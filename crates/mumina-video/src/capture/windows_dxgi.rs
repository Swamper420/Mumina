//! DXGI Desktop Duplication capturer (see `csrc/mumina_dxgi.cpp`).
//!
//! Change-driven GPU capture: a static desktop costs nothing, a game at 60+ fps is copied once
//! per presented frame (paced to the configured frame rate). Falls back to GDI in `windows.rs`
//! when duplication is unavailable (Windows 7, RDP sessions, some hybrid-GPU laptops).

use std::ffi::{CStr, c_char, c_int, c_longlong, c_void};
use std::time::{Duration, Instant};

use crate::capture::ScreenCapturer;
use crate::{CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError};

use super::windows::WinMonitor;

// Justification: FFI to the in-tree C++ DXGI shim compiled by build.rs for Windows targets.
#[allow(unsafe_code)]
unsafe extern "C" {
    fn mdx_open(left: c_int, top: c_int, err: *mut c_char, errlen: c_int) -> *mut c_void;
    fn mdx_size(c: *const c_void, width: *mut c_int, height: *mut c_int);
    fn mdx_next(c: *mut c_void, timeout_ms: c_int, err: *mut c_char, errlen: c_int) -> c_int;
    fn mdx_read(
        c: *mut c_void,
        out: *mut u8,
        out_cap: c_longlong,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mdx_close(c: *mut c_void);
}

fn err_string(buf: &[c_char]) -> String {
    // Justification: the shim always NUL-terminates via snprintf; the buffer is zero-initialised.
    #[allow(unsafe_code)]
    let s = unsafe { CStr::from_ptr(buf.as_ptr()) };
    s.to_string_lossy().into_owned()
}

pub struct DxgiScreenCapturer {
    monitor: WinMonitor,
    handle: *mut c_void,
    frame_interval: Duration,
    last_capture: Option<Instant>,
}

// Justification: the duplication handle and its D3D11 device are owned exclusively by this
// capturer and only used from the single capture OS thread after construction.
#[allow(unsafe_code)]
unsafe impl Send for DxgiScreenCapturer {}

impl DxgiScreenCapturer {
    pub fn open(monitor: WinMonitor, fps: u8) -> Result<Self, VideoError> {
        let mut err = [0 as c_char; 256];
        // Justification: valid error buffer of the declared length.
        #[allow(unsafe_code)]
        let handle = unsafe { mdx_open(monitor.x, monitor.y, err.as_mut_ptr(), 256) };
        if handle.is_null() {
            return Err(VideoError::CaptureUnavailable(format!(
                "DXGI desktop duplication: {}",
                err_string(&err)
            )));
        }
        let fps = u64::from(fps.clamp(1, 120));
        Ok(Self {
            monitor,
            handle,
            frame_interval: Duration::from_micros(1_000_000 / fps),
            last_capture: None,
        })
    }

    fn size(&self) -> (u32, u32) {
        let (mut w, mut h) = (0, 0);
        // Justification: live handle owned by self; out-pointers are valid stack locals.
        #[allow(unsafe_code)]
        unsafe {
            mdx_size(self.handle, &mut w, &mut h);
        }
        (w.max(0) as u32, h.max(0) as u32)
    }
}

impl ScreenCapturer for DxgiScreenCapturer {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            id: self.monitor.id.clone(),
            name: self.monitor.name.clone(),
            width: self.monitor.width,
            height: self.monitor.height,
            is_primary: self.monitor.is_primary,
            kind: ScreenSourceKind::Monitor,
        }
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame_reusing(timeout, &mut Vec::new())
    }

    fn next_frame_reusing(
        &mut self,
        timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        // Pace to the configured frame rate; DXGI accumulates updates, so waiting here means the
        // next acquire returns the newest image rather than a stale one.
        let mut budget = timeout;
        if let Some(last) = self.last_capture {
            let elapsed = last.elapsed();
            if elapsed < self.frame_interval {
                let rem = self.frame_interval - elapsed;
                if rem >= timeout {
                    std::thread::sleep(timeout);
                    return Ok(None);
                }
                std::thread::sleep(rem);
                budget = timeout - rem;
            }
        }

        let mut err = [0 as c_char; 256];
        let timeout_ms = budget.as_millis().min(i32::MAX as u128) as c_int;
        // Justification: live handle owned by self; valid error buffer.
        #[allow(unsafe_code)]
        let rc = unsafe { mdx_next(self.handle, timeout_ms, err.as_mut_ptr(), 256) };
        match rc {
            0 => return Ok(None),
            1 => {}
            _ => {
                return Err(VideoError::CaptureFailed(format!(
                    "DXGI desktop duplication: {}",
                    err_string(&err)
                )));
            }
        }

        let (w, h) = self.size();
        let len = (w as usize) * (h as usize) * 4;
        storage.resize(len, 0);
        // Justification: mdx_read checks the byte count against the acquired frame.
        #[allow(unsafe_code)]
        let rc = unsafe {
            mdx_read(
                self.handle,
                storage.as_mut_ptr(),
                len as c_longlong,
                err.as_mut_ptr(),
                256,
            )
        };
        if rc != 1 {
            return Err(VideoError::CaptureFailed(format!(
                "DXGI readback failed: {}",
                err_string(&err)
            )));
        }
        self.last_capture = Some(Instant::now());
        Ok(Some(CapturedFrame {
            width: w,
            height: h,
            stride: (w as usize) * 4,
            format: PixelFormat::Bgra,
            data: std::mem::take(storage),
        }))
    }
}

impl Drop for DxgiScreenCapturer {
    fn drop(&mut self) {
        // Justification: handle was returned by mdx_open and is closed exactly once.
        #[allow(unsafe_code)]
        unsafe {
            mdx_close(self.handle);
        }
    }
}
