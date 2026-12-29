//! Keeping a sound stream alive when its device is unplugged, switched off or replaced.
//!
//! The device callbacks only bump atomics. The thread that owns the stream asks [`DeviceWatch`]
//! what to do: keep it, let go of it, or open one again.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::AudioError;
use crate::devices::{
    DeviceChoice, DeviceMatch, Direction, best_match, select_device, system_default,
};
use crate::thread_priority::{Urgency, raise};

/// A device that has not called back for this long is as good as gone. Bluetooth headsets can take
/// a few seconds to change their mode.
const STALLED_AFTER: Duration = Duration::from_secs(4);
/// Gives the system time to choose its new default device.
const FIRST_RETRY: Duration = Duration::from_millis(100);
const MAX_RETRY: Duration = Duration::from_secs(5);
/// A stream that lived this long was fine, so losing it starts over with quick retries.
const PROVEN_AFTER: Duration = Duration::from_secs(10);
/// How often to look for the chosen device while another one stands in.
const FIRST_SEARCH: Duration = Duration::from_secs(3);
const MAX_SEARCH: Duration = Duration::from_secs(60);

/// What the device callbacks report. Real-time safe: only atomics.
#[derive(Debug, Default)]
pub(crate) struct StreamHealth {
    callbacks: AtomicU32,
    gaps: AtomicU32,
    lost: AtomicBool,
}

impl StreamHealth {
    pub fn called(&self) {
        if self.callbacks.fetch_add(1, Ordering::Relaxed) == 0 {
            // `cpal` leaves this to us.
            raise(Urgency::Callback);
        }
    }

    /// The device asked for more than was queued.
    pub fn ran_dry(&self) {
        self.gaps.fetch_add(1, Ordering::Relaxed);
    }

    pub fn failed(&self, err: &cpal::Error) {
        if is_fatal(err) {
            self.lost.store(true, Ordering::Release);
        }
    }

    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    /// How often the device ran dry since the last call.
    pub fn take_gaps(&self) -> u32 {
        self.gaps.swap(0, Ordering::Relaxed)
    }
}

/// Whether a stream is over after `err`. Glitches and refused priorities aren't, and other errors
/// show by the callbacks stopping.
pub(crate) fn is_fatal(err: &cpal::Error) -> bool {
    matches!(
        err.kind(),
        cpal::ErrorKind::DeviceNotAvailable
            | cpal::ErrorKind::StreamInvalidated
            | cpal::ErrorKind::HostUnavailable
    )
}

/// Open a stream on the chosen device, or on the system default if it is missing or refuses.
pub(super) fn open_device<T>(
    direction: Direction,
    choice: Option<&DeviceChoice>,
    open: impl Fn(&cpal::Device) -> Result<T, AudioError>,
) -> Result<(T, DeviceMatch), AudioError> {
    let (device, fit) = select_device(direction, choice)?;
    match open(&device) {
        Err(_) if choice.is_some() && fit > DeviceMatch::Fallback => {
            Ok((open(&system_default(direction)?)?, DeviceMatch::Fallback))
        }
        result => Ok((result?, fit)),
    }
}

/// What the owner of the stream has to do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Keep,
    /// The device is gone: drop the stream.
    Lost,
    /// Drop the stream, if there is one, and open one now.
    Open,
}

struct Live {
    health: Arc<StreamHealth>,
    seen_callbacks: u32,
    alive_at: Instant,
    opened_at: Instant,
}

pub(super) struct DeviceWatch {
    direction: Direction,
    choice: Option<DeviceChoice>,
    live: Option<Live>,
    retry_delay: Duration,
    retry_at: Instant,
    search_delay: Duration,
    search: Option<Search>,
}

impl DeviceWatch {
    pub fn new(direction: Direction, choice: Option<DeviceChoice>) -> Self {
        Self {
            direction,
            choice,
            live: None,
            retry_delay: FIRST_RETRY,
            retry_at: Instant::now(),
            search_delay: FIRST_SEARCH,
            search: None,
        }
    }

    pub fn step(&mut self, now: Instant) -> Step {
        let Some(live) = &mut self.live else {
            return if now >= self.retry_at {
                Step::Open
            } else {
                Step::Keep
            };
        };
        let callbacks = live.health.callbacks.load(Ordering::Relaxed);
        if callbacks != live.seen_callbacks {
            live.seen_callbacks = callbacks;
            live.alive_at = now;
        }
        if live.health.is_lost() || now.saturating_duration_since(live.alive_at) > STALLED_AFTER {
            self.retry_delay = if now.saturating_duration_since(live.opened_at) > PROVEN_AFTER {
                FIRST_RETRY
            } else {
                (self.retry_delay * 2).min(MAX_RETRY)
            };
            self.retry_at = now + self.retry_delay;
            self.live = None;
            self.search = None;
            return Step::Lost;
        }
        if self.search.as_ref().is_some_and(Search::succeeded) {
            self.search = None;
            return Step::Open;
        }
        Step::Keep
    }

