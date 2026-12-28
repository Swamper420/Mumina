//! Tiny offline DSP toolkit for the chicken sound effects: oscillators, noise, a
//! time-varying state-variable filter, envelopes and mixing. Everything renders into plain
//! `Vec<f32>` buffers at 48 kHz mono and is fully deterministic.

use std::f32::consts::{PI, TAU};

/// Output sample rate (matches `INTERNAL_SAMPLE_RATE_HZ`).
pub(super) const SR: f32 = 48_000.0;

/// Number of samples in `secs` seconds.
pub(super) fn len(secs: f32) -> usize {
    (secs.max(0.0) * SR) as usize
}

/// Small deterministic xorshift generator (the variant seed drives all randomness).
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        // SplitMix64 scramble so nearby seeds diverge immediately; never zero.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self((z ^ (z >> 31)) | 1)
    }

    pub(super) fn next_u32(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }

    /// Uniform in `[0, 1)`.
    pub(super) fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Uniform in `[-1, 1)`.
    pub(super) fn bipolar(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub(super) fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

#[derive(Clone, Copy)]
pub(super) enum Wave {
    Sine,
    Triangle,
    Saw,
    Square,
    /// Pulse with the given duty cycle (0..1).
    Pulse(f32),
}

fn wave_at(wave: Wave, phase: f32) -> f32 {
    match wave {
        Wave::Sine => (phase * TAU).sin(),
        Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
        Wave::Saw => 2.0 * phase - 1.0,
        Wave::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Wave::Pulse(duty) => {
            if phase < duty {
                1.0
            } else {
                -1.0
            }
        }
    }
}

/// An oscillator of `secs` seconds whose frequency follows `freq(u)` with `u` in `[0, 1]`.
pub(super) fn osc(secs: f32, wave: Wave, freq: impl Fn(f32) -> f32) -> Vec<f32> {
    let n = len(secs);
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let u = i as f32 / n.max(1) as f32;
            let s = wave_at(wave, phase);
            phase = (phase + freq(u).clamp(0.0, SR * 0.45) / SR).fract();
            s
        })
        .collect()
}

/// A fixed-pitch note.
pub(super) fn note(secs: f32, wave: Wave, hz: f32) -> Vec<f32> {
    osc(secs, wave, |_| hz)
}

/// White noise.
pub(super) fn noise(secs: f32, rng: &mut Rng) -> Vec<f32> {
    (0..len(secs)).map(|_| rng.bipolar()).collect()
}

/// Which output of the state-variable filter to keep.
#[derive(Clone, Copy)]
pub(super) enum Mode {
    Low,
    Band,
    High,
}

/// Topology-preserving state-variable filter with a time-varying cutoff `cutoff(u)` (Hz).
/// The band output is normalised to unity gain at the centre frequency.
pub(super) fn svf(buf: &mut [f32], mode: Mode, q: f32, cutoff: impl Fn(f32) -> f32) {
    let n = buf.len().max(1) as f32;
    let k = 1.0 / q.max(0.1);
    let (mut ic1, mut ic2) = (0.0f32, 0.0f32);
    for (i, x) in buf.iter_mut().enumerate() {
        let fc = cutoff(i as f32 / n).clamp(10.0, SR * 0.45);
        let g = (PI * fc / SR).tan();
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = *x - ic2;
        let v1 = a1 * ic1 + a2 * v3;
        let v2 = ic2 + a2 * ic1 + a3 * v3;
        ic1 = 2.0 * v1 - ic1;
        ic2 = 2.0 * v2 - ic2;
        *x = match mode {
            Mode::Low => v2,
            Mode::Band => v1 * k,
            Mode::High => *x - k * v1 - v2,
        };
    }
}

pub(super) fn lowpass(buf: &mut [f32], hz: f32) {
    svf(buf, Mode::Low, 0.707, |_| hz);
}

pub(super) fn highpass(buf: &mut [f32], hz: f32) {
    svf(buf, Mode::High, 0.707, |_| hz);
}

pub(super) fn bandpass(buf: &mut [f32], q: f32, cutoff: impl Fn(f32) -> f32) {
    svf(buf, Mode::Band, q, cutoff);
}

