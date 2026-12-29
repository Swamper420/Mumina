//! Safe wrapper over the C++ media shim (`csrc/mumina_media.cpp`).
// Justification: this module is the FFI boundary to the runtime-loaded FFmpeg media shim. Every
// `unsafe` block passes the owned media buffer (which outlives the native handle), valid
// out-pointers, and an opaque handle that is created and destroyed only here.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io::{Read, Seek, SeekFrom};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::ptr;

use super::{MAX_MEDIA_PLAYBACK_BYTES, MediaDecoderConfig, MediaInfo, MediaItem};
use crate::hw::ffmpeg::decoder::{RawDecoder, SurfaceExporter};
use crate::{DecodeTarget, DecodedPixelFormat, VideoError};

#[repr(C)]
struct RawPlayer {
    _private: [u8; 0],
}

#[repr(C)]
struct MediaInfoRaw {
    duration_ms: i64,
    has_video: i32,
    has_audio: i32,
    width: i32,
    height: i32,
    src_width: i32,
    src_height: i32,
    video_codec: [c_char; 32],
    audio_codec: [c_char; 32],
}

#[repr(C)]
struct MediaItemRaw {
    pts_ms: i64,
    video: *const u8,
    video_len: i32,
    width: i32,
    height: i32,
    audio: *const f32,
    audio_frames: i32,
}

type MfmReadFn = unsafe extern "C" fn(*mut c_void, *mut u8, c_int) -> c_int;
type MfmSeekFn = unsafe extern "C" fn(*mut c_void, i64, c_int) -> i64;
type MfmCloseFn = unsafe extern "C" fn(*mut c_void);

unsafe extern "C" {
    fn mfm_available() -> c_int;
    fn mfm_load(dirs: *const c_char, err: *mut c_char, errlen: c_int) -> c_int;
    #[allow(clippy::too_many_arguments)]
    fn mfm_open(
        data: *const u8,
        size: i64,
        max_w: c_int,
        max_h: c_int,
        out_fmt: c_int,
        audio_rate: c_int,
        hardware: c_int,
        info: *mut MediaInfoRaw,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut RawPlayer;
    #[allow(clippy::too_many_arguments)]
    fn mfm_open_io(
        io_opaque: *mut c_void,
        size: i64,
        io_read: MfmReadFn,
        io_seek: MfmSeekFn,
        io_close: MfmCloseFn,
        max_w: c_int,
        max_h: c_int,
        out_fmt: c_int,
        audio_rate: c_int,
        hardware: c_int,
        info: *mut MediaInfoRaw,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut RawPlayer;
    fn mfm_next(
        p: *mut RawPlayer,
        item: *mut MediaItemRaw,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mfm_seek(p: *mut RawPlayer, ms: i64) -> c_int;
    fn mfm_set_target(p: *mut RawPlayer, w: c_int, h: c_int, format: c_int, gpu: c_int);
    fn mfm_video(p: *mut RawPlayer) -> *mut RawDecoder;
    fn mff_decoder_hw_name(d: *mut RawDecoder) -> *const c_char;
    fn mfm_pixels(
        p: *mut RawPlayer,
        item: *mut MediaItemRaw,
        err: *mut c_char,
        len: c_int,
    ) -> c_int;
    fn mfm_close(p: *mut RawPlayer);
}

const ERR_LEN: usize = 320;

fn err_message(buf: &[c_char; ERR_LEN]) -> String {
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

fn c_name(buf: &[c_char; 32]) -> Option<String> {
    // SAFETY: the shim writes NUL-terminated names with snprintf into a zeroed struct.
    let s = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
    if s.is_empty() {
        None
    } else {
        Some(s.into_owned())
    }
}

pub(super) fn load(dirs: &[PathBuf]) -> Result<(), String> {
    // SAFETY: pure query.
    if unsafe { mfm_available() } == 0 {
        return Err("built without libavformat/libswresample headers".to_string());
    }
    let joined = dirs
        .iter()
        .map(|d| d.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    let c_dirs = CString::new(joined).map_err(|_| "invalid FFmpeg search path".to_string())?;
    let mut err = [0 as c_char; ERR_LEN];
    // SAFETY: valid NUL-terminated string and an error buffer of the advertised length.
    let rc = unsafe { mfm_load(c_dirs.as_ptr(), err.as_mut_ptr(), ERR_LEN as c_int) };
    if rc == 0 {
        Ok(())
    } else {
        Err(err_message(&err))
    }
}

trait MediaIo: Read + Seek + Send {}
impl<T: Read + Seek + Send> MediaIo for T {}

struct ReaderBox {
    inner: Box<dyn MediaIo>,
}

unsafe extern "C" fn rust_io_read(opaque: *mut c_void, buf: *mut u8, buf_size: c_int) -> c_int {
    if opaque.is_null() || buf.is_null() || buf_size <= 0 {
        return -1;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `opaque` is owned exclusively by the single-threaded FFmpeg handle.
        let holder = unsafe { &mut *opaque.cast::<ReaderBox>() };
        // SAFETY: FFmpeg provides a writable buffer of `buf_size` bytes.
        let slice = unsafe { std::slice::from_raw_parts_mut(buf, buf_size as usize) };
        match holder.inner.read(slice) {
            Ok(n) => c_int::try_from(n).unwrap_or(buf_size),
            Err(_) => -1,
        }
    }));
    res.unwrap_or(-1)
}

unsafe extern "C" fn rust_io_seek(opaque: *mut c_void, offset: i64, origin: c_int) -> i64 {
    if opaque.is_null() {
        return -1;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `opaque` is owned exclusively by the single-threaded FFmpeg handle.
        let holder = unsafe { &mut *opaque.cast::<ReaderBox>() };
        let whence = match origin {
            0 => match u64::try_from(offset) {
                Ok(v) => SeekFrom::Start(v),
                Err(_) => return -1,
            },
            1 => SeekFrom::Current(offset),
            2 => SeekFrom::End(offset),
            _ => return -1,
        };
        match holder.inner.seek(whence) {
            Ok(pos) => i64::try_from(pos).unwrap_or(-1),
            Err(_) => -1,
        }
    }));
    res.unwrap_or(-1)
}

unsafe extern "C" fn rust_io_close(opaque: *mut c_void) {
    if !opaque.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: allocated with `Box::into_raw` in `MediaDecoder::open_reader` and freed once.
            unsafe {
                drop(Box::from_raw(opaque.cast::<ReaderBox>()));
            }
        }));
    }
}

