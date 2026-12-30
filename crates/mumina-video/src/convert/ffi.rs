//! Safe wrapper over `csrc/mumina_convert.cpp`.
// Justification: this module is the FFI boundary to the converter. Every `unsafe` block passes
// boxed readers and writers that the native job owns and frees through `rust_io_close`, valid
// out-pointers, and an opaque handle that is created and destroyed only here.
#![allow(unsafe_code)]

use std::ffi::{CString, c_char, c_int, c_void};
use std::fs::File;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use super::{AudioPlan, Encoder, Plan, VideoPlan};
use crate::VideoError;
use crate::media::io::{
    ERR_LEN, MfmCloseFn, MfmReadFn, MfmSeekFn, MfmWriteFn, boxed, err_message, rust_io_close,
    rust_io_read, rust_io_seek, rust_io_write,
};

#[repr(C)]
struct RawJob {
    _private: [u8; 0],
}

#[repr(C)]
struct ConfigRaw {
    encoder: *const c_char,
    plain: i32,
    width: i32,
    height: i32,
    video_kbps: i32,
    max_fps_milli: i32,
    audio_kbps: i32,
    hardware: i32,
    start_ms: i64,
    end_ms: i64,
}

#[repr(C)]
struct OutputRaw {
    out: *mut c_void,
    reread: *mut c_void,
    write: MfmWriteFn,
    seek: MfmSeekFn,
    read: MfmReadFn,
    close: MfmCloseFn,
}

unsafe extern "C" {
    #[allow(clippy::too_many_arguments)]
    fn mfc_open(
        input: *mut c_void,
        size: i64,
        read: MfmReadFn,
        seek: MfmSeekFn,
        close: MfmCloseFn,
        out: *const OutputRaw,
        cfg: *const ConfigRaw,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut RawJob;
    fn mfc_step(job: *mut RawJob, done_ms: *mut i64, err: *mut c_char, errlen: c_int) -> c_int;
    fn mfc_close(job: *mut RawJob);
    fn mfc_try(
        name: *const c_char,
        plain: c_int,
        w: c_int,
        h: c_int,
        kbps: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
}

struct Job(*mut RawJob);

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: created by `mfc_open` and freed once.
        unsafe { mfc_close(self.0) };
    }
}

fn int(v: u32) -> c_int {
    c_int::try_from(v).unwrap_or(c_int::MAX)
}

fn millis(v: u64) -> i64 {
    // Leaves room for the shim's finer clock.
    i64::try_from(v)
        .unwrap_or(i64::MAX)
        .min(i64::MAX / 1_000_000)
}

pub(super) fn try_encoder(encoder: Encoder, width: u32, height: u32) -> Result<(), VideoError> {
    let name = CString::new(encoder.name).unwrap_or_default();
    let mut err = [0 as c_char; ERR_LEN];
    // SAFETY: a NUL-terminated name and an error buffer of the advertised length.
    let rc = unsafe {
        mfc_try(
            name.as_ptr(),
            encoder.plain.into(),
            int(width),
            int(height),
            2000,
            err.as_mut_ptr(),
            ERR_LEN as c_int,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(VideoError::CodecUnavailable(err_message(&err)))
    }
}

pub(super) fn run(
    input: &Path,
    output: &Path,
    plan: &Plan,
    encoder: Option<Encoder>,
    hardware: bool,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<u64, VideoError> {
    let failed = |e: std::io::Error| VideoError::EncodeFailed(e.to_string());
    let source = File::open(input).map_err(failed)?;
    let size = i64::try_from(source.metadata().map_err(failed)?.len()).unwrap_or(i64::MAX);
    let (out, reread) = super::create(output).map_err(failed)?;
    let name = CString::new(encoder.map_or("", |e| e.name)).unwrap_or_default();
    let (width, height, video_kbps, max_fps) = match plan.video {
        VideoPlan::Keep => (0, 0, 0, 0),
        VideoPlan::Encode {
            width,
            height,
            kbps,
            max_fps_milli,
        } => (width, height, kbps, max_fps_milli.unwrap_or(0)),
    };
    let config = ConfigRaw {
        encoder: name.as_ptr(),
        plain: encoder.is_some_and(|e| e.plain).into(),
        width: int(width),
        height: int(height),
        video_kbps: int(video_kbps),
        max_fps_milli: int(max_fps),
        audio_kbps: match plan.audio {
            AudioPlan::None => -1,
            AudioPlan::Keep => 0,
            AudioPlan::Encode { kbps } => int(kbps),
        },
        hardware: hardware.into(),
        start_ms: millis(plan.start_ms),
        end_ms: plan.end_ms.map_or(-1, millis),
    };
    let target = OutputRaw {
        out: boxed(out),
        reread: boxed(reread),
        write: rust_io_write,
        seek: rust_io_seek,
        read: rust_io_read,
        close: rust_io_close,
    };
    let mut err = [0 as c_char; ERR_LEN];
    // SAFETY: the job takes over all three handles and closes them even when it fails to open.
    // `name` outlives the job, which keeps the pointer to it.
    let raw = unsafe {
        mfc_open(
            boxed(source),
            size,
            rust_io_read,
            rust_io_seek,
            rust_io_close,
            &target,
            &config,
            err.as_mut_ptr(),
            ERR_LEN as c_int,
        )
    };
    if raw.is_null() {
        return Err(VideoError::EncodeFailed(err_message(&err)));
    }
    let job = Job(raw);
    loop {
        if super::cancelled(cancel) {
            return Err(VideoError::Cancelled);
        }
        let mut done_ms = 0;
        // SAFETY: live job and valid out-pointers.
        let rc = unsafe { mfc_step(job.0, &mut done_ms, err.as_mut_ptr(), ERR_LEN as c_int) };
        match rc {
            1 => progress((done_ms as f32 / plan.duration_ms.max(1) as f32).clamp(0.0, 1.0)),
            0 => break,
            _ => return Err(VideoError::EncodeFailed(err_message(&err))),
        }
    }
    drop(job);
    Ok(std::fs::metadata(output).map_err(failed)?.len())
}
