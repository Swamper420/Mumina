//! Codec-agnostic screen-share encoder: hardware/software H.264 via FFmpeg with automatic
//! fallback to the pure-Rust JPEG dirty-tile codec.

use std::time::Instant;

use bytes::Bytes;
use mumina_protocol::{ChannelId, PROTOCOL_VERSION, VideoCodec, VideoFlags, VideoFrame};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::encoder::{EncodeOutcome, EncoderConfig, ScreenVideoEncoder, compute_scaled_dimensions};
use crate::h264::ParameterSetCache;
use crate::hw::{EncoderPreference, H264Encoder, H264EncoderConfig, encoder_candidates};
use crate::{CapturedFrame, VideoError};

/// Requested screen-share codec family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodecPreference {
    /// H.264 (hardware first) with automatic JPEG fallback if no encoder works.
    #[default]
    H264,
    /// Pure-Rust JPEG tiles (best for static text-heavy desktops on old machines).
    Jpeg,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenEncoderConfig {
    pub codec: CodecPreference,
    pub encoder_preference: EncoderPreference,
    /// Optional exact FFmpeg encoder name to try first (e.g. `h264_vaapi`).
    pub forced_encoder: Option<String>,
    pub max_width: u16,
    pub max_height: u16,
    pub fps: u8,
    pub bitrate_kbps: u32,
    pub keyframe_interval_secs: u16,
    pub low_latency: bool,
    pub jpeg_quality: u8,
    pub tile_delta: bool,
}

/// What actually got opened (shown in the UI share badge & stats).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncoderInfo {
    pub codec: VideoCodec,
    pub encoder_name: String,
    pub hardware: bool,
    /// Why H.264 was not used (when the codec fell back to JPEG).
    pub fallback_reason: Option<String>,
}

pub enum ScreenEncoder {
    H264(Box<H264ScreenEncoder>),
    Jpeg {
        encoder: Box<ScreenVideoEncoder>,
        info: EncoderInfo,
    },
}

impl ScreenEncoder {
    /// Open the best encoder for `cfg` given the source size. Never fails: JPEG is always there.
    #[must_use]
    pub fn open(cfg: &ScreenEncoderConfig, src_w: u32, src_h: u32) -> Self {
        let fallback_reason = if cfg.codec == CodecPreference::H264 {
            match H264ScreenEncoder::open(cfg, src_w, src_h) {
                Ok(enc) => return Self::H264(Box::new(enc)),
                Err(err) => {
                    warn!(error = %err, "H.264 screen encoder unavailable; falling back to JPEG tiles");
                    Some(err.to_string())
                }
            }
        } else {
            None
        };
        Self::jpeg(cfg, fallback_reason)
    }

    fn jpeg(cfg: &ScreenEncoderConfig, fallback_reason: Option<String>) -> Self {
        let codec = if cfg.tile_delta {
            VideoCodec::JpegTiles
        } else {
            VideoCodec::Jpeg
        };
        Self::Jpeg {
            encoder: Box::new(ScreenVideoEncoder::new(EncoderConfig {
                max_width: cfg.max_width,
                max_height: cfg.max_height,
                jpeg_quality: cfg.jpeg_quality,
                keyframe_interval: u32::from(cfg.fps.max(1)) * 5,
                tile_delta_enabled: cfg.tile_delta,
            })),
            info: EncoderInfo {
                codec,
                encoder_name: "jpeg".to_string(),
                hardware: false,
                fallback_reason,
            },
        }
    }

    #[must_use]
    pub fn info(&self) -> EncoderInfo {
        match self {
            Self::H264(enc) => enc.info(),
            Self::Jpeg { info, .. } => info.clone(),
        }
    }

    #[must_use]
    pub fn last_encode_ms(&self) -> f32 {
        match self {
            Self::H264(enc) => enc.last_encode_ms,
            Self::Jpeg { encoder, .. } => encoder.stats().last_encode_ms,
        }
    }

    /// Current H.264 target bitrate (0 for JPEG).
    #[must_use]
    pub fn bitrate_kbps(&self) -> u32 {
        match self {
            Self::H264(enc) => enc.target_kbps,
            Self::Jpeg { .. } => 0,
        }
    }

    /// Request a new target bitrate (adaptive bitrate). Applied at the next frame.
    pub fn set_bitrate_kbps(&mut self, kbps: u32) {
        if let Self::H264(enc) = self {
            enc.set_bitrate_kbps(kbps);
        }
    }

    /// Encode one captured frame into zero or more wire frames (sender id left as 0).
    pub fn encode(
        &mut self,
        frame: &CapturedFrame,
        channel_id: ChannelId,
        timestamp_ms: u32,
        force_keyframe: bool,
    ) -> Result<Vec<VideoFrame>, VideoError> {
        match self {
            Self::H264(enc) => enc.encode(frame, channel_id, timestamp_ms, force_keyframe),
            Self::Jpeg { encoder, .. } => {
                match encoder.encode_frame(frame, channel_id, timestamp_ms, force_keyframe)? {
                    EncodeOutcome::Frame(f) => Ok(vec![f]),
                    EncodeOutcome::Unchanged => Ok(Vec::new()),
                }
            }
        }
    }
}

/// FFmpeg H.264 encoder that tracks output dimensions, applies bitrate changes, and makes every
/// keyframe self-contained.
pub struct H264ScreenEncoder {
    /// `None` only transiently while reopening (or after a failed reopen, retried next frame).
    encoder: Option<H264Encoder>,
    name: String,
    hardware: bool,
    base: H264EncoderConfig,
    max_width: u16,
    max_height: u16,
    target_kbps: u32,
    params: ParameterSetCache,
    seq: u32,
    need_idr: bool,
    pub last_encode_ms: f32,
}

impl H264ScreenEncoder {
    pub fn open(cfg: &ScreenEncoderConfig, src_w: u32, src_h: u32) -> Result<Self, VideoError> {
        let (w, h) = output_dims(src_w, src_h, cfg.max_width, cfg.max_height);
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
            fallback_reason: None,
        }
    }

    pub fn set_bitrate_kbps(&mut self, kbps: u32) {
        self.target_kbps = kbps.clamp(300, 100_000);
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
        self.base = cfg;
        self.need_idr = true;
        Ok(())
    }

    pub fn encode(
        &mut self,
        frame: &CapturedFrame,
        channel_id: ChannelId,
        timestamp_ms: u32,
        force_keyframe: bool,
    ) -> Result<Vec<VideoFrame>, VideoError> {
        let start = Instant::now();
        let (w, h) = output_dims(frame.width, frame.height, self.max_width, self.max_height);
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
                seq,
                width: self.base.width,
                height: self.base.height,
                timestamp_ms,
                payload: Bytes::from(au),
            });
        }
        self.last_encode_ms = start.elapsed().as_secs_f32() * 1000.0;
        Ok(out)
    }
}

fn output_dims(src_w: u32, src_h: u32, max_w: u16, max_h: u16) -> (u16, u16) {
    let (w, h) = compute_scaled_dimensions(src_w, src_h, max_w, max_h);
    // Hardware encoders want even dimensions (macroblock alignment is handled internally).
    (w & !1, h & !1)
}
