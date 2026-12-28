//! Echo cancellation: takes out of the microphone what this computer's own speakers play.
//!
//! The work is done by WebRTC's AEC3 (the `sonora` port), which finds the delay between speakers
//! and microphone by itself. It works on 10 ms frames and delays the microphone by about 9 ms.

use std::time::Instant;

use sonora::config::EchoCanceller as EchoSettings;
use sonora::{AudioProcessing, Config, StreamConfig};

use crate::INTERNAL_SAMPLE_RATE_HZ;
use crate::echo_reference;

/// 10 ms at 48 kHz.
const ECHO_FRAME_SAMPLES: usize = INTERNAL_SAMPLE_RATE_HZ as usize / 100;
pub type EchoFrame = [f32; ECHO_FRAME_SAMPLES];

/// The canceller itself, given both sides explicitly.
pub struct EchoCanceller {
    apm: AudioProcessing,
    scratch: EchoFrame,
}

impl Default for EchoCanceller {
    fn default() -> Self {
        Self::new()
    }
}

impl EchoCanceller {
    #[must_use]
    pub fn new() -> Self {
        let mono = StreamConfig::new(INTERNAL_SAMPLE_RATE_HZ, 1);
        Self {
            apm: AudioProcessing::builder()
                .config(Config {
                    echo_canceller: Some(EchoSettings::default()),
                    ..Config::default()
                })
                .capture_config(mono)
                .render_config(mono)
                .build(),
            scratch: [0.0; ECHO_FRAME_SAMPLES],
        }
    }

    /// Tell what the speakers play. Call it before the microphone frame that could contain it.
    pub fn played(&mut self, frame: &EchoFrame) {
        let result = self
            .apm
            .process_render_f32(&[frame], &mut [&mut self.scratch]);
        debug_assert!(result.is_ok(), "{result:?}");
    }

    /// Remove the echo from one microphone frame in place.
    pub fn clean(&mut self, frame: &mut EchoFrame) {
        // Only a wrong frame size or format could fail, and both are fixed.
        let result = self
            .apm
            .process_capture_f32(&[frame], &mut [&mut self.scratch]);
        debug_assert!(result.is_ok(), "{result:?}");
        if result.is_ok() {
            *frame = self.scratch;
        }
    }
}

/// The canceller of the capture thread, which listens to every output stream of this process.
pub(crate) struct LiveEchoCanceller {
    canceller: EchoCanceller,
    played: Vec<f32>,
    /// Microphone samples waiting for a whole frame.
    waiting: Vec<f32>,
}

impl LiveEchoCanceller {
    pub fn new() -> Self {
        echo_reference::restart();
        Self {
            canceller: EchoCanceller::new(),
            played: Vec::with_capacity(ECHO_FRAME_SAMPLES * 8),
            waiting: Vec::with_capacity(ECHO_FRAME_SAMPLES * 8),
        }
    }

    /// Take microphone samples from `mic` and append the cleaned ones to `out`.
    pub fn process(&mut self, mic: &mut Vec<f32>, out: &mut Vec<f32>) {
        self.waiting.append(mic);
        let frames = self.waiting.as_chunks_mut::<ECHO_FRAME_SAMPLES>().0;
        let whole = frames.len() * ECHO_FRAME_SAMPLES;
        for frame in frames {
            if !echo_reference::read(Instant::now(), &mut self.played) {
                // Nothing plays. Silence keeps the canceller's two clocks together.
                self.played.clear();
                self.played.resize(ECHO_FRAME_SAMPLES, 0.0);
            }
            let played = self.played.as_chunks::<ECHO_FRAME_SAMPLES>().0;
            for frame in played {
                self.canceller.played(frame);
            }
            let used = played.len() * ECHO_FRAME_SAMPLES;
            self.played.drain(..used);
            self.canceller.clean(frame);
        }
        out.extend_from_slice(&self.waiting[..whole]);
        self.waiting.drain(..whole);
    }

    /// The microphone samples not cleaned yet, for when cancellation is switched off.
    pub fn into_rest(self) -> Vec<f32> {
        self.waiting
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = INTERNAL_SAMPLE_RATE_HZ as usize;

    struct Noise(u32);

    impl Noise {
        /// Between -1 and 1.
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
        }
    }

