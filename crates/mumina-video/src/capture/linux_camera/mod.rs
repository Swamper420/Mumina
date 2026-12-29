//! Native single-planar V4L2 webcams.
mod decode;
mod v4l2;
use super::{ScreenCapturer, pace::FramePacer};
use crate::{CaptureConfig, CapturedFrame, ScreenSource, ScreenSourceKind, VideoError};
use std::time::{Duration, Instant};
use v4l2::Device;

const MJPG: u32 = u32::from_le_bytes(*b"MJPG");
const YUYV: u32 = u32::from_le_bytes(*b"YUYV");
const NV12: u32 = u32::from_le_bytes(*b"NV12");
const RGB: u32 = u32::from_le_bytes(*b"RGB3");
const BGR: u32 = u32::from_le_bytes(*b"BGR3");

fn supported(code: u32) -> bool {
    matches!(code, MJPG | YUYV | NV12 | RGB | BGR)
}

// Mirrors struct mode in mumina_v4l2.c. num/den are seconds per frame.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Mode {
    code: u32,
    w: u32,
    h: u32,
    num: u32,
    den: u32,
    stride: u32,
    full: u32,
}
impl Mode {
    fn valid(self) -> bool {
        supported(self.code)
            && (2..=1920).contains(&self.w)
            && (2..=1080).contains(&self.h)
            && (!matches!(self.code, YUYV | NV12) || self.w.is_multiple_of(2))
            && (self.code != NV12 || self.h.is_multiple_of(2))
    }
    fn fps(self) -> u32 {
        self.den
            .saturating_add(self.num / 2)
            .checked_div(self.num)
            .unwrap_or_default()
    }
    fn score(self, w: u32, h: u32, fps: u32) -> (u32, bool, u32, bool, std::cmp::Reverse<u32>) {
        let fits = self.w <= w && self.h <= h;
        let area = self.w * self.h;
        (
            self.fps().min(fps),
            fits,
            if fits { area } else { u32::MAX - area },
            self.code != MJPG,
            std::cmp::Reverse(self.fps().abs_diff(fps)),
        )
    }
}

fn node_number(s: &str) -> Option<u32> {
    let n = s.strip_prefix("video")?;
    n.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| n.parse().ok())?
}
fn source(node: &str, dev: &Device, mode: Mode) -> ScreenSource {
    ScreenSource {
        id: format!("camera:{node}"),
        name: format!("{} ({node})", dev.name),
        kind: ScreenSourceKind::Camera,
        is_primary: false,
        width: mode.w,
        height: mode.h,
        refresh_hz: None,
    }
}
pub(super) fn list() -> Vec<ScreenSource> {
    let mut entries: Vec<_> = std::fs::read_dir("/dev")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let node = e.file_name().into_string().ok()?;
            Some((node_number(&node)?, node, e.path()))
        })
        .collect();
    entries.sort_by_key(|e| e.0);
    entries
        .into_iter()
        .filter_map(|(_, node, path)| {
            let device = Device::open(&path).ok()?;
            let best = device
                .modes(1920, 1080, 30)
                .into_iter()
                .max_by_key(|m| m.score(1920, 1080, 30))?;
            Some(source(&node, &device, best))
        })
        .collect()
}
pub(super) fn open(
    node: &str,
    config: &CaptureConfig,
) -> Result<Box<dyn ScreenCapturer>, VideoError> {
    node_number(node).ok_or_else(|| VideoError::SourceNotFound(node.into()))?;
    let device = Device::open(&std::path::Path::new("/dev").join(node))?;
    let w = u32::from(config.max_width.clamp(2, 1920));
    let h = u32::from(config.max_height.clamp(2, 1080));
    let fps = u32::from(config.fps.max(1));
    let best = device
        .modes(w, h, fps)
        .into_iter()
        .max_by_key(|m| m.score(w, h, fps))
        .ok_or_else(|| VideoError::CaptureUnavailable("no supported webcam size".into()))?;
    let mut source = source(node, &device, best);
    let (stream, mode) = device.start(best)?;
    source.width = mode.w;
    source.height = mode.h;
    Ok(Box::new(Camera {
        source,
        mode,
        stream,
        pacer: FramePacer::new(config.fps),
    }))
}

struct Camera {
    source: ScreenSource,
    mode: Mode,
    stream: v4l2::Stream,
    pacer: FramePacer,
}
impl ScreenCapturer for Camera {
    fn source_info(&self) -> ScreenSource {
        self.source.clone()
    }
    fn max_fps(&self) -> Option<u8> {
        u8::try_from(self.mode.fps()).ok().filter(|v| *v != 0)
    }
    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame_reusing(timeout, &mut Vec::new())
    }
    fn next_frame_reusing(
        &mut self,
        timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        let start = Instant::now();
        if !self.pacer.wait_for_push(timeout) {
            return Ok(None);
        }
        let frame = self
            .stream
            .read(timeout.saturating_sub(start.elapsed()), |bytes| {
                decode::convert(self.mode, bytes, storage)
            })?;
        if frame.is_some() {
            self.pacer.took();
        }
        Ok(frame)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn format_prioritizes_rate_then_size_then_raw() {
        let mode = |code, w, h, den| Mode {
            code,
            w,
            h,
            num: 1,
            den,
            ..Mode::default()
        };
        let score = |m: Mode| m.score(1920, 1080, 30);
        assert!(score(mode(MJPG, 1920, 1080, 30)) > score(mode(YUYV, 1920, 1080, 5)));
        assert!(score(mode(YUYV, 1280, 720, 30)) > score(mode(MJPG, 1280, 720, 30)));
        assert!(score(mode(MJPG, 1920, 1080, 30)) > score(mode(NV12, 1280, 720, 60)));
        assert_eq!(node_number("video17"), Some(17));
        assert_eq!(node_number("video0/../null"), None);
    }
    #[test]
    #[ignore = "needs a connected V4L2 webcam"]
    fn live_webcam() {
        let source = list().into_iter().next().expect("no camera available");
        for _ in 0..2 {
            let mut camera = open(
                source.id.strip_prefix("camera:").unwrap(),
                &CaptureConfig::default(),
            )
            .unwrap();
            let actual = camera.source_info();
            let frame = camera.next_frame(Duration::from_secs(3)).unwrap().unwrap();
            assert_eq!((frame.width, frame.height), (actual.width, actual.height));
            assert_eq!(frame.data.len(), frame.stride * frame.height as usize);
        }
    }
}
