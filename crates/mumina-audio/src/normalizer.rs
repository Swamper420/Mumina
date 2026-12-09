//! Per-sender automatic voice level normalization for the playback mixer.
//!
//! A slow, speech-gated automatic gain control: each remote sender's long-term speech loudness is
//! tracked and a smoothed gain pulls it toward a common target, so quiet and loud peers end up at
//! a similar level without any manual volume tweaking. The gain only moves while the sender is
//! speaking (silence and the quiet gaps between words never get boosted), rises slowly and falls
//! quickly, and is ramped across each frame so it never produces zipper noise. Allocation-free:
//! it runs on the dedicated playback/mixer OS thread, never inside a `cpal` callback.

/// Live-updatable normalization parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizerConfig {
    pub enabled: bool,
    /// Long-term speech RMS level every sender is pulled toward, in dBFS.
    pub target_dbfs: f32,
    /// Largest boost applied to a quiet sender, in dB.
    pub max_boost_db: f32,
}

impl Default for NormalizerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            target_dbfs: DEFAULT_TARGET_DBFS,
            max_boost_db: DEFAULT_MAX_BOOST_DB,
        }
    }
}

impl NormalizerConfig {
    /// Normalization switched off (unity gain for every sender).
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Self::default()
        }
    }

    /// Clamp to the supported ranges, replacing non-finite values with the defaults.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let target = if self.target_dbfs.is_finite() {
            self.target_dbfs
        } else {
            DEFAULT_TARGET_DBFS
        };
        let boost = if self.max_boost_db.is_finite() {
            self.max_boost_db
        } else {
            DEFAULT_MAX_BOOST_DB
        };
        Self {
            enabled: self.enabled,
            target_dbfs: target.clamp(MIN_TARGET_DBFS, MAX_TARGET_DBFS),
            max_boost_db: boost.clamp(0.0, MAX_BOOST_LIMIT_DB),
        }
    }
}

pub const DEFAULT_TARGET_DBFS: f32 = -20.0;
pub const DEFAULT_MAX_BOOST_DB: f32 = 18.0;
pub const MIN_TARGET_DBFS: f32 = -30.0;
pub const MAX_TARGET_DBFS: f32 = -12.0;
pub const MAX_BOOST_LIMIT_DB: f32 = 30.0;

/// Loud senders are turned down by at most this much.
const MAX_CUT_DB: f32 = 12.0;
/// Frames quieter than this never count as speech.
const SPEECH_GATE_DBFS: f32 = -55.0;
/// Frames this far below the *short-term* level (word tails, breaths) are ignored. Gating against
/// the short-term level, not the long-term estimate, matters: after a shout the long-term level
/// sits far above normal speech, and gating against it would reject every later frame and keep
/// the sender turned down for good.
const RELATIVE_GATE_DB: f32 = 15.0;
/// Time constant of the short-term level the relative gate compares against.
const GATE_TIME_CONSTANT_S: f32 = 0.4;
/// Time constant of the long-term speech level estimate.
const LEVEL_TIME_CONSTANT_S: f32 = 1.5;
/// Gain slew rates: boost slowly so noise bursts cannot pump, cut quickly to tame shouting.
const BOOST_RATE_DB_PER_S: f32 = 8.0;
const CUT_RATE_DB_PER_S: f32 = 30.0;
/// The normalization gain never pushes a frame's peak above −1 dBFS on its own.
const PEAK_CEILING: f32 = 0.891;
const SILENT_DBFS: f32 = -120.0;

/// Normalization state for one remote sender.
#[derive(Debug, Clone)]
pub struct VoiceNormalizer {
    /// Smoothed speech level in dBFS. Averaged in dB rather than power so one shout cannot
    /// dominate the estimate: it falls back as fast as it rose once normal speech resumes.
    speech_level_db: f32,
    speech_frames: u32,
    /// Short-term mean-square power of frames above the absolute gate, for the relative gate.
    gate_power: f32,
    /// Smoothed normalization gain in dB (before the per-frame peak guard).
    gain_db: f32,
    /// Linear gain applied at the end of the previous frame, the start of the next ramp.
    applied_gain: f32,
}

