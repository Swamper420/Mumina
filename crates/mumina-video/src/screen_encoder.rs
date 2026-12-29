//! H.264 screen-share encoder: picks a working implementation, tracks the output size, applies
//! bitrate changes, recovers from driver failures, and makes every keyframe self-contained.

use std::time::Instant;

use bytes::Bytes;
use mumina_protocol::{
    ChannelId, MAX_VIDEO_FRAME_BYTES, PROTOCOL_VERSION, VideoCodec, VideoFlags, VideoFrame,
};
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

use crate::h264::{ParameterSetCache, avc_codec_string};
use crate::hw::{
    EncodedPacket, EncoderPreference, H264Encoder, H264EncoderConfig, LiveBitrate,
    encoder_candidates,
};
use crate::sps::SpsInfo;
use crate::{CapturedFrame, GpuSurface, PixelFormat, VideoError, compute_scaled_dimensions};

/// Largest access unit that still fits a wire frame, with room for its header and parameter sets.
const MAX_ENCODED_BYTES: usize = MAX_VIDEO_FRAME_BYTES - 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenEncoderConfig {
    pub encoder_preference: EncoderPreference,
    /// Optional exact FFmpeg encoder name to try first (e.g. `h264_vaapi`).
    pub forced_encoder: Option<String>,
    pub max_width: u16,
    pub max_height: u16,
    pub fps: u8,
    pub bitrate_kbps: u32,
    pub keyframe_interval_secs: u16,
    pub low_latency: bool,
}

/// What actually got opened (shown in the UI share badge & stats).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncoderInfo {
    pub codec: VideoCodec,
    pub encoder_name: String,
    pub hardware: bool,
}

/// A new rate has to differ this much (in percent) before an encoder starts over for it.
const RESTART_THRESHOLD_PERCENT: u32 = 15;
/// Recoveries in a row before [`ScreenEncoder::encode`] gives up.
const MAX_RECOVERIES: u32 = 2;
/// Frames in a row that must come out fine to count as recovered.
const RECOVERED_AFTER_FRAMES: u32 = 120;

pub struct ScreenEncoder {
    /// `None` only transiently while reopening (or after a failed reopen, retried next frame).
    encoder: Option<H264Encoder>,
    candidates: Vec<String>,
    name: String,
    hardware: bool,
    base: H264EncoderConfig,
    max_width: u16,
    max_height: u16,
    target_kbps: u32,
    params: ParameterSetCache,
    codec_profile: Option<String>,
    format_rev: u16,
    seq: u32,
    need_idr: bool,
    last_encode_ms: f32,
    recoveries: u32,
    good_frames: u32,
    /// Frames that went in since the last one came out.
    silent_frames: u32,
    /// Pictures on the GPU can't be encoded there, so they take the way through CPU memory.
    gpu_failed: bool,
    staging: Vec<u8>,
    /// Pictures in a row that could not be copied from the GPU either.
    unreadable_frames: u32,
}

impl ScreenEncoder {
    /// Open the best encoder for `cfg` given the source size.
    pub fn open(cfg: &ScreenEncoderConfig, src_w: u32, src_h: u32) -> Result<Self, VideoError> {
        let (w, h) = compute_scaled_dimensions(src_w, src_h, cfg.max_width, cfg.max_height);
        let fps = cfg.fps.clamp(1, 240);
        let bitrate = cfg.bitrate_kbps.clamp(300, 100_000);
        let base = H264EncoderConfig {
            width: w,
            height: h,
            fps,
            bitrate_kbps: bitrate,
            max_bitrate_kbps: bitrate,
            keyframe_interval: u32::from(fps) * u32::from(cfg.keyframe_interval_secs.clamp(1, 60)),
            low_latency: cfg.low_latency,
        };
        let mut this = Self {
            encoder: None,
            candidates: encoder_candidates(cfg.encoder_preference, cfg.forced_encoder.as_deref()),
            name: String::new(),
            hardware: false,
            base,
            max_width: cfg.max_width,
            max_height: cfg.max_height,
            target_kbps: bitrate,
            params: ParameterSetCache::new(),
            codec_profile: None,
            format_rev: 0,
            seq: 0,
            need_idr: true,
            last_encode_ms: 0.0,
            recoveries: 0,
            good_frames: 0,
            silent_frames: 0,
            gpu_failed: false,
            staging: Vec::new(),
            unreadable_frames: 0,
        };
        this.open_any(&base, None)?;
        Ok(this)
    }

