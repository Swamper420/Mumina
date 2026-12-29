//! When the mixer threads mix, and how they wait in between.
//!
//! Waits are only as exact as the system's timer. Windows rounds them up to 15.6 ms, three mix
//! steps, and a busy phone can be as late. So a thread that wakes up late makes up for all it
//! missed at once: the device played that audio whether or not somebody mixed it.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// The ring empties between wake-ups, so look at it at least this often.
const LONGEST_WAIT: Duration = Duration::from_millis(5);
/// After a longer interruption (the computer slept) the missed time is skipped.
const MAX_BEHIND: Duration = Duration::from_millis(100);

pub(crate) struct MixClock {
    step: Duration,
    next: Instant,
}

impl MixClock {
    pub fn new(step: Duration, now: Instant) -> Self {
        Self { step, next: now }
    }

    /// Mix as soon as possible, and on schedule from then on.
    pub fn restart(&mut self, now: Instant) {
        self.next = now;
    }

    /// Whether to mix one step now. Ask again after every step, without waiting, until it says no.
    ///
    /// Steps follow the clock, so that packets get as much time as possible to arrive. With fewer
    /// than `low` frames `queued` the device could run dry before the next step, so it is not
    /// waited for. From `target` on nothing is mixed: that keeps the delay down when the device
    /// plays slower than the clock.
    pub fn due(&mut self, now: Instant, queued: usize, low: usize, target: usize) -> bool {
        if queued >= target {
            if now >= self.next {
                self.next = now + self.step;
            }
            return false;
        }
        if queued < low {
            self.next = now + self.step;
            return true;
        }
        if now < self.next {
            return false;
        }
        self.next += self.step;
        if now.saturating_duration_since(self.next) > MAX_BEHIND {
            self.next = now;
        }
        true
    }

    /// Wait for the next step or, where that costs no precision, a message.
    pub fn wait<T>(&self, rx: &Receiver<T>) -> Result<T, RecvTimeoutError> {
        let wait = self.time_left(Instant::now());
        if cfg!(windows) {
            use std::sync::mpsc::TryRecvError;
            // `sleep` uses a high-resolution timer, `recv_timeout` can't.
            std::thread::sleep(wait);
            rx.try_recv().map_err(|err| match err {
                TryRecvError::Empty => RecvTimeoutError::Timeout,
                TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
            })
        } else {
            rx.recv_timeout(wait)
        }
    }

    fn time_left(&self, now: Instant) -> Duration {
        self.next.saturating_duration_since(now).min(LONGEST_WAIT)
    }
}

/// A device and a mixer thread with imprecise waits, in simulated time.
#[cfg(test)]
pub(super) mod simulation {
    use super::*;

    #[derive(Clone, Copy)]
    pub struct Timing {
        /// Waits end on a multiple of this, like on Windows. Zero: on time.
        pub tick: Duration,
        /// Every hundredth wake-up is this late.
        pub stall: Duration,
    }

    /// Plays for a minute. `levels` returns `(low, target)` and learns whether the device ran dry,
    /// answering with the frames of silence to queue. Returns the interruptions per ten seconds.
    pub fn gaps(
        timing: Timing,
        step_frames: usize,
        callback: usize,
        mut levels: impl FnMut(bool) -> (usize, usize, usize),
    ) -> Vec<u32> {
        let start = Instant::now();
        let frames = |n: usize| Duration::from_nanos(n as u64 * 1_000_000_000 / 48_000);
        // This device's clock is a little fast, so it drains the ring.
        let device_time = |n: usize| frames(n).mul_f64(0.9995);
        let mut clock = MixClock::new(frames(step_frames), start);
        let mut queued = levels(false).1;
        let mut gaps = vec![0; 6];
        let (mut played, mut wakes, mut now) = (0, 0_u32, Duration::ZERO);
        while now < Duration::from_secs(60) {
            let mut ran_dry = false;
            while device_time(played + callback) <= now {
                played += callback;
                ran_dry |= queued < callback;
                queued = queued.saturating_sub(callback);
            }
            // The minute may end during a stall.
            if let Some(gaps) = gaps.get_mut((now.as_secs() / 10) as usize) {
                *gaps += u32::from(ran_dry);
            }
            let (low, target, silence) = levels(ran_dry);
            queued += silence;
            while clock.due(start + now, queued, low, target) {
                queued += step_frames;
            }

            wakes += 1;
            now += clock.time_left(start + now) + Duration::from_micros(80);
            if !timing.tick.is_zero() {
                let ticks = now.as_nanos().div_ceil(timing.tick.as_nanos());
                now = timing.tick * u32::try_from(ticks).unwrap();
            }
            if wakes.is_multiple_of(100) {
                now += timing.stall;
            }
        }
        gaps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: Duration = Duration::from_millis(5);
    const MS: Duration = Duration::from_millis(1);

    /// Steps mixed in one go, each adding 240 frames.
    fn steps(clock: &mut MixClock, now: Instant, mut queued: usize) -> usize {
        let mut steps = 0;
        while clock.due(now, queued, 480, 1200) {
            queued += 240;
            steps += 1;
        }
        steps
    }

    #[test]
    fn a_late_wake_up_makes_up_for_what_was_missed() {
        let start = Instant::now();
        let mut clock = MixClock::new(STEP, start);
        assert_eq!(steps(&mut clock, start, 480), 1);
        assert_eq!(steps(&mut clock, start + MS, 720), 0);
        // Steps were due after 5, 10 and 15 ms.
        assert_eq!(steps(&mut clock, start + 16 * MS, 480), 3);
        // Never more than the target, however late.
        assert_eq!(steps(&mut clock, start + 90 * MS, 480), 3);
    }

    #[test]
    fn a_nearly_empty_ring_is_refilled_without_waiting() {
        let start = Instant::now();
        let mut clock = MixClock::new(STEP, start);
        assert_eq!(steps(&mut clock, start, 0), 2);
        assert_eq!(clock.time_left(start), STEP);
    }

    #[test]
    fn time_spent_asleep_is_not_mixed_without_a_device() {
        let start = Instant::now();
        let mut clock = MixClock::new(STEP, start);
        let now = start + Duration::from_secs(3600);
        let mut steps = 0;
        while clock.due(now, 0, 0, 1) {
            steps += 1;
        }
        assert!((1..=2).contains(&steps), "{steps}");
    }
}