    pub fn opened(&mut self, now: Instant, health: &Arc<StreamHealth>, fit: DeviceMatch) {
        self.live = Some(Live {
            health: Arc::clone(health),
            seen_callbacks: 0,
            alive_at: now,
            opened_at: now,
        });
        self.search = None;
        match &self.choice {
            Some(choice) if fit < DeviceMatch::Exact => {
                let (direction, choice) = (self.direction, choice.clone());
                self.search = Search::start(self.search_delay, move || {
                    best_match(direction, &choice) > fit
                });
                // It may be there but refuse to open, and every attempt interrupts the sound.
                self.search_delay = (self.search_delay * 2).min(MAX_SEARCH);
            }
            _ => self.search_delay = FIRST_SEARCH,
        }
    }

    pub fn open_failed(&mut self, now: Instant) {
        self.live = None;
        self.search = None;
        self.retry_delay = (self.retry_delay * 2).min(MAX_RETRY);
        self.retry_at = now + self.retry_delay;
    }
}

/// Looks for a better device now and then, on its own thread: asking the system for its devices
/// would interrupt the sound.
struct Search {
    found: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: thread::Thread,
}

impl Search {
    fn start(every: Duration, probe: impl Fn() -> bool + Send + 'static) -> Option<Self> {
        let found = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (t_found, t_stop) = (Arc::clone(&found), Arc::clone(&stop));
        let handle = thread::Builder::new()
            .name("mumina-audio-search".to_string())
            .spawn(move || {
                let mut next = Instant::now() + every;
                loop {
                    thread::park_timeout(next.saturating_duration_since(Instant::now()));
                    if t_stop.load(Ordering::Acquire) {
                        return;
                    }
                    if Instant::now() < next {
                        continue;
                    }
                    if probe() {
                        t_found.store(true, Ordering::Release);
                        return;
                    }
                    next = Instant::now() + every;
                }
            })
            .ok()?;
        Some(Self {
            found,
            stop,
            thread: handle.thread().clone(),
        })
    }

    fn succeeded(&self) -> bool {
        self.found.load(Ordering::Acquire)
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.thread.unpark();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(now: Instant) -> (DeviceWatch, Arc<StreamHealth>) {
        let mut watch = DeviceWatch::new(Direction::Output, None);
        let health = Arc::new(StreamHealth::default());
        watch.opened(now, &health, DeviceMatch::Exact);
        (watch, health)
    }

    #[test]
    fn only_a_dead_stream_is_given_up() {
        use cpal::ErrorKind::{
            DeviceChanged, DeviceNotAvailable, RealtimeDenied, StreamInvalidated, Xrun,
        };
        for (kind, fatal) in [
            (Xrun, false),
            (RealtimeDenied, false),
            (DeviceChanged, false),
            (DeviceNotAvailable, true),
            (StreamInvalidated, true),
        ] {
            let now = Instant::now();
            let (mut watch, health) = live(now);
            health.failed(&kind.into());
            let expected = if fatal { Step::Lost } else { Step::Keep };
            assert_eq!(watch.step(now), expected, "{kind:?}");
        }
    }

    #[test]
    fn a_lost_device_is_reopened_at_once_and_then_less_often() {
        let mut now = Instant::now();
        let (mut watch, health) = live(now);
        now += Duration::from_secs(60);
        health.called();
        assert_eq!(watch.step(now), Step::Keep);
        health.failed(&cpal::ErrorKind::DeviceNotAvailable.into());
        assert_eq!(watch.step(now), Step::Lost);
        assert_eq!(watch.step(now), Step::Keep);
        now += FIRST_RETRY;
        assert_eq!(watch.step(now), Step::Open);

        let mut attempts = 0;
        for _ in 0..600 {
            now += Duration::from_millis(100);
            if watch.step(now) == Step::Open {
                attempts += 1;
                watch.open_failed(now);
            }
        }
        assert!((12..=20).contains(&attempts), "{attempts} in a minute");

        let health = Arc::new(StreamHealth::default());
        watch.opened(now, &health, DeviceMatch::Exact);
        assert_eq!(watch.step(now), Step::Keep);
    }

    #[test]
    fn a_device_that_falls_silent_without_an_error_is_given_up() {
        let mut now = Instant::now();
        let (mut watch, health) = live(now);
        for _ in 0..20 {
            now += Duration::from_secs(1);
            health.called();
            assert_eq!(watch.step(now), Step::Keep);
        }
        now += STALLED_AFTER;
        assert_eq!(watch.step(now), Step::Keep);
        now += Duration::from_millis(1);
        assert_eq!(watch.step(now), Step::Lost);
    }

    #[test]
    fn the_chosen_device_is_looked_for_until_it_returns() {
        let connected = Arc::new(AtomicBool::new(false));
        let probe = Arc::clone(&connected);
        let search = Search::start(Duration::from_millis(5), move || {
            probe.load(Ordering::Acquire)
        });
        let now = Instant::now();
        let (mut watch, _health) = live(now);
        watch.search = search;
        thread::sleep(Duration::from_millis(40));
        assert_eq!(watch.step(now), Step::Keep);
        connected.store(true, Ordering::Release);
        let deadline = Instant::now() + Duration::from_secs(5);
        while watch.step(now) != Step::Open {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        // Once is enough: opening it is up to the owner now.
        assert_eq!(watch.step(now), Step::Keep);
    }
}
