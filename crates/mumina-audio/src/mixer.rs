//! Per-sender Opus decoder + jitter buffer summing mixer with optional soft limiter.

use std::collections::HashMap;

use mumina_protocol::{SessionId, VoiceFlags};
use serde::{Deserialize, Serialize};

use crate::jitter::{JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop};
use crate::opus_codec::{MAX_OPUS_PACKET_SAMPLES, OpusDecoder, opus_packet_samples};
use crate::{AudioError, INTERNAL_SAMPLE_RATE_HZ};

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
    /// Duration of this sender's most recent packet in 48 kHz samples. Senders choose their
    /// own Opus frame duration, which need not match the local mix tick.
    packet_samples: usize,
    /// One decoded packet (sized for the longest legal Opus packet).
    decode_buf: Vec<f32>,
    /// Decoded samples not yet mixed; `pending[..pending_len]` is valid. Pre-allocated so the
    /// mixer thread never reallocates.
    pending: Vec<f32>,
    pending_len: usize,
}

impl SenderChannel {
    fn append_decoded(&mut self, samples: usize) {
        let end = self.pending_len + samples;
        self.pending[self.pending_len..end].copy_from_slice(&self.decode_buf[..samples]);
        self.pending_len = end;
    }

    fn append_silence(&mut self, samples: usize) {
        let end = self.pending_len + samples;
        self.pending[self.pending_len..end].fill(0.0);
        self.pending_len = end;
    }

