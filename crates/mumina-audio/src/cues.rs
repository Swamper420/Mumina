//! Classical, acoustic UI sound cues (voice join/leave, peer join/leave, mute/deafen, game cues).
//!
//! All cues are pre-rendered once into 48 kHz mono PCM buffers on the dedicated playback thread
//! using modal physical synthesis (inharmonic string/bar partials, mallet/hammer strike transients,
//! soundboard body resonance, and a small-hall early-reflection + FDN reverb tail).
//! Zero binary assets, zero heap allocations in the `cpal` real-time callback.

use std::f32::consts::{PI, TAU};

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

#[derive(Debug, Clone, Copy)]
enum Timbre {
    /// Warm acoustic grand piano: felt hammer transient, stiff unison strings, singing decay.
    GrandPiano,
    /// Soft felt-damped piano for gentle departures and closing gestures.
    FeltPiano,
    /// Windows 7-style celesta bell-piano shimmer for upper harmonic accents.
    Celesta,
    /// Warm rosewood marimba bar over a tuned resonator.
    Marimba,
    /// Classical plucked acoustic harp string.
    AcousticHarp,
    /// Crisp hollow-wood percussion tap (for tactile mute/unmute/tick cues).
    WoodTap,
}

#[derive(Debug, Clone, Copy)]
struct AcousticNote {
    start_ms: f32,
    duration_ms: f32,
    freq_hz: f32,
    gain: f32,
    timbre: Timbre,
}

struct CueSpec {
    notes: &'static [AcousticNote],
    total_ms: f32,
    reverb_wet: f32,
    target_peak: f32,
}

const fn note(
    start_ms: f32,
    duration_ms: f32,
    freq_hz: f32,
    gain: f32,
    timbre: Timbre,
) -> AcousticNote {
    AcousticNote {
        start_ms,
        duration_ms,
        freq_hz,
        gain,
        timbre,
    }
}

