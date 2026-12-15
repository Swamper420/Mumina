//! Android camera preview. Platform handles stay with the Activity. Conversion runs
//! on the video capture thread, away from Java callbacks and the async runtime.
use crate::{
    CapturedFrame, PixelFormat, ScreenCapturer, ScreenSource, ScreenSourceKind, VideoError,
};
use std::sync::OnceLock;
use std::time::Duration;

pub trait CameraBridge: Sync {
    fn cameras(&self) -> Vec<(String, String)>;
    /// Sensor width, height and clockwise rotation in degrees.
    fn start(&self, id: &str) -> Result<(u32, u32, u32), String>;
    /// Latest NV21 preview, empty on timeout, None when closed.
    fn poll(&self, timeout: Duration) -> Option<Vec<u8>>;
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
    let (w, h, rotation) = bridge.start(id).map_err(VideoError::CaptureUnavailable)?;
    (source.width, source.height) = if matches!(rotation, 90 | 270) {
        (h, w)
    } else {
        (w, h)
    };
    Ok(Box::new(PhoneCamera {
        source,
        bridge,
        w,
        h,
        rotation,
    }))
}

struct PhoneCamera {
    source: ScreenSource,
    bridge: &'static dyn CameraBridge,
    w: u32,
    h: u32,
    rotation: u32,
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
        let bytes = self
            .bridge
            .poll(timeout)
            .ok_or_else(|| VideoError::CaptureFailed("Camera closed".into()))?;
        if bytes.is_empty() {
            return Ok(None);
        }
        convert(
            &bytes,
            self.w as usize,
            self.h as usize,
            self.rotation,
            storage,
        )?;
        Ok(Some(CapturedFrame {
            width: self.source.width,
            height: self.source.height,
            stride: self.source.width as usize * 3,
            format: PixelFormat::Rgb24,
            data: std::mem::take(storage),
        }))
    }
}

fn convert(
    nv21: &[u8],
    w: usize,
    h: usize,
    rotation: u32,
    out: &mut Vec<u8>,
) -> Result<(), VideoError> {
    if w > 4096
        || h > 4096
        || !w.is_multiple_of(2)
        || !h.is_multiple_of(2)
        || nv21.len() != w * h * 3 / 2
        || !matches!(rotation, 0 | 90 | 180 | 270)
    {
        return Err(VideoError::InvalidFrame(
            "Invalid NV21 camera preview".into(),
        ));
    }
    out.resize(w * h * 3, 0);
    for y in 0..h {
        for x in 0..w {
            let uv = w * h + (y / 2) * w + (x & !1);
            let v = i32::from(nv21[uv]) - 128;
            let u = i32::from(nv21[uv + 1]) - 128;
            let l = 298 * (i32::from(nv21[y * w + x]) - 16).max(0) + 128;
            let pos = 3 * match rotation {
                90 => x * h + h - 1 - y,
                180 => w * h - 1 - y * w - x,
                270 => (w - 1 - x) * h + y,
                _ => y * w + x,
            };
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
    let mut out = vec![];
    for (rotation, white) in [(0, 0), (90, 1), (180, 7), (270, 6)] {
        convert(
            &[235, 16, 16, 16, 16, 16, 16, 16, 128, 128, 128, 128],
            4,
            2,
            rotation,
            &mut out,
        )
        .unwrap();
        assert_eq!(&out[white * 3..white * 3 + 3], &[255; 3]);
        assert_eq!(out.iter().filter(|&&b| b != 0).count(), 3);
    }
    convert(&[82, 82, 82, 82, 240, 90], 2, 2, 0, &mut out).unwrap();
    assert_eq!(&out[..3], &[255, 1, 0]);
    assert!(convert(&[0; 5], 2, 2, 0, &mut out).is_err());
}
