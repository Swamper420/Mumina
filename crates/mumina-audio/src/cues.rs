//! Synthesized UI sound cues (voice join/leave, peer join/leave, mute/deafen).
//!
//! All cues are pre-rendered once into tiny 48 kHz mono PCM buffers on the dedicated playback
//! thread (zero binary assets, zero heap allocations in the `cpal` real-time callback).

use std::f32::consts::TAU;

use crate::INTERNAL_SAMPLE_RATE_HZ;

/// Discrete UI audio feedback cues controlled by `ClientSettings::sound_cues`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum SoundCue {
    /// Local user joined a voice channel (or switched channels).
    JoinChannel = 0,
    /// Local user left voice for the lobby.
    LeaveChannel = 1,
    /// Another user entered our current voice channel.
    PeerJoined = 2,
    /// Another user left our current voice channel.
    PeerLeft = 3,
    /// Local microphone muted.
    Mute = 4,
    /// Local microphone unmuted.
    Unmute = 5,
    /// Local audio deafened.
    Deafen = 6,
    /// Local audio undeafened.
    Undeafen = 7,
    /// Draw & Guess drawing opens.
    DrawStart = 8,
    /// Ten seconds remain in a drawing turn.
    DrawTimeLow = 9,
    /// The word and points are revealed.
    DrawEnd = 10,
}

impl SoundCue {
    const COUNT: usize = 11;

    const ALL: [Self; Self::COUNT] = [
        Self::JoinChannel,
        Self::LeaveChannel,
        Self::PeerJoined,
        Self::PeerLeft,
        Self::Mute,
        Self::Unmute,
        Self::Deafen,
        Self::Undeafen,
        Self::DrawStart,
        Self::DrawTimeLow,
        Self::DrawEnd,
    ];
}

struct ToneNote {
    start_ms: f32,
    duration_ms: f32,
    freq_start_hz: f32,
    freq_end_hz: f32,
    gain: f32,
    harmonic2: f32,
}