    /// Open the first candidate that works.
    fn open_any(
        &mut self,
        cfg: &H264EncoderConfig,
        gpu: Option<&GpuSurface>,
    ) -> Result<(), VideoError> {
        // Free the old session first: consumer GPUs limit concurrent encoder sessions.
        self.encoder = None;
        let (encoder, skipped) =
            crate::hw::open_best_encoder_for(&self.candidates, cfg, gpu).map_err(|(err, _)| err)?;
        for (name, reason) in &skipped {
            info!(encoder = %name, %reason, "skipped H.264 encoder");
        }
        info!(
            encoder = encoder.name(),
            hardware = encoder.is_hardware(),
            width = cfg.width,
            height = cfg.height,
            fps = cfg.fps,
            bitrate_kbps = cfg.bitrate_kbps,
            "opened H.264 screen encoder"
        );
        self.installed(encoder, cfg);
        Ok(())
    }

    fn installed(&mut self, encoder: H264Encoder, cfg: &H264EncoderConfig) {
        self.name = encoder.name().to_string();
        self.hardware = encoder.is_hardware();
        self.encoder = Some(encoder);
        if (cfg.width, cfg.height) != (self.base.width, self.base.height) {
            self.format_rev = self.format_rev.wrapping_add(1);
        }
        self.base = *cfg;
        self.need_idr = true;
        self.silent_frames = 0;
    }

    #[must_use]
    pub fn info(&self) -> EncoderInfo {
        EncoderInfo {
            codec: VideoCodec::H264,
            encoder_name: self.name.clone(),
            hardware: self.hardware,
        }
    }

    #[must_use]
    pub const fn last_encode_ms(&self) -> f32 {
        self.last_encode_ms
    }

    #[must_use]
    pub const fn bitrate_kbps(&self) -> u32 {
        self.target_kbps
    }

    /// What a new bitrate does to the stream. With `Unsupported` only changes of
    /// 15 % and more have an effect, and each opens the encoder again with a keyframe.
    #[must_use]
    pub fn live_bitrate(&self) -> LiveBitrate {
        self.encoder
            .as_ref()
            .map_or(LiveBitrate::Unsupported, H264Encoder::live_bitrate)
    }

    /// Whether pictures on the GPU are encoded there. Once this is `false` they are copied to CPU
    /// memory first, and the capturer should hand out such frames in the first place
    /// ([`ScreenCapturer::set_gpu_frames`](crate::ScreenCapturer::set_gpu_frames)).
    #[must_use]
    pub const fn gpu_frames_useful(&self) -> bool {
        !self.gpu_failed
    }

    /// Current output: width, height and frame rate.
    #[must_use]
    pub const fn format(&self) -> (u16, u16, u8) {
        (self.base.width, self.base.height, self.base.fps)
    }

    /// Goes up by one with every change of [`Self::format`]. Encoded frames carry it.
    #[must_use]
    pub const fn format_rev(&self) -> u16 {
        self.format_rev
    }

    /// RFC 6381 codec string of the current SPS, once a keyframe came out.
    #[must_use]
    pub fn codec_profile(&self) -> Option<&str> {
        self.codec_profile.as_deref()
    }

    /// The current SPS, once a keyframe came out.
    #[must_use]
    pub fn sps_info(&self) -> Option<SpsInfo> {
        self.params.sps_info()
    }

    /// Request a new target bitrate. Applied at the next frame, keeping the reference chain where
    /// the encoder allows it (see [`Self::live_bitrate`]).
    pub fn set_bitrate_kbps(&mut self, kbps: u32) {
        self.target_kbps = kbps.clamp(300, 100_000);
    }

    /// Fit the output into `(max_width, max_height)` at `fps` from the next frame on, which will
    /// be a keyframe if anything changed.
    pub fn set_format(&mut self, max_width: u16, max_height: u16, fps: u8) {
        self.max_width = max_width;
        self.max_height = max_height;
        let fps = fps.clamp(1, 240);
        if fps != self.base.fps {
            let secs = self.base.keyframe_interval / u32::from(self.base.fps.max(1));
            self.base.fps = fps;
            self.base.keyframe_interval = secs.max(1) * u32::from(fps);
            self.format_rev = self.format_rev.wrapping_add(1);
            self.encoder = None;
        }
    }

