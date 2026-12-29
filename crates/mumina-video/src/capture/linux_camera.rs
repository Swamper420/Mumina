//! V4L2 webcams via the same system GStreamer installation as Wayland capture.
use super::{ScreenCapturer, linux};
use crate::{
    CaptureConfig, CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError,
};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use std::{fs, path::Path};

pub(super) fn list() -> Vec<ScreenSource> {
    let mut sources = Vec::new();
    for entry in fs::read_dir("/sys/class/video4linux")
        .into_iter()
        .flatten()
        .flatten()
    {
        let node = entry.file_name().to_string_lossy().into_owned();
        // UVC exposes a second metadata-only node. Only offer the primary video interface.
        if !node
            .strip_prefix("video")
            .is_some_and(|s| s.parse::<u32>().is_ok())
            || !Path::new("/dev").join(&node).exists()
            || !fs::read_to_string(entry.path().join("index")).is_ok_and(|s| s.trim() == "0")
        {
            continue;
        }
        let name = fs::read_to_string(entry.path().join("name")).unwrap_or_default();
        sources.push(ScreenSource {
            id: format!("camera:{node}"),
            name: format!("{} ({node})", name.trim()),
            kind: ScreenSourceKind::Camera,
            is_primary: false,
            width: 1280,
            height: 720,
            refresh_hz: None,
        });
    }
    sources.sort_by(|a, b| a.id.cmp(&b.id));
    sources
}

pub(super) fn open(
    node: &str,
    config: &CaptureConfig,
) -> Result<Box<dyn ScreenCapturer>, VideoError> {
    let source = list()
        .into_iter()
        .find(|s| s.id == format!("camera:{node}"))
        .ok_or_else(|| VideoError::SourceNotFound(node.into()))?;
    let mut cmd = Command::new("gst-launch-1.0");
    cmd.args(["-q","v4l2src",&format!("device=/dev/{node}"),"!", "video/x-raw,width=(int)[1,1920],height=(int)[1,1080];image/jpeg,width=(int)[1,1920],height=(int)[1,1080]","!","decodebin"]);
    Camera::start(cmd, source, config.fps)
}

/// Raw RGB on the standard output, at most `fps` pictures a second.
fn configure_output(cmd: &mut Command, out_w: u16, out_h: u16, fps: u8) {
    let caps = format!("video/x-raw,format=RGB,width={out_w},height={out_h}");
    cmd.args([
        "!",
        "videoconvert",
        "!",
        "videoscale",
        "add-borders=true",
        "!",
        "videorate",
        "drop-only=true",
        &format!("max-rate={fps}"),
        "!",
        &caps,
        "!",
        "fdsink",
        "fd=1",
    ]);
}

struct Camera {
    source: ScreenSource,
    child: Child,
    frames: Receiver<Vec<u8>>,
    first: Option<Vec<u8>>,
    last: Instant,
}

impl Camera {
    fn start(
        mut cmd: Command,
        source: ScreenSource,
        fps: u8,
    ) -> Result<Box<dyn ScreenCapturer>, VideoError> {
        configure_output(&mut cmd, 1280, 720, fps.clamp(1, 30));
        linux::scrub_appimage_env(&mut cmd);
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| {
                VideoError::CaptureUnavailable(format!(
                    "Camera requires gst-launch-1.0 with V4L2 support ({e})"
                ))
            })?;
        let mut stdout = child.stdout.take().expect("piped stdout");
        let (tx, frames) = mpsc::sync_channel(1);
        let mut camera = Self {
            source,
            child,
            frames,
            first: None,
            last: Instant::now(),
        };
        // Separate reader so stopping a stalled camera can still kill and reap the helper.
        std::thread::Builder::new()
            .name("mumina-camera-reader".into())
            .spawn(move || {
                loop {
                    let mut data = vec![0; 1280 * 720 * 3];
                    if stdout.read_exact(&mut data).is_err() || tx.send(data).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| VideoError::CaptureFailed(e.to_string()))?;
        camera.first=Some(camera.frames.recv_timeout(Duration::from_secs(6)).map_err(|_|VideoError::CaptureUnavailable("Camera did not start. Check camera access, other apps and GStreamer V4L2 plugins.".into()))?);
        Ok(Box::new(camera))
    }
}
impl ScreenCapturer for Camera {
    fn source_info(&self) -> ScreenSource {
        self.source.clone()
    }
    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        let data = match self
            .first
            .take()
            .map(Ok)
            .unwrap_or_else(|| self.frames.recv_timeout(timeout))
        {
            Ok(data) => data,
            Err(RecvTimeoutError::Timeout) if self.last.elapsed() < Duration::from_secs(5) => {
                return Ok(None);
            }
            Err(_) => {
                return Err(VideoError::CaptureFailed(
                    "Camera stopped delivering frames".into(),
                ));
            }
        };
        self.last = Instant::now();
        Ok(Some(CapturedFrame::cpu(
            1280,
            720,
            1280 * 3,
            PixelFormat::Rgb24,
            data,
        )))
    }
}
impl Drop for Camera {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
#[ignore = "requires GStreamer with videotestsrc"]
fn pipeline_delivers_rgb_and_stops() {
    let mut cmd = Command::new("gst-launch-1.0");
    cmd.args(["-q", "videotestsrc", "is-live=true", "!", "decodebin"]);
    let mut camera = Camera::start(
        cmd,
        ScreenSource {
            id: "camera:test".into(),
            name: "test".into(),
            width: 1280,
            height: 720,
            is_primary: false,
            kind: ScreenSourceKind::Camera,
            refresh_hz: None,
        },
        15,
    )
    .unwrap();
    for _ in 0..2 {
        let frame = camera.next_frame(Duration::from_secs(1)).unwrap().unwrap();
        assert_eq!(frame.data.len(), frame.stride * 720);
    }
}

#[test]
#[ignore = "requires gst-launch-1.0 and videotestsrc"]
fn rate_limit_preserves_sparse_frames_and_caps_fast_sources() {
    for (rate, count, expected) in [(1, 61, 61), (60, 120, 120), (120, 240, 120)] {
        let mut cmd = Command::new("gst-launch-1.0");
        cmd.args([
            "-q",
            "videotestsrc",
            "pattern=black",
            &format!("num-buffers={count}"),
            "!",
            &format!("video/x-raw,width=66,height=32,framerate={rate}/1"),
        ]);
        configure_output(&mut cmd, 66, 32, 60);
        let output = cmd.output().expect("launch pipeline");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        // 66 RGB pixels occupy 198 bytes plus two bytes of row padding.
        assert_eq!(output.stdout.len(), expected * 200 * 32, "input fps {rate}");
    }
}
