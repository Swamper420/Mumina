//! A sound the user made: recorded or imported, trimmed, levelled and ready to keep.
use std::sync::Arc;

use super::codec::{self, Decoded};
use super::ogg;
use crate::opus_codec::{
    MAX_OPUS_STEREO_PACKET_SAMPLES, OpusFrameDuration, OpusMusicConfig, StereoOpusEncoder,
};
use crate::{AudioError, DPDFNET_HOP_SAMPLES, INTERNAL_SAMPLE_RATE_HZ, compute_rms_db};

/// The longest custom sound. Longer files are cut there.
pub const MAX_SOUND_SECS: usize = 10;
/// The largest encoded custom sound accepted from a sound pack (10 s at 160 kbps and then some).
pub const MAX_SOUND_BYTES: usize = 256 * 1024;

pub(super) const MAX_SOUND_FRAMES: usize = MAX_SOUND_SECS * INTERNAL_SAMPLE_RATE_HZ as usize;
/// Peak custom sounds are levelled to, about as loud as the loudest bundled ones.
const TARGET_PEAK: f32 = 0.6;
/// Largest boost for a quiet take: +24 dB.
const MAX_GAIN: f32 = 15.848_932;
/// Nothing this quiet counts as a sound.
const SILENCE_DB: f32 = -55.0;
/// Windows this far below the loudest one are the room, not the sound.
const TRIM_RANGE_DB: f32 = 32.0;
/// Kept before and after the loud part.
const LEAD_FRAMES: usize = 960;
const TAIL_FRAMES: usize = 3_840;
const FADE_OUT_FRAMES: usize = 1_440;
const BITRATE_KBPS: u16 = 96;

/// 48 kHz stereo audio of at most [`MAX_SOUND_SECS`].
#[derive(Debug, Clone)]
pub struct SoundClip {
    pcm: Arc<[f32]>,
    truncated: bool,
}

impl SoundClip {
    /// Trim, level and cap a 48 kHz mono recording. `None` when it is silent.
    #[must_use]
    pub fn from_mono(pcm: &[f32]) -> Option<Self> {
        Self::from_stereo(pcm.iter().flat_map(|&s| [s, s]).collect())
    }

    /// Trim, level and cap 48 kHz interleaved stereo audio. `None` when it is silent.
    #[must_use]
    pub fn from_stereo(mut pcm: Vec<f32>) -> Option<Self> {
        for s in &mut pcm {
            if !s.is_finite() {
                *s = 0.0;
            }
        }
        let mono: Vec<f32> = pcm
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| 0.5 * (p[0] + p[1]))
            .collect();
        let levels: Vec<f32> = mono
            .chunks(DPDFNET_HOP_SAMPLES)
            .map(compute_rms_db)
            .collect();
        let loudest = levels.iter().copied().fold(f32::MIN, f32::max);
        if loudest < SILENCE_DB {
            return None;
        }
        let loud = |db: &f32| *db >= (loudest - TRIM_RANGE_DB).max(SILENCE_DB);
        let first = levels.iter().position(loud)? * DPDFNET_HOP_SAMPLES;
        let last = (levels.iter().rposition(loud)? + 1) * DPDFNET_HOP_SAMPLES;
        let start = first.saturating_sub(LEAD_FRAMES);
        let end = (last + TAIL_FRAMES).min(mono.len());
        let truncated = end - start > MAX_SOUND_FRAMES;
        let end = end.min(start + MAX_SOUND_FRAMES);