const fn spec_for(cue: SoundCue) -> CueSpec {
    match cue {
        // Warm ascending Dmaj9 arpeggio (D4 -> A4 -> E5 -> F#5) on Grand Piano + Celesta shimmer.
        SoundCue::JoinChannel => CueSpec {
            notes: const {
                &[
                    note(0.0, 320.0, 293.66, 0.72, Timbre::GrandPiano), // D4
                    note(55.0, 290.0, 440.00, 0.68, Timbre::GrandPiano), // A4
                    note(110.0, 260.0, 659.25, 0.64, Timbre::GrandPiano), // E5
                    note(165.0, 250.0, 739.99, 0.56, Timbre::Celesta),  // F#5
                ]
            },
            total_ms: 460.0,
            reverb_wet: 0.16,
            target_peak: 0.30,
        },
        // Peaceful descending Felt Piano + Harp cadence (F#5 -> E5 -> A4 -> D4).
        SoundCue::LeaveChannel => CueSpec {
            notes: const {
                &[
                    note(0.0, 200.0, 739.99, 0.55, Timbre::FeltPiano), // F#5
                    note(58.0, 210.0, 659.25, 0.58, Timbre::FeltPiano), // E5
                    note(116.0, 230.0, 440.00, 0.64, Timbre::FeltPiano), // A4
                    note(174.0, 240.0, 293.66, 0.72, Timbre::FeltPiano), // D4
                ]
            },
            total_ms: 430.0,
            reverb_wet: 0.15,
            target_peak: 0.28,
        },
        // Gentle rosewood marimba + soft celesta rising fifth (D5 -> A5).
        SoundCue::PeerJoined => CueSpec {
            notes: const {
                &[
                    note(0.0, 170.0, 587.33, 0.68, Timbre::Marimba), // D5
                    note(62.0, 200.0, 880.00, 0.52, Timbre::Celesta), // A5
                ]
            },
            total_ms: 300.0,
            reverb_wet: 0.13,
            target_peak: 0.22,
        },
        // Gentle rosewood marimba falling fifth (A5 -> D5).
        SoundCue::PeerLeft => CueSpec {
            notes: const {
                &[
                    note(0.0, 160.0, 880.00, 0.54, Timbre::Marimba), // A5
                    note(62.0, 190.0, 587.33, 0.66, Timbre::Marimba), // D5
                ]
            },
            total_ms: 290.0,
            reverb_wet: 0.12,
            target_peak: 0.21,
        },
        // Tactile walnut wood tap + soft damped low string (no pitch sweep).
        SoundCue::Mute => CueSpec {
            notes: const {
                &[
                    note(0.0, 75.0, 310.00, 0.78, Timbre::WoodTap),
                    note(12.0, 95.0, 196.00, 0.42, Timbre::FeltPiano), // G3 damped
                ]
            },
            total_ms: 140.0,
            reverb_wet: 0.08,
            target_peak: 0.23,
        },
        // Crisp maple wood tap + open harmonic lift (no pitch sweep).
        SoundCue::Unmute => CueSpec {
            notes: const {
                &[
                    note(0.0, 70.0, 440.00, 0.72, Timbre::WoodTap),
                    note(24.0, 105.0, 587.33, 0.50, Timbre::AcousticHarp), // D5
                ]
            },
            total_ms: 155.0,
            reverb_wet: 0.09,
            target_peak: 0.23,
        },
        // Warm low felt-piano closing fifth (A3 -> D3).
        SoundCue::Deafen => CueSpec {
            notes: const {
                &[
                    note(0.0, 140.0, 220.00, 0.72, Timbre::FeltPiano), // A3
                    note(68.0, 180.0, 146.83, 0.85, Timbre::FeltPiano), // D3
                    note(68.0, 80.0, 240.00, 0.30, Timbre::WoodTap),
                ]
            },
            total_ms: 280.0,
            reverb_wet: 0.12,
            target_peak: 0.27,
        },
        // Clear acoustic piano opening (D3 -> A3 -> D4).
        SoundCue::Undeafen => CueSpec {
            notes: const {
                &[
                    note(0.0, 150.0, 146.83, 0.72, Timbre::GrandPiano), // D3
                    note(52.0, 165.0, 220.00, 0.68, Timbre::GrandPiano), // A3
                    note(104.0, 180.0, 293.66, 0.65, Timbre::Celesta),  // D4
                ]
            },
            total_ms: 310.0,
            reverb_wet: 0.14,
            target_peak: 0.28,
        },
        // Bright classical harp + celesta flourish (G4 -> B4 -> D5 -> A5).
        SoundCue::DrawStart => CueSpec {
            notes: const {
                &[
                    note(0.0, 200.0, 392.00, 0.66, Timbre::AcousticHarp), // G4
                    note(48.0, 200.0, 493.88, 0.64, Timbre::AcousticHarp), // B4
                    note(96.0, 210.0, 587.33, 0.64, Timbre::AcousticHarp), // D5
                    note(144.0, 220.0, 880.00, 0.56, Timbre::Celesta),    // A5
                ]
            },
            total_ms: 390.0,
            reverb_wet: 0.15,
            target_peak: 0.28,
        },
        // Classical pocket-watch / wooden metronome + celesta triple chime.
        SoundCue::DrawTimeLow => CueSpec {
            notes: const {
                &[
                    note(0.0, 85.0, 659.25, 0.56, Timbre::Celesta),
                    note(0.0, 55.0, 520.00, 0.45, Timbre::WoodTap),
                    note(105.0, 85.0, 659.25, 0.58, Timbre::Celesta),
                    note(105.0, 55.0, 520.00, 0.45, Timbre::WoodTap),
                    note(210.0, 130.0, 880.00, 0.65, Timbre::Celesta),
                ]
            },
            total_ms: 370.0,
            reverb_wet: 0.12,
            target_peak: 0.28,
        },
        // Warm classical harp + piano resolving cadence (F5 -> C5 -> A4 -> F4).
        SoundCue::DrawEnd => CueSpec {
            notes: const {
                &[
                    note(0.0, 180.0, 698.46, 0.58, Timbre::AcousticHarp), // F5
                    note(55.0, 190.0, 523.25, 0.62, Timbre::AcousticHarp), // C5
                    note(110.0, 210.0, 440.00, 0.65, Timbre::GrandPiano), // A4
                    note(165.0, 225.0, 349.23, 0.72, Timbre::GrandPiano), // F4
                ]
            },
            total_ms: 410.0,
            reverb_wet: 0.15,
            target_peak: 0.28,
        },
    }
}

/// Deterministic xorshift32 PRNG for reproducible mallet/hammer strike transients.
struct Rng(u32);

