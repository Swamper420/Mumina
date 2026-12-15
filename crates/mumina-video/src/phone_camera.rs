//! Android camera preview. Platform handles stay with the Activity. Conversion runs
//! on the video capture thread, away from Java callbacks and the async runtime.
//!
//! [`DUAL`] streams the rear and front cameras at once (where Android reports the pair can run
//! concurrently) as one picture: stacked while the phone is upright, side by side when it is
//! turned sideways. Every frame follows the current display rotation.
use crate::{
    CapturedFrame, PixelFormat, ScreenCapturer, ScreenSource, ScreenSourceKind, VideoError,
};
use std::sync::OnceLock;
use std::time::Duration;

/// Bridge id of the rear + front camera pair.
pub const DUAL: &str = "dual";

/// One camera feed as the Activity opened it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lens {
    /// NV21 preview size in sensor orientation.
    pub width: u32,
    pub height: u32,
    /// Clockwise sensor rotation relative to the device's natural orientation.
    pub sensor_degrees: u32,
    pub front: bool,
}

impl Lens {
    /// Clockwise rotation that makes this feed upright on a display rotated by `display_degrees`.
    #[must_use]
    pub fn upright_degrees(&self, display_degrees: u32) -> u32 {
        let d = display_degrees % 360;
        if self.front {
            (self.sensor_degrees + d) % 360
        } else {
            (self.sensor_degrees + 360 - d) % 360
        }
    }

    fn upright_size(&self, display_degrees: u32) -> (u32, u32) {
        if matches!(self.upright_degrees(display_degrees), 90 | 270) {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }
}

pub trait CameraBridge: Sync {
    fn cameras(&self) -> Vec<(String, String)>;
    /// Opens one lens, or the rear then the front lens for [`DUAL`].
    fn start(&self, id: &str) -> Result<Vec<Lens>, String>;
    /// Latest NV21 preview of feed `slot`: empty on timeout, None when closed.
    fn poll(&self, slot: usize, timeout: Duration) -> Option<Vec<u8>>;
    /// Clockwise display rotation in degrees (0, 90, 180 or 270).
    fn display_rotation(&self) -> u32;
    fn stop(&self);
}
static BRIDGE: OnceLock<&'static dyn CameraBridge> = OnceLock::new();

pub fn install(bridge: &'static dyn CameraBridge) {
    let _ = BRIDGE.set(bridge);
}

#[must_use]
pub fn list() -> Vec<ScreenSource> {
    let Some(bridge) = BRIDGE.get() else {
        return vec![];
    };
    bridge
        .cameras()
        .into_iter()
        .map(|(id, name)| ScreenSource {
            id: format!("camera:{id}"),
            name,
            width: 0,
            height: 0,
            is_primary: false,
            kind: ScreenSourceKind::Camera,
        })
        .collect()
}

pub fn open(id: &str) -> Result<Box<dyn ScreenCapturer>, VideoError> {
    let mut source = list()
        .into_iter()
        .find(|s| s.id == format!("camera:{id}"))
        .ok_or_else(|| VideoError::SourceNotFound(id.into()))?;
    let bridge = *BRIDGE.get().ok_or(VideoError::Cancelled)?;
    let lenses = bridge.start(id).map_err(VideoError::CaptureUnavailable)?;
    if lenses.is_empty() || lenses.len() > 2 {
        bridge.stop();
        return Err(VideoError::CaptureUnavailable(
            "The camera reported no preview".into(),
        ));
    }
    let layout = Layout::new(&lenses, bridge.display_rotation());
    (source.width, source.height) = (layout.width, layout.height);
    Ok(Box::new(PhoneCamera {
        source,
        bridge,
        frames: vec![Vec::new(); lenses.len()],
        lenses,
    }))
}

/// Where each upright feed goes in the shared picture.
#[derive(Debug, PartialEq, Eq)]
struct Layout {
    width: u32,
    height: u32,
    /// Per feed: rotation and top-left corner.
    feeds: Vec<(u32, u32, u32)>,
}

impl Layout {
    fn new(lenses: &[Lens], display_degrees: u32) -> Self {
        let sizes: Vec<_> = lenses
            .iter()
            .map(|l| l.upright_size(display_degrees))
            .collect();
        // Upright camera pictures share the screen's shape: tall ones stack, wide ones sit side by side.
        let stacked = sizes.first().is_some_and(|&(w, h)| h > w);
        let (width, height) = if stacked {
            (
                sizes.iter().map(|s| s.0).max().unwrap_or(0),
                sizes.iter().map(|s| s.1).sum(),
            )
        } else {
            (
                sizes.iter().map(|s| s.0).sum(),
                sizes.iter().map(|s| s.1).max().unwrap_or(0),
            )
        };
        let mut offset = 0;
        let feeds = lenses
            .iter()
            .zip(&sizes)
            .map(|(lens, &(w, h))| {
                // Centre a smaller feed across the other axis.
                let at = if stacked {
                    ((width - w) / 2, offset)
                } else {
                    (offset, (height - h) / 2)
                };
                offset += if stacked { h } else { w };
                (lens.upright_degrees(display_degrees), at.0, at.1)
            })
            .collect();
        Self {
            width,
            height,
            feeds,
        }
    }
}

struct PhoneCamera {
    source: ScreenSource,
    bridge: &'static dyn CameraBridge,
    lenses: Vec<Lens>,
    /// Newest NV21 picture of every feed. The first feed paces capture; the others reuse their
    /// last picture until a newer one arrives.
    frames: Vec<Vec<u8>>,
}
impl Drop for PhoneCamera {
    fn drop(&mut self) {
        self.bridge.stop();
    }
}
impl ScreenCapturer for PhoneCamera {
    fn source_info(&self) -> ScreenSource {
        self.source.clone()
    }
    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame_reusing(timeout, &mut Vec::new())
    }
    fn next_frame_reusing(
        &mut self,
        timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        for slot in 0..self.lenses.len() {
            let wait = if slot == 0 { timeout } else { Duration::ZERO };
            let bytes = self
                .bridge
                .poll(slot, wait)
                .ok_or_else(|| VideoError::CaptureFailed("Camera closed".into()))?;
            if !bytes.is_empty() {
                self.frames[slot] = bytes;
            } else if slot == 0 {
                return Ok(None);
            }
        }
        let layout = Layout::new(&self.lenses, self.bridge.display_rotation());
        compose(&layout, &self.lenses, &self.frames, storage)?;
        (self.source.width, self.source.height) = (layout.width, layout.height);
        Ok(Some(CapturedFrame {
            width: layout.width,
            height: layout.height,
            stride: layout.width as usize * 3,
            format: PixelFormat::Rgb24,
            data: std::mem::take(storage),
        }))
    }
}