impl Default for VoiceNormalizer {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceNormalizer {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            speech_level_db: SILENT_DBFS,
            speech_frames: 0,
            gate_power: 0.0,
            gain_db: 0.0,
            applied_gain: 1.0,
        }
    }

    /// Current smoothed normalization gain in dB (0 when disabled or before any speech).
    #[must_use]
    pub fn gain_db(&self) -> f32 {
        self.gain_db
    }

    /// Analyse and scale one interleaved stereo frame in place. `speaking` is the sender's voice
    /// activity for this frame: the level estimate and gain only adapt while it is set.
    pub fn process(
        &mut self,
        config: &NormalizerConfig,
        frame: &mut [f32],
        frame_secs: f32,
        speaking: bool,
    ) {
        if frame.len() < 2 {
            return;
        }
        if !config.enabled {
            // Glide back to unity so switching normalization off mid-sentence never clicks.
            self.gain_db = 0.0;
            self.ramp(frame, 1.0);
            return;
        }

        let mut sum_sq = 0.0_f32;
        let mut peak = 0.0_f32;
        for &s in frame.iter() {
            if s.is_finite() {
                sum_sq += s * s;
                peak = peak.max(s.abs());
            }
        }
        let power = sum_sq / frame.len() as f32;
        let level_db = power_db(power);

        let voiced = speaking && level_db > SPEECH_GATE_DBFS;
        if voiced {
            let alpha = if self.gate_power > 0.0 {
                frame_secs / GATE_TIME_CONSTANT_S
            } else {
                1.0
            };
            self.gate_power += alpha * (power - self.gate_power);
        }
        let is_speech = voiced && level_db > power_db(self.gate_power) - RELATIVE_GATE_DB;
        if is_speech {
            self.speech_frames = self.speech_frames.saturating_add(1);
            // Running mean for the first second or so, then an exponential average: the first
            // words settle the level quickly instead of waiting out the full time constant.
            let alpha = (1.0 / self.speech_frames as f32).max(frame_secs / LEVEL_TIME_CONSTANT_S);
            self.speech_level_db += alpha * (level_db - self.speech_level_db);

            let desired = (config.target_dbfs - self.speech_level_db)
                .clamp(-MAX_CUT_DB, config.max_boost_db.max(0.0));
            let delta = (desired - self.gain_db).clamp(
                -CUT_RATE_DB_PER_S * frame_secs,
                BOOST_RATE_DB_PER_S * frame_secs,
            );
            self.gain_db += delta;
        }

        let mut target = db_to_gain(self.gain_db);
        if peak > 0.0 && peak * target > PEAK_CEILING {
            // Never let the boost itself clip; turning loud senders down is left to the gain.
            target = target.min((PEAK_CEILING / peak).max(1.0));
        }
        self.ramp(frame, target);
    }

    /// Scale `frame` with a linear gain ramp from the previous frame's gain to `target`.
    fn ramp(&mut self, frame: &mut [f32], target: f32) {
        let start = self.applied_gain;
        let pairs = frame.as_chunks_mut::<2>().0;
        let n = pairs.len().max(1) as f32;
        let step = (target - start) / n;
        let mut g = start;
        for pair in pairs {
            g += step;
            pair[0] *= g;
            pair[1] *= g;
        }
        self.applied_gain = target;
    }
}

#[inline]
fn power_db(power: f32) -> f32 {
    if power > 0.0 {
        (10.0 * power.log10()).max(SILENT_DBFS)
    } else {
        SILENT_DBFS
    }
}