/// Pull decoder for one media file (backed by an in-memory buffer or a `Read + Seek` source).
pub struct MediaDecoder {
    raw: *mut RawPlayer,
    exporter: SurfaceExporter,
    format: DecodedPixelFormat,
    // Read by the native AVIOContext through a raw pointer when opened from memory;
    // boxed so the heap address never moves. Dropped after `raw` (see `Drop`).
    _data: Option<Box<[u8]>>,
}

// SAFETY: the handle is exclusively owned and used only through `&mut self`; FFmpeg demuxer and
// decoder contexts may move between threads as long as they are not used concurrently.
unsafe impl Send for MediaDecoder {}

fn code(format: DecodedPixelFormat) -> c_int {
    match format {
        DecodedPixelFormat::I420 => 0,
        DecodedPixelFormat::Rgba => 1,
        DecodedPixelFormat::Nv12 => 2,
    }
}
impl MediaDecoder {
    pub fn set_target(&mut self, target: DecodeTarget) {
        self.format = target.format;
        // SAFETY: live player, with dimensions bounded for the shim's signed buffer lengths.
        unsafe {
            mfm_set_target(
                self.raw,
                target.max_width.clamp(2, 8192).into(),
                target.max_height.clamp(2, 8192).into(),
                code(target.format),
                target.allow_gpu.into(),
            )
        }
    }
    pub fn hardware_name(&self) -> Option<String> {
        // SAFETY: the decoder is part of this player. Null (audio only) yields an empty name.
        let name = unsafe { CStr::from_ptr(mff_decoder_hw_name(mfm_video(self.raw))) };
        (!name.is_empty()).then(|| name.to_string_lossy().into_owned())
    }
    fn finish(
        raw: *mut RawPlayer,
        data: Option<Box<[u8]>>,
        config: &MediaDecoderConfig,
        info: &MediaInfoRaw,
    ) -> (Self, MediaInfo) {
        let mut decoder = Self {
            raw,
            _data: data,
            format: config.format,
            exporter: SurfaceExporter::default(),
        };
        decoder.set_target(DecodeTarget {
            format: config.format,
            max_width: config.max_width.max(16),
            max_height: config.max_height.max(16),
            allow_gpu: config.allow_gpu,
        });
        let to_u16 = |v: i32| u16::try_from(v.max(0)).unwrap_or(u16::MAX);
        let media = MediaInfo {
            duration_ms: u64::try_from(info.duration_ms).ok(),
            has_video: info.has_video != 0,
            has_audio: info.has_audio != 0,
            width: to_u16(info.width),
            height: to_u16(info.height),
            source_width: u32::try_from(info.src_width).unwrap_or(0),
            source_height: u32::try_from(info.src_height).unwrap_or(0),
            hardware_decoder: decoder.hardware_name(),
            video_codec: c_name(&info.video_codec),
            audio_codec: c_name(&info.audio_codec),
        };
        (decoder, media)
    }

