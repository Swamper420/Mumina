//! Plays finished PCM into a stereo stream on a mixer thread.
use std::sync::Arc;

/// Simultaneous sounds; the one that has played longest is replaced when all are busy.
const VOICES: usize = 12;

/// Something the cue mixer can play: 48 kHz PCM and how loud. Whoever queues it decoded it, so
/// the mixing thread never decodes, locks or looks anything up.
#[derive(Debug, Clone)]
pub struct CueSound {
    pub pcm: Arc<[f32]>,
    /// Interleaved `[L, R, ...]`; otherwise mono, played centred.
    pub stereo: bool,
    pub gain: f32,
}

impl CueSound {
    #[must_use]
    pub fn mono(pcm: Arc<[f32]>) -> Self {
        Self {
            pcm,
            stereo: false,
            gain: 1.0,
        }
    }

    #[must_use]
    pub fn stereo(pcm: Arc<[f32]>, gain: f32) -> Self {
        Self {
            pcm,
            stereo: true,
            gain,
        }
    }
}

#[derive(Debug)]
struct Voice {
    sound: CueSound,
    pos: usize,
}

/// Polyphonic, allocation-free cue mixer running on a playback thread.
///
/// A voice holds its own reference to the audio, so replacing a sound never cuts off or changes
/// one that is playing. The last reference is dropped on this thread or on the one that replaced
/// the sound, never in a `cpal` callback: that only ever sees the ring buffer.
#[derive(Debug, Default)]
pub struct CueMixer {
    voices: [Option<Voice>; VOICES],
}

impl CueMixer {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue a sound for immediate playback.
    pub fn play(&mut self, sound: CueSound) {
        if sound.pcm.is_empty() {
            return;
        }
        let voice = Voice { sound, pos: 0 };
        let slot = self
            .voices
            .iter_mut()
            .max_by_key(|s| s.as_ref().map_or(usize::MAX, |v| v.pos));
        if let Some(slot) = slot {
            *slot = Some(voice);
        }
    }

    /// Returns `true` if any sound is currently playing.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.voices.iter().any(Option::is_some)
    }

    /// Mix all active sounds into an interleaved 48 kHz stereo buffer (`[L, R, L, R, ...]`).
    pub fn mix_into_stereo(&mut self, out: &mut [f32], gain: f32) {
        let base = gain.clamp(0.0, 2.0);
        let out = out.as_chunks_mut::<2>().0;
        for slot in &mut self.voices {
            let Some(Voice { sound, pos }) = slot else {
                continue;
            };
            let gain = base * sound.gain;
            let rest = &sound.pcm[*pos..];
            let add = |frame: &mut [f32; 2], l: f32, r: f32| {
                frame[0] = (frame[0] + l * gain).clamp(-1.0, 1.0);
                frame[1] = (frame[1] + r * gain).clamp(-1.0, 1.0);
            };
            if sound.stereo {
                for (frame, s) in out.iter_mut().zip(rest.as_chunks::<2>().0) {
                    add(frame, s[0], s[1]);
                }
                *pos += out.len() * 2;
            } else {
                for (frame, &s) in out.iter_mut().zip(rest) {
                    add(frame, s, s);
                }
                *pos += out.len();
            }
            if *pos >= sound.pcm.len() {
                *slot = None;
            }
        }
    }
}
