//! H.264 decoder sessions.

use std::ffi::{CStr, c_char, c_int};
use std::ptr;

use super::{ERR_LEN, ErrBuf};
use crate::hw::{DecodeTarget, DecodedPicture, DecodedPixelFormat, ensure_loaded, fit_dimensions};
use crate::{GpuSurface, VideoError};

#[repr(C)]
pub(crate) struct RawDecoder {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn mff_decoder_open(hw_mode: c_int, err: *mut c_char, errlen: c_int) -> *mut RawDecoder;
    fn mff_decoder_close(d: *mut RawDecoder);
    fn mff_decoder_hw_name(d: *mut RawDecoder) -> *const c_char;
    fn mff_decoder_error_unsupported(code: c_int) -> c_int;
    fn mff_decoder_send(
        d: *mut RawDecoder,
        data: *const u8,
        size: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mff_decoder_receive(
        d: *mut RawDecoder,
        width: *mut c_int,
        height: *mut c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    #[allow(clippy::too_many_arguments)]
    fn mff_decoder_convert(
        d: *mut RawDecoder,
        out: *mut u8,
        out_cap: c_int,
        dst_w: c_int,
        dst_h: c_int,
        out_fmt: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mff_decoder_flush(d: *mut RawDecoder);
    #[cfg(target_os = "linux")]
    fn mff_decoder_export(
        d: *mut RawDecoder,
        out: *mut super::dmabuf::MffDmaBuf,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
}

/// Picture buffers kept for reuse.
const SPARE_BUFFERS: usize = 4;

/// FFmpeg-backed H.264 decoder (hardware hwaccel when available, software otherwise).
pub struct H264Decoder {
    raw: *mut RawDecoder,
    spare: Vec<Vec<u8>>,
    exporter: SurfaceExporter,
}

// SAFETY: exclusively owned handle used only through `&mut self` on one thread at a time.
unsafe impl Send for H264Decoder {}

fn stream_error(code: c_int, err: &ErrBuf) -> VideoError {
    // SAFETY: plain integer comparison in the shim.
    if unsafe { mff_decoder_error_unsupported(code) } == 1 {
        VideoError::Unsupported(format!(
            "this device can't decode this kind of H.264 stream ({})",
            err.message()
        ))
    } else {
        VideoError::DecodeFailed(err.message())
    }
}

impl H264Decoder {
    pub fn open(prefer_hardware: bool) -> Result<Self, VideoError> {
        ensure_loaded()?;
        let mut err = ErrBuf::new();
        // SAFETY: error buffer length matches; returns null on failure.
        let raw =
            unsafe { mff_decoder_open(c_int::from(prefer_hardware), err.ptr(), ERR_LEN as c_int) };
        if raw.is_null() {
            return Err(VideoError::CodecUnavailable(err.message()));
        }
        Ok(Self {
            raw,
            spare: Vec::new(),
            exporter: SurfaceExporter::default(),
        })
    }

    /// Active hardware decode API (e.g. `vaapi`, `d3d11va`), or `None` in software mode.
    #[must_use]
    pub fn hardware_name(&self) -> Option<String> {
        // SAFETY: returns a pointer into the live decoder or a static empty string.
        let name = unsafe { CStr::from_ptr(mff_decoder_hw_name(self.raw)) };
        let s = name.to_string_lossy();
        if s.is_empty() {
            None
        } else {
            Some(s.into_owned())
        }
    }

    pub fn flush(&mut self) {
        // SAFETY: live handle.
        unsafe { mff_decoder_flush(self.raw) };
    }

    /// Give the memory of a picture that is no longer needed back for the next one.
    pub fn recycle(&mut self, data: Vec<u8>) {
        if self.spare.len() < SPARE_BUFFERS && data.capacity() > 0 {
            self.spare.push(data);
        }
    }

    /// A buffer of `len` bytes with old contents: fresh pages for every picture cost more than
    /// decoding it.
    fn buffer(&mut self, len: usize) -> Vec<u8> {
        let mut data = self.spare.pop().unwrap_or_default();
        data.resize(len, 0);
        data
    }

    /// Decode one Annex-B access unit and hand out every finished picture (usually one) the way
    /// `target` wants it.
    pub fn decode(
        &mut self,
        access_unit: &[u8],
        target: &DecodeTarget,
    ) -> Result<Vec<DecodedPicture>, VideoError> {
        if access_unit.is_empty() || access_unit.len() > i32::MAX as usize {
            return Err(VideoError::InvalidFrame(
                "empty or oversized access unit".into(),
            ));
        }
        let mut err = ErrBuf::new();
        // SAFETY: the slice is valid for `len` bytes; the shim copies it into a padded packet.
        let rc = unsafe {
            mff_decoder_send(
                self.raw,
                access_unit.as_ptr(),
                access_unit.len() as c_int,
                err.ptr(),
                ERR_LEN as c_int,
            )
        };
        if rc < 0 {
            return Err(stream_error(rc, &err));
        }

        let mut pictures = Vec::new();
        loop {
            let mut w: c_int = 0;
            let mut h: c_int = 0;
            let mut err = ErrBuf::new();
            // SAFETY: out-pointers are valid locals.
            let rc = unsafe {
                mff_decoder_receive(self.raw, &mut w, &mut h, err.ptr(), ERR_LEN as c_int)
            };
            if rc == 0 {
                break;
            }
            if rc < 0 {
                return Err(stream_error(rc, &err));
            }
            let src_w = u16::try_from(w.clamp(2, 8192)).unwrap_or(8192);
            let src_h = u16::try_from(h.clamp(2, 8192)).unwrap_or(8192);
            if target.allow_gpu
                && let Some(surface) = self.export(src_w, src_h)
            {
                pictures.push(surface);
                continue;
            }
            pictures.push(self.download(src_w, src_h, target)?);
        }
        Ok(pictures)
    }

    /// The picture just received, left where it is on the GPU. `None` if this one has to go
    /// through CPU memory.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn export(&mut self, width: u16, height: u16) -> Option<DecodedPicture> {
        Some(DecodedPicture {
            width,
            height,
            format: DecodedPixelFormat::Nv12,
            data: Vec::new(),
            // SAFETY: this decoder owns the current picture and exporter.
            surface: Some(unsafe { self.exporter.surface(self.raw, width, height) }?),
            timestamp_us: None,
        })
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    fn export(&self, _width: u16, _height: u16) -> Option<DecodedPicture> {
        None
    }

    /// The picture just received, in CPU memory.
    fn download(
        &mut self,
        src_w: u16,
        src_h: u16,
        target: &DecodeTarget,
    ) -> Result<DecodedPicture, VideoError> {
        let format = target.format;
        let (width, height) = fit_dimensions(src_w, src_h, target.max_width, target.max_height);
        let len = format.buffer_len(width, height);
        let mut data = self.buffer(len);
        let fmt_code: c_int = match format {
            DecodedPixelFormat::I420 => 0,
            DecodedPixelFormat::Rgba => 1,
            DecodedPixelFormat::Nv12 => 2,
        };
        let mut err = ErrBuf::new();
        // SAFETY: `data` has exactly `len` bytes, which the shim validates against the
        // required size for `(width, height, format)` before writing.
        let written = unsafe {
            mff_decoder_convert(
                self.raw,
                data.as_mut_ptr(),
                len as c_int,
                c_int::from(width),
                c_int::from(height),
                fmt_code,
                err.ptr(),
                ERR_LEN as c_int,
            )
        };
        if written < 0 {
            return Err(VideoError::DecodeFailed(err.message()));
        }
        Ok(DecodedPicture {
            width,
            height,
            format,
            data,
            surface: None,
            timestamp_us: None,
        })
    }

    /// [`Self::decode`] for decoders that need the presentation time. FFmpeg finishes the picture
    /// of an access unit before it returns.
    pub fn decode_at(
        &mut self,
        access_unit: &[u8],
        _timestamp_us: u64,
        target: &DecodeTarget,
    ) -> Result<Vec<DecodedPicture>, VideoError> {
        self.decode(access_unit, target)
    }

    /// Pictures finished since the last call, without waiting.
    pub fn poll(&mut self, _target: &DecodeTarget) -> Result<Vec<DecodedPicture>, VideoError> {
        Ok(Vec::new())
    }

    /// Whether pictures are still on their way, so that [`Self::poll`] is worth calling.
    #[must_use]
    pub const fn has_pending(&self) -> bool {
        false
    }
}

impl Drop for H264Decoder {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            // SAFETY: handle created by `mff_decoder_open` and freed exactly once.
            unsafe { mff_decoder_close(self.raw) };
            self.raw = ptr::null_mut();
        }
    }
}

/// One per decoder. The Windows converter caches its device across pictures.
#[derive(Default)]
pub(crate) struct SurfaceExporter {
    #[cfg(target_os = "windows")]
    exporter: super::d3d11::Exporter,
}
impl SurfaceExporter {
    #[cfg(target_os = "windows")]
    pub(crate) unsafe fn surface(
        &mut self,
        raw: *mut RawDecoder,
        width: u16,
        height: u16,
    ) -> Option<GpuSurface> {
        // SAFETY: live handle, always the same one.
        unsafe { self.exporter.export(raw, width, height) }
    }

    #[cfg(target_os = "linux")]
    pub(crate) unsafe fn surface(
        &self,
        raw: *mut RawDecoder,
        _width: u16,
        _height: u16,
    ) -> Option<GpuSurface> {
        let mut err = ErrBuf::new();
        let buffer = super::dmabuf::describe(|out| {
            // SAFETY: live handle, a description to fill in and an error buffer.
            unsafe { mff_decoder_export(raw, out, err.ptr(), ERR_LEN as c_int) }
        })
        .inspect_err(|_| tracing::debug!(error = err.message(), "keeping to CPU pictures"))
        .ok()??;
        Some(GpuSurface::DmaBuf(std::sync::Arc::new(buffer)))
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    pub(crate) unsafe fn surface(
        &self,
        _raw: *mut RawDecoder,
        _width: u16,
        _height: u16,
    ) -> Option<GpuSurface> {
        None
    }
}
