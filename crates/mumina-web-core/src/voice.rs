//! Browser-side voice DSP reusing Mumina's pure-Rust `BypassDenoiser`, `VadGate`,
//! `JitterBuffer`, and `VoiceNormalizer`.

use std::collections::HashMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use bytes::Bytes;
use mumina_audio::{
    BypassDenoiser, DPDFNET_HOP_SAMPLES, Denoiser, JitterBuffer, JitterBufferConfig, JitterPacket,
    JitterPop, NormalizerConfig, VadGate, VoiceNormalizer,
};
use mumina_protocol::{SessionId, VoiceFlags, decode_red_payload};
use wasm_bindgen::prelude::*;

/// Capture-side DSP for the Web PWA: explicit `BypassDenoiser` + hysteresis `VadGate`.
#[wasm_bindgen]
pub struct WebCaptureDsp {
    denoiser: BypassDenoiser,
    vad: VadGate,
    mic_gain: f32,
    was_speaking: bool,
    last_rms_db: f32,
}

#[wasm_bindgen]
impl WebCaptureDsp {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(open_db: f32, close_db: f32, hold_ms: u32) -> Self {
        Self {
            denoiser: BypassDenoiser,
            vad: VadGate::new_with_release(open_db, close_db, hold_ms, 40, 20),
            mic_gain: 1.0,
            was_speaking: false,
            last_rms_db: -100.0,
        }
    }

    pub fn reconfigure_vad(&mut self, open_db: f32, close_db: f32, hold_ms: u32) {
        self.vad
            .reconfigure_with_release(open_db, close_db, hold_ms, 40, 20);
    }

    pub fn set_mic_gain(&mut self, gain: f32) {
        self.mic_gain = gain.clamp(0.0, 4.0);
    }

    /// Surfaces the honest denoiser state (`"bypassed"` — browser hardware NS is OS-managed).
    #[must_use]
    pub fn denoiser_status(&self) -> String {
        match self.denoiser.status() {
            mumina_audio::DenoiserStatus::Bypassed => "bypassed".to_string(),
            _ => "other".to_string(),
        }
    }

    #[must_use]
    pub fn last_rms_db(&self) -> f32 {
        self.last_rms_db
    }

    /// Process a 20 ms (960-sample) 48 kHz mono PCM frame.
    /// Returns a bitmask:
    /// - bit 0 (`1`): transmit voice frame
    /// - bit 1 (`2`): end-of-stream marker (`VoiceFlags::END_OF_STREAM`)
    pub fn process_frame(&mut self, pcm: &mut [f32], ptt_active: bool, use_ptt: bool) -> u8 {
        if (self.mic_gain - 1.0).abs() > f32::EPSILON {
            for s in pcm.iter_mut() {
                *s = (*s * self.mic_gain).clamp(-1.0, 1.0);
            }
        }
        // Run BypassDenoiser on 10 ms hops (honest contract validation).
        for hop in pcm.as_chunks_mut::<DPDFNET_HOP_SAMPLES>().0 {
            let _ = self.denoiser.process_frame(hop);
        }

        let (vad_open, rms_db, release_gain) = self.vad.process_frame_with_gain(pcm);
        self.last_rms_db = rms_db;

        let active = if use_ptt { ptt_active } else { vad_open };
        if active {
            if !use_ptt && release_gain < 1.0 {
                for s in pcm.iter_mut() {
                    *s *= release_gain;
                }
            }
            self.was_speaking = true;
            1
        } else if self.was_speaking {
            self.was_speaking = false;
            1 | 2 // send final EOS frame
        } else {
            0
        }
    }
}

/// Mean square below which a frame counts as silence (−50 dBFS).
const QUIET_POWER: f32 = 1e-5;

/// Samples in one playback tick (20 ms).
const TICK_SAMPLES: usize = 960;

/// Duration of an Opus packet in 48 kHz samples, read from its header (RFC 6716, section 3.1).
fn opus_packet_samples(packet: &[u8]) -> Option<usize> {
    let toc = *packet.first()?;
    let config = usize::from(toc >> 3);
    let frame = match config {
        0..12 => [480, 960, 1920, 2880][config & 3],
        12..16 => [480, 960][config & 1],
        _ => [120, 240, 480, 960][config & 3],
    };
    let frames = match toc & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => usize::from(packet.get(1)? & 0x3F),
    };
    // No legal packet is longer than 120 ms.
    (480..=5760)
        .contains(&(frame * frames))
        .then_some(frame * frames)
}

