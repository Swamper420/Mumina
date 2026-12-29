//! Shortens or lengthens decoded audio without a click, so the voice delay can both shrink
//! and proactively grow during continuous speech and music.

/// Frames over which the two sides of a splice are crossfaded (5 ms at 48 kHz).
pub(crate) const FADE: usize = 240;
/// Shortest cut or stretch worth making (2.5 ms).
pub(crate) const MIN_CUT: usize = 120;
/// Longest cut or stretch in audible sound (15 ms, one period of a 67 Hz voice).
pub(crate) const MAX_VOICED_CUT: usize = 720;
/// Extra stereo-frame headroom to reserve in `SenderChannel::pending` for `stretch`.
pub(crate) const MAX_STRETCH_PAD: usize = MAX_VOICED_CUT + FADE;
/// How alike both sides of a cut must be, as a normalized correlation.
const MIN_MATCH: f32 = 0.85;
/// Mean square below which audio counts as silence (−50 dBFS).
const QUIET_POWER: f32 = 1e-5;

/// Whether interleaved `pcm` is quiet enough to cut or pad anywhere.
pub(crate) fn is_quiet(pcm: &[f32]) -> bool {
    pcm.iter().map(|s| s * s).sum::<f32>() <= QUIET_POWER * pcm.len() as f32
}

/// Cut up to `max_cut` frames from the start of interleaved stereo `pcm` and return how many
/// were cut; the rest moves to the front. The first frame is kept, so the result still
/// continues whatever was played before.
///
/// Silence is cut freely. In sound, exactly one repetition of the waveform is taken out (a pitch
/// period of a voice), and nothing at all where it does not repeat.
pub(crate) fn cut(pcm: &mut [f32], max_cut: usize) -> usize {
    let frames = pcm.len() / 2;
    let longest = max_cut.min(frames.saturating_sub(FADE));
    if longest < MIN_CUT {
        return 0;
    }
    let lag = if is_quiet(&pcm[..(longest + FADE) * 2]) {
        longest
    } else {
        match best_repetition(pcm, longest.min(MAX_VOICED_CUT)) {
            Some(lag) => lag,
            None => return 0,
        }
    };

    for i in 0..FADE {
        let w = (i as f32 + 0.5) / FADE as f32;
        for ch in 0..2 {
            let before = pcm[i * 2 + ch];
            let after = pcm[(lag + i) * 2 + ch];
            pcm[i * 2 + ch] = before + (after - before) * w;
        }
    }
    pcm.copy_within((lag + FADE) * 2..frames * 2, FADE * 2);
    lag
}

/// Lengthen interleaved stereo `pcm` (whose first `valid_frames` stereo frames are valid) by up
/// to `max_stretch` frames without a click, returning how many frames were inserted.
///
/// Silence is padded freely. In sound, one pitch-matched waveform period is duplicated with a
/// 5 ms crossfade, and nothing is changed where the waveform does not repeat cleanly.
pub(crate) fn stretch(pcm: &mut [f32], valid_frames: usize, max_stretch: usize) -> usize {
    let capacity_frames = pcm.len() / 2;
    let room = capacity_frames.saturating_sub(valid_frames);
    let max_add = max_stretch.min(room);
    if max_add < MIN_CUT || valid_frames < FADE + MIN_CUT {
        return 0;
    }
    let avail = valid_frames - FADE;
    let longest = max_add.min(avail);
    if longest < MIN_CUT {
        return 0;
    }

    if is_quiet(&pcm[..valid_frames.min(longest + FADE) * 2]) {
        pcm.copy_within(0..valid_frames * 2, max_add * 2);
        pcm[..max_add * 2].fill(0.0);
        return max_add;
    }

    let Some(lag) = best_repetition(&pcm[..valid_frames * 2], longest.min(MAX_VOICED_CUT)) else {
        return 0;
    };

    // Move `FADE..valid_frames` right by `lag`, leaving `0..lag` intact (continuous with prior
    // audio), then crossfade `lag..lag+FADE` from original `lag..lag+FADE` back into original
    // `0..FADE`. Original index `k` sits at `k` if `k < FADE`, else `k + lag`.
    pcm.copy_within(FADE * 2..valid_frames * 2, (lag + FADE) * 2);
    let mut fade_buf = [0.0_f32; FADE * 2];
    for i in 0..FADE {
        let w = (i as f32 + 0.5) / FADE as f32;
        let orig_after_idx = if lag + i < FADE { lag + i } else { 2 * lag + i };
        for ch in 0..2 {
            let before = pcm[orig_after_idx * 2 + ch];
            let after = pcm[i * 2 + ch];
            fade_buf[i * 2 + ch] = before + (after - before) * w;
        }
    }
    pcm[lag * 2..(lag + FADE) * 2].copy_from_slice(&fade_buf);
    lag
}

