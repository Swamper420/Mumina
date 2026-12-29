//! Whether the picture differs from the last one handed out.

use std::time::{Duration, Instant};

use super::Placed;

/// Tracks changes of the desktop image and the pointer between frames.
#[derive(Debug, Default)]
pub struct Damage {
    have_image: bool,
    image_changed: bool,
    /// The pointer in the last delivered frame, `None` if it had none.
    shown: Option<Placed>,
    changed_at: Option<Instant>,
    last_stamp: Option<Instant>,
}

impl Damage {
    /// There is a new desktop image, presented at `at`.
    pub fn image(&mut self, at: Instant) {
        self.have_image = true;
        self.image_changed = true;
        self.changed(at);
    }

    /// The pointer moved or changed at `at`. Only makes a frame due if that is visible.
    pub fn pointer(&mut self, at: Instant) {
        self.changed(at);
    }

    fn changed(&mut self, at: Instant) {
        self.changed_at = Some(self.changed_at.map_or(at, |t| t.max(at)));
    }

    /// The same state after the desktop image was lost: nothing is due until there is a new one.
    #[must_use]
    pub fn without_image(&self) -> Self {
        Self {
            last_stamp: self.last_stamp,
            ..Self::default()
        }
    }

    /// Whether a frame with the pointer at `pointer` would differ from the last one. Stays true
    /// until [`Self::delivered`], so a frame nobody could take yet is not lost.
    #[must_use]
    pub fn frame_due(&self, pointer: Option<Placed>) -> bool {
        self.have_image && (self.image_changed || pointer != self.shown)
    }

    /// A frame went out. Returns its time: when the change happened, always later than the
    /// frame before.
    pub fn delivered(&mut self, pointer: Option<Placed>, now: Instant) -> Instant {
        self.image_changed = false;
        self.shown = pointer;
        let mut stamp = self.changed_at.take().unwrap_or(now).min(now);
        if let Some(last) = self.last_stamp {
            stamp = stamp.max(last + Duration::from_micros(1));
        }
        self.last_stamp = Some(stamp);
        stamp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Option<Placed> = Some(Placed {
        x: 5,
        y: 6,
        shape: 1,
    });

    fn moved(x: i32) -> Option<Placed> {
        Some(Placed { x, y: 6, shape: 1 })
    }

    #[test]
    fn nothing_is_due_before_the_first_image_or_without_a_change() {
        let now = Instant::now();
        let mut damage = Damage::default();
        damage.pointer(now);
        assert!(!damage.frame_due(AT), "a pointer without a desktop");
        damage.image(now);
        assert!(damage.frame_due(None));
        damage.delivered(AT, now);
        assert!(!damage.frame_due(AT));
        // Windows also reports the pointer when it did not move.
        damage.pointer(now);
        assert!(!damage.frame_due(AT));
    }

    #[test]
    fn pointer_only_changes_make_frames() {
        let now = Instant::now();
        let mut damage = Damage::default();
        damage.image(now);
        damage.delivered(AT, now);
        assert!(damage.frame_due(moved(9)), "moved");
        damage.delivered(moved(9), now);
        assert!(damage.frame_due(None), "vanished");
        damage.delivered(None, now);
        assert!(!damage.frame_due(None), "moving on another monitor");
        let other = Some(Placed {
            shape: 2,
            ..AT.expect("place")
        });
        damage.delivered(AT, now);
        assert!(damage.frame_due(other), "new shape");
    }

    #[test]
    fn an_undelivered_change_stays_due() {
        let now = Instant::now();
        let mut damage = Damage::default();
        damage.image(now);
        for _ in 0..3 {
            assert!(damage.frame_due(AT));
        }
        damage.delivered(AT, now);
        assert!(!damage.frame_due(AT));
    }

    #[test]
    fn a_lost_image_is_never_shown_again() {
        let now = Instant::now();
        let mut damage = Damage::default();
        damage.image(now);
        let first = damage.delivered(AT, now);
        damage.image(now);
        let mut damage = damage.without_image();
        damage.pointer(now);
        assert!(!damage.frame_due(moved(9)));
        damage.image(now);
        assert!(damage.frame_due(AT));
        assert!(damage.delivered(AT, now) > first, "time goes on");
    }

    #[test]
    fn stamps_are_the_time_of_the_change_and_always_grow() {
        let start = Instant::now();
        let ms = |n| start + Duration::from_millis(n);
        let mut damage = Damage::default();
        damage.image(ms(10));
        assert_eq!(damage.delivered(None, ms(14)), ms(10));
        // Image and pointer changed: the later one counts, in whatever order they are reported.
        damage.pointer(ms(25));
        damage.image(ms(20));
        assert_eq!(damage.delivered(AT, ms(26)), ms(25));
        // An older time than the last frame's, and one from the future.
        damage.image(ms(24));
        assert_eq!(
            damage.delivered(AT, ms(27)),
            ms(25) + Duration::from_micros(1)
        );
        damage.image(ms(90));
        assert_eq!(damage.delivered(AT, ms(40)), ms(40));
    }
}
