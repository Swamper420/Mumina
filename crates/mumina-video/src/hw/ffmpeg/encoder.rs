//! H.264 encoder sessions.

use std::ffi::{CString, c_char, c_int};
use std::ptr;

use super::{ERR_LEN, ErrBuf};
use crate::hw::{
    EncodedPacket, H264EncoderConfig, LiveBitrate, ensure_loaded, is_hardware_encoder,
};
use crate::{CapturedFrame, GpuSurface, PixelFormat, VideoError};

#[repr(C)]
pub(super) struct RawEncoder {
    _private: [u8; 0],
}

#[repr(C)]
pub(super) struct MffEncoderConfig {
    encoder: *const c_char,
    width: i32,
    height: i32,
    fps: i32,
    bitrate_kbps: i32,
    vbv_kbit: i32,
    max_frame_bytes: i32,
    level: i32,
    gop: i32,
    low_latency: i32,
}

unsafe extern "C" {
    fn mff_encoder_open(
        cfg: *const MffEncoderConfig,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut RawEncoder;
    fn mff_encoder_close(e: *mut RawEncoder);
    fn mff_encoder_live_bitrate(e: *const RawEncoder) -> c_int;
    fn mff_encoder_set_bitrate(e: *mut RawEncoder, kbps: c_int, vbv_kbit: c_int) -> c_int;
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
}

/// Source format of [`mff_encoder_send`] besides the ones of [`PixelFormat`].
#[cfg(target_os = "linux")]
const SRC_NV12: c_int = 3;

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
    /// The device whose textures it takes.
    #[cfg(target_os = "windows")]
    device: Option<crate::d3d11::ComRef>,
    #[cfg(target_os = "linux")]
    gpu: super::gpu_input::GpuInput,
}

// SAFETY: the encoder handle is exclusively owned and only used through `&mut self`; FFmpeg
// codec contexts may move between threads as long as they are not used concurrently.
unsafe impl Send for H264Encoder {}

impl H264Encoder {
    /// Open the named FFmpeg encoder (e.g. `h264_vaapi`, `h264_nvenc`, `h264_mf:hw`).
    pub fn open(name: &str, config: &H264EncoderConfig) -> Result<Self, VideoError> {
        Self::open_on(name, config, None)
    }

    /// `gpu` is a picture of the kind that will be encoded, for encoders that have to be opened on
    /// the device it is on.
    fn open_on(
        name: &str,
        config: &H264EncoderConfig,
        gpu: Option<&GpuSurface>,
    ) -> Result<Self, VideoError> {
        ensure_loaded()?;
        let c_name = CString::new(name)
            .map_err(|_| VideoError::CodecUnavailable("invalid encoder name".into()))?;
        let level = config.level().ok_or_else(|| {
            VideoError::Unsupported(format!(
                "H.264 has no level for {}x{} at {} fps",
                config.width, config.height, config.fps
            ))
        })?;
        let raw_cfg = MffEncoderConfig {
            encoder: c_name.as_ptr(),
            width: i32::from(config.width & !1),
            height: i32::from(config.height & !1),
            fps: i32::from(config.fps.clamp(1, 240)),
            bitrate_kbps: config.bitrate_kbps.clamp(100, 200_000) as i32,
            vbv_kbit: config.vbv_kbit() as i32,
            max_frame_bytes: (config.vbv_kbit() * 1000 / 8) as i32,
            level: i32::from(level),
            gop: config.keyframe_interval.clamp(1, 10_000) as i32,
            low_latency: i32::from(config.low_latency),
        };
        let mut err = ErrBuf::new();
        // SAFETY: `raw_cfg` and `c_name` outlive the call; error buffer length is correct.
        let raw = match gpu {
            #[cfg(target_os = "windows")]
            Some(GpuSurface::D3d11(texture)) => unsafe {
                super::d3d11::open_encoder(&raw_cfg, texture, &mut err)
            },
            // Elsewhere the encoder finds out with the first picture.
            _ => unsafe { mff_encoder_open(&raw_cfg, err.ptr(), ERR_LEN as c_int) },
        };
        if raw.is_null() {
            return Err(VideoError::CodecUnavailable(err.message()));
        }
        Ok(Self {
            raw,
            name: name.to_string(),
            config: *config,
            #[cfg(target_os = "windows")]
            device: gpu.map(|GpuSurface::D3d11(texture)| texture.device().clone()),
            #[cfg(target_os = "linux")]
            gpu: super::gpu_input::GpuInput::default(),
        })
    }