    /// Something like speech: syllables of harmonics under moving formants, with short pauses.
    fn speech(seconds: usize, pitch_hz: f32, seed: u32) -> Vec<f32> {
        let mut rng = Noise(seed);
        let mut out = Vec::with_capacity(seconds * SECOND);
        while out.len() < seconds * SECOND {
            let len = ((0.24 + 0.12 * rng.next()) * SECOND as f32) as usize;
            let pitch = pitch_hz * (1.0 + 0.2 * rng.next());
            let formants = [
                500.0 + 300.0 * rng.next(),
                1500.0 + 600.0 * rng.next(),
                2600.0 + 400.0 * rng.next(),
            ];
            let gains: Vec<f32> = (1..30)
                .map(|h| {
                    let peak = |c: f32| 1.0 / (1.0 + ((h as f32 * pitch - c) / 120.0).powi(2));
                    formants.iter().map(|&c| peak(c)).sum()
                })
                .collect();
            for i in 0..len {
                let t = i as f32 / SECOND as f32;
                let tone: f32 = gains
                    .iter()
                    .enumerate()
                    .map(|(h, g)| g * (std::f32::consts::TAU * (h + 1) as f32 * pitch * t).sin())
                    .sum();
                let swell = (std::f32::consts::PI * i as f32 / len as f32).sin();
                out.push(0.12 * tone * swell);
            }
            let pause = ((0.11 + 0.08 * rng.next()) * SECOND as f32) as usize;
            out.resize(out.len() + pause, 0.0);
        }
        out.truncate(seconds * SECOND);
        out
    }

    /// `played` as a microphone hears it: late, with room reflections and speaker distortion.
    fn echo_of(played: &[f32], delay_ms: usize) -> Vec<f32> {
        let mut rng = Noise(77);
        let mut out = vec![0.0; played.len()];
        for k in 0..40 {
            let gain = 0.5 * rng.next() * (-(k as f32) / 12.0).exp();
            let delay = delay_ms * SECOND / 1000 + k * 37;
            for (o, &p) in out[delay..].iter_mut().zip(played) {
                *o += gain * p;
            }
        }
        out.iter_mut().for_each(|s| *s = (*s * 1.5).tanh() / 1.5);
        out
    }

    fn cancel(played: &[f32], mic: &[f32]) -> Vec<f32> {
        let mut canceller = EchoCanceller::new();
        let mut out = mic.to_vec();
        let frames = out.as_chunks_mut::<ECHO_FRAME_SAMPLES>().0;
        for (played, mic) in played.as_chunks().0.iter().zip(frames) {
            canceller.played(played);
            canceller.clean(mic);
        }
        assert!(out.iter().all(|s| s.is_finite()));
        out
    }

    fn settled_db(pcm: &[f32]) -> f32 {
        crate::compute_rms_db(&pcm[4 * SECOND..])
    }

    #[test]
    fn echo_disappears_at_any_delay() {
        let played = speech(6, 120.0, 5);
        for delay_ms in [10, 90, 300] {
            let mic = echo_of(&played, delay_ms);
            let reduction = settled_db(&mic) - settled_db(&cancel(&played, &mic));
            assert!(reduction > 30.0, "{delay_ms} ms: only {reduction:.0} dB");
        }
    }

    #[test]
    fn your_own_voice_stays() {
        let played = speech(6, 120.0, 5);
        let voice = speech(6, 210.0, 9);
        // About 10 dB below the voice, as from the speakers of a laptop. An echo as loud as the
        // voice costs up to 7 dB in the first seconds, while the canceller learns the room.
        let echo = echo_of(&played, 90);
        let both: Vec<f32> = voice.iter().zip(&echo).map(|(v, e)| v + 0.3 * e).collect();
        let silence = vec![0.0; voice.len()];
        for (case, played, mic, most_lost_db) in [
            ("nobody else talks", &silence, &voice, 2.0),
            ("headphones", &played, &voice, 2.0),
            ("both talk over speakers", &played, &both, 4.0),
        ] {
            let lost = settled_db(&voice) - settled_db(&cancel(played, mic));
            assert!(lost.abs() < most_lost_db, "{case}: {lost:.1} dB");
        }
    }
}