fn notes_for(cue: SoundCue) -> &'static [ToneNote] {
    match cue {
        // Warm ascending fifth/fourth (E5 -> A5)
        SoundCue::JoinChannel => &[
            ToneNote {
                start_ms: 0.0,
                duration_ms: 95.0,
                freq_start_hz: 659.25,
                freq_end_hz: 659.25,
                gain: 0.16,
                harmonic2: 0.12,
            },
            ToneNote {
                start_ms: 65.0,
                duration_ms: 135.0,
                freq_start_hz: 880.0,
                freq_end_hz: 880.0,
                gain: 0.17,
                harmonic2: 0.10,
            },
        ],
        // Warm descending (A5 -> E5)
        SoundCue::LeaveChannel => &[
            ToneNote {
                start_ms: 0.0,
                duration_ms: 90.0,
                freq_start_hz: 880.0,
                freq_end_hz: 880.0,
                gain: 0.15,
                harmonic2: 0.10,
            },
            ToneNote {
                start_ms: 65.0,
                duration_ms: 130.0,
                freq_start_hz: 659.25,
                freq_end_hz: 659.25,
                gain: 0.15,
                harmonic2: 0.12,
            },
        ],
        // Subtle peer-in chime (C5 -> G5, quieter so it never interrupts speech)
        SoundCue::PeerJoined => &[
            ToneNote {
                start_ms: 0.0,
                duration_ms: 75.0,
                freq_start_hz: 523.25,
                freq_end_hz: 523.25,
                gain: 0.12,
                harmonic2: 0.08,
            },
            ToneNote {
                start_ms: 52.0,
                duration_ms: 105.0,
                freq_start_hz: 783.99,
                freq_end_hz: 783.99,
                gain: 0.12,
                harmonic2: 0.08,
            },
        ],
        // Subtle peer-out chime (G5 -> C5)
        SoundCue::PeerLeft => &[
            ToneNote {
                start_ms: 0.0,
                duration_ms: 75.0,
                freq_start_hz: 783.99,
                freq_end_hz: 783.99,
                gain: 0.11,
                harmonic2: 0.08,
            },
            ToneNote {
                start_ms: 52.0,
                duration_ms: 105.0,
                freq_start_hz: 523.25,
                freq_end_hz: 523.25,
                gain: 0.11,
                harmonic2: 0.08,
            },
        ],
        // Crisp short low tap (mic muted)
        SoundCue::Mute => &[ToneNote {
            start_ms: 0.0,
            duration_ms: 85.0,
            freq_start_hz: 440.0,
            freq_end_hz: 330.0,
            gain: 0.14,
            harmonic2: 0.10,
        }],
        // Crisp short lift (mic unmuted)
        SoundCue::Unmute => &[ToneNote {
            start_ms: 0.0,
            duration_ms: 85.0,
            freq_start_hz: 349.23,
            freq_end_hz: 523.25,
            gain: 0.14,
            harmonic2: 0.10,
        }],
        // Low two-step drop (deafened)
        SoundCue::Deafen => &[
            ToneNote {
                start_ms: 0.0,
                duration_ms: 75.0,
                freq_start_hz: 392.0,
                freq_end_hz: 392.0,
                gain: 0.14,
                harmonic2: 0.10,
            },
            ToneNote {
                start_ms: 55.0,
                duration_ms: 110.0,
                freq_start_hz: 261.63,
                freq_end_hz: 261.63,
                gain: 0.15,
                harmonic2: 0.12,
            },
        ],
        // Two-step lift (undeafened)
        SoundCue::Undeafen => &[
            ToneNote {
                start_ms: 0.0,
                duration_ms: 75.0,
                freq_start_hz: 261.63,
                freq_end_hz: 261.63,
                gain: 0.14,
                harmonic2: 0.12,
            },
            ToneNote {
                start_ms: 55.0,
                duration_ms: 110.0,
                freq_start_hz: 392.0,
                freq_end_hz: 392.0,
                gain: 0.15,
                harmonic2: 0.10,
            },
        ],
        SoundCue::DrawStart => {
            const {
                &[
                    game_note(0.0, 100.0, 587.33, 0.12),
                    game_note(70.0, 160.0, 880.0, 0.13),
                ]
            }
        }
        SoundCue::DrawTimeLow => {
            const {
                &[
                    game_note(0.0, 80.0, 783.99, 0.15),
                    game_note(115.0, 80.0, 783.99, 0.15),
                    game_note(230.0, 120.0, 987.77, 0.15),
                ]
            }
        }
        SoundCue::DrawEnd => {
            const {
                &[
                    game_note(0.0, 120.0, 698.46, 0.12),
                    game_note(90.0, 170.0, 523.25, 0.12),
                ]
            }
        }
    }
}

const fn game_note(start_ms: f32, duration_ms: f32, frequency: f32, gain: f32) -> ToneNote {
    ToneNote {
        start_ms,
        duration_ms,
        freq_start_hz: frequency,
        freq_end_hz: frequency,
        gain,
        harmonic2: 0.10,
    }
}

/// Synthesize a 48 kHz mono PCM waveform for `cue`.
#[must_use]
pub fn synthesize_cue(cue: SoundCue) -> Vec<f32> {
    let notes = notes_for(cue);
    #[allow(clippy::cast_precision_loss)]
    let sr = INTERNAL_SAMPLE_RATE_HZ as f32;
    let total_ms = notes
        .iter()
        .map(|n| n.start_ms + n.duration_ms)
        .fold(0.0_f32, f32::max);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let total_samples = ((total_ms * 0.001 * sr).ceil() as usize).max(1);
    let mut out = vec![0.0_f32; total_samples];

    for note in notes {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let start = (note.start_ms * 0.001 * sr).round() as usize;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let len = ((note.duration_ms * 0.001 * sr).round() as usize).max(1);
        let attack = ((0.008 * sr) as usize).min(len / 3).max(1);
        let release = ((0.025 * sr) as usize).min(len / 2).max(1);
        let mut phase = 0.0_f32;

        for i in 0..len {
            let idx = start + i;
            if idx >= out.len() {
                break;
            }
            #[allow(clippy::cast_precision_loss)]
            let t = i as f32 / len as f32;
            let freq = note.freq_start_hz + (note.freq_end_hz - note.freq_start_hz) * t;
            phase += TAU * freq / sr;
            if phase >= TAU {
                phase -= TAU;
            }

            // Raised-cosine attack + exponential body decay + smooth tail release (click-free).
            #[allow(clippy::cast_precision_loss)]
            let env_attack = if i < attack {
                0.5 - 0.5 * (std::f32::consts::PI * i as f32 / attack as f32).cos()
            } else {
                1.0
            };
            let env_decay = (-3.2 * t).exp();
            #[allow(clippy::cast_precision_loss)]
            let env_release = if i + release > len {
                let rem = (len - i) as f32 / release as f32;
                0.5 - 0.5 * (std::f32::consts::PI * rem).cos()
            } else {
                1.0
            };
            let env = env_attack * env_decay * env_release;
            let tone = phase.sin() + note.harmonic2 * (2.0 * phase).sin();
            out[idx] += tone * note.gain * env;
        }
    }

    for s in &mut out {
        *s = s.clamp(-0.9, 0.9);
    }
    out
}

