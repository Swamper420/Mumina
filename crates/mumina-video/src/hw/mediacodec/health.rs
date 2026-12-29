//! Whether a decoder keeps up, and how far a hot phone is asked to slow down.

use std::time::Duration;

/// Time a decoder may be behind, on balance, before it counts as too slow for the stream.
const PATIENCE: Duration = Duration::from_secs(3);

/// Tells a decoder that falls behind for good from one that had a hiccup.
#[derive(Debug, Default)]
pub struct KeepUp {
    late: Duration,
}

impl KeepUp {
    /// Record one frame, `interval` after the one before, and whether the decoder is behind. False
    /// once it has been behind for too long.
    pub fn observe(&mut self, behind: bool, interval: Duration) -> bool {
        // A pause in the stream is no evidence either way.
        let interval = interval.min(Duration::from_millis(100));
        if behind {
            self.late += interval;
        } else {
            self.late = self.late.saturating_sub(interval);
        }
        self.late < PATIENCE
    }
}

/// How hot the device is, from Android's thermal status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Heat {
    #[default]
    Normal,
    /// The system throttles and the user notices it.
    Severe,
    /// The device is about to protect itself.
    Critical,
}

impl Heat {
    /// From `PowerManager.THERMAL_STATUS_*`.
    #[must_use]
    pub const fn from_status(status: i32) -> Self {
        match status {
            ..=2 => Self::Normal,
            3 => Self::Severe,
            _ => Self::Critical,
        }
    }

    /// Pictures per second worth showing or sending in this state.
    #[must_use]
    pub const fn max_fps(self) -> Option<u32> {
        match self {
            Self::Normal => None,
            Self::Severe => Some(30),
            Self::Critical => Some(15),
        }
    }
}

/// Thins out pictures to a maximum rate, evenly.
#[derive(Debug, Default)]
pub struct Pacer {
    due_us: u64,
}

impl Pacer {
    /// Whether the picture at `timestamp_us` is wanted under `max_fps`.
    pub fn admit(&mut self, timestamp_us: u64, max_fps: Option<u32>) -> bool {
        let Some(fps) = max_fps else {
            self.due_us = 0;
            return true;
        };
        let interval = 1_000_000 / u64::from(fps.max(1));
        // The clock went backwards: a new stream.
        if self.due_us > timestamp_us + 2 * interval {
            self.due_us = 0;
        }
        // Early by a quarter still counts as on time, for sources that jitter.
        if timestamp_us + interval / 4 < self.due_us {
            return false;
        }
        self.due_us = (self.due_us + interval).max(timestamp_us + interval / 2);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hiccup_is_forgiven_and_a_slow_decoder_is_not() {
        for fps in [15u32, 60, 120] {
            let interval = Duration::from_secs(1) / fps;
            let mut k = KeepUp::default();
            for i in 0..2_000 {
                assert!(k.observe(i % 3 == 0, interval));
            }
            let failed = (0..1_000).position(|_| !k.observe(true, interval));
            let secs = failed.expect("too slow for good") as f32 / fps as f32;
            assert!((2.5..3.5).contains(&secs), "{fps} fps: {secs}");
        }
    }

    #[test]
    fn heat_thins_out_pictures_evenly() {
        assert_eq!(Heat::from_status(0).max_fps(), None);
        assert_eq!(Heat::from_status(3).max_fps(), Some(30));
        assert_eq!(Heat::from_status(5).max_fps(), Some(15));
        let count = |src: u64, max| {
            let mut p = Pacer::default();
            (0..src * 4)
                .filter(|i| p.admit(i * 1_000_000 / src, max))
                .count()
        };
        assert_eq!(count(60, None), 240);
        assert!((118..=122).contains(&count(60, Some(30))));
        assert!((118..=122).contains(&count(30, Some(30))), "at the rate");
        assert!((58..=62).contains(&count(30, Some(15))));
        // A restarted clock doesn't block for long.
        let mut p = Pacer::default();
        assert!(p.admit(90_000_000, Some(30)));
        assert!(p.admit(0, Some(30)));
    }
}
