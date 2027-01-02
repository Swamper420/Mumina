//! wlroots Wayland fallback via `grim -t ppm -`.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::has_command;
use crate::capture::ScreenCapturer;
use crate::{CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError};

pub(super) struct GrimCapturer {
    frame_interval: Duration,
    last_capture: Option<Instant>,
    last_w: u32,
    last_h: u32,
    include_cursor: bool,
}

impl GrimCapturer {
    pub(super) fn new(fps: u8) -> Result<Self, VideoError> {
        if !has_command("grim") {
            return Err(VideoError::CaptureUnavailable(
                "grim command not found in PATH".to_string(),
            ));
        }
        let fps = u64::from(fps.clamp(1, 30));
        Ok(Self {
            frame_interval: Duration::from_millis((1000 / fps).max(1)),
            last_capture: None,
            last_w: 0,
            last_h: 0,
            include_cursor: true,
        })
    }
}

impl ScreenCapturer for GrimCapturer {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            id: "wayland:grim".to_string(),
            name: "Wayland Screen (grim)".to_string(),
            width: self.last_w,
            height: self.last_h,
            is_primary: true,
            kind: ScreenSourceKind::Monitor,
            refresh_hz: None,
        }
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        if let Some(last) = self.last_capture {
            let elapsed = last.elapsed();
            if elapsed < self.frame_interval {
                let rem = self.frame_interval - elapsed;
                if rem > timeout {
                    std::thread::sleep(timeout);
                    return Ok(None);
                }
                std::thread::sleep(rem);
            }
        }

        let mut output = run_grim(self.include_cursor)?;
        if !output.status.success() && self.include_cursor {
            self.include_cursor = false;
            output = run_grim(false)?;
        }
        if !output.status.success() {
            return Err(VideoError::CaptureFailed(format!(
                "grim exited with status {}",
                output.status
            )));
        }

        let (w, h, rgb) = parse_ppm_p6(&output.stdout)?;
        self.last_w = w;
        self.last_h = h;
        self.last_capture = Some(Instant::now());
        Ok(Some(CapturedFrame::cpu(
            w,
            h,
            (w as usize) * 3,
            PixelFormat::Rgb24,
            rgb,
        )))
    }
}

fn run_grim(include_cursor: bool) -> Result<std::process::Output, VideoError> {
    let mut cmd = Command::new("grim");
    if include_cursor {
        cmd.arg("-c");
    }
    cmd.args(["-t", "ppm", "-"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| VideoError::CaptureFailed(format!("grim failed: {e}")))
}

fn parse_ppm_p6(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), VideoError> {
    let mut i = 0usize;
    let mut tokens = Vec::with_capacity(4);
    while tokens.len() < 4 && i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if start < i {
            tokens.push(&bytes[start..i]);
        }
    }
    if tokens.len() < 4 || tokens[0] != b"P6" {
        return Err(VideoError::InvalidFrame("invalid PPM P6 header".into()));
    }
    // Skip single whitespace byte separating maxval and raw RGB bytes.
    if i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let w: u32 = std::str::from_utf8(tokens[1])
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| VideoError::InvalidFrame("invalid PPM width".into()))?;
    let h: u32 = std::str::from_utf8(tokens[2])
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| VideoError::InvalidFrame("invalid PPM height".into()))?;
    let expected = (w as usize)
        .checked_mul(h as usize)
        .and_then(|px| px.checked_mul(3))
        .ok_or_else(|| VideoError::InvalidFrame("PPM dimensions overflow".into()))?;
    let end = i
        .checked_add(expected)
        .ok_or_else(|| VideoError::InvalidFrame("PPM payload length overflow".into()))?;
    if bytes.len() < end {
        return Err(VideoError::InvalidFrame("truncated PPM payload".into()));
    }
    Ok((w, h, bytes[i..end].to_vec()))
}