    /// Conceal one missing packet; falls back to silence if the decoder rejects PLC.
    fn append_concealment(&mut self) {
        let samples = self.packet_samples;
        match self
            .decoder
            .decode_plc_samples(&mut self.decode_buf, samples)
        {
            Ok(n) => self.append_decoded(n.min(samples)),
            Err(_) => self.append_silence(samples),
        }
    }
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
                    packet_samples: self.frame_samples,
                    decode_buf: vec![0.0; MAX_OPUS_PACKET_SAMPLES],
                    pending: vec![0.0; self.frame_samples + MAX_OPUS_PACKET_SAMPLES],
                    pending_len: 0,
                })
            }
        };
        if let Some(samples) = opus_packet_samples(&packet.payload)
            && samples != ch.packet_samples
        {
            ch.packet_samples = samples;
            let frame_ms = u16::try_from(samples * 1000 / INTERNAL_SAMPLE_RATE_HZ as usize)
                .unwrap_or(u16::MAX);
            ch.jitter.set_frame_ms(frame_ms);
        }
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

        let mut total_buffered_ms = 0.0_f32;
        for ch in self.senders.values() {
            let st = ch.jitter.stats();
            out.packets_received = out.packets_received.saturating_add(st.packets_pushed);
            out.packets_popped = out.packets_popped.saturating_add(st.packets_popped);
            out.plc_frames = out.plc_frames.saturating_add(st.plc_frames);
            out.late_dropped = out.late_dropped.saturating_add(st.late_dropped);
            out.overflow_dropped = out.overflow_dropped.saturating_add(st.overflow_dropped);
            total_buffered_ms +=
                ch.jitter.buffered_packets() as f32 * f32::from(ch.jitter.frame_ms().max(1));
        }

        out.avg_jitter_buffer_ms = total_buffered_ms / self.senders.len() as f32;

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

        let frame_samples = self.frame_samples;
        for ch in self.senders.values_mut() {
            // Pull packets until one local mix tick is covered: a 10 ms sender needs two pops
            // per 20 ms tick, a 40 ms sender one pop every other tick.
            while ch.pending_len < frame_samples {
                match ch.jitter.pop() {
                    JitterPop::Packet(pkt) => {
                        let is_dtx = pkt.flags.contains(VoiceFlags::DTX);
                        let is_eos = pkt.flags.contains(VoiceFlags::END_OF_STREAM);
                        if pkt.payload.is_empty() {
                            ch.append_silence(ch.packet_samples);
                        } else {
                            // A corrupt packet from one sender is concealed; it must never
                            // abort the mix for everyone else.
                            match ch.decoder.decode_packet(&pkt.payload, &mut ch.decode_buf) {
                                Ok(n) if n > 0 => ch.append_decoded(n),
                                _ => ch.append_concealment(),
                            }
                        }
                        ch.speaking = !(is_dtx || (is_eos && !ch.jitter.is_active()));
                    }
                    JitterPop::Plc => {
                        ch.append_concealment();
                        ch.speaking = true;
                    }
                    JitterPop::Silence => {
                        if ch.pending_len > 0 {
                            // Stream ended mid-tick: pad the tail with silence.
                            let pad = frame_samples - ch.pending_len;
                            ch.append_silence(pad);
                        } else {
                            ch.speaking = false;
                        }
                        break;
                    }
                }
            }

            if ch.pending_len == 0 {
                continue;
            }

            if !ch.muted {
                let gain = ch.gain;
                for (dst, &src) in mix.iter_mut().zip(ch.pending[..frame_samples].iter()) {
                    *dst += src * gain;
                }
            }
            ch.pending.copy_within(frame_samples..ch.pending_len, 0);
            ch.pending_len -= frame_samples;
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
    use crate::opus_codec::{OpusConfig, OpusEncoder, OpusFrameDuration};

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

    fn encode_packets(duration: OpusFrameDuration, count: usize) -> Vec<bytes::Bytes> {
        let mut enc = OpusEncoder::new(OpusConfig {
            frame_duration: duration,
            dtx: false,
            ..OpusConfig::default()
        })
        .expect("encoder");
        let n = enc.frame_samples();
        let mut opus = vec![0u8; 1500];
        (0..count)
            .map(|i| {
                let pcm: Vec<f32> = (0..n)
                    .map(|s| 0.3 * ((i * n + s) as f32 * 0.05).sin())
                    .collect();
                let len = enc.encode_frame(&pcm, &mut opus).expect("encode");
                bytes::Bytes::copy_from_slice(&opus[..len])
            })
            .collect()
    }

    fn push_all(mixer: &mut VoiceMixer, sender: SessionId, first_seq: u32, pkts: &[bytes::Bytes]) {
        for (i, payload) in pkts.iter().enumerate() {
            mixer
                .push_packet(
                    sender,
                    JitterPacket {
                        seq: first_seq + i as u32,
                        timestamp: 0,
                        flags: VoiceFlags::NONE,
                        payload: payload.clone(),
                    },
                )
                .expect("push");
        }
    }

    /// Regression: a 20 ms receiver used to fail `decode_frame` ("buffer too small") on a
    /// peer's 40 ms packets, and the error aborted the whole mix, silencing every sender.
    #[test]
    fn mixer_decodes_senders_with_different_frame_durations() {
        let local = OpusFrameDuration::Ms20.samples();
        let mut mixer = VoiceMixer::new(local, JitterBufferConfig::default(), true);
        // 480 ms of audio from each: sender 1 in 40 ms frames, sender 2 in 10 ms frames.
        let slow = encode_packets(OpusFrameDuration::Ms40, 12);
        let fast = encode_packets(OpusFrameDuration::Ms10, 48);

        let mut out = vec![0.0_f32; local];
        let mut energy = 0.0_f32;
        // Deliver packets in real time, one 20 ms tick at a time, then drain.
        for tick in 0..32usize {
            if tick % 2 == 0 && tick / 2 < slow.len() {
                push_all(&mut mixer, 1, (tick / 2) as u32, &slow[tick / 2..=tick / 2]);
            }
            if tick * 2 + 1 < fast.len() {
                push_all(
                    &mut mixer,
                    2,
                    (tick * 2) as u32,
                    &fast[tick * 2..tick * 2 + 2],
                );
            }
            mixer
                .mix_frame(&mut out)
                .expect("mix never fails on peer frame size");
            assert!(out.iter().all(|s| s.is_finite()));
            energy += out.iter().map(|s| s * s).sum::<f32>();
        }
        assert!(energy > 1.0, "senders should be audible, energy={energy}");

        let t = mixer.telemetry();
        assert_eq!(t.active_senders, 2);
        assert_eq!(
            t.packets_popped,
            12 + 48,
            "every packet must be played exactly once"
        );
        assert_eq!(t.late_dropped + t.overflow_dropped, 0);
    }

    /// Regression: after a peer restarts its audio engine (any Opus settings change) its
    /// sequence numbers restart at 0; the receiver must resync rather than drop them as late.
    #[test]
    fn mixer_resyncs_when_sender_sequence_restarts() {
        let local = OpusFrameDuration::Ms20.samples();
        let mut mixer = VoiceMixer::new(local, JitterBufferConfig::default(), true);
        let pkts = encode_packets(OpusFrameDuration::Ms20, 20);
        let mut out = vec![0.0_f32; local];

        // Old stream is mid-playout at seq 500..; then the sender restarts at seq 0.
        let mut seqs: Vec<u32> = (500..504).collect();
        seqs.extend(0..16);
        for (i, &seq) in seqs.iter().enumerate() {
            push_all(&mut mixer, 9, seq, &pkts[i..=i]);
            mixer.mix_frame(&mut out).expect("mix");
        }
        for _ in 0..8 {
            mixer.mix_frame(&mut out).expect("mix");
        }
        let t = mixer.telemetry();
        assert_eq!(t.late_dropped, 0);
        // Old stream: 500..=502 played, 503 was still buffered and is discarded by the resync.
        // Restarted stream: all 16 packets play.
        assert_eq!(
            t.packets_popped,
            3 + 16,
            "restarted stream should play in full"
        );
    }
}