    /// Probe `data` and open decoders for its best video and audio tracks.
    pub fn open(
        data: Vec<u8>,
        config: &MediaDecoderConfig,
    ) -> Result<(Self, MediaInfo), VideoError> {
        super::ensure_media_loaded()?;
        if data.is_empty() || data.len() > MAX_MEDIA_PLAYBACK_BYTES {
            return Err(VideoError::InvalidFrame(
                "media file is empty or too large to play".into(),
            ));
        }
        let data = data.into_boxed_slice();
        let mut info = MediaInfoRaw {
            duration_ms: -1,
            has_video: 0,
            has_audio: 0,
            width: 0,
            height: 0,
            src_width: 0,
            src_height: 0,
            video_codec: [0; 32],
            audio_codec: [0; 32],
        };
        let fmt = code(config.format);
        let audio_rate = config
            .audio_rate
            .map_or(0, |r| r.clamp(8_000, 384_000) as c_int);
        let mut err = [0 as c_char; ERR_LEN];
        // SAFETY: `data` lives in `Self` for as long as the handle; out-pointers are valid.
        let raw = unsafe {
            mfm_open(
                data.as_ptr(),
                data.len() as i64,
                c_int::from(config.max_width.clamp(16, 8192)),
                c_int::from(config.max_height.clamp(16, 8192)),
                fmt,
                audio_rate,
                config.prefer_hardware.into(),
                &mut info,
                err.as_mut_ptr(),
                ERR_LEN as c_int,
            )
        };
        if raw.is_null() {
            return Err(VideoError::DecodeFailed(err_message(&err)));
        }
        Ok(Self::finish(raw, Some(data), config, &info))
    }
    /// Probe a seekable `Read + Seek + Send` source of known `size` (such as a local file or a
    /// chunked network reader) without loading the whole file into memory.
    pub fn open_reader<R: Read + Seek + Send + 'static>(
        reader: R,
        size: u64,
        config: &MediaDecoderConfig,
    ) -> Result<(Self, MediaInfo), VideoError> {
        super::ensure_media_loaded()?;
        let Ok(size_i64) = i64::try_from(size) else {
            return Err(VideoError::InvalidFrame("media file size overflow".into()));
        };
        if size_i64 <= 0 {
            return Err(VideoError::InvalidFrame("media file is empty".into()));
        }
        let mut info = MediaInfoRaw {
            duration_ms: -1,
            has_video: 0,
            has_audio: 0,
            width: 0,
            height: 0,
            src_width: 0,
            src_height: 0,
            video_codec: [0; 32],
            audio_codec: [0; 32],
        };
        let fmt = code(config.format);
        let audio_rate = config
            .audio_rate
            .map_or(0, |r| r.clamp(8_000, 384_000) as c_int);
        let mut err = [0 as c_char; ERR_LEN];
        let opaque = Box::into_raw(Box::new(ReaderBox {
            inner: Box::new(reader),
        }))
        .cast::<c_void>();
        // SAFETY: `mfm_open_io` takes ownership of `opaque` and always frees it via `rust_io_close`
        // either on error or when `mfm_close` runs.
        let raw = unsafe {
            mfm_open_io(
                opaque,
                size_i64,
                rust_io_read,
                rust_io_seek,
                rust_io_close,
                c_int::from(config.max_width.clamp(16, 8192)),
                c_int::from(config.max_height.clamp(16, 8192)),
                fmt,
                audio_rate,
                config.prefer_hardware.into(),
                &mut info,
                err.as_mut_ptr(),
                ERR_LEN as c_int,
            )
        };
        if raw.is_null() {
            return Err(VideoError::DecodeFailed(err_message(&err)));
        }
        Ok(Self::finish(raw, None, config, &info))
    }
    /// Decode until the next picture or audio chunk is ready.
    pub fn next_item(&mut self) -> Result<MediaItem<'_>, VideoError> {
        let mut item = MediaItemRaw {
            pts_ms: 0,
            video: ptr::null(),
            video_len: 0,
            width: 0,
            height: 0,
            audio: ptr::null(),
            audio_frames: 0,
        };
        let mut err = [0 as c_char; ERR_LEN];
        // SAFETY: live handle and valid out-pointers.
        let mut rc = unsafe { mfm_next(self.raw, &mut item, err.as_mut_ptr(), ERR_LEN as c_int) };
        if rc == 3
            && let (Ok(width), Ok(height)) = (u16::try_from(item.width), u16::try_from(item.height))
        {
            // SAFETY: code 3 identifies a live hardware picture, valid until the next call.
            let surface = unsafe { self.exporter.surface(mfm_video(self.raw), width, height) };
            if surface.is_some() {
                return Ok(MediaItem::Video {
                    pts_ms: item.pts_ms,
                    width,
                    height,
                    format: DecodedPixelFormat::Nv12,
                    data: &[],
                    surface,
                });
            }
        }
        if matches!(rc, 1 | 3) {
            // SAFETY: same current picture, exclusively borrowed until conversion completes.
            rc = unsafe { mfm_pixels(self.raw, &mut item, err.as_mut_ptr(), ERR_LEN as c_int) };
        }
        match rc {
            0 => Ok(MediaItem::End),
            1 if !item.video.is_null() && item.video_len > 0 => {
                // SAFETY: the shim guarantees `video_len` readable bytes until the next call,
                // which `&mut self` borrowing prevents while the slice is alive.
                let data =
                    unsafe { std::slice::from_raw_parts(item.video, item.video_len as usize) };
                Ok(MediaItem::Video {
                    pts_ms: item.pts_ms,
                    width: u16::try_from(item.width).unwrap_or(0),
                    height: u16::try_from(item.height).unwrap_or(0),
                    format: self.format,
                    surface: None,
                    data,
                })
            }
            2 if !item.audio.is_null() && item.audio_frames > 0 => {
                // SAFETY: `audio_frames` stereo frames (2 floats each) valid until next call.
                let samples = unsafe {
                    std::slice::from_raw_parts(item.audio, item.audio_frames as usize * 2)
                };
                Ok(MediaItem::Audio {
                    pts_ms: item.pts_ms,
                    samples,
                })
            }
            rc if rc < 0 => Err(VideoError::DecodeFailed(err_message(&err))),
            _ => Err(VideoError::DecodeFailed("malformed decoder output".into())),
        }
    }

    /// Jump to the keyframe at or before `ms`. Callers drop output earlier than `ms`.
    pub fn seek(&mut self, ms: u64) -> Result<(), VideoError> {
        let ms = i64::try_from(ms).unwrap_or(i64::MAX / 2000);
        // SAFETY: live handle.
        let rc = unsafe { mfm_seek(self.raw, ms) };
        if rc < 0 {
            return Err(VideoError::DecodeFailed(format!("seek failed ({rc})")));
        }
        Ok(())
    }
}

impl Drop for MediaDecoder {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            // SAFETY: handle created by `mfm_open` and freed exactly once, before `_data`.
            unsafe { mfm_close(self.raw) };
            self.raw = ptr::null_mut();
        }
    }
}