    /// The same kind of encoder again, for a new size or rate or after a failure.
    fn reopen(
        &mut self,
        width: u16,
        height: u16,
        gpu: Option<&GpuSurface>,
    ) -> Result<(), VideoError> {
        let cfg = self.config_for(width, height);
        self.encoder = None;
        let encoder = match gpu.filter(|_| !self.gpu_failed) {
            Some(gpu) => H264Encoder::open_verified(&self.name, &cfg, Some(gpu))?,
            None => H264Encoder::open(&self.name, &cfg)?,
        };
        self.installed(encoder, &cfg);
        Ok(())
    }

    fn config_for(&self, width: u16, height: u16) -> H264EncoderConfig {
        H264EncoderConfig {
            width,
            height,
            bitrate_kbps: self.target_kbps,
            max_bitrate_kbps: self.target_kbps,
            ..self.base
        }
    }

    /// Bring the open encoder to the size and bitrate wanted.
    fn configure(
        &mut self,
        width: u16,
        height: u16,
        gpu: Option<&GpuSurface>,
    ) -> Result<(), VideoError> {
        let current = self.base.bitrate_kbps.max(1);
        let same_size = (width, height) == (self.base.width, self.base.height);
        if let Some(encoder) = self.encoder.as_mut().filter(|_| same_size) {
            if self.target_kbps == current {
                return Ok(());
            }
            let small =
                self.target_kbps.abs_diff(current) * 100 < current * RESTART_THRESHOLD_PERCENT;
            if small && encoder.live_bitrate() != LiveBitrate::Seamless {
                return Ok(());
            }
            if encoder.set_bitrate_kbps(self.target_kbps)? {
                debug!(
                    from = current,
                    to = self.target_kbps,
                    "changed bitrate live"
                );
                self.base.bitrate_kbps = self.target_kbps;
                self.base.max_bitrate_kbps = self.target_kbps;
                return Ok(());
            }
        }
        self.reopen(width, height, gpu)
    }

    /// Get the encoder working again after `err`: the same one first, then any that opens.
    fn recover(&mut self, err: VideoError, width: u16, height: u16) -> Result<(), VideoError> {
        self.good_frames = 0;
        self.recoveries += 1;
        if self.recoveries > MAX_RECOVERIES {
            return Err(err);
        }
        warn!(error = %err, attempt = self.recoveries, "H.264 encoder failed; opening it again");
        if self.recoveries == 1 && self.reopen(width, height, None).is_ok() {
            return Ok(());
        }
        let cfg = self.config_for(width, height);
        self.open_any(&cfg, None)
    }

    /// Let the encoder take `surface` where it lies. `false` if it has to go through CPU memory.
    fn attach_gpu(&mut self, surface: &GpuSurface) -> Result<bool, VideoError> {
        if self.gpu_failed {
            return Ok(false);
        }
        if self.encoder.as_ref().is_some_and(|e| e.accepts(surface)) {
            return Ok(true);
        }
        let cfg = self.base;
        let opened = self.open_any(&cfg, Some(surface));
        if opened.is_ok() && self.encoder.as_ref().is_some_and(|e| e.accepts(surface)) {
            return Ok(true);
        }
        warn!("no encoder takes pictures from the GPU; copying them");
        self.gpu_failed = true;
        if self.encoder.is_none() {
            self.open_any(&cfg, None)?;
        }
        Ok(false)
    }

    /// Encode one captured frame into zero or more wire frames. Sender and generation are left
    /// at 0 for the caller to fill in.
    ///
    /// A failing encoder is opened again by itself. An error means that did not help, or that the
    /// frame itself was unusable.
    pub fn encode(
        &mut self,
        frame: &CapturedFrame,
        channel_id: ChannelId,
        timestamp_us: u64,
        force_keyframe: bool,
    ) -> Result<Vec<VideoFrame>, VideoError> {
        let start = Instant::now();
        let (w, h) =
            compute_scaled_dimensions(frame.width, frame.height, self.max_width, self.max_height);
        let packets = loop {
            let result = self
                .configure(w, h, frame.surface.as_ref())
                .and_then(|()| self.encode_once(frame, force_keyframe));
            match result {
                Ok(packets) => break packets,
                Err(err @ VideoError::InvalidFrame(_)) => return Err(err),
                Err(err) => self.recover(err, w, h)?,
            }
        };
        let out = self.wire_frames(packets, channel_id, timestamp_us);
        self.last_encode_ms = start.elapsed().as_secs_f32() * 1000.0;
        Ok(out)
    }

