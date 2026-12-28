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
use mumina_protocol::{SessionId, VoiceFlags};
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

struct PeerTrack {
    jitter: JitterBuffer,
    normalizer: VoiceNormalizer,
    gain: f32,
    muted: bool,
    active: bool,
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
        let track = self.peers.entry(sender_id).or_insert_with(|| PeerTrack {
            jitter: JitterBuffer::new(self.config),
            normalizer: VoiceNormalizer::new(),
            gain: 1.0,
            muted: false,
            active: false,
        });
        track.gain = gain.clamp(0.0, 2.0);
    }

    pub fn set_peer_muted(&mut self, sender_id: u16, muted: bool) {
        let track = self.peers.entry(sender_id).or_insert_with(|| PeerTrack {
            jitter: JitterBuffer::new(self.config),
            normalizer: VoiceNormalizer::new(),
            gain: 1.0,
            muted: false,
            active: false,
        });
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
        let track = self.peers.entry(sender_id).or_insert_with(|| PeerTrack {
            jitter: JitterBuffer::new(self.config),
            normalizer: VoiceNormalizer::new(),
            gain: 1.0,
            muted: false,
            active: false,
        });
        track.jitter.push(JitterPacket {
            generation,
            seq,
            timestamp,
            flags: VoiceFlags::from_bits(flags),
            payload: Bytes::copy_from_slice(opus),
        });
    }

    /// Pop one 20 ms tick from every active peer's jitter buffer as JSON array for Opus decoding.
    #[must_use]
    pub fn pop_tick_json(&mut self) -> String {
        let mut out = Vec::new();
        for (&sender_id, track) in &mut self.peers {
            match track.jitter.pop() {
                JitterPop::Packet(pkt) => {
                    track.active = true;
                    if !track.muted {
                        out.push(PoppedPacket {
                            sender_id,
                            kind: "packet",
                            opus_b64: BASE64.encode(&pkt.payload),
                        });
                    }
                }
                JitterPop::Plc => {
                    track.active = true;
                    if !track.muted {
                        out.push(PoppedPacket {
                            sender_id,
                            kind: "plc",
                            opus_b64: String::new(),
                        });
                    }
                }
                JitterPop::Silence => {
                    track.active = false;
                }
            }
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
}