/// Polyphonic, zero-allocation (post-init) cue mixer running on the playback OS thread.
pub struct CueMixer {
    clips: [Vec<f32>; SoundCue::COUNT],
    active: [Option<(SoundCue, usize)>; 4],
}

impl Default for CueMixer {
    fn default() -> Self {
        Self::new()
    }
}

impl CueMixer {
    #[must_use]
    pub fn new() -> Self {
        let clips = std::array::from_fn(|i| synthesize_cue(SoundCue::ALL[i]));
        Self {
            clips,
            active: [None; 4],
        }
    }

    /// Queue a cue for immediate playback. If all 4 voices are busy, replaces the oldest slot.
    pub fn trigger(&mut self, cue: SoundCue) {
        if let Some(slot) = self.active.iter_mut().find(|s| s.is_none()) {
            *slot = Some((cue, 0));
            return;
        }
        // Evict whichever voice is furthest along.
        if let Some(slot) = self
            .active
            .iter_mut()
            .max_by_key(|s| s.map_or(usize::MAX, |(_, pos)| pos))
        {
            *slot = Some((cue, 0));
        }
    }

    /// Returns `true` if any cue is currently playing.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.iter().any(Option::is_some)
    }

    /// Mix all active cues into an interleaved 48 kHz stereo buffer (`[L, R, L, R, ...]`).
    pub fn mix_into_stereo(&mut self, stereo: &mut [f32], gain: f32) {
        let gain = gain.clamp(0.0, 2.0);
        for slot in &mut self.active {
            let Some((cue, pos)) = slot else {
                continue;
            };
            let clip = &self.clips[*cue as usize];
            let (pairs, _) = stereo.as_chunks_mut::<2>();
            for pair in pairs {
                if *pos >= clip.len() {
                    break;
                }
                let sample = clip[*pos] * gain;
                pair[0] = (pair[0] + sample).clamp(-1.0, 1.0);
                pair[1] = (pair[1] + sample).clamp(-1.0, 1.0);
                *pos += 1;
            }
            if *pos >= clip.len() {
                *slot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_cues_synthesize_clean_click_free_pcm() {
        for cue in SoundCue::ALL {
            let pcm = synthesize_cue(cue);
            assert!(
                pcm.len() >= 2_400 && pcm.len() <= 24_000,
                "{cue:?} unexpected length {}",
                pcm.len()
            );
            let mut peak = 0.0_f32;
            for &s in &pcm {
                assert!(s.is_finite(), "{cue:?} produced non-finite sample");
                peak = peak.max(s.abs());
            }
            assert!(
                peak > 0.05 && peak <= 0.5,
                "{cue:?} peak {peak} out of pleasant range"
            );
            // Smooth start & end prevents audible clicks.
            assert!(pcm[0].abs() < 0.01, "{cue:?} start sample click");
            assert!(pcm[pcm.len() - 1].abs() < 0.01, "{cue:?} end sample click");
        }
    }

    #[test]
    fn cue_mixer_plays_polyphonically_and_finishes() {
        let mut mixer = CueMixer::new();
        assert!(!mixer.is_active());
        mixer.trigger(SoundCue::JoinChannel);
        mixer.trigger(SoundCue::Mute);
        assert!(mixer.is_active());

        let mut buf = vec![0.0_f32; 960 * 2];
        let mut energy = 0.0_f32;
        for _ in 0..40 {
            buf.fill(0.0);
            mixer.mix_into_stereo(&mut buf, 1.0);
            energy += buf.iter().map(|s| s * s).sum::<f32>();
        }
        assert!(energy > 1.0, "expected audible cue energy");
        assert!(!mixer.is_active(), "cues should finish within 800 ms");
    }
}
