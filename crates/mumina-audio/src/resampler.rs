//! Allocation-free mono resampler (Catmull-Rom cubic Hermite) and channel layout helpers.

/// Streaming mono sample-rate converter with identity fast-path when `in_rate == out_rate`.
#[derive(Debug, Clone)]
pub struct LinearCubicResampler {
    in_rate: u32,
    out_rate: u32,
    step: f64,
    phase: f64,
    history: [f32; 4],
    primed: usize,
}

impl LinearCubicResampler {
    #[must_use]
    pub fn new(in_rate: u32, out_rate: u32) -> Self {
        let safe_in = in_rate.max(1);
        let safe_out = out_rate.max(1);
        Self {
            in_rate: safe_in,
            out_rate: safe_out,
            step: f64::from(safe_in) / f64::from(safe_out),
            phase: 0.0,
            history: [0.0; 4],
            primed: 0,
        }
    }

    #[must_use]
    pub const fn in_rate(&self) -> u32 {
        self.in_rate
    }

    #[must_use]
    pub const fn out_rate(&self) -> u32 {
        self.out_rate
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.history = [0.0; 4];
        self.primed = 0;
    }

    /// Resample mono `input` samples, appending output samples into `out` (never shrinks/reallocs if pre-reserved).
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if input.is_empty() {
            return;
        }
        if self.in_rate == self.out_rate {
            out.extend_from_slice(input);
            return;
        }

        for &sample in input {
            self.history[0] = self.history[1];
            self.history[1] = self.history[2];
            self.history[2] = self.history[3];
            self.history[3] = sample;

            if self.primed < 3 {
                self.primed += 1;
                continue;
            }

            while self.phase < 1.0 {
                let y0 = self.history[0];
                let y1 = self.history[1];
                let y2 = self.history[2];
                let y3 = self.history[3];
                let t = self.phase as f32;
                let interpolated = catmull_rom(y0, y1, y2, y3, t);
                out.push(if interpolated.is_finite() {
                    interpolated.clamp(-1.0, 1.0)
                } else {
                    0.0
                });
                self.phase += self.step;
            }
            self.phase -= 1.0;
        }
    }
}

/// 4-point Catmull-Rom cubic Hermite interpolation at `t in [0, 1)`.
#[inline]
fn catmull_rom(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * y1)
        + (-y0 + y2) * t
        + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
        + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3)
}

/// Downmix interleaved multi-channel PCM into mono by averaging channels per frame.
pub fn interleaved_to_mono(interleaved: &[f32], channels: usize, out_mono: &mut Vec<f32>) {
    let ch = channels.max(1);
    if ch == 1 {
        out_mono.extend_from_slice(interleaved);
        return;
    }
    let inv = 1.0 / ch as f32;
    for frame in interleaved.chunks_exact(ch) {
        let sum: f32 = frame.iter().copied().sum();
        out_mono.push(sum * inv);
    }
}

/// Upmix mono PCM into interleaved multi-channel PCM by duplicating each sample across channels.
pub fn mono_to_interleaved(mono: &[f32], channels: usize, out_interleaved: &mut Vec<f32>) {
    let ch = channels.max(1);
    if ch == 1 {
        out_interleaved.extend_from_slice(mono);
        return;
    }
    for &sample in mono {
        for _ in 0..ch {
            out_interleaved.push(sample);
        }
    }
}

/// Allocation-free interleaved stereo resampler with identity fast-path when `in_rate == out_rate`.
#[derive(Debug, Clone)]
pub struct StereoResampler {
    left: LinearCubicResampler,
    right: LinearCubicResampler,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
}