/// Multiply by `gain(u)` with `u` in `[0, 1]` over the buffer.
pub(super) fn shape(buf: &mut [f32], gain: impl Fn(f32) -> f32) {
    let n = buf.len().max(1) as f32;
    for (i, x) in buf.iter_mut().enumerate() {
        *x *= gain(i as f32 / n);
    }
}

/// Linear fade-in over `attack` seconds and fade-out over `release` seconds.
pub(super) fn fade(buf: &mut [f32], attack: f32, release: f32) {
    let n = buf.len();
    let a = len(attack).min(n);
    let r = len(release).min(n);
    for (i, x) in buf[..a].iter_mut().enumerate() {
        *x *= i as f32 / a as f32;
    }
    for (i, x) in buf[n - r..].iter_mut().rev().enumerate() {
        *x *= i as f32 / r as f32;
    }
}

/// Percussive envelope: `attack` seconds linear rise, then exponential decay with time
/// constant `decay` seconds.
pub(super) fn perc(buf: &mut [f32], attack: f32, decay: f32) {
    let a = len(attack).max(1);
    let d = (decay * SR).max(1.0);
    for (i, x) in buf.iter_mut().enumerate() {
        let g = if i < a {
            i as f32 / a as f32
        } else {
            (-((i - a) as f32) / d).exp()
        };
        *x *= g;
    }
}

/// Smooth bell from 0 up to 1 and back to 0 over `u` in `[0, 1]`.
pub(super) fn bell(u: f32) -> f32 {
    (u.clamp(0.0, 1.0) * PI).sin()
}

/// Mix `src * gain` into `out` starting `at` seconds in, growing `out` as needed.
pub(super) fn mix(out: &mut Vec<f32>, at: f32, src: &[f32], gain: f32) {
    let start = len(at);
    if out.len() < start + src.len() {
        out.resize(start + src.len(), 0.0);
    }
    for (o, s) in out[start..].iter_mut().zip(src) {
        *o += s * gain;
    }
}

/// Soft saturation (adds grit to roars and squawks).
pub(super) fn drive(buf: &mut [f32], amount: f32) {
    let norm = amount.tanh().max(1e-6);
    for x in buf.iter_mut() {
        *x = (*x * amount).tanh() / norm;
    }
}

/// A feedback echo (cheap "reverb" for ghostly or sad sounds).
pub(super) fn echo(buf: &mut Vec<f32>, delay: f32, feedback: f32, repeats: usize) {
    let d = len(delay).max(1);
    buf.resize(buf.len() + d * repeats, 0.0);
    for i in d..buf.len() {
        buf[i] += buf[i - d] * feedback;
    }
}

/// Equal-tempered frequency of a MIDI note number.
pub(super) fn midi(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

/// A bell/chime tone: a few inharmonic sine partials with exponential decays.
pub(super) fn chime(secs: f32, hz: f32, partials: &[(f32, f32)], decay: f32) -> Vec<f32> {
    let mut out = vec![0.0; len(secs)];
    for &(ratio, gain) in partials {
        let mut p = note(secs, Wave::Sine, hz * ratio);
        perc(&mut p, 0.002, decay / ratio.sqrt());
        mix(&mut out, 0.0, &p, gain);
    }
    out
}

/// A plucky synth note (square/triangle) with a short attack and exponential tail.
pub(super) fn blip(secs: f32, wave: Wave, hz: f32, decay: f32) -> Vec<f32> {
    let mut b = note(secs, wave, hz);
    perc(&mut b, 0.004, decay);
    fade(&mut b, 0.0, 0.01);
    b
}

/// Low sine "thump" whose pitch drops from `hi` to `lo` Hz.
pub(super) fn thump(secs: f32, hi: f32, lo: f32) -> Vec<f32> {
    let mut t = osc(secs, Wave::Sine, |u| lo + (hi - lo) * (-u * 6.0).exp());
    perc(&mut t, 0.002, secs * 0.35);
    t
}

/// A short filtered noise burst.
pub(super) fn burst(secs: f32, rng: &mut Rng, mode: Mode, hz: f32, decay: f32) -> Vec<f32> {
    let mut b = noise(secs, rng);
    svf(&mut b, mode, 0.9, |_| hz);
    perc(&mut b, 0.001, decay);
    b
}
