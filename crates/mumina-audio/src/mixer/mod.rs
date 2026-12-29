//! Per-sender Opus stereo decoder + jitter buffer summing mixer with optional per-sender level
//! normalization and soft limiter.
//!
//! Every sender uses a 48 kHz stereo Opus decoder: mono voice senders decode cleanly to centered
//! stereo (`L == R`), while stereo senders (such as music bots) preserve full left/right stereo
//! separation inside the normal voice channel mix.

use std::collections::HashMap;
use std::time::Instant;

use mumina_protocol::{SessionId, VoiceFlags, decode_red_payload};
use serde::{Deserialize, Serialize};

use crate::jitter::{JitterBufferConfig, JitterPacket};
use crate::normalizer::NormalizerConfig;
use crate::opus_codec::opus_packet_samples;
use crate::{AudioError, INTERNAL_SAMPLE_RATE_HZ};

mod peer;
use peer::{SenderChannel, SenderOverride};

/// Aggregated jitter-buffer and packet-loss telemetry across all active remote senders.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct MixerTelemetry {
    pub active_senders: u16,
    pub packets_received: u64,
    pub packets_popped: u64,
    pub red_recovered: u64,
    pub fec_recovered: u64,
    pub plc_frames: u64,
    pub waited_frames: u64,
    pub late_dropped: u64,
    pub overflow_dropped: u64,
    pub avg_jitter_buffer_ms: f32,
    pub avg_jitter_target_ms: f32,
    pub measured_jitter_ms: f32,
    pub packet_loss_pct: f32,
}

/// Highest per-sender playback gain (10× = +20 dB, i.e. 1000 %) so very quiet peers can be
/// boosted locally; the soft limiter keeps the boosted mix from hard-clipping.
pub const MAX_SENDER_GAIN: f32 = 10.0;

/// Multi-speaker voice/music mixer maintaining independent jitter buffers & stereo Opus decoders per sender.
pub struct VoiceMixer {
    frame_samples: usize,
    jitter_config: JitterBufferConfig,
    soft_limiter: bool,
    normalizer: NormalizerConfig,
    senders: HashMap<SessionId, SenderChannel>,
    sender_overrides: HashMap<SessionId, SenderOverride>,
    /// Pre-allocated stereo scratch buffer used by the mono compatibility helper [`Self::mix_frame`].
    mono_scratch: Vec<f32>,
    started: Instant,
    #[cfg(test)]
    simulated_ms: Option<f64>,
}

impl VoiceMixer {
    #[must_use]
    pub fn new(
        frame_samples: usize,
        jitter_config: JitterBufferConfig,
        soft_limiter: bool,
    ) -> Self {
        Self {
            frame_samples,
            jitter_config,
            soft_limiter,
            normalizer: NormalizerConfig::disabled(),
            senders: HashMap::new(),
            sender_overrides: HashMap::new(),
            mono_scratch: vec![0.0; frame_samples * 2],
            started: Instant::now(),
            #[cfg(test)]
            simulated_ms: None,
        }
    }

    /// Convert `at` into milliseconds on the jitter buffers' monotonic clock.
    fn time_ms(&self, at: Instant) -> f64 {
        #[cfg(test)]
        if let Some(ms) = self.simulated_ms {
            return ms;
        }
        if at >= self.started {
            at.duration_since(self.started).as_secs_f64() * 1000.0
        } else {
            -(self.started.duration_since(at).as_secs_f64() * 1000.0)
        }
    }

    /// Push a received voice packet into `sender_id`'s jitter buffer using the current time.
    pub fn push_packet(
        &mut self,
        sender_id: SessionId,
        packet: JitterPacket,
    ) -> Result<(), AudioError> {
        self.push_packet_at(sender_id, packet, Instant::now())
    }