/// The offset in `MIN_CUT..=longest` where the waveform best repeats its first `FADE` frames.
fn best_repetition(pcm: &[f32], longest: usize) -> Option<usize> {
    let mono = |i: usize| pcm[i * 2] + pcm[i * 2 + 1];
    let head_power: f32 = (0..FADE).map(|i| mono(i) * mono(i)).sum();
    let mut best = (MIN_MATCH, None);
    for lag in MIN_CUT..=longest {
        let (mut dot, mut power) = (0.0_f32, 0.0_f32);
        for i in 0..FADE {
            let (a, b) = (mono(i), mono(lag + i));
            dot += a * b;
            power += b * b;
        }
        let norm = (head_power * power).sqrt();
        if norm > 0.0 && dot / norm > best.0 {
            best = (dot / norm, Some(lag));
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, amp: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let s = amp * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin();
                [s, s * 0.5]
            })
            .collect()
    }

    fn biggest_step(pcm: &[f32]) -> f32 {
        pcm.as_chunks::<2>()
            .0
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_voiced_cut_takes_out_whole_periods_without_a_click() {
        for hz in [80.0_f32, 120.0, 210.0, 440.0] {
            let mut pcm = tone(hz, 0.5, 1920);
            let smooth = biggest_step(&pcm);
            let cut = cut(&mut pcm, 960);
            assert!(cut >= MIN_CUT, "{hz} Hz: nothing cut");
            let periods = cut as f32 * hz / 48_000.0;
            assert!(
                (periods - periods.round()).abs() < 0.05,
                "{hz} Hz: {periods}"
            );
            let rest = &pcm[..(1920 - cut) * 2];
            assert!(biggest_step(rest) < smooth * 1.1, "{hz} Hz clicks");
            let expected = tone(hz, 0.5, 1920);
            let last = rest.len() - 2;
            assert_eq!(rest[last], expected[1919 * 2], "the end stays put");
        }
    }

    #[test]
    fn silence_is_cut_freely_and_noise_is_left_alone() {
        let mut silence = vec![0.0_f32; 1920 * 2];
        assert_eq!(cut(&mut silence, 960), 960);

        let mut x = 1_u32;
        let noise: Vec<f32> = (0..1920)
            .flat_map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let s = ((x >> 16) as f32 / 32_768.0 - 1.0) * 0.4;
                [s, s]
            })
            .collect();
        let mut pcm = noise.clone();
        assert_eq!(cut(&mut pcm, 960), 0);
        assert_eq!(pcm, noise);
    }

    #[test]
    fn a_voiced_stretch_inserts_whole_periods_without_a_click() {
        for hz in [80.0_f32, 120.0, 210.0, 440.0] {
            let original = tone(hz, 0.5, 1920);
            let smooth = biggest_step(&original);
            let mut pcm = vec![0.0_f32; (1920 + MAX_STRETCH_PAD) * 2];
            pcm[..original.len()].copy_from_slice(&original);
            let added = stretch(&mut pcm, 1920, 960);
            assert!(added >= MIN_CUT, "{hz} Hz: nothing stretched");
            let periods = added as f32 * hz / 48_000.0;
            assert!(
                (periods - periods.round()).abs() < 0.05,
                "{hz} Hz: {periods}"
            );
            let out = &pcm[..(1920 + added) * 2];
            assert!(biggest_step(out) < smooth * 1.15, "{hz} Hz clicks");
            assert_eq!(out[0], original[0], "the start stays continuous");
            assert_eq!(
                out[out.len() - 2],
                original[original.len() - 2],
                "the end stays intact"
            );
        }
    }

    #[test]
    fn too_little_audio_is_never_cut() {
        assert_eq!(cut(&mut tone(200.0, 0.5, 300), 960), 0);
        assert_eq!(cut(&mut tone(200.0, 0.5, 1920), MIN_CUT - 1), 0);
        assert_eq!(cut(&mut [], 960), 0);
    }
}
