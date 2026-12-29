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

use crate::jitter::{JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop};
use crate::normalizer::{NormalizerConfig, VoiceNormalizer};
use crate::opus_codec::{
    MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES, StereoOpusDecoder, opus_packet_samples,
};
use crate::splice;
use crate::{AudioError, INTERNAL_SAMPLE_RATE_HZ};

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

/// Local per-sender settings remembered across a sender's channel being created and dropped.
#[derive(Debug, Clone, Copy)]
struct SenderOverride {
    gain: f32,
    muted: bool,
    /// Whether automatic level normalization applies (off for bots, whose music is pre-mastered).
    normalize: bool,
}

impl Default for SenderOverride {
    fn default() -> Self {
        Self {
            gain: 1.0,
            muted: false,
            normalize: true,
        }
    }
}

/// Highest per-sender playback gain (10× = +20 dB, i.e. 1000 %) so very quiet peers can be
/// boosted locally; the soft limiter keeps the boosted mix from hard-clipping.
pub const MAX_SENDER_GAIN: f32 = 10.0;

/// A sender's packet duration until its first packet tells (20 ms). The decoder takes any.
const START_PACKET_SAMPLES: usize = 960;

struct SenderChannel {
    generation: u32,
    jitter: JitterBuffer,
    decoder: StereoOpusDecoder,
    gain: f32,
    muted: bool,
    speaking: bool,
    normalize: bool,
    normalizer: VoiceNormalizer,
    /// Duration of this sender's most recent packet in 48 kHz samples per channel. Senders choose
    /// their own Opus frame duration, which need not match the local mix tick.
    packet_samples: usize,
    /// One decoded stereo packet (interleaved L/R, sized for the longest legal Opus packet).
    decode_buf: Vec<f32>,
    /// Decoded interleaved stereo samples not yet mixed; `pending[..pending_frames * 2]` is valid.
    /// Pre-allocated so the mixer thread never reallocates.
    pending: Vec<f32>,
    pending_frames: usize,
    /// Frames of audio to skip because the voice delay is longer than the connection needs. A
    /// packet was already taken early to make up for them.
    surplus_frames: usize,
    /// The most recent packet was near silence, so filler added now is not heard.
    quiet: bool,
}

impl SenderChannel {
    /// Move one item from the jitter buffer into `pending`. Returns false if there is nothing to
    /// play.
    fn pull(&mut self, now_ms: f64) -> bool {
        match self.jitter.pop(now_ms) {
            JitterPop::Packet(pkt) => {
                let is_dtx = pkt.flags.contains(VoiceFlags::DTX);
                let is_eos = pkt.flags.contains(VoiceFlags::END_OF_STREAM);
                if pkt.payload.is_empty() {
                    self.append_silence(self.packet_samples);
                    self.quiet = true;
                } else {
                    // A corrupt packet from one sender is concealed; it must never
                    // abort the mix for everyone else.
                    match self
                        .decoder
                        .decode_packet(&pkt.payload, &mut self.decode_buf)
                    {
                        Ok(n) if n > 0 => {
                            self.append_decoded(n);
                            self.quiet = splice::is_quiet(&self.decode_buf[..n * 2]);
                        }
                        _ => self.append_concealment(),
                    }
                }
                self.speaking = !(is_dtx || (is_eos && !self.jitter.is_active()));
                true
            }
            JitterPop::Fec(next_payload) => {
                let frames = self.packet_samples;
                match self
                    .decoder
                    .decode_fec_samples(&next_payload, &mut self.decode_buf, frames)
                {
                    Ok(n) if n > 0 => {
                        self.append_decoded(n.min(frames));
                        self.quiet = splice::is_quiet(&self.decode_buf[..n.min(frames) * 2]);
                    }
                    _ => self.append_concealment(),
                }
                self.speaking = true;
                true
            }
            JitterPop::Plc => {
                self.append_concealment();
                self.speaking = true;
                true
            }
            JitterPop::Silence => false,
        }
    }

