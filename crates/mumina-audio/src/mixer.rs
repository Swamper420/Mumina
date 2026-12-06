//! Per-sender Opus decoder + jitter buffer summing mixer with optional soft limiter.

use std::collections::HashMap;

use mumina_protocol::{SessionId, VoiceFlags};
use serde::{Deserialize, Serialize};

use crate::AudioError;
use crate::jitter::{JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop};
use crate::opus_codec::OpusDecoder;

/// Aggregated jitter-buffer and packet-loss telemetry across all active remote senders.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct MixerTelemetry {
    pub active_senders: u16,
    pub packets_received: u64,
    pub packets_popped: u64,
    pub plc_frames: u64,
    pub late_dropped: u64,
    pub overflow_dropped: u64,
    pub avg_jitter_buffer_ms: f32,
    pub packet_loss_pct: f32,
}

struct SenderChannel {
    jitter: JitterBuffer,
    decoder: OpusDecoder,
    gain: f32,
    muted: bool,
    speaking: bool,
    scratch_pcm: Vec<f32>,
}

/// Multi-speaker voice mixer maintaining independent jitter buffers & Opus decoders per sender.
pub struct VoiceMixer {
    frame_samples: usize,
    jitter_config: JitterBufferConfig,
    soft_limiter: bool,
    senders: HashMap<SessionId, SenderChannel>,
    sender_overrides: HashMap<SessionId, (f32, bool)>,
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
            senders: HashMap::new(),
            sender_overrides: HashMap::new(),
        }
    }

    /// Push a received voice packet into `sender_id`'s jitter buffer.
    pub fn push_packet(
        &mut self,
        sender_id: SessionId,
        packet: JitterPacket,
    ) -> Result<(), AudioError> {
        let override_cfg = self
            .sender_overrides
            .get(&sender_id)
            .copied()
            .unwrap_or((1.0, false));
        let ch = match self.senders.entry(sender_id) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let decoder = OpusDecoder::new(self.frame_samples)?;
                e.insert(SenderChannel {
                    jitter: JitterBuffer::new(self.jitter_config),
                    decoder,
                    gain: override_cfg.0,
                    muted: override_cfg.1,
                    speaking: false,
                    scratch_pcm: vec![0.0; self.frame_samples],
                })
            }
        };
        ch.jitter.push(packet);
        Ok(())
    }

    pub fn remove_sender(&mut self, sender_id: SessionId) {
        self.senders.remove(&sender_id);
    }

    pub fn set_sender_gain(&mut self, sender_id: SessionId, gain: f32) {
        let clamped = gain.clamp(0.0, 4.0);
        let entry = self
            .sender_overrides
            .entry(sender_id)
            .or_insert((1.0, false));
        entry.0 = clamped;
        if let Some(ch) = self.senders.get_mut(&sender_id) {
            ch.gain = clamped;
        }
    }

    pub fn set_sender_muted(&mut self, sender_id: SessionId, muted: bool) {
        let entry = self
            .sender_overrides
            .entry(sender_id)
            .or_insert((1.0, false));
        entry.1 = muted;
        if let Some(ch) = self.senders.get_mut(&sender_id) {
            ch.muted = muted;
        }
    }

    pub fn set_soft_limiter(&mut self, enabled: bool) {
        self.soft_limiter = enabled;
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

        let mut total_buffered_packets = 0usize;
        for ch in self.senders.values() {
            let st = ch.jitter.stats();
            out.packets_received = out.packets_received.saturating_add(st.packets_pushed);
            out.packets_popped = out.packets_popped.saturating_add(st.packets_popped);
            out.plc_frames = out.plc_frames.saturating_add(st.plc_frames);
            out.late_dropped = out.late_dropped.saturating_add(st.late_dropped);
            out.overflow_dropped = out.overflow_dropped.saturating_add(st.overflow_dropped);
            total_buffered_packets =
                total_buffered_packets.saturating_add(ch.jitter.buffered_packets());
        }

        let frame_ms = f32::from(self.jitter_config.frame_ms.max(1));
        out.avg_jitter_buffer_ms =
            (total_buffered_packets as f32 / self.senders.len() as f32) * frame_ms;

        let lost = out.plc_frames + out.late_dropped + out.overflow_dropped;
        let denom = out.packets_popped + lost;
        if denom > 0 {
            out.packet_loss_pct = (lost as f32 / denom as f32) * 100.0;
        }
        out
    }

    /// Decode and mix one frame across all active senders into `out_pcm`.
    pub fn mix_frame(&mut self, out_pcm: &mut [f32]) -> Result<usize, AudioError> {
        if out_pcm.len() < self.frame_samples {
            return Err(AudioError::InvalidFrameLength {
                got: out_pcm.len(),
                expected: self.frame_samples,
            });
        }

        let mix = &mut out_pcm[..self.frame_samples];
        mix.fill(0.0);

        for ch in self.senders.values_mut() {
            match ch.jitter.pop() {
                JitterPop::Packet(pkt) => {
                    let is_dtx = pkt.flags.contains(VoiceFlags::DTX);
                    let is_eos = pkt.flags.contains(VoiceFlags::END_OF_STREAM);
                    if !pkt.payload.is_empty() {
                        ch.decoder
                            .decode_frame(&pkt.payload, &mut ch.scratch_pcm, false)?;
                    } else {
                        ch.scratch_pcm.fill(0.0);
                    }
                    ch.speaking = !(is_dtx || (is_eos && !ch.jitter.is_active()));
                }
                JitterPop::Plc => {
                    ch.decoder.decode_plc(&mut ch.scratch_pcm)?;
                    ch.speaking = true;
                }
                JitterPop::Silence => {
                    ch.speaking = false;
                    continue;
                }
            }

            if !ch.muted {
                let gain = ch.gain;
                for (dst, &src) in mix.iter_mut().zip(ch.scratch_pcm.iter()) {
                    *dst += src * gain;
                }
            }
        }

        if self.soft_limiter {
            for sample in mix.iter_mut() {
                *sample = soft_limit_sample(*sample);
            }
        }

        Ok(self.frame_samples)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opus_codec::{OpusConfig, OpusEncoder};

    #[test]
    fn mixer_telemetry_reports_jitter_and_loss() {
        let enc = OpusEncoder::new(OpusConfig::default()).expect("encoder");
        let frame_samples = enc.frame_samples();
        let mut mixer = VoiceMixer::new(frame_samples, JitterBufferConfig::default(), true);
        assert_eq!(mixer.telemetry(), MixerTelemetry::default());

        let mut enc = enc;
        let pcm = vec![0.1_f32; frame_samples];
        let mut opus = vec![0u8; 512];
        let len = enc.encode_frame(&pcm, &mut opus).expect("encode");
        let payload = bytes::Bytes::copy_from_slice(&opus[..len]);

        // Push seq 1 and seq 3 (skip seq 2 so PLC triggers once after buffering)
        mixer
            .push_packet(
                7,
                JitterPacket {
                    seq: 1,
                    timestamp: 0,
                    flags: VoiceFlags::NONE,
                    payload: payload.clone(),
                },
            )
            .expect("push 1");
        mixer
            .push_packet(
                7,
                JitterPacket {
                    seq: 3,
                    timestamp: 1920,
                    flags: VoiceFlags::NONE,
                    payload,
                },
            )
            .expect("push 3");

        let pre_pop = mixer.telemetry();
        assert_eq!(pre_pop.active_senders, 1);
        assert_eq!(pre_pop.packets_received, 2);
        assert!(pre_pop.avg_jitter_buffer_ms >= 40.0);

        let mut out = vec![0.0_f32; frame_samples];
        mixer.mix_frame(&mut out).expect("pop seq 1");
        mixer.mix_frame(&mut out).expect("pop seq 2 -> PLC");
        mixer.mix_frame(&mut out).expect("pop seq 3");

        let post = mixer.telemetry();
        assert_eq!(post.packets_popped, 2);
        assert_eq!(post.plc_frames, 1);
        assert!((post.packet_loss_pct - (100.0 / 3.0)).abs() < 0.1);
    }
}