    fn encode_once(
        &mut self,
        frame: &CapturedFrame,
        force_keyframe: bool,
    ) -> Result<Vec<EncodedPacket>, VideoError> {
        let mut copy = None;
        if let Some(surface) = &frame.surface
            && !self.attach_gpu(surface)?
        {
            let mut pixels = std::mem::take(&mut self.staging);
            if let Err(err) = surface.read_bgra(&mut pixels) {
                return self.skip_unreadable(err);
            }
            self.unreadable_frames = 0;
            copy = Some(CapturedFrame {
                captured_at: frame.captured_at,
                ..CapturedFrame::cpu(
                    frame.width,
                    frame.height,
                    frame.width as usize * 4,
                    PixelFormat::Bgra,
                    pixels,
                )
            });
        }
        let force_idr = force_keyframe || self.need_idr;
        let result = match self.encoder.as_mut() {
            Some(encoder) => encoder.encode(copy.as_ref().unwrap_or(frame), force_idr),
            None => Err(VideoError::CodecUnavailable("encoder not open".into())),
        };
        let on_gpu = frame.surface.is_some() && copy.is_none();
        if let Some(copy) = copy {
            self.staging = copy.data;
        }
        let packets = result.inspect_err(|_| {
            // Whatever is wrong, the way through CPU memory has fewer parts that can fail.
            self.gpu_failed |= on_gpu;
        })?;
        self.need_idr = false;
        self.watch_output(&packets)?;
        Ok(packets)
    }

    /// The capturer has not switched to CPU memory yet (see [`Self::gpu_frames_useful`]). Give it
    /// a second.
    fn skip_unreadable(&mut self, err: VideoError) -> Result<Vec<EncodedPacket>, VideoError> {
        self.unreadable_frames += 1;
        if self.unreadable_frames > u32::from(self.base.fps) {
            return Err(err);
        }
        debug!(error = %err, "skipping a picture that is stuck on the GPU");
        self.need_idr = true;
        Ok(Vec::new())
    }

    /// An encoder that swallows frames or produces ones too large to send has failed too.
    fn watch_output(&mut self, packets: &[EncodedPacket]) -> Result<(), VideoError> {
        if packets.is_empty() {
            self.silent_frames += 1;
            if self.silent_frames > u32::from(self.base.fps).max(10) {
                return Err(VideoError::EncodeFailed(format!(
                    "{} took {} frames without producing any",
                    self.name, self.silent_frames
                )));
            }
            return Ok(());
        }
        self.silent_frames = 0;
        if let Some(large) = packets.iter().find(|p| p.data.len() > MAX_ENCODED_BYTES) {
            return Err(VideoError::EncodeFailed(format!(
                "{} produced a frame of {} bytes",
                self.name,
                large.data.len()
            )));
        }
        self.good_frames += 1;
        if self.good_frames >= RECOVERED_AFTER_FRAMES {
            self.recoveries = 0;
        }
        Ok(())
    }

    fn wire_frames(
        &mut self,
        packets: Vec<EncodedPacket>,
        channel_id: ChannelId,
        timestamp_us: u64,
    ) -> Vec<VideoFrame> {
        let mut out = Vec::with_capacity(packets.len());
        for packet in packets {
            let (au, is_idr) = self.params.normalise_access_unit(&packet.data);
            if au.is_empty() {
                continue;
            }
            let keyframe = is_idr && self.params.has_parameter_sets();
            if keyframe {
                self.codec_profile = avc_codec_string(&au);
            }
            let seq = self.seq;
            self.seq = self.seq.wrapping_add(1);
            out.push(VideoFrame {
                version: PROTOCOL_VERSION,
                codec: VideoCodec::H264,
                flags: if keyframe {
                    VideoFlags::KEYFRAME
                } else {
                    VideoFlags::NONE
                },
                channel_id,
                sender_id: 0,
                generation: 0,
                format_rev: self.format_rev,
                seq,
                width: self.base.width,
                height: self.base.height,
                timestamp_us,
                payload: Bytes::from(au),
            });
        }
        out
    }
}
