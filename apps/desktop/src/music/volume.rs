//! Sending the volume while its slider moves: a few steps a second and always the last one, and
//! what the bot reports meanwhile does not pull the slider back. Pure, unit-tested.

use std::time::{Duration, Instant};

/// Shortest time between two volume requests.
const EVERY: Duration = Duration::from_millis(100);
/// Ignore the bot's volume this long after the last change: it glides there.
const HOLD: Duration = Duration::from_millis(1500);
/// A drag that ended unnoticed holds no longer than this.
const LONGEST_DRAG: Duration = Duration::from_secs(20);

#[derive(Debug, Default)]
pub struct VolumeSender {
    sent_at: Option<Instant>,
    waiting: Option<u8>,
    dragging: bool,
    touched: Option<Instant>,
}

impl VolumeSender {
    /// The slider moved to `pct`: how long to wait before `flush` (zero: now).
    pub fn push(&mut self, pct: u8, released: bool, now: Instant) -> Duration {
        self.waiting = Some(pct);
        self.dragging = !released;
        self.touched = Some(now);
        self.sent_at.map_or(Duration::ZERO, |t| {
            (t + EVERY).saturating_duration_since(now)
        })
    }

    /// The value to send now, if there is a new one.
    pub fn flush(&mut self, now: Instant) -> Option<u8> {
        let pct = self.waiting.take()?;
        self.sent_at = Some(now);
        Some(pct)
    }

    /// How much longer the slider keeps its own value.
    #[must_use]
    pub fn held(&self, now: Instant) -> Option<Duration> {
        let hold = if self.dragging { LONGEST_DRAG } else { HOLD };
        self.touched
            .map(|t| (t + hold).saturating_duration_since(now))
            .filter(|left| !left.is_zero())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_sends_ten_a_second_and_the_last_value() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut v = VolumeSender::default();
        let mut sent = Vec::new();
        let mut due = None;
        // The pointer moves every 8 ms for a second.
        for step in 0..=125_u64 {
            let now = at(step * 8);
            if due.is_some_and(|d| now >= d) {
                sent.extend(v.flush(now));
                due = None;
            }
            let wait = v.push((step / 2) as u8, step == 125, now);
            if wait.is_zero() {
                sent.extend(v.flush(now));
            } else if due.is_none() {
                due = Some(now + wait);
            }
        }
        sent.extend(v.flush(at(1100)));
        assert!((9..=12).contains(&sent.len()), "{sent:?}");
        assert_eq!(sent.last(), Some(&62));
        assert_eq!(v.flush(at(1200)), None);
    }

    #[test]
    fn the_slider_keeps_its_value_while_held_and_shortly_after() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut v = VolumeSender::default();
        assert_eq!(v.held(start), None);
        v.push(40, false, start);
        assert!(v.held(at(5000)).is_some(), "still dragging");
        v.push(42, true, at(5000));
        assert!(v.held(at(6000)).is_some());
        assert_eq!(v.held(at(6500)), None);
        v.push(42, false, at(7000));
        assert_eq!(v.held(at(60_000)), None);
    }
}
