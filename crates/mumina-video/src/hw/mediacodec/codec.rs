//! Thin owner of one `AMediaCodec`, used synchronously from a single codec thread.
// Justification: this module is the FFI boundary to libmediandk. The codec handle is created,
// used and deleted only here. Buffer slices borrow the codec and end before their index is given
// back with `queue`/`release`.
#![allow(unsafe_code)]

use std::ffi::{CString, c_char, c_void};
use std::ptr::{self, NonNull};
use std::sync::OnceLock;
use std::time::Duration;

use ndk::media::media_format::MediaFormat;
use ndk::native_window::NativeWindow;
use ndk_sys as ffi;

use super::catalog::MIME;

const KEY_FRAME: u32 = ffi::AMEDIACODEC_BUFFER_FLAG_KEY_FRAME as u32;
const CODEC_CONFIG: u32 = ffi::AMEDIACODEC_BUFFER_FLAG_CODEC_CONFIG as u32;

/// A failed codec call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecError {
    call: &'static str,
    status: i32,
}

impl CodecError {
    /// The device has no codec session left, or gave ours to another app.
    pub fn is_resource_limit(self) -> bool {
        [
            ffi::media_status_t::AMEDIACODEC_ERROR_INSUFFICIENT_RESOURCE.0,
            ffi::media_status_t::AMEDIACODEC_ERROR_RECLAIMED.0,
        ]
        .contains(&self.status)
    }
}

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} failed ({})", self.call, self.status)
    }
}

type Result<T> = std::result::Result<T, CodecError>;

fn check(call: &'static str, status: ffi::media_status_t) -> Result<()> {
    match status {
        ffi::media_status_t::AMEDIA_OK => Ok(()),
        other => Err(CodecError {
            call,
            status: other.0,
        }),
    }
}

/// One finished output buffer. Has to go back with [`Codec::release`].
#[derive(Debug, Clone, Copy)]
pub struct Output {
    pub index: usize,
    pub timestamp_us: u64,
    offset: usize,
    size: usize,
    flags: u32,
}

impl Output {
    pub const fn is_empty(&self) -> bool {
        self.size == 0
    }
    pub const fn is_keyframe(&self) -> bool {
        self.flags & KEY_FRAME != 0
    }
    /// Parameter sets instead of a picture.
    pub const fn is_config(&self) -> bool {
        self.flags & CODEC_CONFIG != 0
    }
}

pub enum Dequeued {
    Output(Output),
    /// The output format or buffers changed. Ask again.
    Changed,
    Nothing,
}

pub struct Codec {
    raw: NonNull<ffi::AMediaCodec>,
    started: bool,
}

// SAFETY: AMediaCodec may be used from any thread, one call at a time, which `&mut self` ensures.
unsafe impl Send for Codec {}

impl Codec {
    /// The codec called `name`, or the system's choice for H.264.
    pub fn create(name: Option<&str>, encoder: bool) -> Result<Self> {
        let failed = CodecError {
            call: "creating the codec",
            status: 0,
        };
        let text = CString::new(name.unwrap_or(MIME)).map_err(|_| failed)?;
        // SAFETY: a valid NUL-terminated string. Returns null on failure.
        let raw = unsafe {
            match (name, encoder) {
                (Some(_), _) => ffi::AMediaCodec_createCodecByName(text.as_ptr()),
                (None, true) => ffi::AMediaCodec_createEncoderByType(text.as_ptr()),
                (None, false) => ffi::AMediaCodec_createDecoderByType(text.as_ptr()),
            }
        };
        NonNull::new(raw)
            .map(|raw| Self {
                raw,
                started: false,
            })
            .ok_or(failed)
    }

