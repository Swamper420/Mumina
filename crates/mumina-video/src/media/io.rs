//! Files and readers as FFmpeg sees them: callbacks over boxed Rust I/O.
// Justification: `boxed` hands a heap allocation to exactly one native handle, which calls back
// from one thread at a time and frees it once through `rust_io_close`.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub(crate) type MfmReadFn = unsafe extern "C" fn(*mut c_void, *mut u8, c_int) -> c_int;
pub(crate) type MfmWriteFn = unsafe extern "C" fn(*mut c_void, *const u8, c_int) -> c_int;
pub(crate) type MfmSeekFn = unsafe extern "C" fn(*mut c_void, i64, c_int) -> i64;
pub(crate) type MfmCloseFn = unsafe extern "C" fn(*mut c_void);

pub(crate) trait MediaIo: Read + Write + Seek + Send {}
impl<T: Read + Write + Seek + Send> MediaIo for T {}

struct IoBox(Box<dyn MediaIo>);

/// Give a file or reader to native code.
pub(crate) fn boxed(io: impl MediaIo + 'static) -> *mut c_void {
    Box::into_raw(Box::new(IoBox(Box::new(io)))).cast()
}

/// A source nobody writes to.
pub(crate) struct ReadOnly<R>(pub R);

impl<R: Read> Read for ReadOnly<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl<R: Seek> Seek for ReadOnly<R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.0.seek(pos)
    }
}

impl<R> Write for ReadOnly<R> {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::Unsupported.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) const ERR_LEN: usize = 320;

pub(crate) fn err_message(buf: &[c_char; ERR_LEN]) -> String {
    // SAFETY: zero-initialised buffer that the shim NUL-terminates via snprintf.
    let s = unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .trim()
        .to_string();
    if s.is_empty() {
        "unknown FFmpeg error".to_string()
    } else {
        s
    }
}

pub(crate) unsafe extern "C" fn rust_io_read(
    opaque: *mut c_void,
    buf: *mut u8,
    buf_size: c_int,
) -> c_int {
    if opaque.is_null() || buf.is_null() || buf_size <= 0 {
        return -1;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `opaque` is owned exclusively by the single-threaded FFmpeg handle.
        let holder = unsafe { &mut *opaque.cast::<IoBox>() };
        // SAFETY: FFmpeg provides a writable buffer of `buf_size` bytes.
        let slice = unsafe { std::slice::from_raw_parts_mut(buf, buf_size as usize) };
        match holder.0.read(slice) {
            Ok(n) => c_int::try_from(n).unwrap_or(buf_size),
            Err(_) => -1,
        }
    }));
    res.unwrap_or(-1)
}

pub(crate) unsafe extern "C" fn rust_io_seek(
    opaque: *mut c_void,
    offset: i64,
    origin: c_int,
) -> i64 {
    if opaque.is_null() {
        return -1;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `opaque` is owned exclusively by the single-threaded FFmpeg handle.
        let holder = unsafe { &mut *opaque.cast::<IoBox>() };
        let whence = match origin {
            0 => match u64::try_from(offset) {
                Ok(v) => SeekFrom::Start(v),
                Err(_) => return -1,
            },
            1 => SeekFrom::Current(offset),
            2 => SeekFrom::End(offset),
            _ => return -1,
        };
        match holder.0.seek(whence) {
            Ok(pos) => i64::try_from(pos).unwrap_or(-1),
            Err(_) => -1,
        }
    }));
    res.unwrap_or(-1)
}

pub(crate) unsafe extern "C" fn rust_io_close(opaque: *mut c_void) {
    if !opaque.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: allocated by `boxed` and freed once.
            unsafe {
                drop(Box::from_raw(opaque.cast::<IoBox>()));
            }
        }));
    }
}

/// Writes all of it, or returns -1.
pub(crate) unsafe extern "C" fn rust_io_write(
    opaque: *mut c_void,
    buf: *const u8,
    len: c_int,
) -> c_int {
    let Ok(size) = usize::try_from(len) else {
        return -1;
    };
    if opaque.is_null() || buf.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `opaque` is owned exclusively by the single-threaded FFmpeg handle.
        let holder = unsafe { &mut *opaque.cast::<IoBox>() };
        // SAFETY: FFmpeg provides `len` readable bytes.
        let data = unsafe { std::slice::from_raw_parts(buf, size) };
        if holder.0.write_all(data).is_ok() {
            len
        } else {
            -1
        }
    }))
    .unwrap_or(-1)
}