impl Rng {
    fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        // Map to [-1.0, 1.0].
        #[allow(clippy::cast_precision_loss)]
        let norm = (x as f32) / (u32::MAX as f32);
        norm * 2.0 - 1.0
    }
}

struct ModalPartial {
    ratio: f32,
    amp: f32,
    decay_rate: f32,
}

fn partials_for(timbre: Timbre, freq_hz: f32) -> &'static [ModalPartial] {
    let _ = freq_hz;
    match timbre {
        Timbre::GrandPiano => &[
            ModalPartial {
                ratio: 1.0000,
                amp: 1.00,
                decay_rate: 4.5,
            },
            ModalPartial {
                ratio: 2.0007,
                amp: 0.58,
                decay_rate: 7.5,
            },
            ModalPartial {
                ratio: 3.0024,
                amp: 0.34,
                decay_rate: 11.5,
            },
            ModalPartial {
                ratio: 4.0058,
                amp: 0.20,
                decay_rate: 16.5,
            },
            ModalPartial {
                ratio: 5.0110,
                amp: 0.11,
                decay_rate: 23.0,
            },
            ModalPartial {
                ratio: 6.0190,
                amp: 0.06,
                decay_rate: 31.0,
            },
            ModalPartial {
                ratio: 7.0300,
                amp: 0.03,
                decay_rate: 40.0,
            },
        ],
        Timbre::FeltPiano => &[
            ModalPartial {
                ratio: 1.0000,
                amp: 1.00,
                decay_rate: 5.0,
            },
            ModalPartial {
                ratio: 2.0006,
                amp: 0.40,
                decay_rate: 9.5,
            },
            ModalPartial {
                ratio: 3.0020,
                amp: 0.16,
                decay_rate: 16.0,
            },
            ModalPartial {
                ratio: 4.0050,
                amp: 0.06,
                decay_rate: 25.0,
            },
        ],
        Timbre::Celesta => &[
            ModalPartial {
                ratio: 1.000,
                amp: 1.00,
                decay_rate: 6.5,
            },
            ModalPartial {
                ratio: 2.000,
                amp: 0.38,
                decay_rate: 11.0,
            },
            ModalPartial {
                ratio: 3.004,
                amp: 0.22,
                decay_rate: 16.5,
            },
            ModalPartial {
                ratio: 4.018,
                amp: 0.10,
                decay_rate: 24.0,
            },
            ModalPartial {
                ratio: 5.420,
                amp: 0.05,
                decay_rate: 34.0,
            },
        ],
        Timbre::Marimba => &[
            ModalPartial {
                ratio: 1.000,
                amp: 1.00,
                decay_rate: 9.0,
            },
            ModalPartial {
                ratio: 3.985,
                amp: 0.26,
                decay_rate: 28.0,
            },
            ModalPartial {
                ratio: 9.210,
                amp: 0.05,
                decay_rate: 60.0,
            },
        ],
        Timbre::AcousticHarp => &[
            ModalPartial {
                ratio: 1.0000,
                amp: 1.00,
                decay_rate: 5.5,
            },
            ModalPartial {
                ratio: 2.0002,
                amp: 0.52,
                decay_rate: 8.5,
            },
            ModalPartial {
                ratio: 3.0008,
                amp: 0.28,
                decay_rate: 13.0,
            },
            ModalPartial {
                ratio: 4.0020,
                amp: 0.14,
                decay_rate: 19.0,
            },
            ModalPartial {
                ratio: 5.0040,
                amp: 0.04,
                decay_rate: 28.0,
            },
        ],
        Timbre::WoodTap => &[
            ModalPartial {
                ratio: 1.00,
                amp: 1.00,
                decay_rate: 42.0,
            },
            ModalPartial {
                ratio: 1.58,
                amp: 0.48,
                decay_rate: 65.0,
            },
            ModalPartial {
                ratio: 2.34,
                amp: 0.22,
                decay_rate: 95.0,
            },
            ModalPartial {
                ratio: 3.18,
                amp: 0.09,
                decay_rate: 130.0,
            },
        ],
    }
}

