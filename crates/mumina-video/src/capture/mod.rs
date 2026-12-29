//! Platform screen capture abstraction and headless synthetic test capturer.

use std::time::{Duration, Instant};

use crate::{
    CaptureConfig, CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError,
};

#[cfg(any(test, target_os = "android"))]
pub mod android_screen;
pub mod cursor;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod linux_camera;
pub mod pace;
#[cfg(any(test, target_os = "windows"))]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))] // only its tests run elsewhere
mod win_logic;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
mod windows_camera;
#[cfg(all(target_os = "windows", mumina_dxgi))]
mod windows_dxgi;
#[cfg(target_os = "windows")]
mod windows_gdi;

/// Pluggable screen capture source polled on a dedicated OS capture thread.
pub trait ScreenCapturer: Send {
    fn source_info(&self) -> ScreenSource;

    /// Capture the next raw frame, waiting up to `timeout` if the backend is push-based.
    /// Returning `Ok(None)` indicates no new frame arrived before `timeout`.
    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError>;

    /// Backends that overwrite every pixel can take ownership of the supplied storage
    /// on success. A timeout leaves it available for the next poll.
    fn next_frame_reusing(
        &mut self,
        timeout: Duration,
        _storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame(timeout)
    }

    /// Highest rate this backend really delivers at the current size, if it knows.
    fn max_fps(&self) -> Option<u8> {
        None
    }

    /// Whether frames may be [`GpuSurface`](crate::GpuSurface)s. Turned off when nobody can take
    /// them from the GPU after all; the source stays open and goes on with frames in CPU memory.
    fn set_gpu_frames(&mut self, _allow: bool) {}
}

/// Enumerate available screen capture sources on the current operating system.
#[must_use]
pub fn list_screen_sources() -> Vec<ScreenSource> {
    #[cfg(target_os = "linux")]
    {
        let mut sources = linux::list_linux_sources();
        sources.extend(linux_camera::list());
        sources
    }
    #[cfg(target_os = "windows")]
    {
        let mut sources = windows::list_windows_sources();
        sources.extend(windows_camera::list());
        sources
    }
    #[cfg(target_os = "android")]
    {
        android_screen::sources(crate::phone_camera::list())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "android")))]
    {
        Vec::new()
    }
}

/// Open a live OS screen capturer for `config.source_id` (or the primary/default source if `None`).
pub fn open_screen_capturer(
    source_id: Option<&str>,
    config: &CaptureConfig,
) -> Result<Box<dyn ScreenCapturer>, VideoError> {
    if let Some(id) = source_id.and_then(|id| id.strip_prefix("camera:")) {
        #[cfg(target_os = "linux")]
        return linux_camera::open(id, config);
        #[cfg(target_os = "windows")]
        return windows_camera::open(id);
        #[cfg(target_os = "android")]
        return crate::phone_camera::open(id);
        #[cfg(not(any(target_os = "android", target_os = "windows", target_os = "linux")))]
        return Err(VideoError::SourceNotFound(id.into()));
    }
    if source_id == Some("synthetic:test") {
        let w = u32::from(config.max_width.clamp(160, 1920));
        let h = u32::from(config.max_height.clamp(120, 1080));
        return Ok(Box::new(SyntheticScreenCapturer::new(w, h, config.fps)));
    }

    #[cfg(target_os = "linux")]
    {
        linux::open_linux_capturer(source_id, config)
    }
    #[cfg(target_os = "windows")]
    {
        windows::open_windows_capturer(source_id, config)
    }
    #[cfg(target_os = "android")]
    {
        match source_id {
            None | Some(android_screen::ID) => android_screen::open(),
            Some(id) => Err(VideoError::SourceNotFound(id.into())),
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "android")))]
    {
        let _ = (source_id, config);
        Err(VideoError::CaptureUnavailable(
            "native screen capture unavailable on this platform".to_string(),
        ))
    }
}

/// Deterministic animated RGB test pattern capturer for headless integration tests and offline demos.
pub struct SyntheticScreenCapturer {
    width: u32,
    height: u32,
    frame_interval: Duration,
    frame_index: u64,
    last_emit: Option<Instant>,
    buf: Vec<u8>,
}

impl SyntheticScreenCapturer {
    #[must_use]
    pub fn new(width: u32, height: u32, fps: u8) -> Self {
        let w = width.clamp(64, 1920);
        let h = height.clamp(64, 1080);
        let fps = u64::from(fps.clamp(1, 60));
        let mut buf = vec![0u8; (w * h * 3) as usize];
        // Static dark-Aero slate background so partial updates exercise dirty-tile deltas.
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 3) as usize;
                buf[idx] = 24;
                buf[idx + 1] = 32;
                buf[idx + 2] = 44;
            }
        }
        Self {
            width: w,
            height: h,
            frame_interval: Duration::from_millis((1000 / fps).max(1)),
            frame_index: 0,
            last_emit: None,
            buf,
        }
    }
}

impl ScreenCapturer for SyntheticScreenCapturer {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            id: "synthetic:test".to_string(),
            name: format!("Synthetic Test Pattern ({}x{})", self.width, self.height),
            width: self.width,
            height: self.height,
            is_primary: false,
            kind: ScreenSourceKind::Synthetic,
            refresh_hz: None,
        }
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        if let Some(last) = self.last_emit {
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

        // Draw a small moving 32x32 highlight block so consecutive frames differ by only 1-2 tiles.
        let w = self.width as usize;
        let h = self.height as usize;
        let block = 32usize.min(w).min(h);
        let prev_x = ((self.frame_index.saturating_sub(1) as usize) * 8) % (w - block + 1).max(1);
        let curr_x = ((self.frame_index as usize) * 8) % (w - block + 1).max(1);
        let y0 = (h / 2).saturating_sub(block / 2);

        if self.frame_index > 0 {
            for dy in 0..block {
                for dx in 0..block {
                    let idx = ((y0 + dy) * w + (prev_x + dx)) * 3;
                    self.buf[idx] = 24;
                    self.buf[idx + 1] = 32;
                    self.buf[idx + 2] = 44;
                }
            }
        }
        for dy in 0..block {
            for dx in 0..block {
                let idx = ((y0 + dy) * w + (curr_x + dx)) * 3;
                self.buf[idx] = 90;
                self.buf[idx + 1] = 180;
                self.buf[idx + 2] = 245;
            }
        }

        self.frame_index += 1;
        self.last_emit = Some(Instant::now());

        Ok(Some(CapturedFrame::cpu(
            self.width,
            self.height,
            w * 3,
            PixelFormat::Rgb24,
            self.buf.clone(),
        )))
    }
}