    /// Queue at least `frame_samples` of this sender's audio, if it has any, keeping its delay
    /// near what the connection needs.
    fn fill(&mut self, frame_samples: usize, now_ms: f64) {
        if self.quiet && self.pending_frames < frame_samples && self.jitter.grow_due() {
            self.jitter.adjusted();
            self.append_silence(self.packet_samples);
        }
        // Pull packets until one local mix tick is covered: a 10 ms sender needs two pops
        // per 20 ms tick, a 40 ms sender one pop every other tick.
        while self.pending_frames < frame_samples {
            if !self.pull(now_ms) {
                self.surplus_frames = 0;
                if self.pending_frames > 0 {
                    // Stream ended mid-tick: pad the tail with silence.
                    self.append_silence(frame_samples - self.pending_frames);
                } else {
                    self.speaking = false;
                }
                return;
            }
        }

        // Proactively lengthen decoded audio via WSOLA stretch during continuous speech/music
        // whenever the jitter buffer asks to grow—absorbing jitter or clock drift before underrun.
        if self.jitter.grow_due() {
            let added = splice::stretch(
                &mut self.pending,
                self.pending_frames,
                self.packet_samples.min(splice::MAX_VOICED_CUT),
            );
            if added > 0 {
                self.pending_frames += added;
                self.surplus_frames = 0;
                self.jitter.adjusted();
                return;
            }
        }

        let has_room = (self.pending_frames + self.packet_samples) * 2 <= self.pending.len();
        if self.surplus_frames < splice::MIN_CUT
            && has_room
            && let Some(ms) = self.jitter.shrink_due()
        {
            self.jitter.adjusted();
            let excess = (ms * f64::from(INTERNAL_SAMPLE_RATE_HZ) / 1000.0) as usize;
            self.surplus_frames += excess.min(self.packet_samples);
            self.pull(now_ms);
        }
        if self.surplus_frames >= splice::MIN_CUT {
            let spare = self.pending_frames - frame_samples;
            let cut = splice::cut(
                &mut self.pending[..self.pending_frames * 2],
                self.surplus_frames.min(spare),
            );
            self.pending_frames -= cut;
            self.surplus_frames -= cut;
        }
    }

    /// `frames`, or as many as `pending` still has room for. Queued packets may be longer than
    /// `packet_samples` when a sender switches durations.
    fn fitting(&self, frames: usize) -> usize {
        frames.min(self.pending.len() / 2 - self.pending_frames)
    }

    fn append_decoded(&mut self, frames: usize) {
        let frames = self.fitting(frames);
        let start = self.pending_frames * 2;
        let len = frames * 2;
        self.pending[start..start + len].copy_from_slice(&self.decode_buf[..len]);
        self.pending_frames += frames;
    }

    fn append_silence(&mut self, frames: usize) {
        let frames = self.fitting(frames);
        let start = self.pending_frames * 2;
        let len = frames * 2;
        self.pending[start..start + len].fill(0.0);
        self.pending_frames += frames;
    }