    pub fn start(
        &mut self,
        format: &MediaFormat,
        surface: Option<&NativeWindow>,
        encoder: bool,
    ) -> Result<()> {
        let flags = if encoder {
            ffi::AMEDIACODEC_CONFIGURE_FLAG_ENCODE as u32
        } else {
            0
        };
        let window = surface.map_or(ptr::null_mut(), |s| s.ptr().as_ptr());
        // SAFETY: codec, format and window are live for the call. The codec takes its own
        // references.
        check("configure", unsafe {
            ffi::AMediaCodec_configure(
                self.raw.as_ptr(),
                format.as_ptr(),
                window,
                ptr::null_mut(),
                flags,
            )
        })?;
        // SAFETY: live, configured codec.
        check("start", unsafe {
            ffi::AMediaCodec_start(self.raw.as_ptr())
        })?;
        self.started = true;
        Ok(())
    }

    pub fn flush(&mut self) -> Result<()> {
        // SAFETY: live codec.
        check("flush", unsafe {
            ffi::AMediaCodec_flush(self.raw.as_ptr())
        })
    }

    /// Index of a free input buffer.
    pub fn dequeue_input(&mut self, wait: Duration) -> Result<Option<usize>> {
        // SAFETY: live codec.
        let index =
            unsafe { ffi::AMediaCodec_dequeueInputBuffer(self.raw.as_ptr(), micros(wait)) };
        match index {
            0.. => Ok(Some(index as usize)),
            -1 => Ok(None),
            status => Err(CodecError {
                call: "dequeueInputBuffer",
                status: status as i32,
            }),
        }
    }

    /// The memory of input buffer `index`.
    pub fn input(&mut self, index: usize) -> Result<&mut [u8]> {
        let mut size = 0;
        // SAFETY: live codec. The buffer stays ours until it is queued, which needs `&mut self`.
        // It is plain shared memory, so any byte pattern in it is a valid `u8`.
        unsafe {
            let data = ffi::AMediaCodec_getInputBuffer(self.raw.as_ptr(), index, &mut size);
            if data.is_null() {
                return Err(CodecError {
                    call: "getInputBuffer",
                    status: 0,
                });
            }
            Ok(std::slice::from_raw_parts_mut(data, size))
        }
    }

    pub fn queue(&mut self, index: usize, size: usize, timestamp_us: u64) -> Result<()> {
        // SAFETY: live codec and an index it handed out. It validates the size.
        check("queueInputBuffer", unsafe {
            ffi::AMediaCodec_queueInputBuffer(self.raw.as_ptr(), index, 0, size, timestamp_us, 0)
        })
    }

    pub fn dequeue_output(&mut self, wait: Duration) -> Result<Dequeued> {
        let mut info = ffi::AMediaCodecBufferInfo {
            offset: 0,
            size: 0,
            presentationTimeUs: 0,
            flags: 0,
        };
        // SAFETY: live codec and a valid out-pointer.
        let index = unsafe {
            ffi::AMediaCodec_dequeueOutputBuffer(self.raw.as_ptr(), &mut info, micros(wait))
        };
        match index {
            0.. => Ok(Dequeued::Output(Output {
                index: index as usize,
                timestamp_us: u64::try_from(info.presentationTimeUs).unwrap_or(0),
                offset: usize::try_from(info.offset).unwrap_or(0),
                size: usize::try_from(info.size).unwrap_or(0),
                flags: info.flags,
            })),
            -1 => Ok(Dequeued::Nothing),
            -3 | -2 => Ok(Dequeued::Changed),
            status => Err(CodecError {
                call: "dequeueOutputBuffer",
                status: status as i32,
            }),
        }
    }

    /// Copy of the bytes of an encoder's output buffer.
    pub fn read(&mut self, output: &Output) -> Result<Vec<u8>> {
        let mut capacity = 0;
        // SAFETY: live codec. The buffer is ours until it is released, which needs `&mut self`,
        // and the range is checked against its size.
        unsafe {
            let data =
                ffi::AMediaCodec_getOutputBuffer(self.raw.as_ptr(), output.index, &mut capacity);
            let end = output.offset.saturating_add(output.size);
            // Some versions report the valid size instead of the capacity.
            if data.is_null() || (end > capacity && output.size > capacity) {
                return Err(CodecError {
                    call: "getOutputBuffer",
                    status: 0,
                });
            }
            Ok(std::slice::from_raw_parts(data.add(output.offset), output.size).to_vec())
        }
    }

