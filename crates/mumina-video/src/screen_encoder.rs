//! H.264 screen-share encoder: picks a working implementation, tracks the output size, applies
//! bitrate changes, and makes every keyframe self-contained.

use std::time::Instant;

use bytes::Bytes;
use mumina_protocol::{ChannelId, PROTOCOL_VERSION, VideoCodec, VideoFlags, VideoFrame};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::h264::{ParameterSetCache, avc_codec_string};
use crate::hw::{EncoderPreference, H264Encoder, H264EncoderConfig, encoder_candidates};
use crate::{CapturedFrame, VideoError, compute_scaled_dimensions};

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

pub struct ScreenEncoder {
    /// `None` only transiently while reopening (or after a failed reopen, retried next frame).
    encoder: Option<H264Encoder>,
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
        let candidates = encoder_candidates(cfg.encoder_preference, cfg.forced_encoder.as_deref());
        let (encoder, skipped) =
            crate::hw::open_best_encoder(&candidates, &base).map_err(|(err, _)| err)?;
        for (name, reason) in &skipped {
            info!(encoder = %name, %reason, "skipped H.264 encoder");
        }
        info!(
            encoder = encoder.name(),
            hardware = encoder.is_hardware(),
            width = w,
            height = h,
            fps,
            bitrate_kbps = bitrate,
            "opened H.264 screen encoder"
        );
        Ok(Self {
            name: encoder.name().to_string(),
            hardware: encoder.is_hardware(),
            encoder: Some(encoder),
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
        })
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

    /// Request a new target bitrate. Applied at the next frame, keeping the reference chain where
    /// the encoder allows it.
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

    fn reopen(&mut self, width: u16, height: u16) -> Result<(), VideoError> {
        let cfg = H264EncoderConfig {
            width,
            height,
            bitrate_kbps: self.target_kbps,
            max_bitrate_kbps: self.target_kbps,
            ..self.base
        };
        // Free the old session first: consumer GPUs limit concurrent encoder sessions.
        self.encoder = None;
        self.encoder = Some(H264Encoder::open(&self.name, &cfg)?);
        if (width, height) != (self.base.width, self.base.height) {
            self.format_rev = self.format_rev.wrapping_add(1);
        }
        self.base = cfg;
        self.need_idr = true;
        Ok(())
    }

    /// Encode one captured frame into zero or more wire frames. Sender and generation are left
    /// at 0 for the caller to fill in.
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
        let cur = self.base;
        // Only reconfigure for a meaningful bitrate change: reopening forces an IDR.
        let bitrate_changed =
            self.target_kbps.abs_diff(cur.bitrate_kbps) * 100 > cur.bitrate_kbps.max(1) * 12;
        if self.encoder.is_none() || w != cur.width || h != cur.height || bitrate_changed {
            self.reopen(w, h)?;
        }

        let force_idr = force_keyframe || self.need_idr;
        let first = match self.encoder.as_mut() {
            Some(enc) => enc.encode(frame, force_idr),
            None => Err(VideoError::CodecUnavailable("encoder not open".into())),
        };
        let packets = match first {
            Ok(p) => p,
            Err(err) => {
                // One recovery attempt (e.g. GPU reset / driver hiccup), then surface the error.
                warn!(error = %err, "H.264 encode failed; reopening encoder");
                self.reopen(w, h)?;
                match self.encoder.as_mut() {
                    Some(enc) => enc.encode(frame, true)?,
                    None => return Err(err),
                }
            }
        };
        self.need_idr = false;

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
        self.last_encode_ms = start.elapsed().as_secs_f32() * 1000.0;
        Ok(out)
    }
}