struct PeerTrack {
    jitter: JitterBuffer,
    normalizer: VoiceNormalizer,
    gain: f32,
    muted: bool,
    active: bool,
    /// The last decoded frame was near silence.
    quiet: bool,
    /// Samples handed out for decoding beyond the ticks played so far.
    ahead: usize,
    reported_lost: u64,
    reported_total: u64,
    reported_late: u64,
}

impl PeerTrack {
    fn new(config: JitterBufferConfig) -> Self {
        Self {
            jitter: JitterBuffer::new(config),
            normalizer: VoiceNormalizer::new(),
            gain: 1.0,
            muted: false,
            active: false,
            quiet: false,
            ahead: 0,
            reported_lost: 0,
            reported_total: 0,
            reported_late: 0,
        }
    }
}

/// The jitter buffers' clock, in milliseconds.
#[cfg(target_arch = "wasm32")]
fn now_ms() -> f64 {
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = performance, js_name = now)]
        fn performance_now() -> f64;
    }
    performance_now()
}

#[cfg(not(target_arch = "wasm32"))]
fn now_ms() -> f64 {
    static START: std::sync::LazyLock<std::time::Instant> =
        std::sync::LazyLock::new(std::time::Instant::now);
    START.elapsed().as_secs_f64() * 1000.0
}

#[derive(serde::Serialize)]
struct PoppedPacket {
    sender_id: SessionId,
    kind: &'static str,
    opus_b64: String,
}

/// Multi-speaker jitter buffer, normalizer, and soft-limiting mixer for the Web PWA.
#[wasm_bindgen]
pub struct WebJitterMixer {
    config: JitterBufferConfig,
    norm_cfg: NormalizerConfig,
    peers: HashMap<SessionId, PeerTrack>,
    output_gain: f32,
}