impl StereoResampler {
    #[must_use]
    pub fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            left: LinearCubicResampler::new(in_rate, out_rate),
            right: LinearCubicResampler::new(in_rate, out_rate),
            in_l: Vec::with_capacity(2048),
            in_r: Vec::with_capacity(2048),
            out_l: Vec::with_capacity(2048),
            out_r: Vec::with_capacity(2048),
        }
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    /// Resample interleaved stereo `input` (`[L0, R0, L1, R1, ...]`), appending interleaved stereo
    /// samples into `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let pairs = input.len() / 2;
        if pairs == 0 {
            return;
        }
        let even = &input[..pairs * 2];
        if self.left.in_rate() == self.left.out_rate() {
            out.extend_from_slice(even);
            return;
        }
        self.in_l.clear();
        self.in_r.clear();
        self.out_l.clear();
        self.out_r.clear();
        for lr in even.as_chunks::<2>().0 {
            self.in_l.push(lr[0]);
            self.in_r.push(lr[1]);
        }
        self.left.process(&self.in_l, &mut self.out_l);
        self.right.process(&self.in_r, &mut self.out_r);
        let n = self.out_l.len().min(self.out_r.len());
        out.reserve(n * 2);
        for i in 0..n {
            out.push(self.out_l[i]);
            out.push(self.out_r[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compute_rms_db;
    use std::f32::consts::TAU;

    #[test]
    fn identity_resampler_is_bit_exact() {
        let mut r = LinearCubicResampler::new(48_000, 48_000);
        let input: Vec<f32> = (0..480).map(|i| (i as f32 * 0.01).sin()).collect();
        let mut out = Vec::with_capacity(480);
        r.process(&input, &mut out);
        assert_eq!(out, input);
    }

    #[test]
    fn round_trip_44100_to_48000_to_44100_preserves_sine_energy() {
        let total_in = 4410; // 100 ms @ 44.1 kHz
        let input: Vec<f32> = (0..total_in)
            .map(|i| 0.5 * (TAU * 440.0 * (i as f32 / 44_100.0)).sin())
            .collect();

        let mut up = LinearCubicResampler::new(44_100, 48_000);
        let mut mid = Vec::with_capacity(5000);
        up.process(&input, &mut mid);
        assert!((mid.len() as isize - 4800).abs() <= 16);
        assert!(mid.iter().all(|s| s.is_finite()));

        let mut down = LinearCubicResampler::new(48_000, 44_100);
        let mut out = Vec::with_capacity(5000);
        down.process(&mid, &mut out);
        assert!((out.len() as isize - 4410).abs() <= 24);
        assert!(out.iter().all(|s| s.is_finite()));

        let in_rms = compute_rms_db(&input);
        let out_rms = compute_rms_db(&out[100..]);
        assert!((in_rms - out_rms).abs() < 1.5, "in={in_rms} out={out_rms}");
    }

    #[test]
    fn channel_downmix_and_upmix() {
        let stereo = [0.2_f32, 0.6, -0.4, -0.8];
        let mut mono = Vec::new();
        interleaved_to_mono(&stereo, 2, &mut mono);
        assert_eq!(mono.len(), 2);
        assert!((mono[0] - 0.4).abs() < 1e-6);
        assert!((mono[1] + 0.6).abs() < 1e-6);

        let mut up = Vec::new();
        mono_to_interleaved(&mono, 2, &mut up);
        assert_eq!(up.len(), 4);
        assert!((up[0] - 0.4).abs() < 1e-6);
        assert!((up[1] - 0.4).abs() < 1e-6);
    }

    #[test]
    fn stereo_resampler_preserves_channels_across_rate_change() {
        let frames = 4800; // 100 ms @ 48 kHz
        let mut input = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = i as f32 / 48_000.0;
            input.push(0.5 * (TAU * 440.0 * t).sin()); // left only
            input.push(0.0); // right silent
        }
        let mut r = StereoResampler::new(48_000, 44_100);
        let mut out = Vec::with_capacity(frames * 2);
        r.process(&input, &mut out);
        assert_eq!(out.len() % 2, 0);
        let out_frames = out.len() / 2;
        assert!((out_frames as isize - 4410).abs() <= 24);
        let left_e: f32 = out.as_chunks::<2>().0.iter().map(|lr| lr[0] * lr[0]).sum();
        let right_e: f32 = out.as_chunks::<2>().0.iter().map(|lr| lr[1] * lr[1]).sum();
        assert!(left_e > 100.0 && right_e == 0.0);
    }
}