    /// Give an output buffer back, on its way to the surface if `render`.
    pub fn release(&mut self, index: usize, render: bool) -> Result<()> {
        // SAFETY: live codec and an index it handed out.
        check("releaseOutputBuffer", unsafe {
            ffi::AMediaCodec_releaseOutputBuffer(self.raw.as_ptr(), index, render)
        })
    }

    pub fn set_parameter(&mut self, key: &str, value: i32) -> Result<()> {
        let mut params = MediaFormat::new();
        params.set_i32(key, value);
        // SAFETY: live codec and format.
        check("setParameters", unsafe {
            ffi::AMediaCodec_setParameters(self.raw.as_ptr(), params.as_ptr())
        })
    }

    pub fn set_surface(&mut self, surface: &NativeWindow) -> Result<()> {
        // SAFETY: live codec and window. The codec takes its own reference.
        check("setOutputSurface", unsafe {
            ffi::AMediaCodec_setOutputSurface(self.raw.as_ptr(), surface.ptr().as_ptr())
        })
    }

    /// `(stride, slice height)` of the input buffers, from Android 9 on.
    pub fn input_geometry(&mut self) -> Option<(usize, usize)> {
        type GetFormat = unsafe extern "C" fn(*mut ffi::AMediaCodec) -> *mut ffi::AMediaFormat;
        static GET: OnceLock<Option<GetFormat>> = OnceLock::new();
        let get = (*GET.get_or_init(|| {
            symbol(c"libmediandk.so", c"AMediaCodec_getInputFormat")
                // SAFETY: the symbol has this signature since API 28.
                .map(|p| unsafe { std::mem::transmute::<*mut c_void, GetFormat>(p) })
        }))?;
        // SAFETY: live codec. The returned format is ours to free.
        let format = unsafe { NonNull::new(get(self.raw.as_ptr()))? };
        let read = |key: &std::ffi::CStr| {
            let mut value = 0;
            // SAFETY: live format, valid key and out-pointer.
            unsafe { ffi::AMediaFormat_getInt32(format.as_ptr(), key.as_ptr(), &mut value) }
                .then_some(value)
                .and_then(|v| usize::try_from(v).ok())
                .filter(|v| *v > 0)
        };
        let geometry = (read(c"stride"), read(c"slice-height"));
        // SAFETY: ours, and not used afterwards.
        unsafe { ffi::AMediaFormat_delete(format.as_ptr()) };
        Some((geometry.0?, geometry.1?))
    }
}

impl Drop for Codec {
    fn drop(&mut self) {
        // SAFETY: the handle was created by `create` and is deleted exactly once.
        unsafe {
            if self.started {
                ffi::AMediaCodec_stop(self.raw.as_ptr());
            }
            ffi::AMediaCodec_delete(self.raw.as_ptr());
        }
    }
}

fn micros(wait: Duration) -> i64 {
    i64::try_from(wait.as_micros()).unwrap_or(i64::MAX)
}

/// A symbol newer than the oldest Android we run on.
pub fn symbol(library: &std::ffi::CStr, name: &std::ffi::CStr) -> Option<*mut c_void> {
    // SAFETY: valid NUL-terminated names. The system library stays loaded for the process.
    let found = unsafe {
        let handle = libc::dlopen(library.as_ptr().cast::<c_char>(), libc::RTLD_NOW);
        if handle.is_null() {
            return None;
        }
        libc::dlsym(handle, name.as_ptr().cast::<c_char>())
    };
    (!found.is_null()).then_some(found)
}