    /// Open and prove the encoder works by encoding a few black test frames.
    ///
    /// Besides producing output, the encoder must honour an IDR request in the middle of the
    /// stream: watchers who join late (or resync after loss) wait for one, and some encoders
    /// answer a forced keyframe with a plain I-frame that a fresh decoder cannot start from.
    ///
    /// `gpu` is a picture of the kind that will be encoded. An encoder that can't take it where it
    /// is fails here.
    pub fn open_verified(
        name: &str,
        config: &H264EncoderConfig,
        gpu: Option<&GpuSurface>,
    ) -> Result<Self, VideoError> {
        const PROBE_FRAMES: u32 = 16;
        let mut enc = Self::open_on(name, config, gpu)?;
        let w = u32::from(config.width & !1);
        let h = u32::from(config.height & !1);
        let probe = match gpu {
            Some(surface) => CapturedFrame::gpu(w, h, surface.clone()),
            None => CapturedFrame::cpu(
                w,
                h,
                (w as usize) * 4,
                PixelFormat::Bgra,
                vec![0u8; (w as usize) * (h as usize) * 4],
            ),
        };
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
            enc = Self::open_on(name, config, gpu)?;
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

    /// Whether [`Self::encode`] takes this picture from the GPU.
    #[must_use]
    pub fn accepts(&self, surface: &GpuSurface) -> bool {
        match surface {
            // The encoder keeps its device alive, so no other can have the same address.
            #[cfg(target_os = "windows")]
            GpuSurface::D3d11(texture) => self
                .device
                .as_ref()
                .is_some_and(|device| device.as_ptr() == texture.raw_device()),
            #[cfg(target_os = "linux")]
            GpuSurface::DmaBuf(_) => self.gpu.usable(),
            #[cfg(not(any(target_os = "linux", target_os = "windows")))]
            _ => false,
        }
    }

    /// What [`Self::set_bitrate_kbps`] does to this encoder.
    #[must_use]
    pub fn live_bitrate(&self) -> LiveBitrate {
        // SAFETY: live handle.
        match unsafe { mff_encoder_live_bitrate(self.raw) } {
            1 => LiveBitrate::Seamless,
            2 => LiveBitrate::WithKeyframe,
            _ => LiveBitrate::Unsupported,
        }
    }

    /// Change the bitrate from the next frame on. `Ok(false)` if this encoder has to be reopened
    /// for that.
    pub fn set_bitrate_kbps(&mut self, kbps: u32) -> Result<bool, VideoError> {
        let config = H264EncoderConfig {
            bitrate_kbps: kbps,
            max_bitrate_kbps: kbps,
            ..self.config
        };
        // SAFETY: live handle, plain integers.
        let applied = unsafe {
            mff_encoder_set_bitrate(
                self.raw,
                config.bitrate_kbps.clamp(100, 200_000) as c_int,
                config.vbv_kbit() as c_int,
            )
        } == 1;
        if applied {
            self.config = config;
        }
        Ok(applied)
    }

    /// Convert/scale `frame` to the encoder's dimensions, encode it, and return any finished
    /// access units (usually exactly one with low-latency settings).
    pub fn encode(
        &mut self,
        frame: &CapturedFrame,
        force_idr: bool,
    ) -> Result<Vec<EncodedPacket>, VideoError> {
        #[cfg(target_os = "windows")]
        if let Some(surface @ GpuSurface::D3d11(texture)) = &frame.surface
            && self.accepts(surface)
        {
            // SAFETY: live handle, and `accepts` made sure that the texture is on its device.
            unsafe { super::d3d11::send(self.raw, texture, force_idr) }?;
            return self.drain();
        }
        #[cfg(target_os = "linux")]
        if let Some(GpuSurface::DmaBuf(picture)) = &frame.surface {
            self.send_gpu(picture, force_idr)?;
            return self.drain();
        }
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
        // SAFETY: `frame.data` covers `stride * height` bytes (checked above).
        unsafe {
            self.send(
                &frame.data,
                (frame.width, frame.height),
                frame.stride,
                src_format_code(frame.format),
                force_idr,
            )?;
        }
        self.drain()
    }

    /// # Safety
    /// `data` must cover a picture of `size` with rows of `stride` bytes in `format`.
    unsafe fn send(
        &mut self,
        data: &[u8],
        (width, height): (u32, u32),
        stride: usize,
        format: c_int,
        force_idr: bool,
    ) -> Result<(), VideoError> {
        let mut err = ErrBuf::new();
        // SAFETY: as promised by the caller; the handle is live.
        let rc = unsafe {
            mff_encoder_send(
                self.raw,
                data.as_ptr(),
                width as c_int,
                height as c_int,
                stride as c_int,
                format,
                c_int::from(force_idr),
                err.ptr(),
                ERR_LEN as c_int,
            )
        };
        if rc < 0 {
            return Err(VideoError::EncodeFailed(err.message()));
        }
        Ok(())
    }

    /// Scale and convert on the GPU: into the encoder's own memory if it shares that, else through
    /// a small copy in CPU memory.
    #[cfg(target_os = "linux")]
    fn send_gpu(
        &mut self,
        picture: &crate::gpu::DmaBuf,
        force_idr: bool,
    ) -> Result<(), VideoError> {
        let (width, height) = (
            u32::from(self.config.width & !1),
            u32::from(self.config.height & !1),
        );
        if self.gpu.draw_into(self.raw, picture, force_idr)? {
            return Ok(());
        }
        let mut nv12 = self.gpu.read_nv12(picture, width, height)?;
        // SAFETY: `read_nv12` returns a full picture of this size without padding.
        let sent =
            unsafe { self.send(&nv12, (width, height), width as usize, SRC_NV12, force_idr) };
        self.gpu.recycle(&mut nv12);
        sent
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
