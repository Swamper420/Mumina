//! Frame pacing for backends that take pictures on demand.

use std::time::{Duration, Instant};

/// Deadlines on a fixed grid, so sleeping a little too long once does not lower the rate.
#[derive(Debug)]
pub struct FramePacer {
    period: Duration,
    next: Option<Instant>,
}

impl FramePacer {
    #[must_use]
    pub fn new(fps: u8) -> Self {
        Self {
            period: Duration::from_secs(1) / u32::from(fps.max(1)),
            next: None,
        }
    }

    #[must_use]
    pub const fn period(&self) -> Duration {
        self.period
    }

    /// Sleep until the next frame is due. `false` if that is more than `timeout` away, having
    /// slept for `timeout`.
    pub fn wait(&mut self, timeout: Duration) -> bool {
        let now = Instant::now();
        let left = self.remaining(now);
        if left > timeout {
            std::thread::sleep(timeout);
            return false;
        }
        if !left.is_zero() {
            std::thread::sleep(left);
        }
        self.advance(now + left);
        true
    }

    /// For sources that send pictures by themselves: sleep until one may be taken, which is up to
    /// half a period early because they don't keep to this grid. Call [`Self::took`] with every
    /// picture. `false` if it is not time yet after `timeout`.
    pub fn wait_for_push(&self, timeout: Duration) -> bool {
        let left = self
            .remaining(Instant::now())
            .saturating_sub(self.period / 2);
        std::thread::sleep(left.min(timeout));
        left <= timeout
    }

    /// A picture was taken after [`Self::wait_for_push`].
    pub fn took(&mut self) {
        self.advance(Instant::now());
    }

    fn remaining(&self, now: Instant) -> Duration {
        self.next
            .map_or(Duration::ZERO, |next| next.saturating_duration_since(now))
    }

    /// A frame is being taken at `now`.
    fn advance(&mut self, now: Instant) {
        let next = self.next.unwrap_or(now) + self.period;
        // More than a frame behind: start over rather than rushing out the missed ones.
        self.next = Some(if next + self.period < now {
            now + self.period
        } else {
            next
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadlines_stay_on_the_grid_when_sleeps_overrun() {
        let mut pacer = FramePacer::new(120);
        let start = Instant::now();
        let mut now = start;
        for frame in 0..1200u32 {
            now += pacer.remaining(now) + Duration::from_micros(900);
            pacer.advance(now);
            let ideal = start + pacer.period * frame;
            assert!(
                now - ideal < Duration::from_millis(2),
                "frame {frame} is late"
            );
        }
        // 1000 / 120 rounded to whole milliseconds would be 4 % off here.
        assert!((now - start).as_secs_f64() - 1199.0 / 120.0 < 0.002);
    }

    #[test]
    fn a_long_stall_does_not_cause_a_burst() {
        let mut pacer = FramePacer::new(60);
        let start = Instant::now();
        pacer.advance(start);
        let late = start + Duration::from_secs(1);
        assert_eq!(pacer.remaining(late), Duration::ZERO);
        pacer.advance(late);
        assert_eq!(pacer.remaining(late), pacer.period);
    }

    #[test]
    fn a_short_timeout_reports_not_due() {
        let mut pacer = FramePacer::new(1);
        assert!(pacer.wait(Duration::ZERO));
        assert!(!pacer.wait(Duration::from_millis(1)));
    }
}