fn render_note(note: &AcousticNote, out: &mut [f32], sr: f32, rng: &mut Rng) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let start = (note.start_ms * 0.001 * sr).round() as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let len = ((note.duration_ms * 0.001 * sr).round() as usize).max(1);

    let (attack_ms, unison_detune_cents, transient_amt, transient_lp) = match note.timbre {
        Timbre::GrandPiano => (2.8, 1.05, 0.18, 0.25),
        Timbre::FeltPiano => (5.0, 0.85, 0.11, 0.14),
        Timbre::Celesta => (2.2, 0.65, 0.12, 0.35),
        Timbre::Marimba => (3.5, 0.0, 0.22, 0.16),
        Timbre::AcousticHarp => (3.2, 0.45, 0.14, 0.28),
        Timbre::WoodTap => (1.2, 0.0, 0.36, 0.32),
    };

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let attack_samples = ((attack_ms * 0.001 * sr) as usize).min(len / 3).max(1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let release_samples = ((0.030 * sr) as usize).min(len / 2).max(1);

    let partials = partials_for(note.timbre, note.freq_hz);
    let nyquist_limit = sr * 0.42;

    // Precompute detune multipliers for unison string chorus.
    let detune_a = 2.0_f32.powf(unison_detune_cents / 1200.0);
    let detune_b = 2.0_f32.powf(-unison_detune_cents / 1200.0);
    let has_unison = unison_detune_cents > 0.0;

    let mut transient_lp_state = 0.0_f32;
    let transient_len = ((0.009 * sr) as usize).min(len);

    for i in 0..len {
        let idx = start + i;
        if idx >= out.len() {
            break;
        }
        #[allow(clippy::cast_precision_loss)]
        let t_sec = i as f32 / sr;

        // Smooth raised-cosine attack + smooth tail release.
        #[allow(clippy::cast_precision_loss)]
        let env_attack = if i < attack_samples {
            0.5 - 0.5 * (PI * i as f32 / attack_samples as f32).cos()
        } else {
            1.0
        };
        #[allow(clippy::cast_precision_loss)]
        let env_release = if i + release_samples > len {
            let rem = (len - i) as f32 / release_samples as f32;
            0.5 - 0.5 * (PI * rem).cos()
        } else {
            1.0
        };

        let mut modal_sum = 0.0_f32;
        for p in partials {
            let f = note.freq_hz * p.ratio;
            if f >= nyquist_limit {
                continue;
            }
            let decay = (-p.decay_rate * t_sec).exp();
            let base_phase = TAU * f * t_sec;
            let sig = if has_unison {
                0.46 * base_phase.sin()
                    + 0.27 * (base_phase * detune_a).sin()
                    + 0.27 * (base_phase * detune_b).sin()
            } else {
                base_phase.sin()
            };
            modal_sum += sig * p.amp * decay;
        }

        // Physical hammer / mallet strike transient (filtered noise burst).
        let strike = if i < transient_len {
            let noise = rng.next_f32();
            transient_lp_state += transient_lp * (noise - transient_lp_state);
            let strike_env = (-t_sec * 420.0).exp();
            transient_lp_state * strike_env * transient_amt
        } else {
            0.0
        };

        out[idx] += (modal_sum * env_attack + strike) * env_release * note.gain;
    }
}

/// Apply wooden soundboard / cavity warmth (gentle 260 Hz resonance + 6.5 kHz air roll-off).
fn apply_soundboard_body(buf: &mut [f32], sr: f32) {
    // 2nd-order peaking EQ at 260 Hz (+2.5 dB, Q = 0.9)
    let f0 = 260.0_f32;
    let gain_db = 2.5_f32;
    let q = 0.9_f32;
    let a = 10.0_f32.powf(gain_db / 40.0);
    let w0 = TAU * f0 / sr;
    let alpha = w0.sin() / (2.0 * q);

    let b0 = 1.0 + alpha * a;
    let b1 = -2.0 * w0.cos();
    let b2 = 1.0 - alpha * a;
    let a0 = 1.0 + alpha / a;
    let a1 = -2.0 * w0.cos();
    let a2 = 1.0 - alpha / a;

    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    let mut x1 = 0.0_f32;
    let mut x2 = 0.0_f32;
    let mut y1 = 0.0_f32;
    let mut y2 = 0.0_f32;

    // Gentle 1-pole air low-pass at 6.5 kHz.
    let lp_alpha = 1.0 - (-TAU * 6500.0 / sr).exp();
    let mut lp_state = 0.0_f32;

    for s in buf.iter_mut() {
        let x0 = *s;
        let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;

        lp_state += lp_alpha * (y0 - lp_state);
        *s = lp_state;
    }
}