    /// Push a received voice packet stamped with its socket-arrival `Instant`.
    pub fn push_packet_at(
        &mut self,
        sender_id: SessionId,
        packet: JitterPacket,
        arrived_at: Instant,
    ) -> Result<(), AudioError> {
        let now_ms = self.time_ms(arrived_at);
        let override_cfg = self
            .sender_overrides
            .get(&sender_id)
            .copied()
            .unwrap_or_default();
        let ch = match self.senders.entry(sender_id) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => e.insert(SenderChannel::new(
                packet.generation,
                self.jitter_config,
                override_cfg,
                self.frame_samples,
            )?),
        };
        if packet.generation != ch.generation {
            if packet.generation.wrapping_sub(ch.generation) > u32::MAX / 2 {
                return Ok(()); // A delayed datagram must never reopen a retired stream.
            }
            ch.reset_generation(packet.generation)?;
        }
        let Ok((primary_payload, red_entries)) = decode_red_payload(packet.flags, packet.payload)
        else {
            return Ok(());
        };
        let primary_flags = packet.flags.without(VoiceFlags::HAS_RED);
        if let Some(samples) = opus_packet_samples(&primary_payload) {
            ch.packet_samples = samples;
            let frame_ms = u16::try_from(samples * 1000 / INTERNAL_SAMPLE_RATE_HZ as usize)
                .unwrap_or(u16::MAX);
            ch.jitter.set_frame_ms(frame_ms);
        }
        let primary_seq = packet.seq;
        let primary_ts = packet.timestamp;
        let primary_gen = packet.generation;
        ch.jitter.push(
            JitterPacket {
                generation: primary_gen,
                seq: primary_seq,
                timestamp: primary_ts,
                flags: primary_flags,
                payload: primary_payload,
            },
            now_ms,
        );
        for entry in red_entries {
            let offset = u32::from(entry.seq_offset);
            let red_seq = primary_seq.wrapping_sub(offset);
            let red_ts = primary_ts.wrapping_sub(offset.saturating_mul(ch.packet_samples as u32));
            ch.jitter.push_redundant(JitterPacket {
                generation: primary_gen,
                seq: red_seq,
                timestamp: red_ts,
                flags: entry.flags,
                payload: entry.payload,
            });
        }
        Ok(())
    }

    pub fn remove_sender(&mut self, sender_id: SessionId) {
        self.senders.remove(&sender_id);
    }

    pub fn set_sender_gain(&mut self, sender_id: SessionId, gain: f32) {
        let clamped = gain.clamp(0.0, MAX_SENDER_GAIN);
        self.sender_overrides.entry(sender_id).or_default().gain = clamped;
        if let Some(ch) = self.senders.get_mut(&sender_id) {
            ch.gain = clamped;
        }
    }

    pub fn set_sender_muted(&mut self, sender_id: SessionId, muted: bool) {
        self.sender_overrides.entry(sender_id).or_default().muted = muted;
        if let Some(ch) = self.senders.get_mut(&sender_id) {
            ch.muted = muted;
        }
    }

    /// Opt one sender in or out of automatic level normalization (bots are opted out).
    pub fn set_sender_normalization(&mut self, sender_id: SessionId, enabled: bool) {
        self.sender_overrides
            .entry(sender_id)
            .or_default()
            .normalize = enabled;
        if let Some(ch) = self.senders.get_mut(&sender_id) {
            ch.normalize = enabled;
        }
    }

    pub fn set_soft_limiter(&mut self, enabled: bool) {
        self.soft_limiter = enabled;
    }

    /// Per-sender automatic level normalization, applied before each sender's manual gain.
    pub fn set_normalizer(&mut self, config: NormalizerConfig) {
        self.normalizer = config.sanitized();
    }

    /// Current normalization gain in dB for `sender_id`, if it is being mixed.
    #[must_use]
    pub fn sender_normalization_db(&self, sender_id: SessionId) -> Option<f32> {
        self.senders
            .get(&sender_id)
            .map(|ch| ch.normalizer.gain_db())
    }

    pub fn clear(&mut self) {
        self.senders.clear();
    }

    #[must_use]
    pub fn speaking_senders(&self) -> Vec<SessionId> {
        let mut out: Vec<SessionId> = self
            .senders
            .iter()
            .filter_map(|(&id, ch)| ch.speaking.then_some(id))
            .collect();
        out.sort_unstable();
        out
    }

    /// Aggregate jitter-buffer delay and packet-loss statistics across all tracked senders.
    #[must_use]
    pub fn telemetry(&self) -> MixerTelemetry {
        let mut out = MixerTelemetry {
            active_senders: u16::try_from(self.senders.len()).unwrap_or(u16::MAX),
            ..MixerTelemetry::default()
        };
        if self.senders.is_empty() {
            return out;
        }

        let mut total_buffered_ms = 0.0_f32;
        let mut total_target_ms = 0.0_f32;
        let mut max_measured_jitter_ms = 0.0_f32;
        for ch in self.senders.values() {
            let st = ch.jitter.stats();
            out.packets_received = out.packets_received.saturating_add(st.packets_pushed);
            out.packets_popped = out.packets_popped.saturating_add(st.packets_popped);
            out.red_recovered = out.red_recovered.saturating_add(st.red_recovered);
            out.fec_recovered = out.fec_recovered.saturating_add(st.fec_recovered);
            out.plc_frames = out.plc_frames.saturating_add(st.plc_frames);
            out.waited_frames = out.waited_frames.saturating_add(st.waited_frames);
            out.late_dropped = out.late_dropped.saturating_add(st.late_dropped);
            out.overflow_dropped = out.overflow_dropped.saturating_add(st.overflow_dropped);
            total_buffered_ms +=
                ch.jitter.buffered_packets() as f32 * f32::from(ch.jitter.frame_ms().max(1));
            total_target_ms += ch.jitter.target_delay_ms() as f32;
            max_measured_jitter_ms =
                max_measured_jitter_ms.max(ch.jitter.measured_jitter_ms() as f32);
        }

        let n = self.senders.len() as f32;
        out.avg_jitter_buffer_ms = total_buffered_ms / n;
        out.avg_jitter_target_ms = total_target_ms / n;
        out.measured_jitter_ms = max_measured_jitter_ms;

        // Network packet loss includes frames concealed via PLC, recovered via Opus FEC or RED,
        // or dropped late/overflow—excluding frames that only waited for a late packet that played.
        let lost = out.plc_frames.saturating_sub(out.waited_frames)
            + out.fec_recovered
            + out.red_recovered
            + out.late_dropped
            + out.overflow_dropped;
        let denom = out.packets_popped.saturating_sub(out.red_recovered) + lost;
        if denom > 0 {
            out.packet_loss_pct = (lost as f32 / denom as f32) * 100.0;
        }
        out
    }

    /// Decode and mix one interleaved 48 kHz stereo frame (`frame_samples * 2` floats) across all
    /// active senders into `out_stereo`. Returns the number of stereo frames mixed (`frame_samples`).
    pub fn mix_frame_stereo(&mut self, out_stereo: &mut [f32]) -> Result<usize, AudioError> {
        self.mix_frame_stereo_at(out_stereo, Instant::now())
    }

    /// Decode and mix one interleaved 48 kHz stereo frame at an explicit monotonic `playout_now`.
    pub fn mix_frame_stereo_at(
        &mut self,
        out_stereo: &mut [f32],
        playout_now: Instant,
    ) -> Result<usize, AudioError> {
        let expected_floats = self.frame_samples * 2;
        if out_stereo.len() < expected_floats {
            return Err(AudioError::InvalidFrameLength {
                got: out_stereo.len(),
                expected: expected_floats,
            });
        }

        let mix = &mut out_stereo[..expected_floats];
        mix.fill(0.0);

        let now_ms = self.time_ms(playout_now);
        let frame_samples = self.frame_samples;
        let frame_secs = frame_samples as f32 / INTERNAL_SAMPLE_RATE_HZ as f32;
        let normalizer = self.normalizer;
        let unnormalized = NormalizerConfig::disabled();
        for ch in self.senders.values_mut() {
            ch.fill(frame_samples, now_ms);
            if ch.pending_frames == 0 {
                continue;
            }

            ch.normalizer.process(
                if ch.normalize {
                    &normalizer
                } else {
                    &unnormalized
                },
                &mut ch.pending[..expected_floats],
                frame_secs,
                ch.speaking,
            );
            if !ch.muted {
                let gain = ch.gain;
                for (dst, &src) in mix.iter_mut().zip(ch.pending[..expected_floats].iter()) {
                    *dst += src * gain;
                }
            }
            let total_floats = ch.pending_frames * 2;
            ch.pending.copy_within(expected_floats..total_floats, 0);
            ch.pending_frames -= frame_samples;
        }

        if self.soft_limiter {
            // Stereo-linked soft limiter: preserves left/right imaging on loud peaks, and matches
            // per-sample limiting identically when L == R.
            for pair in mix.as_chunks_mut::<2>().0 {
                let (l, r) = soft_limit_stereo(pair[0], pair[1]);
                pair[0] = l;
                pair[1] = r;
            }
        }

        Ok(self.frame_samples)
    }

    /// Decode and mix one mono frame across all active senders into `out_pcm` (downmixes stereo
    /// senders via `(L + R) * 0.5`).
    pub fn mix_frame(&mut self, out_pcm: &mut [f32]) -> Result<usize, AudioError> {
        if out_pcm.len() < self.frame_samples {
            return Err(AudioError::InvalidFrameLength {
                got: out_pcm.len(),
                expected: self.frame_samples,
            });
        }
        let mut scratch = std::mem::take(&mut self.mono_scratch);
        let res = self.mix_frame_stereo(&mut scratch);
        if res.is_ok() {
            for (dst, lr) in out_pcm[..self.frame_samples]
                .iter_mut()
                .zip(scratch.as_chunks::<2>().0)
            {
                *dst = 0.5 * (lr[0] + lr[1]);
            }
        }
        self.mono_scratch = scratch;
        res
    }
}

/// Transparent linear region below 0.85 with smooth `tanh` knee bounding output to `[-1.0, 1.0]`.
#[inline]
fn soft_limit_sample(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    const KNEE: f32 = 0.85;
    let abs = x.abs();
    if abs <= KNEE {
        x
    } else {
        let excess = (abs - KNEE) / (1.0 - KNEE);
        x.signum() * (KNEE + (1.0 - KNEE) * excess.tanh())
    }
}

/// Stereo-linked soft limiter so loud stereo transients never skew L/R balance.
#[inline]
fn soft_limit_stereo(l: f32, r: f32) -> (f32, f32) {
    let l = if l.is_finite() { l } else { 0.0 };
    let r = if r.is_finite() { r } else { 0.0 };
    const KNEE: f32 = 0.85;
    let peak = l.abs().max(r.abs());
    if peak <= KNEE {
        (l, r)
    } else {
        let limited = soft_limit_sample(peak);
        let scale = limited / peak;
        (l * scale, r * scale)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "../mixer_network_tests.rs"]
mod network_tests;
