//! Safe wrappers over the C++ FFmpeg shim (`csrc/mumina_ffmpeg.cpp`).
// Justification: this module is the FFI boundary to the runtime-loaded FFmpeg shim. Every
// `unsafe` block passes owned, correctly-sized buffers and opaque handles that are only
// created/destroyed here; handles are never shared between threads concurrently.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int};
use std::path::PathBuf;
use std::ptr;

use super::{
    DecodeTarget, DecodedPicture, DecodedPixelFormat, EncodedPacket, H264EncoderConfig,
    ensure_loaded, is_hardware_encoder,
};
use crate::{CapturedFrame, PixelFormat, VideoError};

#[repr(C)]
struct RawEncoder {
    _private: [u8; 0],
}

#[repr(C)]
struct RawDecoder {
    _private: [u8; 0],
}

#[repr(C)]
struct MffEncoderConfig {
    encoder: *const c_char,
    width: i32,
    height: i32,
    fps: i32,
    bitrate_kbps: i32,
    max_bitrate_kbps: i32,
    gop: i32,
    low_latency: i32,
}

unsafe extern "C" {
    fn mff_load(dirs: *const c_char, log_level: c_int, err: *mut c_char, errlen: c_int) -> c_int;
    fn mff_versions() -> *const c_char;
    fn mff_encoder_open(
        cfg: *const MffEncoderConfig,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut RawEncoder;
    fn mff_encoder_close(e: *mut RawEncoder);
    #[allow(clippy::too_many_arguments)]
    fn mff_encoder_send(
        e: *mut RawEncoder,
        src: *const u8,
        src_w: c_int,
        src_h: c_int,
        src_stride: c_int,
        src_fmt: c_int,
        force_idr: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mff_encoder_receive(
        e: *mut RawEncoder,
        data: *mut *const u8,
        size: *mut c_int,
        is_key: *mut c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mff_decoder_open(hw_mode: c_int, err: *mut c_char, errlen: c_int) -> *mut RawDecoder;
    fn mff_decoder_close(d: *mut RawDecoder);
    fn mff_decoder_hw_name(d: *mut RawDecoder) -> *const c_char;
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

const fn src_format_code(fmt: PixelFormat) -> c_int {
    match fmt {
        PixelFormat::Rgb24 => 0,
        PixelFormat::Rgba => 1,
        PixelFormat::Bgra => 2,
    }
}

/// FFmpeg-backed H.264 encoder session (hardware or software).
pub struct H264Encoder {
    raw: *mut RawEncoder,
    name: String,
    config: H264EncoderConfig,
}

// SAFETY: the encoder handle is exclusively owned and only used through `&mut self`; FFmpeg
// codec contexts may move between threads as long as they are not used concurrently.
unsafe impl Send for H264Encoder {}

impl H264Encoder {
    /// Open the named FFmpeg encoder (e.g. `h264_vaapi`, `h264_nvenc`, `h264_mf:hw`).
    pub fn open(name: &str, config: &H264EncoderConfig) -> Result<Self, VideoError> {
        ensure_loaded()?;
        let c_name = CString::new(name)
            .map_err(|_| VideoError::CodecUnavailable("invalid encoder name".into()))?;
        let fps = i32::from(config.fps.clamp(1, 240));
        let raw_cfg = MffEncoderConfig {
            encoder: c_name.as_ptr(),
            width: i32::from(config.width & !1),
            height: i32::from(config.height & !1),
            fps,
            bitrate_kbps: config.bitrate_kbps.clamp(100, 200_000) as i32,
            max_bitrate_kbps: config.max_bitrate_kbps.clamp(100, 400_000) as i32,
            gop: config.keyframe_interval.clamp(1, 10_000) as i32,
            low_latency: i32::from(config.low_latency),
        };
        let mut err = ErrBuf::new();
        // SAFETY: `raw_cfg` and `c_name` outlive the call; error buffer length is correct.
        let raw = unsafe { mff_encoder_open(&raw_cfg, err.ptr(), ERR_LEN as c_int) };
        if raw.is_null() {
            return Err(VideoError::CodecUnavailable(err.message()));
        }
        Ok(Self {
            raw,
            name: name.to_string(),
            config: *config,
        })
    }

    /// Open and prove the encoder works by encoding a few black test frames.
    ///
    /// Besides producing output, the encoder must honour an IDR request in the middle of the
    /// stream: watchers who join late (or resync after loss) wait for one, and some encoders
    /// answer a forced keyframe with a plain I-frame that a fresh decoder cannot start from.
    pub fn open_verified(name: &str, config: &H264EncoderConfig) -> Result<Self, VideoError> {
        const PROBE_FRAMES: u32 = 16;
        let mut enc = Self::open(name, config)?;
        let w = u32::from(config.width & !1);
        let h = u32::from(config.height & !1);
        let probe = CapturedFrame::cpu(
            w,
            h,
            (w as usize) * 4,
            PixelFormat::Bgra,
            vec![0u8; (w as usize) * (h as usize) * 4],
        );
        let mut sent = 0u32;
        let mut received = 0u32;
        let mut idr_count = 0u32;
        let mut mid_stream_forced = false;
        for i in 0..PROBE_FRAMES {
            // Frame 0 opens the stream with an IDR; once that is out, request a second one.
            let force = i == 0 || (!mid_stream_forced && idr_count >= 1);
            mid_stream_forced |= force && i > 0;
            let packets = enc.encode(&probe, force)?;
            sent += 1;
            received += packets.len() as u32;
            idr_count += packets
                .iter()
                .filter(|p| crate::h264::contains_idr(&p.data))
                .count() as u32;
            if idr_count >= 2 {
                break;
            }
        }
        if received == 0 {
            return Err(VideoError::CodecUnavailable(format!(
                "{name} produced no output for {sent} test frames"
            )));
        }
        if idr_count == 0 {
            return Err(VideoError::CodecUnavailable(format!(
                "{name} did not produce an IDR keyframe on request"
            )));
        }
        if idr_count < 2 {
            return Err(VideoError::CodecUnavailable(format!(
                "{name} ignored a mid-stream IDR request (late watchers could never start decoding)"
            )));
        }
        if received < sent {
            // Encoder still holds test frames internally; reopen so they never reach watchers.
            drop(enc);
            enc = Self::open(name, config)?;
        }
        Ok(enc)
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn is_hardware(&self) -> bool {
        is_hardware_encoder(&self.name)
    }

    #[must_use]
    pub const fn config(&self) -> &H264EncoderConfig {
        &self.config
    }

    /// Convert/scale `frame` to the encoder's dimensions, encode it, and return any finished
    /// access units (usually exactly one with low-latency settings).
    pub fn encode(
        &mut self,
        frame: &CapturedFrame,
        force_idr: bool,
    ) -> Result<Vec<EncodedPacket>, VideoError> {
        let bpp = frame.format.bytes_per_pixel();
        let needed = frame.stride.saturating_mul(frame.height as usize);
        if frame.width == 0
            || frame.height == 0
            || frame.stride < (frame.width as usize) * bpp
            || frame.data.len() < needed
            || frame.stride > i32::MAX as usize
        {
            return Err(VideoError::InvalidFrame(
                "captured frame buffer does not match its dimensions".into(),
            ));
        }
        let mut err = ErrBuf::new();
        // SAFETY: `frame.data` covers `stride * height` bytes (checked above); handle is live.
        let rc = unsafe {
            mff_encoder_send(
                self.raw,
                frame.data.as_ptr(),
                frame.width as c_int,
                frame.height as c_int,
                frame.stride as c_int,
                src_format_code(frame.format),
                c_int::from(force_idr),
                err.ptr(),
                ERR_LEN as c_int,
            )
        };
        if rc < 0 {
            return Err(VideoError::EncodeFailed(err.message()));
        }
        self.drain()
    }

    fn drain(&mut self) -> Result<Vec<EncodedPacket>, VideoError> {
        let mut out = Vec::new();
        loop {
            let mut data: *const u8 = ptr::null();
            let mut size: c_int = 0;
            let mut key: c_int = 0;
            let mut err = ErrBuf::new();
            // SAFETY: out-pointers are valid locals; packet memory stays valid until the next
            // receive call, and we copy it out immediately below.
            let rc = unsafe {
                mff_encoder_receive(
                    self.raw,
                    &mut data,
                    &mut size,
                    &mut key,
                    err.ptr(),
                    ERR_LEN as c_int,
                )
            };
            if rc == 0 {
                break;
            }
            if rc < 0 {
                return Err(VideoError::EncodeFailed(err.message()));
            }
            if !data.is_null() && size > 0 {
                // SAFETY: FFmpeg guarantees `size` readable bytes at `data` for this packet.
                let bytes = unsafe { std::slice::from_raw_parts(data, size as usize) }.to_vec();
                out.push(EncodedPacket {
                    data: bytes,
                    keyframe: key != 0,
                });
            }
        }
        Ok(out)
    }
}

impl Drop for H264Encoder {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            // SAFETY: handle created by `mff_encoder_open` and freed exactly once.
            unsafe { mff_encoder_close(self.raw) };
            self.raw = ptr::null_mut();
        }
    }
}

/// FFmpeg-backed H.264 decoder (hardware hwaccel when available, software otherwise).
pub struct H264Decoder {
    raw: *mut RawDecoder,
}

// SAFETY: exclusively owned handle used only through `&mut self` on one thread at a time.
unsafe impl Send for H264Decoder {}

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
        Ok(Self { raw })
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

    /// Decode one Annex-B access unit and convert every finished picture for `target`. Returns the converted pictures (usually zero or one).
    pub fn decode(
        &mut self,
        access_unit: &[u8],
        target: &DecodeTarget,
    ) -> Result<Vec<DecodedPicture>, VideoError> {
        let format = target.format;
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
            return Err(VideoError::DecodeFailed(err.message()));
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
                return Err(VideoError::DecodeFailed(err.message()));
            }
            let src_w = u16::try_from(w.clamp(2, 8192)).unwrap_or(8192);
            let src_h = u16::try_from(h.clamp(2, 8192)).unwrap_or(8192);
            let (dst_w, dst_h) =
                super::fit_dimensions(src_w, src_h, target.max_width, target.max_height);
            let len = format.buffer_len(dst_w, dst_h);
            let mut data = vec![0u8; len];
            let fmt_code: c_int = match format {
                DecodedPixelFormat::I420 => 0,
                DecodedPixelFormat::Rgba => 1,
                DecodedPixelFormat::Nv12 => 2,
            };
            let mut err = ErrBuf::new();
            // SAFETY: `data` has exactly `len` bytes, which the shim validates against the
            // required size for `(dst_w, dst_h, format)` before writing.
            let written = unsafe {
                mff_decoder_convert(
                    self.raw,
                    data.as_mut_ptr(),
                    len as c_int,
                    c_int::from(dst_w),
                    c_int::from(dst_h),
                    fmt_code,
                    err.ptr(),
                    ERR_LEN as c_int,
                )
            };
            if written < 0 {
                return Err(VideoError::DecodeFailed(err.message()));
            }
            pictures.push(DecodedPicture {
                width: dst_w,
                height: dst_h,
                format,
                data,
                surface: None,
                timestamp_us: None,
            });
        }
        Ok(pictures)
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