        let mut pcm = pcm[start * 2..end * 2].to_vec();
        let peak = pcm.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        let gain = (TARGET_PEAK / peak.max(1e-6)).min(MAX_GAIN);
        let frames = pcm.len() / 2;
        let fade = FADE_OUT_FRAMES.min(frames / 4);
        for (i, frame) in pcm.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let out = ((frames - i) as f32 / fade.max(1) as f32).min(1.0);
            frame[0] *= gain * out;
            frame[1] *= gain * out;
        }
        codec::apply_click_guard(&mut pcm);
        Some(Self {
            pcm: pcm.into(),
            truncated,
        })
    }

    /// This 48 kHz interleaved stereo audio as it is, cut to the longest sound.
    pub(super) fn exact(pcm: &[f32]) -> Self {
        let len = pcm.len().min(MAX_SOUND_FRAMES * 2);
        Self {
            pcm: pcm[..len].into(),
            truncated: len < pcm.len(),
        }
    }

    /// Decode a WAV or Ogg Opus file for [`Self::from_stereo`], at most a little over the
    /// longest sound (enough to tell that something was cut).
    pub fn decode_file(bytes: &[u8]) -> Result<Vec<f32>, AudioError> {
        let limit = MAX_SOUND_FRAMES + INTERNAL_SAMPLE_RATE_HZ as usize * 5;
        let Decoded { pcm, .. } = if bytes.starts_with(b"RIFF") {
            codec::decode_wav_stereo(bytes, limit)
        } else {
            codec::decode_ogg_opus_stereo(bytes, limit)
        }
        .map_err(AudioError::Codec)?;
        Ok(pcm)
    }

    /// Check and decode an encoded clip from a sound pack, exactly as it is. Fails on anything
    /// too large or too long before holding it in memory.
    pub fn from_encoded(ogg_opus: &[u8]) -> Result<Self, AudioError> {
        if ogg_opus.len() > MAX_SOUND_BYTES {
            return Err(AudioError::Codec("the sound is too large".into()));
        }
        let decoded = codec::decode_ogg_opus_stereo(ogg_opus, MAX_SOUND_FRAMES + 960)
            .map_err(AudioError::Codec)?;
        if decoded.truncated {
            return Err(AudioError::Codec("the sound is too long".into()));
        }
        if decoded.pcm.len() < 2 {
            return Err(AudioError::Codec("the sound is empty".into()));
        }
        Ok(Self {
            pcm: decoded.pcm.into(),
            truncated: false,
        })
    }

    /// Encode as an Ogg Opus file (96 kbps stereo).
    pub fn encode(&self) -> Result<Vec<u8>, AudioError> {
        let mut encoder = StereoOpusEncoder::new(OpusMusicConfig {
            frame_duration: OpusFrameDuration::Ms20,
            bitrate_kbps: BITRATE_KBPS,
            vbr: true,
            inband_fec: false,
            expected_packet_loss_pct: 0,
            dtx: false,
        })?;
        let pre_skip = encoder.lookahead()?;
        let frame_len = encoder.interleaved_frame_len();
        let mut frame = vec![0.0_f32; frame_len];
        let mut buf = vec![0_u8; MAX_OPUS_STEREO_PACKET_SAMPLES];
        // The decoder is `pre_skip` behind, so push that much silence after the clip.
        let total = self.pcm.len() + usize::from(pre_skip) * 2;
        let mut packets = Vec::with_capacity(total.div_ceil(frame_len));
        for at in (0..total).step_by(frame_len) {
            frame.fill(0.0);
            let part = self.pcm.get(at..).unwrap_or_default();
            let n = part.len().min(frame_len);
            frame[..n].copy_from_slice(&part[..n]);
            let len = encoder.encode_frame(&frame, &mut buf)?;
            packets.push(buf[..len].to_vec());
        }
        Ok(ogg::mux(&packets, pre_skip, self.pcm.len() as u64 / 2))
    }

    /// The samples, 48 kHz interleaved stereo.
    #[must_use]
    pub fn pcm(&self) -> Arc<[f32]> {
        Arc::clone(&self.pcm)
    }

    #[must_use]
    pub fn seconds(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let frames = (self.pcm.len() / 2) as f32;
        frames / 48_000.0
    }

    /// Whether the source was longer than [`MAX_SOUND_SECS`] and got cut.
    #[must_use]
    pub fn truncated(&self) -> bool {
        self.truncated
    }

    /// `n` peaks from 0 to 1 for drawing the clip, relative to its loudest one.
    #[must_use]
    pub fn peaks(&self, n: usize) -> Vec<f32> {
        let step = (self.pcm.len() / n.max(1)).max(1);
        let mut peaks: Vec<f32> = (0..n)
            .map(|i| {
                let part = self.pcm.get(i * step..).unwrap_or_default();
                part[..part.len().min(step)]
                    .iter()
                    .fold(0.0_f32, |m, s| m.max(s.abs()))
            })
            .collect();
        let top = peaks.iter().copied().fold(1e-6, f32::max);
        peaks.iter_mut().for_each(|p| *p /= top);
        peaks
    }
}
