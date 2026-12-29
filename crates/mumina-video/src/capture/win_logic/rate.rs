//! How many frames per second a display shows and a backend can take.

use std::time::Duration;

/// Highest rate a share can ask for.
const MAX_FPS: f64 = 120.0;
/// Part of the frame period that taking the picture may use up.
const BUSY: f64 = 0.8;

/// Windows cuts rates like 59.94 Hz down to 59. Undo that for the usual ones.
#[must_use]
pub fn nominal_hz(hz: u32) -> Option<u16> {
    let usual = |v: u32| v.is_multiple_of(5) || v.is_multiple_of(12);
    // 0 and 1 stand for "the default of the hardware".
    let hz = u16::try_from(hz).ok().filter(|&hz| hz > 1)?;
    let raw = u32::from(hz);
    Some(if !usual(raw) && usual(raw + 1) {
        hz + 1
    } else {
        hz
    })
}

/// Measured cost of taking one picture through CPU memory.
#[derive(Debug, Default)]
pub struct Throughput {
    seconds: Option<f64>,
}

impl Throughput {
    /// One picture took `spent` of work, not counting waits. The first few count as they are,
    /// later ones move the average slowly.
    pub fn add(&mut self, spent: Duration) {
        let spent = spent.as_secs_f64();
        self.seconds = Some(
            self.seconds
                .map_or(spent, |mean| mean + (spent - mean) * 0.1),
        );
    }

    /// Start over, e.g. at another picture size.
    pub fn clear(&mut self) {
        self.seconds = None;
    }

    /// Highest rate that is both shown by the display and sustained by the backend. `None` if
    /// neither is known.
    #[must_use]
    pub fn max_fps(&self, refresh_hz: Option<u16>) -> Option<u8> {
        let measured = self.seconds.map(|s| BUSY / s.max(1e-6));
        let fps = match (refresh_hz.map(f64::from), measured) {
            (Some(display), Some(backend)) => display.min(backend),
            (Some(one), None) | (None, Some(one)) => one,
            (None, None) => return None,
        };
        // In range because of the clamp.
        Some(fps.clamp(1.0, MAX_FPS) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ntsc_rates_are_rounded_up_and_others_kept() {
        for (raw, nominal) in [
            (23, 24),
            (24, 24),
            (29, 30),
            (50, 50),
            (59, 60),
            (60, 60),
            (74, 75),
            (119, 120),
            (143, 144),
            (144, 144),
            (164, 165),
            (239, 240),
            (360, 360),
        ] {
            assert_eq!(nominal_hz(raw), Some(nominal), "{raw}");
        }
        assert_eq!(nominal_hz(0), None);
        assert_eq!(nominal_hz(1), None);
        assert_eq!(nominal_hz(u32::MAX), None);
    }

    #[test]
    fn the_slower_of_display_and_backend_counts() {
        let mut cost = Throughput::default();
        assert_eq!(cost.max_fps(None), None);
        assert_eq!(cost.max_fps(Some(60)), Some(60));
        assert_eq!(cost.max_fps(Some(240)), Some(120));
        cost.add(Duration::from_millis(20));
        assert_eq!(cost.max_fps(Some(60)), Some(40));
        assert_eq!(cost.max_fps(None), Some(40));
        cost.clear();
        cost.add(Duration::from_millis(1));
        assert_eq!(cost.max_fps(Some(60)), Some(60));
        cost.add(Duration::from_secs(60));
        assert_eq!(cost.max_fps(Some(60)), Some(1));
    }

    #[test]
    fn one_slow_picture_does_not_halve_the_rate() {
        let mut cost = Throughput::default();
        for _ in 0..20 {
            cost.add(Duration::from_millis(5));
        }
        cost.add(Duration::from_millis(30));
        assert!(cost.max_fps(Some(120)).is_some_and(|fps| fps > 90));
    }
}
