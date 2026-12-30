//! Safe wrappers over the C++ FFmpeg shim (`csrc/mumina_ffmpeg*.cpp`).
// Justification: this module is the FFI boundary to the runtime-loaded FFmpeg shim. Every
// `unsafe` block passes owned, correctly-sized buffers and opaque handles that are only
// created/destroyed here; handles are never shared between threads concurrently.
#![allow(unsafe_code)]

#[cfg(target_os = "windows")]
mod d3d11;
pub(crate) mod decoder;
#[cfg(target_os = "linux")]
pub(super) mod dmabuf;
mod encoder;
#[cfg(target_os = "linux")]
mod gpu_input;

use std::ffi::{CStr, CString, c_char, c_int};
use std::path::PathBuf;

pub use decoder::H264Decoder;
// Android encodes with MediaCodec.
#[cfg(not(target_os = "android"))]
pub use encoder::H264Encoder;

unsafe extern "C" {
    fn mff_load(dirs: *const c_char, log_level: c_int, err: *mut c_char, errlen: c_int) -> c_int;
    fn mff_versions() -> *const c_char;
}

const ERR_LEN: usize = 320;

// FFmpeg log levels (libavutil/log.h).
const AV_LOG_QUIET: c_int = -8;
const AV_LOG_WARNING: c_int = 24;

struct ErrBuf([c_char; ERR_LEN]);

impl ErrBuf {
    fn new() -> Self {
        Self([0; ERR_LEN])
    }
    fn ptr(&mut self) -> *mut c_char {
        self.0.as_mut_ptr()
    }
    fn message(&self) -> String {
        // SAFETY: the buffer is zero-initialised and the shim always NUL-terminates via snprintf.
        let msg = unsafe { CStr::from_ptr(self.0.as_ptr()) };
        let s = msg.to_string_lossy().trim().to_string();
        if s.is_empty() {
            "unknown FFmpeg error".to_string()
        } else {
            s
        }
    }
}

pub(super) fn load(dirs: &[PathBuf]) -> Result<String, String> {
    let joined = dirs
        .iter()
        .map(|d| d.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    let c_dirs = CString::new(joined).map_err(|_| "invalid FFmpeg search path".to_string())?;
    let level = if std::env::var_os("MUMINA_FFMPEG_LOG").is_some() {
        AV_LOG_WARNING
    } else {
        AV_LOG_QUIET
    };
    let mut err = ErrBuf::new();
    // SAFETY: valid NUL-terminated strings and an error buffer of the advertised length.
    let rc = unsafe { mff_load(c_dirs.as_ptr(), level, err.ptr(), ERR_LEN as c_int) };
    if rc != 0 {
        return Err(err.message());
    }
    // SAFETY: returns a pointer to a static NUL-terminated buffer inside the shim.
    let version = unsafe { CStr::from_ptr(mff_versions()) };
    Ok(version.to_string_lossy().into_owned())
}
