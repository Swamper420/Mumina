//! Coming back after Windows ended Desktop Duplication.
//!
//! That is a normal event: it happens at every change of the display mode, when a UAC prompt or
//! the lock screen comes up, and when the graphics driver restarts.

use std::time::{Duration, Instant};

const E_ACCESSDENIED: u32 = 0x8007_0005;
const UNSUPPORTED: u32 = 0x887A_0004;
const DEVICE_REMOVED: u32 = 0x887A_0005;
const DEVICE_HUNG: u32 = 0x887A_0006;
const DEVICE_RESET: u32 = 0x887A_0007;
const DRIVER_INTERNAL_ERROR: u32 = 0x887A_0020;
const SESSION_DISCONNECTED: u32 = 0x887A_0028;

/// How long to keep trying before another capture method takes over.
const PATIENCE: Duration = Duration::from_secs(10);
/// The same if the graphics card says that it cannot do it at all.
const PATIENCE_UNSUPPORTED: Duration = Duration::from_secs(2);
/// Between looks at whether the user is back from the lock screen or UAC prompt.
const LOCKED_POLL: Duration = Duration::from_millis(250);

/// What to do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Nothing is wrong.
    Capture,
    /// Too early for another attempt.
    Wait(Duration),
    /// Start duplication again on the same device.
    Duplicate,
    /// Look for the display again and start over with a new device.
    Reopen,
    /// It will not come back.
    GiveUp,
}

#[derive(Debug, Clone, Copy)]
struct Outage {
    /// Start of the time that counts against the patience.
    since: Instant,
    failures: u32,
    retry_at: Instant,
    reopen: bool,
    last: u32,
}

/// Retry schedule. Feed it every outcome and do what [`Self::next`] says.
#[derive(Debug, Default)]
pub struct Recovery {
    outage: Option<Outage>,
    /// Duplication runs again, but has not delivered anything yet.
    restarted: bool,
}

impl Recovery {
    /// Duplication ended, or did not start, with `hr`.
    pub fn failed(&mut self, now: Instant, hr: u32) {
        let first = self.outage.is_none();
        let mut outage = self.outage.unwrap_or(Outage {
            since: now,
            failures: 0,
            retry_at: now,
            reopen: false,
            last: hr,
        });
        self.restarted = false;
        outage.last = hr;
        if hr == E_ACCESSDENIED || hr == SESSION_DISCONNECTED {
            // The user is at the lock screen or a UAC prompt, for as long as they like.
            outage.since = now;
            outage.failures = 0;
            outage.retry_at = now + LOCKED_POLL;
            outage.reopen = false;
        } else {
            // The first loss is usually just a mode change: try the same device at once.
            let delay = match outage.failures {
                0 => 0,
                n => 25u64 << n.min(4),
            };
            outage.retry_at = now + Duration::from_millis(delay);
            outage.failures = outage.failures.saturating_add(1);
            outage.reopen = !first
                || matches!(
                    hr,
                    DEVICE_REMOVED | DEVICE_HUNG | DEVICE_RESET | DRIVER_INTERNAL_ERROR
                );
        }
        self.outage = Some(outage);
    }

    /// Duplication started again. Failing before it delivers anything continues the outage.
    pub fn restarted(&mut self) {
        self.restarted = true;
    }

    /// Duplication works.
    pub fn healthy(&mut self) {
        self.outage = None;
        self.restarted = false;
    }

    #[must_use]
    pub fn next(&self, now: Instant) -> Next {
        let Some(outage) = self.outage.filter(|_| !self.restarted) else {
            return Next::Capture;
        };
        let patience = if outage.last == UNSUPPORTED {
            PATIENCE_UNSUPPORTED
        } else {
            PATIENCE
        };
        if now.saturating_duration_since(outage.since) >= patience {
            // The last failure may be older than the patience if nobody called for a while.
            return if outage.failures > 1 {
                Next::GiveUp
            } else {
                Next::Reopen
            };
        }
        if now < outage.retry_at {
            return Next::Wait(outage.retry_at - now);
        }
        if outage.reopen {
            Next::Reopen
        } else {
            Next::Duplicate
        }
    }