/// Apply a subtle, natural small-hall acoustic room (early reflections + 4-line damped Hadamard FDN).
fn apply_room_reverb(buf: &mut [f32], sr: f32, wet: f32) {
    if wet <= 0.001 || buf.is_empty() {
        return;
    }

    // Early reflections (prime-spaced ms taps with alternating signs).
    let er_taps: [(f32, f32); 5] = [
        (7.3, 0.28),
        (13.1, -0.22),
        (19.7, 0.17),
        (27.3, -0.13),
        (37.9, 0.09),
    ];
    let er_offsets: Vec<(usize, f32)> = er_taps
        .iter()
        .map(|&(ms, g)| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            ((ms * 0.001 * sr).round() as usize, g)
        })
        .collect();

    // 4-channel Hadamard FDN delay lines (prime sample lengths at 48 kHz).
    const DELAYS: [usize; 4] = [1187, 1481, 1823, 2213];
    let mut lines = [
        vec![0.0_f32; DELAYS[0]],
        vec![0.0_f32; DELAYS[1]],
        vec![0.0_f32; DELAYS[2]],
        vec![0.0_f32; DELAYS[3]],
    ];
    let mut idx = [0_usize; 4];
    let mut damp = [0.0_f32; 4];

    // Feedback gain for ~180 ms natural studio tail; 1-pole damping around 3.5 kHz.
    let fb = 0.44_f32;
    let damp_alpha = 1.0 - (-TAU * 3500.0 / sr).exp();

    let dry = buf.to_vec();
    for (n, out_s) in buf.iter_mut().enumerate() {
        let mut er = 0.0_f32;
        for &(off, g) in &er_offsets {
            if n >= off {
                er += dry[n - off] * g;
            }
        }

        let input = dry[n] * 0.5 + er * 0.5;
        for c in 0..4 {
            let raw = lines[c][idx[c]];
            damp[c] += damp_alpha * (raw - damp[c]);
        }
        let r = damp;

        // 4x4 normalized Hadamard mixing matrix.
        let h0 = 0.5 * (r[0] + r[1] + r[2] + r[3]);
        let h1 = 0.5 * (r[0] - r[1] + r[2] - r[3]);
        let h2 = 0.5 * (r[0] + r[1] - r[2] - r[3]);
        let h3 = 0.5 * (r[0] - r[1] - r[2] + r[3]);
        let mixed = [h0, h1, h2, h3];

        for c in 0..4 {
            lines[c][idx[c]] = input + mixed[c] * fb;
            idx[c] += 1;
            if idx[c] >= DELAYS[c] {
                idx[c] = 0;
            }
        }

        let fdn_out = (r[0] + r[1] + r[2] + r[3]) * 0.25;
        *out_s = dry[n] * (1.0 - wet * 0.35) + (er * 0.45 + fdn_out * 0.55) * wet;
    }

    // Smooth 32 ms tail fade-out so the reverb tail always ends at zero without clicks.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fade_len = ((0.032 * sr) as usize).min(buf.len() / 3).max(1);
    let start = buf.len() - fade_len;
    for (k, s) in buf[start..].iter_mut().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let rem = (fade_len - k) as f32 / fade_len as f32;
        let env = 0.5 - 0.5 * (PI * rem).cos();
        *s *= env;
    }
}

/// Synthesize a 48 kHz mono PCM waveform for `cue`.
#[must_use]
pub fn synthesize_cue(cue: SoundCue) -> Vec<f32> {
    let spec = spec_for(cue);
    #[allow(clippy::cast_precision_loss)]
    let sr = INTERNAL_SAMPLE_RATE_HZ as f32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let total_samples = ((spec.total_ms * 0.001 * sr).ceil() as usize).max(1);
    let mut out = vec![0.0_f32; total_samples];
    let mut rng = Rng(0x9E37_79B9 ^ ((cue as u32).wrapping_add(1).wrapping_mul(0x85EB_CA6B)));

    for n in spec.notes {
        render_note(n, &mut out, sr, &mut rng);
    }

    apply_soundboard_body(&mut out, sr);
    apply_room_reverb(&mut out, sr, spec.reverb_wet);

    // Peak-normalize to the cue's target level so every sound has consistent, pleasant headroom.
    let peak = out.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
    if peak > 1.0e-6 {
        let scale = spec.target_peak / peak;
        for s in &mut out {
            *s = (*s * scale).clamp(-0.9, 0.9);
        }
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