#[wasm_bindgen]
impl WebJitterMixer {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            config: JitterBufferConfig::default(),
            norm_cfg: NormalizerConfig::default(),
            peers: HashMap::new(),
            output_gain: 1.0,
        }
    }

    pub fn set_output_gain(&mut self, gain: f32) {
        self.output_gain = gain.clamp(0.0, 2.0);
    }

    pub fn set_peer_gain(&mut self, sender_id: u16, gain: f32) {
        let track = self
            .peers
            .entry(sender_id)
            .or_insert_with(|| PeerTrack::new(self.config));
        track.gain = gain.clamp(0.0, 2.0);
    }

    pub fn set_peer_muted(&mut self, sender_id: u16, muted: bool) {
        let track = self
            .peers
            .entry(sender_id)
            .or_insert_with(|| PeerTrack::new(self.config));
        track.muted = muted;
    }

    pub fn remove_peer(&mut self, sender_id: u16) {
        self.peers.remove(&sender_id);
    }

    pub fn push_packet(
        &mut self,
        sender_id: u16,
        generation: u32,
        seq: u32,
        timestamp: u32,
        flags: u8,
        opus: &[u8],
    ) {
        let raw_flags = VoiceFlags::from_bits(flags);
        let Ok((primary_payload, red_entries)) =
            decode_red_payload(raw_flags, Bytes::copy_from_slice(opus))
        else {
            return;
        };
        let track = self
            .peers
            .entry(sender_id)
            .or_insert_with(|| PeerTrack::new(self.config));
        if let Some(samples) = opus_packet_samples(&primary_payload) {
            track
                .jitter
                .set_frame_ms(u16::try_from(samples / 48).unwrap_or(u16::MAX));
        }
        let packet_samples = usize::from(track.jitter.frame_ms()) * 48;
        let packet = JitterPacket {
            generation,
            seq,
            timestamp,
            flags: raw_flags.without(VoiceFlags::HAS_RED),
            payload: primary_payload,
        };
        track.jitter.push(packet, now_ms());
        for entry in red_entries {
            let offset = u32::from(entry.seq_offset);
            track.jitter.push_redundant(JitterPacket {
                generation,
                seq: seq.wrapping_sub(offset),
                timestamp: timestamp.wrapping_sub(offset.saturating_mul(packet_samples as u32)),
                flags: entry.flags,
                payload: entry.payload,
            });
        }
    }

    /// Pop one 20 ms tick from every active peer's jitter buffer as JSON array for Opus decoding.
    #[must_use]
    pub fn pop_tick_json(&mut self) -> String {
        let mut out = Vec::new();
        let now = now_ms();
        for (&sender_id, track) in &mut self.peers {
            // Packets are decoded in JavaScript, so the delay is adjusted by whole packets and
            // only while it cannot be heard.
            let inaudible = track.quiet || track.muted;
            let packet_ms = f64::from(track.jitter.frame_ms());
            if inaudible && track.jitter.shrink_due().is_some_and(|ms| ms >= packet_ms) {
                track.jitter.adjusted();
                let _ = track.jitter.pop(now);
            } else if inaudible && track.jitter.grow_due() {
                track.jitter.adjusted();
                continue;
            }
            // A 10 ms sender needs two packets per tick, a 40 ms sender one every other tick.
            while track.ahead < TICK_SAMPLES {
                let (kind, opus_b64) = match track.jitter.pop(now) {
                    JitterPop::Packet(pkt) => ("packet", BASE64.encode(&pkt.payload)),
                    JitterPop::Fec(_) | JitterPop::Plc => ("plc", String::new()),
                    JitterPop::Silence => break,
                };
                track.ahead += usize::from(track.jitter.frame_ms()) * 48;
                if !track.muted {
                    out.push(PoppedPacket {
                        sender_id,
                        kind,
                        opus_b64,
                    });
                }
            }
            track.active = track.ahead > 0;
            track.ahead = track.ahead.saturating_sub(TICK_SAMPLES);
        }
        serde_json::to_string(&out).unwrap_or_else(|_| "[]".to_string())
    }

    /// Normalize, apply per-peer gain, sum all decoded speaker PCM frames, and soft-limit to `[-1, 1]`.
    #[must_use]
    pub fn mix_decoded_frames(
        &mut self,
        sender_ids: &[u16],
        flat_pcm: &[f32],
        frame_samples: usize,
    ) -> Vec<f32> {
        let mut mix = vec![0.0_f32; frame_samples];
        for (idx, &sid) in sender_ids.iter().enumerate() {
            let start = idx * frame_samples;
            let end = start + frame_samples;
            if end > flat_pcm.len() {
                break;
            }
            let Some(track) = self.peers.get_mut(&sid) else {
                continue;
            };
            if track.muted {
                continue;
            }
            let mut buf = flat_pcm[start..end].to_vec();
            let power = buf.iter().map(|s| s * s).sum::<f32>() / frame_samples.max(1) as f32;
            track.quiet = power <= QUIET_POWER;
            let frame_secs = frame_samples as f32 / 48_000.0;
            track
                .normalizer
                .process(&self.norm_cfg, &mut buf, frame_secs, true);
            let g = track.gain;
            for (m, s) in mix.iter_mut().zip(buf.iter()) {
                *m += *s * g;
            }
        }
        let out_g = self.output_gain;
        for s in &mut mix {
            *s = (*s * out_g).tanh();
        }
        mix
    }

    #[must_use]
    pub fn speaking_senders(&self) -> Vec<u16> {
        self.peers
            .iter()
            .filter_map(|(&id, t)| t.active.then_some(id))
            .collect()
    }

    /// Snapshot `[loss_pct_x10, late_per_min]` across active peers since the previous call,
    /// matching native `ClientController` `VoiceQualityReport` metrics.
    #[must_use]
    pub fn take_quality_report(&mut self, elapsed_secs: f32) -> Vec<u16> {
        let mut d_lost = 0_u64;
        let mut d_total = 0_u64;
        let mut d_late = 0_u64;
        for track in self.peers.values_mut() {
            let st = track.jitter.stats();
            let cur_lost = st
                .plc_frames
                .saturating_sub(st.waited_frames)
                .saturating_add(st.fec_recovered)
                .saturating_add(st.red_recovered)
                .saturating_add(st.late_dropped)
                .saturating_add(st.overflow_dropped);
            let cur_total = st
                .packets_popped
                .saturating_sub(st.red_recovered)
                .saturating_add(cur_lost);
            d_lost = d_lost.saturating_add(cur_lost.saturating_sub(track.reported_lost));
            d_total = d_total.saturating_add(cur_total.saturating_sub(track.reported_total));
            d_late = d_late.saturating_add(st.late_dropped.saturating_sub(track.reported_late));
            track.reported_lost = cur_lost;
            track.reported_total = cur_total;
            track.reported_late = st.late_dropped;
        }
        let loss_pct_x10 = if d_total > 0 {
            ((d_lost as f32 / d_total as f32) * 1000.0)
                .round()
                .clamp(0.0, 1000.0) as u16
        } else {
            0
        };
        let late_per_min = if elapsed_secs > 0.0 {
            ((d_late as f32 / elapsed_secs) * 60.0)
                .round()
                .clamp(0.0, 6000.0) as u16
        } else {
            0
        };
        vec![loss_pct_x10, late_per_min]
    }
}

