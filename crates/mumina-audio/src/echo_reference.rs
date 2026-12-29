//! What the speakers are playing right now, for the echo canceller.
//!
//! Every output stream of this process (voice, sound cues, videos, watch parties, races) copies
//! what it hands to its device into a ring of its own. Copying in the device callback means the
//! streams line up with each other however much each one has queued, so one echo path fits all.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use crate::INTERNAL_SAMPLE_RATE_HZ;
use crate::resampler::LinearCubicResampler;

/// A stream that delivered nothing for this long isn't waited for.
const STALLED_AFTER: Duration = Duration::from_millis(80);
/// The furthest one stream may run ahead of the others, in samples at 48 kHz (100 ms).
const MAX_LEAD: usize = INTERNAL_SAMPLE_RATE_HZ as usize / 10;

static SOURCES: Mutex<Vec<Source>> = Mutex::new(Vec::new());

/// The end a device callback writes to. It never allocates, locks or waits: when nobody reads,
/// the ring fills up and the rest is dropped.
pub(crate) struct Tap(HeapProd<f32>);

impl Tap {
    pub fn open(device_rate: u32) -> Self {
        let (tap, source) = pair(device_rate);
        let mut sources = SOURCES.lock().unwrap_or_else(PoisonError::into_inner);
        register(&mut sources, source);
        tap
    }

    #[inline]
    pub fn play(&mut self, left: f32, right: f32) {
        let _ = self.0.try_push(0.5 * (left + right));
    }
}

fn register(sources: &mut Vec<Source>, source: Source) {
    // Registration is off the callback thread. No reader runs while AEC is disabled.
    let now = Instant::now();
    sources.retain(|s| {
        s.cons.write_is_held()
            || (s.is_playing(now) && (!s.cons.is_empty() || !s.pending.is_empty()))
    });
    sources.push(source);
}

#[test]
fn closed_streams_do_not_accumulate_without_a_reader() {
    let mut sources = vec![];
    for _ in 0..500 {
        let (mut tap, source) = pair(48000);
        register(&mut sources, source);
        tap.play(1., 1.);
        assert_eq!(sources.len(), 1);
    }
}

fn pair(device_rate: u32) -> (Tap, Source) {
    let (prod, cons) = HeapRb::<f32>::new((device_rate / 2).max(4096) as usize).split();
    let source = Source {
        cons,
        resampler: LinearCubicResampler::new(device_rate, INTERNAL_SAMPLE_RATE_HZ),
        pending: Vec::new(),
        last_data: None,
    };
    (Tap(prod), source)
}

struct Source {
    cons: HeapCons<f32>,
    resampler: LinearCubicResampler,
    /// Mono 48 kHz samples the other streams haven't caught up with yet.
    pending: Vec<f32>,
    last_data: Option<Instant>,
}

impl Source {
    fn receive(&mut self, now: Instant) {
        let mut chunk = [0.0_f32; 256];
        loop {
            let n = self.cons.pop_slice(&mut chunk);
            if n == 0 {
                break;
            }
            self.resampler.process(&chunk[..n], &mut self.pending);
            self.last_data = Some(now);
        }
        let excess = self.pending.len().saturating_sub(MAX_LEAD);
        self.pending.drain(..excess);
    }

    fn is_playing(&self, now: Instant) -> bool {
        self.last_data
            .is_some_and(|at| now.saturating_duration_since(at) < STALLED_AFTER)
    }
}

/// Forget what played before anyone listened.
pub(crate) fn restart() {
    let mut sources = SOURCES.lock().unwrap_or_else(PoisonError::into_inner);
    for source in sources.iter_mut() {
        source.cons.clear();
        source.pending.clear();
        source.last_data = None;
    }
}

/// Append what all streams played together since the last call, as mono 48 kHz. Returns false when
/// nothing is playing at all.
pub(crate) fn read(now: Instant, out: &mut Vec<f32>) -> bool {
    let mut sources = SOURCES.lock().unwrap_or_else(PoisonError::into_inner);
    mix(&mut sources, now, out)
}

fn mix(sources: &mut Vec<Source>, now: Instant, out: &mut Vec<f32>) -> bool {
    sources.retain(|s| s.cons.write_is_held() || !s.cons.is_empty() || !s.pending.is_empty());
    for source in sources.iter_mut() {
        source.receive(now);
        if !source.is_playing(now) {
            source.pending.clear();
        }
    }
    // Callbacks take turns, so one stream is always a little ahead: its surplus waits.
    let Some(ready) = sources
        .iter()
        .filter(|s| s.is_playing(now))
        .map(|s| s.pending.len())
        .min()
    else {
        return false;
    };
    let start = out.len();
    out.resize(start + ready, 0.0);
    for source in sources.iter_mut().filter(|s| s.is_playing(now)) {
        for (sum, sample) in out[start..].iter_mut().zip(source.pending.drain(..ready)) {
            *sum += sample;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(tap: &mut Tap, samples: impl IntoIterator<Item = f32>) {
        for s in samples {
            tap.play(s, s);
        }
    }

    #[test]
    fn streams_stay_aligned_however_their_callbacks_take_turns() {
        let (mut voice, a) = pair(48_000);
        let (mut video, b) = pair(48_000);
        let mut sources = vec![a, b];
        let (mut out, mut now) = (Vec::new(), Instant::now());
        let (mut sent_a, mut sent_b) = (0_usize, 0_usize);
        for step in 0..200 {
            now += Duration::from_millis(5);
            // Voice plays a ramp and the video its negative: aligned, they cancel out.
            if step % 2 == 0 {
                play(&mut voice, (sent_a..sent_a + 480).map(|i| i as f32));
                sent_a += 480;
            }
            if step % 4 == 1 {
                play(&mut video, (sent_b..sent_b + 960).map(|i| -(i as f32)));
                sent_b += 960;
            }
            mix(&mut sources, now, &mut out);
        }
        assert!(out.len() > 40_000);
        // The first stream may have been heard alone for a moment before the second began.
        let settled = &out[4800..];
        let offset = settled[0];
        assert!(offset.abs() <= 960.0, "{offset}");
        assert!(settled.iter().all(|&s| s == offset));
    }

    #[test]
    fn a_stream_that_ended_or_hangs_holds_up_nobody() {
        let (mut voice, a) = pair(48_000);
        let (mut video, b) = pair(48_000);
        let (ended, c) = pair(48_000);
        drop(ended);
        let mut sources = vec![a, b, c];
        let (mut out, mut now) = (Vec::new(), Instant::now());
        play(&mut video, [0.0; 480]);
        for _ in 0..100 {
            now += Duration::from_millis(10);
            play(&mut voice, [0.25; 480]);
            assert!(mix(&mut sources, now, &mut out));
        }
        assert_eq!(sources.len(), 2);
        assert!(out.len() >= 90 * 480, "{}", out.len());
        assert_eq!(out.last(), Some(&0.25));
        now += Duration::from_secs(1);
        assert!(!mix(&mut sources, now, &mut out));
    }

    #[test]
    fn other_device_rates_become_48_khz() {
        let (mut tap, source) = pair(44_100);
        let mut sources = vec![source];
        let (mut out, mut now) = (Vec::new(), Instant::now());
        for _ in 0..100 {
            now += Duration::from_millis(10);
            play(&mut tap, [0.5; 441]);
            mix(&mut sources, now, &mut out);
        }
        assert!((47_900..=48_100).contains(&out.len()), "{}", out.len());
    }
}
