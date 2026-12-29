//! Smooth volume changes: the speaker glides to a new volume instead of jumping there.

/// Share of the remaining distance covered per 20 ms frame, so a glide eases into its target.
const EASE: f32 = 0.2;
/// Largest volume change per 20 ms frame, on the 0–1 slider scale (0 to 100% takes about 0.7 s).
const MAX_STEP: f32 = 0.03;
/// Closer than this counts as arrived.
const ARRIVED: f32 = 0.002;

/// Convert a 0–100 user volume percentage into a perceptual linear amplitude gain (`0.0..=1.0`).
#[must_use]
pub fn volume_pct_to_gain(pct: u8) -> f32 {
    level_to_gain(f32::from(pct.min(100)) / 100.0)
}

fn level_to_gain(level: f32) -> f32 {
    level.powf(1.5)
}

/// The volume being heard right now. It moves along the slider scale, so every part of a glide
/// sounds equally fast.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VolumeGlide {
    level: f32,
}

impl VolumeGlide {
    pub(crate) const fn full() -> Self {
        Self { level: 1.0 }
    }

    /// Take `pct` at once (nothing was audible, so there is nothing to glide from).
    pub(crate) fn snap(&mut self, pct: u8) {
        self.level = f32::from(pct.min(100)) / 100.0;
    }

    /// Move one 20 ms frame toward `pct`.
    pub(crate) fn step(&mut self, pct: u8) {
        let target = f32::from(pct.min(100)) / 100.0;
        let left = target - self.level;
        if left.abs() <= ARRIVED {
            self.level = target;
        } else {
            self.level += (left * EASE).clamp(-MAX_STEP, MAX_STEP);
        }
    }

    pub(crate) fn gain(self) -> f32 {
        level_to_gain(self.level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames until `glide` settles at `pct`, checking that every step is small and forward.
    fn glide_to(glide: &mut VolumeGlide, pct: u8) -> usize {
        let target = volume_pct_to_gain(pct);
        let rising = target > glide.gain();
        for frame in 1..500 {
            let before = glide.gain();
            glide.step(pct);
            let change = glide.gain() - before;
            assert!(change.abs() < 0.05, "a jump of {change} at frame {frame}");
            assert!(change == 0.0 || (change > 0.0) == rising, "wrong way");
            if glide.gain() == target {
                return frame;
            }
        }
        panic!("never arrived at {pct}%");
    }

    #[test]
    fn volume_glides_without_jumps_and_arrives() {
        let mut glide = VolumeGlide::full();
        let full_range = glide_to(&mut glide, 0) * 20;
        assert!((500..1200).contains(&full_range), "{full_range} ms");
        assert_eq!(glide.gain(), 0.0, "muting ends in silence");
        glide_to(&mut glide, 100);
        let small = glide_to(&mut glide, 95) * 20;
        assert!(small < 500, "{small} ms for a small change");
        // Changing course halfway continues from where it is.
        for _ in 0..5 {
            glide.step(20);
        }
        glide_to(&mut glide, 90);
        glide.snap(30);
        assert_eq!(glide.gain(), volume_pct_to_gain(30));
    }

    #[test]
    fn gain_is_perceptual() {
        assert_eq!(volume_pct_to_gain(0), 0.0);
        assert_eq!(volume_pct_to_gain(100), 1.0);
        assert_eq!(volume_pct_to_gain(200), 1.0);
        assert!(volume_pct_to_gain(50) < 0.5);
    }
}