/// Draw every feed upright into one RGB picture. A feed without a picture yet stays black.
fn compose(
    layout: &Layout,
    lenses: &[Lens],
    frames: &[Vec<u8>],
    out: &mut Vec<u8>,
) -> Result<(), VideoError> {
    let stride = layout.width as usize;
    out.clear();
    out.resize(stride * layout.height as usize * 3, 0);
    for ((lens, frame), &(rotation, x0, y0)) in lenses.iter().zip(frames).zip(&layout.feeds) {
        if frame.is_empty() {
            continue;
        }
        convert(
            frame,
            lens.width as usize,
            lens.height as usize,
            rotation,
            out,
            stride,
            (x0 as usize, y0 as usize),
        )?;
    }
    Ok(())
}

/// Convert one NV21 picture to RGB, rotated clockwise by `rotation`, into `out` (an RGB picture
/// `stride` pixels wide) with its top-left corner at `at`.
fn convert(
    nv21: &[u8],
    w: usize,
    h: usize,
    rotation: u32,
    out: &mut [u8],
    stride: usize,
    at: (usize, usize),
) -> Result<(), VideoError> {
    let (rw, rh) = if matches!(rotation, 90 | 270) {
        (h, w)
    } else {
        (w, h)
    };
    if w > 4096
        || h > 4096
        || !w.is_multiple_of(2)
        || !h.is_multiple_of(2)
        || nv21.len() != w * h * 3 / 2
        || !matches!(rotation, 0 | 90 | 180 | 270)
        || at.0 + rw > stride
        || (at.1 + rh) * stride * 3 > out.len()
    {
        return Err(VideoError::InvalidFrame(
            "Invalid NV21 camera preview".into(),
        ));
    }
    for y in 0..h {
        for x in 0..w {
            let uv = w * h + (y / 2) * w + (x & !1);
            let v = i32::from(nv21[uv]) - 128;
            let u = i32::from(nv21[uv + 1]) - 128;
            let l = 298 * (i32::from(nv21[y * w + x]) - 16).max(0) + 128;
            let (dx, dy) = match rotation {
                90 => (h - 1 - y, x),
                180 => (w - 1 - x, h - 1 - y),
                270 => (y, w - 1 - x),
                _ => (x, y),
            };
            let pos = 3 * ((at.1 + dy) * stride + at.0 + dx);
            let clamp = |n: i32| (n >> 8).clamp(0, 255) as u8;
            out[pos..pos + 3].copy_from_slice(&[
                clamp(l + 409 * v),
                clamp(l - 100 * u - 208 * v),
                clamp(l + 516 * u),
            ]);
        }
    }
    Ok(())
}