#[inline]
fn db_to_gain(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: usize = 960;
    const FRAME_SECS: f32 = 0.02;

    /// Stereo 440 Hz sine whose RMS is `rms_dbfs`.
    fn sine_frame(rms_dbfs: f32, phase: &mut f32) -> Vec<f32> {
        let amp = db_to_gain(rms_dbfs) * std::f32::consts::SQRT_2;
        let mut out = Vec::with_capacity(FRAME * 2);
        for _ in 0..FRAME {
            let s = amp * phase.sin();
            *phase += 2.0 * std::f32::consts::PI * 440.0 / 48_000.0;
            out.push(s);
            out.push(s);
        }
        out
    }

    fn rms_db(frame: &[f32]) -> f32 {
        power_db(frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32)
    }

    fn run(norm: &mut VoiceNormalizer, cfg: &NormalizerConfig, dbfs: f32, secs: f32) -> f32 {
        let mut phase = 0.0;
        let mut last = 0.0;
        for _ in 0..(secs / FRAME_SECS) as usize {
            let mut frame = sine_frame(dbfs, &mut phase);
            norm.process(cfg, &mut frame, FRAME_SECS, true);
            assert!(frame.iter().all(|s| s.is_finite()));
            last = rms_db(&frame);
        }
        last
    }

    #[test]
    fn quiet_sender_is_boosted_to_target() {
        let cfg = NormalizerConfig::default();
        let mut norm = VoiceNormalizer::new();
        let out = run(&mut norm, &cfg, -32.0, 6.0);
        assert!((out - cfg.target_dbfs).abs() < 0.5, "output {out} dBFS");
        assert!((norm.gain_db() - 12.0).abs() < 0.5);
    }

    #[test]
    fn boost_is_capped_by_max_boost() {
        let cfg = NormalizerConfig {
            max_boost_db: 6.0,
            ..NormalizerConfig::default()
        };
        let mut norm = VoiceNormalizer::new();
        let out = run(&mut norm, &cfg, -40.0, 6.0);
        assert!((out - -34.0).abs() < 0.5, "output {out} dBFS");
    }

    #[test]
    fn loud_sender_is_turned_down() {
        let cfg = NormalizerConfig::default();
        let mut norm = VoiceNormalizer::new();
        let out = run(&mut norm, &cfg, -12.0, 3.0);
        assert!((out - cfg.target_dbfs).abs() < 0.5, "output {out} dBFS");
    }

    /// Regression: a shout used to latch the speech level high, so the relative gate then
    /// rejected all normal speech and the sender stayed turned down until restart.
    #[test]
    fn gain_recovers_after_a_shout() {
        let cfg = NormalizerConfig::default();
        let mut norm = VoiceNormalizer::new();
        run(&mut norm, &cfg, -26.0, 6.0);
        let normal_gain = norm.gain_db();
        assert!((normal_gain - 6.0).abs() < 0.5);
        run(&mut norm, &cfg, -3.0, 3.0);
        assert!(
            norm.gain_db() < -10.0,
            "shout should be cut, gain={}",
            norm.gain_db()
        );
        let out = run(&mut norm, &cfg, -26.0, 8.0);
        assert!(
            (norm.gain_db() - normal_gain).abs() < 0.5,
            "gain should recover to {normal_gain} dB, got {}",
            norm.gain_db()
        );
        assert!((out - cfg.target_dbfs).abs() < 0.5, "output {out} dBFS");
    }

    #[test]
    fn silence_and_non_speech_hold_the_gain() {
        let cfg = NormalizerConfig::default();
        let mut norm = VoiceNormalizer::new();
        run(&mut norm, &cfg, -30.0, 6.0);
        let settled = norm.gain_db();
        // Quiet noise between words, and the sender going silent, must not raise the gain.
        let mut phase = 0.0;
        for _ in 0..200 {
            let mut noise = sine_frame(-60.0, &mut phase);
            norm.process(&cfg, &mut noise, FRAME_SECS, true);
            let mut silent = vec![0.0; FRAME * 2];
            norm.process(&cfg, &mut silent, FRAME_SECS, false);
        }
        assert!((norm.gain_db() - settled).abs() < 1e-3);
    }

    #[test]
    fn boost_never_pushes_peaks_past_ceiling() {
        let cfg = NormalizerConfig::default();
        let mut norm = VoiceNormalizer::new();
        run(&mut norm, &cfg, -38.0, 6.0);
        assert!(norm.gain_db() > 15.0);
        // A sudden loud burst at full boost: after the ramp frame, peaks stay below −1 dBFS.
        let mut phase = 0.0;
        for i in 0..3 {
            let mut burst = sine_frame(-10.0, &mut phase);
            norm.process(&cfg, &mut burst, FRAME_SECS, true);
            if i > 0 {
                let peak = burst.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
                assert!(peak <= PEAK_CEILING + 1e-4, "peak {peak}");
            }
        }
    }

    #[test]
    fn disabled_glides_back_to_unity() {
        let mut norm = VoiceNormalizer::new();
        run(&mut norm, &NormalizerConfig::default(), -36.0, 6.0);
        let off = NormalizerConfig::disabled();
        let mut phase = 0.0;
        let mut frame = sine_frame(-36.0, &mut phase);
        norm.process(&off, &mut frame, FRAME_SECS, true);
        let mut frame = sine_frame(-36.0, &mut phase);
        let before = frame.clone();
        norm.process(&off, &mut frame, FRAME_SECS, true);
        assert_eq!(frame, before);
    }

    #[test]
    fn sanitized_clamps_ranges() {
        let cfg = NormalizerConfig {
            enabled: true,
            target_dbfs: f32::NAN,
            max_boost_db: 99.0,
        }
        .sanitized();
        assert_eq!(cfg.target_dbfs, DEFAULT_TARGET_DBFS);
        assert_eq!(cfg.max_boost_db, MAX_BOOST_LIMIT_DB);
    }
}