    /// The error that keeps it from working.
    #[must_use]
    pub fn last_error(&self) -> u32 {
        self.outage.map_or(0, |o| o.last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCESS_LOST: u32 = 0x887A_0026;

    /// Fails every attempt with `hr` until it gives up. Returns the time and number of attempts.
    fn exhaust(hr: u32) -> (Duration, u32) {
        let start = Instant::now();
        let mut now = start;
        let mut recovery = Recovery::default();
        recovery.failed(now, hr);
        let mut attempts = 0;
        loop {
            match recovery.next(now) {
                Next::Wait(d) => now += d,
                Next::GiveUp => return (now - start, attempts),
                Next::Capture => panic!("nothing works yet"),
                Next::Duplicate | Next::Reopen => {
                    attempts += 1;
                    assert!(attempts < 1000, "never gives up");
                    now += Duration::from_millis(1);
                    recovery.failed(now, hr);
                }
            }
        }
    }

    #[test]
    fn a_mode_change_is_retried_at_once_on_the_same_device() {
        let now = Instant::now();
        let mut recovery = Recovery::default();
        assert_eq!(recovery.next(now), Next::Capture);
        recovery.failed(now, ACCESS_LOST);
        assert_eq!(recovery.next(now), Next::Duplicate);
        recovery.restarted();
        assert_eq!(recovery.next(now), Next::Capture);
        recovery.healthy();
        // The next one starts from the beginning.
        recovery.failed(now, ACCESS_LOST);
        assert_eq!(recovery.next(now), Next::Duplicate);
    }

    #[test]
    fn a_failed_retry_waits_and_reopens() {
        let now = Instant::now();
        let mut recovery = Recovery::default();
        recovery.failed(now, ACCESS_LOST);
        recovery.failed(now, ACCESS_LOST);
        let Next::Wait(delay) = recovery.next(now) else {
            panic!("retries without a pause");
        };
        assert_eq!(recovery.next(now + delay), Next::Reopen);
    }

    #[test]
    fn a_lost_device_is_replaced() {
        for hr in [
            DEVICE_REMOVED,
            DEVICE_HUNG,
            DEVICE_RESET,
            DRIVER_INTERNAL_ERROR,
        ] {
            let now = Instant::now();
            let mut recovery = Recovery::default();
            recovery.failed(now, hr);
            assert_eq!(recovery.next(now), Next::Reopen, "{hr:#X}");
        }
    }

    #[test]
    fn duplication_that_dies_at_once_each_time_is_given_up() {
        let start = Instant::now();
        let mut now = start;
        let mut recovery = Recovery::default();
        recovery.failed(now, ACCESS_LOST);
        let mut starts = 0;
        loop {
            match recovery.next(now) {
                Next::Wait(d) => now += d,
                Next::GiveUp => break,
                Next::Capture => {
                    now += Duration::from_millis(1);
                    recovery.failed(now, ACCESS_LOST);
                }
                Next::Duplicate | Next::Reopen => {
                    starts += 1;
                    recovery.restarted();
                }
            }
            assert!(starts < 100, "busy loop");
        }
        assert!(now - start >= PATIENCE);
    }

    #[test]
    fn gives_up_after_its_patience_without_hammering() {
        let (time, attempts) = exhaust(ACCESS_LOST);
        assert!(time >= PATIENCE && time < PATIENCE * 2, "{time:?}");
        assert!(attempts < 40, "{attempts}");
        let (time, _) = exhaust(UNSUPPORTED);
        assert!(time < PATIENCE_UNSUPPORTED * 2, "{time:?}");
    }

    #[test]
    fn waits_out_the_lock_screen_however_long_it_takes() {
        let mut now = Instant::now();
        let mut recovery = Recovery::default();
        recovery.failed(now, ACCESS_LOST);
        for _ in 0..40_000 {
            match recovery.next(now) {
                Next::Wait(d) => now += d,
                Next::Duplicate => recovery.failed(now, E_ACCESSDENIED),
                other => panic!("{other:?}"),
            }
        }
        // Back at the desktop, the patience for real failures starts fresh.
        recovery.failed(now, ACCESS_LOST);
        assert!(matches!(recovery.next(now), Next::Duplicate | Next::Reopen));
    }

    #[test]
    fn a_long_pause_between_calls_does_not_count_as_failing() {
        let now = Instant::now();
        let mut recovery = Recovery::default();
        recovery.failed(now, ACCESS_LOST);
        assert_eq!(recovery.next(now + PATIENCE * 5), Next::Reopen);
    }
}
