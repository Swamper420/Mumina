//! VAD auto-calibration: derive open/close thresholds from a measured noise floor and speech level.
//!
//! The desktop UI samples the live post-denoise input RMS (the same signal the VAD gate sees)
//! during a short "stay quiet" phase and a "speak normally" phase, then asks this module for
//! thresholds. Keeping the math here keeps it headless and unit-tested.

use serde::{Deserialize, Serialize};

use crate::ClientError;

/// Minimum number of level samples required per calibration phase (~0.5 s of 60 ms telemetry).
pub const MIN_CALIBRATION_SAMPLES: usize = 8;

const MIN_DB: f32 = -80.0;
const MAX_DB: f32 = 0.0;
/// Below this speech-over-noise separation, VAD cannot tell speech from background reliably.
const GOOD_SEPARATION_DB: f32 = 9.0;
const NO_SPEECH_SEPARATION_DB: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VadCalibrationQuality {
    /// Speech is clearly above background noise.
    Good,
    /// Speech is only slightly louder than background noise; VAD may chop or leak.
    LowSeparation,
    /// Speech phase was barely louder than the quiet phase (mic muted, wrong device, too quiet).
    NoSpeechDetected,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VadCalibrationResult {
    pub noise_floor_db: f32,
    pub speech_level_db: f32,
    pub open_threshold_db: f32,
    pub close_threshold_db: f32,
    pub quality: VadCalibrationQuality,
}

/// Suggest VAD thresholds from RMS dBFS samples captured while quiet and while speaking.
pub fn suggest_vad_thresholds(
    noise_levels_db: &[f32],
    speech_levels_db: &[f32],
) -> Result<VadCalibrationResult, ClientError> {
    let noise = clean_levels(noise_levels_db);
    let speech = clean_levels(speech_levels_db);
    if noise.len() < MIN_CALIBRATION_SAMPLES || speech.len() < MIN_CALIBRATION_SAMPLES {
        return Err(ClientError::InvalidInput(format!(
            "VAD calibration needs at least {MIN_CALIBRATION_SAMPLES} level samples per phase \
             (got {} quiet, {} speech); is the microphone running?",
            noise.len(),
            speech.len()
        )));
    }

    // Upper noise percentile so occasional background bumps stay below the gate.
    let noise_floor_db = percentile(&noise, 0.9);
    // Speech contains pauses between words; the upper quartile tracks actual voiced frames.
    let speech_level_db = percentile(&speech, 0.75);
    let separation = speech_level_db - noise_floor_db;

    let (quality, open) = if separation < NO_SPEECH_SEPARATION_DB {
        (
            VadCalibrationQuality::NoSpeechDetected,
            noise_floor_db + 6.0,
        )
    } else if separation < GOOD_SEPARATION_DB {
        (
            VadCalibrationQuality::LowSeparation,
            noise_floor_db + separation * 0.5,
        )
    } else {
        // 40% of the way from noise to speech, at least 6 dB above noise and 3 dB below speech.
        let margin = (separation * 0.4).clamp(6.0, separation - 3.0).min(18.0);
        (VadCalibrationQuality::Good, noise_floor_db + margin)
    };

    let open_threshold_db = open.round().clamp(MIN_DB, MAX_DB);
    let close_gap = if quality == VadCalibrationQuality::Good {
        6.0
    } else {
        3.0
    };
    let close_threshold_db = (open_threshold_db - close_gap)
        .max((noise_floor_db + 2.0).round())
        .min(open_threshold_db)
        .clamp(MIN_DB, open_threshold_db);

    Ok(VadCalibrationResult {
        noise_floor_db,
        speech_level_db,
        open_threshold_db,
        close_threshold_db,
        quality,
    })
}

fn clean_levels(levels: &[f32]) -> Vec<f32> {
    let mut out: Vec<f32> = levels
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(-100.0, MAX_DB))
        .collect();
    out.sort_by(f32::total_cmp);
    out
}

/// Nearest-rank percentile of an already-sorted, non-empty slice.
fn percentile(sorted: &[f32], p: f32) -> f32 {
    let last = sorted.len() - 1;
    let idx = ((last as f32) * p).round() as usize;
    sorted[idx.min(last)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(base: f32, jitter: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| base + jitter * (((i * 7) % 11) as f32 / 10.0 - 0.5))
            .collect()
    }

    #[test]
    fn clear_speech_places_thresholds_between_noise_and_speech() {
        let noise = series(-60.0, 4.0, 50);
        let mut speech = series(-24.0, 6.0, 40);
        speech.extend(series(-58.0, 4.0, 20)); // pauses between words
        let r = suggest_vad_thresholds(&noise, &speech).expect("calibrate");

        assert_eq!(r.quality, VadCalibrationQuality::Good);
        assert!(r.open_threshold_db > r.noise_floor_db + 5.0, "{r:?}");
        assert!(r.open_threshold_db < r.speech_level_db - 2.0, "{r:?}");
        assert!(r.close_threshold_db < r.open_threshold_db, "{r:?}");
        assert!(r.close_threshold_db > r.noise_floor_db, "{r:?}");
    }

    #[test]
    fn low_separation_is_flagged() {
        let noise = series(-40.0, 2.0, 30);
        let speech = series(-34.0, 2.0, 30);
        let r = suggest_vad_thresholds(&noise, &speech).expect("calibrate");
        assert_eq!(r.quality, VadCalibrationQuality::LowSeparation);
        assert!(r.open_threshold_db > r.noise_floor_db);
        assert!(r.close_threshold_db <= r.open_threshold_db);
    }

    #[test]
    fn silent_speech_phase_reports_no_speech() {
        let noise = series(-62.0, 2.0, 30);
        let speech = series(-61.0, 2.0, 30);
        let r = suggest_vad_thresholds(&noise, &speech).expect("calibrate");
        assert_eq!(r.quality, VadCalibrationQuality::NoSpeechDetected);
    }

    #[test]
    fn too_few_or_non_finite_samples_are_rejected() {
        let noise = vec![f32::NAN; 40];
        let speech = series(-20.0, 2.0, 40);
        assert!(suggest_vad_thresholds(&noise, &speech).is_err());
        assert!(suggest_vad_thresholds(&series(-60.0, 1.0, 3), &speech).is_err());
    }

    #[test]
    fn thresholds_stay_in_settings_range() {
        let noise = series(-100.0, 0.0, 20);
        let speech = series(-1.0, 0.0, 20);
        let r = suggest_vad_thresholds(&noise, &speech).expect("calibrate");
        assert!((MIN_DB..=MAX_DB).contains(&r.open_threshold_db));
        assert!((MIN_DB..=r.open_threshold_db).contains(&r.close_threshold_db));
    }
}