impl Default for WebJitterMixer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_dsp_vad_and_eos() {
        let mut dsp = WebCaptureDsp::new(-30.0, -40.0, 0);
        assert_eq!(dsp.denoiser_status(), "bypassed");
        let mut silent = vec![0.0_f32; 960];
        let mut loud = vec![0.3_f32; 960];
        assert_eq!(dsp.process_frame(&mut silent, false, false), 0);
        assert_eq!(dsp.process_frame(&mut loud, false, false), 1);
        // 40 ms release ramp (2 × 20 ms frames) before EOS.
        assert_eq!(dsp.process_frame(&mut silent, false, false), 1);
        assert_eq!(dsp.process_frame(&mut silent, false, false), 1);
        assert_eq!(dsp.process_frame(&mut silent, false, false), 3); // EOS
        assert_eq!(dsp.process_frame(&mut silent, false, false), 0);
    }

    #[test]
    fn packet_duration_is_read_from_the_opus_header() {
        // (config << 3 | frame count code), and the count byte for code 3.
        for (packet, samples) in [
            (&[31 << 3][..], Some(960)),
            (&[30 << 3], Some(480)),
            (&[(31 << 3) | 1], Some(1920)),
            (&[1 << 3], Some(960)),
            (&[2 << 3], Some(1920)),
            (&[14 << 3], Some(480)),
            (&[(31 << 3) | 3, 3], Some(2880)),
            (&[(31 << 3) | 3], None),
            (&[], None),
        ] {
            assert_eq!(opus_packet_samples(packet), samples, "{packet:?}");
        }
    }

    #[test]
    fn every_tick_plays_20_ms_whatever_the_packet_duration() {
        for (toc, per_ten_ticks) in [(30_u8 << 3, 20), (31 << 3, 10), ((31 << 3) | 1, 5)] {
            let mut mixer = WebJitterMixer::new();
            for seq in 0..if per_ten_ticks == 5 { 4 } else { 8 } {
                mixer.push_packet(7, 1, seq, 0, 0, &[toc, 0]);
            }
            let queued = if per_ten_ticks == 5 { 4 } else { 8 };
            let ticks = queued * 10 / per_ten_ticks;
            let mut played = 0;
            for _ in 0..ticks {
                played += mixer.pop_tick_json().matches("\"packet\"").count();
                assert_eq!(mixer.speaking_senders(), vec![7]);
            }
            assert_eq!(played, queued as usize, "toc {toc}");
        }
    }

    #[test]
    fn jitter_mixer_reorders_and_soft_limits() {
        let mut mixer = WebJitterMixer::new();
        mixer.push_packet(7, 1, 0, 0, 0, b"a");
        mixer.push_packet(7, 1, 1, 960, 0, b"b");
        mixer.push_packet(7, 1, 2, 1920, 0, b"c");
        let popped = mixer.pop_tick_json();
        assert!(popped.contains("\"sender_id\":7"), "{popped}");
        let mixed = mixer.mix_decoded_frames(&[7], &vec![0.9_f32; 960], 960);
        assert!(
            mixed
                .iter()
                .all(|s| s.is_finite() && (-1.0..=1.0).contains(s))
        );
    }

    #[test]
    fn quality_report_tracks_windowed_loss_and_resets_deltas() {
        let mut mixer = WebJitterMixer::new();
        assert_eq!(mixer.take_quality_report(2.0), vec![0, 0]);

        // Deliver seq 0, skip seq 1, deliver seq 2..=9 (1 lost out of 10 = 10.0% -> 100).
        let toc = 31_u8 << 3;
        mixer.push_packet(7, 1, 0, 0, 0, &[toc, 1]);
        for seq in 2..10_u32 {
            mixer.push_packet(7, 1, seq, seq * 960, 0, &[toc, 1]);
        }
        for _ in 0..10 {
            let _ = mixer.pop_tick_json();
        }
        let report = mixer.take_quality_report(2.0);
        assert_eq!(report[0], 100, "expected 10.0% loss (100), got {report:?}");
        // Next window with no new traffic reports zero again.
        assert_eq!(mixer.take_quality_report(2.0), vec![0, 0]);
    }
}