#[test]
fn preview_rotation_and_chroma() {
    let mut out = vec![0; 8 * 3];
    for (rotation, white) in [(0, 0), (90, 1), (180, 7), (270, 6)] {
        out.fill(0);
        let stride = if rotation % 180 == 0 { 4 } else { 2 };
        convert(
            &[235, 16, 16, 16, 16, 16, 16, 16, 128, 128, 128, 128],
            4,
            2,
            rotation,
            &mut out,
            stride,
            (0, 0),
        )
        .unwrap();
        assert_eq!(&out[white * 3..white * 3 + 3], &[255; 3]);
        assert_eq!(out.iter().filter(|&&b| b != 0).count(), 3);
    }
    convert(&[82, 82, 82, 82, 240, 90], 2, 2, 0, &mut out, 2, (0, 0)).unwrap();
    assert_eq!(&out[..3], &[255, 1, 0]);
    assert!(convert(&[0; 5], 2, 2, 0, &mut out, 2, (0, 0)).is_err());
    // A picture that would not fit the canvas is refused, not wrapped.
    assert!(convert(&[82, 82, 82, 82, 240, 90], 2, 2, 0, &mut out, 2, (1, 0)).is_err());
}

#[test]
fn dual_layout_follows_display_rotation() {
    // Typical phone: rear sensor at 90°, front at 270°, both 640 × 480.
    let rear = Lens {
        width: 640,
        height: 480,
        sensor_degrees: 90,
        front: false,
    };
    let front = Lens {
        sensor_degrees: 270,
        front: true,
        ..rear
    };
    let pair = [rear, front];
    // Upright phone: two portrait pictures stacked, rear on top.
    assert_eq!(
        Layout::new(&pair, 0),
        Layout {
            width: 480,
            height: 1280,
            feeds: vec![(90, 0, 0), (270, 0, 640)],
        }
    );
    // Turned sideways: two landscape pictures side by side, rear on the left.
    for display in [90, 270] {
        let layout = Layout::new(&pair, display);
        assert_eq!((layout.width, layout.height), (1280, 480));
        assert_eq!((layout.feeds[0].1, layout.feeds[1].1), (0, 640));
        assert!(layout.feeds.iter().all(|f| f.0 % 180 == 0));
    }
    // A single camera keeps its own size.
    assert_eq!(Layout::new(&[rear], 0).width, 480);
    // Feeds of different sizes are centred across the shared axis.
    let small = Lens {
        width: 320,
        height: 240,
        ..front
    };
    let layout = Layout::new(&[rear, small], 0);
    assert_eq!((layout.width, layout.height), (480, 960));
    assert_eq!(layout.feeds[1], (270, 120, 640));
}

#[test]
fn compose_draws_both_feeds() {
    let lens = Lens {
        width: 2,
        height: 2,
        sensor_degrees: 0,
        front: false,
    };
    let white = vec![235, 235, 235, 235, 128, 128];
    let layout = Layout::new(&[lens, lens], 0);
    assert_eq!((layout.width, layout.height), (4, 2));
    let mut out = Vec::new();
    // The second feed has no picture yet and stays black.
    compose(
        &layout,
        &[lens, lens],
        &[white.clone(), Vec::new()],
        &mut out,
    )
    .unwrap();
    assert_eq!(&out[..6], &[255; 6]);
    assert_eq!(&out[6..12], &[0; 6]);
    compose(&layout, &[lens, lens], &[white.clone(), white], &mut out).unwrap();
    assert!(out.iter().all(|&b| b == 255));
}