    /// Conceal one missing packet; falls back to silence if the decoder rejects PLC.
    fn append_concealment(&mut self) {
        let frames = self.packet_samples;
        match self
            .decoder
            .decode_plc_samples(&mut self.decode_buf, frames)
        {
            Ok(n) => self.append_decoded(n.min(frames)),
            Err(_) => self.append_silence(frames),
        }
    }
}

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
            std::collections::hash_map::Entry::Vacant(e) => {
                let decoder = StereoOpusDecoder::new(START_PACKET_SAMPLES)?;
                e.insert(SenderChannel {
                    generation: packet.generation,
                    jitter: JitterBuffer::new(self.jitter_config),
                    decoder,
                    gain: override_cfg.gain,
                    muted: override_cfg.muted,
                    speaking: false,
                    normalize: override_cfg.normalize,
                    normalizer: VoiceNormalizer::new(),
                    packet_samples: START_PACKET_SAMPLES,
                    decode_buf: vec![0.0; MAX_OPUS_STEREO_PACKET_SAMPLES],
                    pending: vec![
                        0.0;
                        (self.frame_samples
                            + MAX_OPUS_PACKET_SAMPLES
                            + splice::MAX_STRETCH_PAD)
                            * 2
                    ],
                    pending_frames: 0,
                    surplus_frames: 0,
                    quiet: false,
                })
            }
        };
        if packet.generation != ch.generation {
            if packet.generation.wrapping_sub(ch.generation) > u32::MAX / 2 {
                return Ok(()); // A delayed datagram must never reopen a retired stream.
            }
            ch.decoder = StereoOpusDecoder::new(START_PACKET_SAMPLES)?;
            ch.jitter.reset();
            ch.pending_frames = 0;
            ch.surplus_frames = 0;
            ch.speaking = false;
            ch.normalizer = VoiceNormalizer::new();
            ch.generation = packet.generation;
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
                    generation: 0,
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
                    generation: 0,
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
        assert_eq!(post.fec_recovered, 1);
        assert_eq!(post.plc_frames, 0);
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
                        generation: 0,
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
            mixer.simulated_ms = Some(i as f64 * 20.0);
            mixer
                .push_packet(
                    9,
                    JitterPacket {
                        generation: u32::from(i >= 4),
                        seq,
                        timestamp: 0,
                        flags: VoiceFlags::NONE,
                        payload: pkts[i].clone(),
                    },
                )
                .unwrap();
            if i == 6 {
                push_all(&mut mixer, 9, 504, &pkts[0..1]);
            }
            mixer.mix_frame(&mut out).expect("mix");
        }
        for tick in 20..28 {
            mixer.simulated_ms = Some(f64::from(tick) * 20.0);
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

    #[test]
    fn mixer_normalizes_loud_sender_toward_target() {
        let local = OpusFrameDuration::Ms20.samples();
        let mut mixer = VoiceMixer::new(local, JitterBufferConfig::default(), false);
        mixer.set_normalizer(NormalizerConfig::default());
        // A loud sine (~−13.5 dBFS RMS), delivered in real time for 4 s.
        let pkts = encode_packets(OpusFrameDuration::Ms20, 200);
        let mut out = vec![0.0_f32; local * 2];
        let mut last_rms_db = 0.0;
        for (i, pkt) in pkts.iter().enumerate() {
            push_all(&mut mixer, 3, i as u32, std::slice::from_ref(pkt));
            mixer.mix_frame_stereo(&mut out).expect("mix");
            assert!(out.iter().all(|s| s.is_finite()));
            let ms = out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32;
            last_rms_db = 10.0 * ms.max(1e-12).log10();
        }
        let gain = mixer.sender_normalization_db(3).expect("sender mixed");
        assert!(
            gain < -4.0,
            "loud sender should be turned down, gain={gain} dB"
        );
        assert!(
            (last_rms_db - -20.0).abs() < 1.5,
            "output should settle near the −20 dBFS target, got {last_rms_db}"
        );

        // Opting this sender out (as is done for bots) returns it to unity gain.
        mixer.set_sender_normalization(3, false);
        push_all(&mut mixer, 3, 200, &pkts[..1]);
        mixer.mix_frame_stereo(&mut out).expect("mix");
        assert_eq!(mixer.sender_normalization_db(3), Some(0.0));
        mixer.set_sender_normalization(3, true);

        // Switching normalization off returns the sender to unity gain.
        mixer.set_normalizer(NormalizerConfig::disabled());
        push_all(&mut mixer, 3, 201, &pkts[1..2]);
        mixer.mix_frame_stereo(&mut out).expect("mix");
        assert_eq!(mixer.sender_normalization_db(3), Some(0.0));
    }

    #[test]
    fn mixer_preserves_stereo_separation_and_centers_mono() {
        use crate::opus_codec::{OpusMusicConfig, StereoOpusEncoder};
        use std::f32::consts::TAU;

        let local = OpusFrameDuration::Ms20.samples();
        let mut mixer = VoiceMixer::new(local, JitterBufferConfig::default(), true);
        let mut st_enc = StereoOpusEncoder::new(OpusMusicConfig::default()).expect("stereo enc");
        let mut opus = vec![0u8; 1500];

        // Sender 1: left-only 440 Hz tone (stereo music bot).
        let mut st_pkts = Vec::new();
        for frame_idx in 0..10usize {
            let mut pcm = Vec::with_capacity(local * 2);
            for i in 0..local {
                let t = (frame_idx * local + i) as f32 / 48_000.0;
                pcm.push(0.45 * (TAU * 440.0 * t).sin());
                pcm.push(0.0);
            }
            let len = st_enc.encode_frame(&pcm, &mut opus).expect("encode stereo");
            st_pkts.push(bytes::Bytes::copy_from_slice(&opus[..len]));
        }

        // Mix stereo sender alone first to assert strong L/R separation.
        push_all(&mut mixer, 1, 0, &st_pkts);
        let mut out_stereo = vec![0.0_f32; local * 2];
        let mut left_e = 0.0_f32;
        let mut right_e = 0.0_f32;
        for tick in 0..10 {
            mixer.mix_frame_stereo(&mut out_stereo).expect("mix stereo");
            if tick >= 3 {
                for lr in out_stereo.as_chunks::<2>().0 {
                    left_e += lr[0] * lr[0];
                    right_e += lr[1] * lr[1];
                }
            }
        }
        assert!(
            left_e > 50.0 && left_e > right_e * 80.0,
            "expected clean L/R separation, left={left_e}, right={right_e}"
        );

        // Now push a mono voice sender and verify L == R.
        let mono_pkts = encode_packets(OpusFrameDuration::Ms20, 6);
        mixer.clear();
        push_all(&mut mixer, 2, 0, &mono_pkts);
        for _ in 0..6 {
            mixer.mix_frame_stereo(&mut out_stereo).expect("mix mono");
            for lr in out_stereo.as_chunks::<2>().0 {
                assert!(
                    (lr[0] - lr[1]).abs() < 1e-5,
                    "mono sender must remain centered in stereo mix"
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "mixer_network_tests.rs"]
mod network_tests;
