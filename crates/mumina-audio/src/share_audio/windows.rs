//! Windows share audio: WASAPI process loopback of everything except Mumina's own process tree
//! (see `csrc/mumina_loopback.cpp`).

use std::ffi::{CStr, c_char, c_int, c_void};
use std::time::Duration;

use super::{SHARE_AUDIO_CHANNELS, ShareAudioCapture};
use crate::AudioError;

// Justification: FFI to the in-tree C++ WASAPI shim compiled by build.rs for Windows targets.
#[allow(unsafe_code)]
unsafe extern "C" {
    fn mlb_open(exclude_pid: u32, err: *mut c_char, errlen: c_int) -> *mut c_void;
    fn mlb_read(
        c: *mut c_void,
        out: *mut f32,
        max_frames: c_int,
        timeout_ms: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mlb_close(c: *mut c_void);
}

const ERR_LEN: usize = 256;
/// Up to one second of stereo audio per read.
const MAX_READ_FRAMES: usize = 48_000;

fn err_string(buf: &[c_char]) -> String {
    // Justification: the shim always NUL-terminates via snprintf; the buffer is zero-initialised.
    #[allow(unsafe_code)]
    let s = unsafe { CStr::from_ptr(buf.as_ptr()) };
    s.to_string_lossy().into_owned()
}

pub(super) struct LoopbackCapture {
    handle: *mut c_void,
    scratch: Vec<f32>,
}

// Justification: the WASAPI audio client from process loopback activation is agile, and this
// handle is owned exclusively by one capture thread at a time.
#[allow(unsafe_code)]
unsafe impl Send for LoopbackCapture {}

impl LoopbackCapture {
    pub(super) fn open() -> Result<Self, AudioError> {
        let mut err = [0 as c_char; ERR_LEN];
        // Justification: valid error buffer of the declared length.
        #[allow(unsafe_code)]
        let handle = unsafe { mlb_open(std::process::id(), err.as_mut_ptr(), ERR_LEN as c_int) };
        if handle.is_null() {
            return Err(AudioError::Capture(format!(
                "system audio capture: {}",
                err_string(&err)
            )));
        }
        Ok(Self {
            handle,
            scratch: vec![0.0; MAX_READ_FRAMES * SHARE_AUDIO_CHANNELS],
        })
    }
}

impl ShareAudioCapture for LoopbackCapture {
    fn read(&mut self, out: &mut Vec<f32>, timeout: Duration) -> Result<usize, AudioError> {
        let mut err = [0 as c_char; ERR_LEN];
        let timeout_ms = timeout.as_millis().min(i32::MAX as u128) as c_int;
        // Justification: live handle owned by self; `scratch` holds MAX_READ_FRAMES stereo frames.
        #[allow(unsafe_code)]
        let frames = unsafe {
            mlb_read(
                self.handle,
                self.scratch.as_mut_ptr(),
                MAX_READ_FRAMES as c_int,
                timeout_ms,
                err.as_mut_ptr(),
                ERR_LEN as c_int,
            )
        };
        if frames < 0 {
            return Err(AudioError::Capture(format!(
                "system audio capture: {}",
                err_string(&err)
            )));
        }
        let samples = frames as usize * SHARE_AUDIO_CHANNELS;
        out.extend_from_slice(&self.scratch[..samples]);
        Ok(samples)
    }

    fn describe(&self) -> String {
        "system audio (excluding Mumina)".to_string()
    }
}

impl Drop for LoopbackCapture {
    fn drop(&mut self) {
        // Justification: handle was returned by mlb_open and is closed exactly once.
        #[allow(unsafe_code)]
        unsafe {
            mlb_close(self.handle);
        }
    }
}
