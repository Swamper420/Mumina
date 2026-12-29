//! What one upload test measured so far.

use mumina_protocol::{PROBE_RECORD_HEADER_LEN, ProbeRecordHeader, ProbeReply};
use tokio::time::Instant;

/// Delays kept between two reports. More records than that cannot shift the median much.
const MAX_DELAYS: usize = 2048;

/// The record that is arriving.
struct Pending {
    header: ProbeRecordHeader,
    began: Instant,
}

pub(super) struct Meter {
    probe_id: u32,
    pending: Option<Pending>,
    /// When the first record of the test, and of the current step, began to arrive.
    first: Option<Instant>,
    step_first: Option<Instant>,
    last_done: Option<Instant>,
    step: u16,
    last_seq: u32,
    received: u64,
    step_bytes: u64,
    /// Smallest difference seen between arrival here and sending there. The clocks are unrelated,
    /// only its growth means something.
    best_offset: Option<i64>,
    delays: Vec<u32>,
    peak_us: u32,
}

impl Meter {
    pub(super) fn new(probe_id: u32) -> Self {
        Self {
            probe_id,
            pending: None,
            first: None,
            step_first: None,
            last_done: None,
            step: 0,
            last_seq: 0,
            received: 0,
            step_bytes: 0,
            best_offset: None,
            delays: Vec::with_capacity(MAX_DELAYS),
            peak_us: 0,
        }
    }

    pub(super) const fn probe_id(&self) -> u32 {
        self.probe_id
    }

    /// A record begins. `false` when it cannot follow the one before.
    pub(super) fn begin(&mut self, header: &ProbeRecordHeader, now: Instant) -> bool {
        if let Some(before) = &self.pending {
            let before = &before.header;
            if header.seq != before.seq.wrapping_add(1)
                || header.step < before.step
                || header.sent_us < before.sent_us
            {
                return false;
            }
        }
        self.pending = Some(Pending {
            header: *header,
            began: now,
        });
        true
    }

    /// Whether the record that began makes the test longer than `limit`.
    pub(super) fn exceeds(&self, limit: u64) -> bool {
        self.received + self.pending_bytes() > limit
    }

    fn pending_bytes(&self) -> u64 {
        self.pending.as_ref().map_or(0, |p| {
            PROBE_RECORD_HEADER_LEN as u64 + u64::from(p.header.payload_len)
        })
    }

    /// The record that began is complete.
    pub(super) fn complete(&mut self, now: Instant) {
        let bytes = self.pending_bytes();
        let Some(Pending { header, began }) = &self.pending else {
            return;
        };
        let first = *self.first.get_or_insert(*began);
        if self.step_first.is_none() || header.step != self.step {
            self.step = header.step;
            self.step_first = Some(*began);
            self.step_bytes = 0;
        }
        self.last_seq = header.seq;
        self.received += bytes;
        self.step_bytes += bytes;
        self.last_done = Some(now);
        let offset = offset_us(first, now, header.sent_us);
        let best = self.best_offset.map_or(offset, |best| best.min(offset));
        self.best_offset = Some(best);
        let delay = clamp_us(offset.saturating_sub(best));
        self.peak_us = self.peak_us.max(delay);
        if self.delays.len() < MAX_DELAYS {
            self.delays.push(delay);
        }
    }

    /// What arrived so far. Nothing before the first complete record.
    pub(super) fn report(&mut self, now: Instant) -> Option<ProbeReply> {
        let first = self.first?;
        let last_done = self.last_done?;
        // A record that is stuck half way is late already, and that must show.
        if self.delays.is_empty()
            && let (Some(pending), Some(best)) = (&self.pending, self.best_offset)
            && pending.header.seq != self.last_seq
        {
            let offset = offset_us(first, now, pending.header.sent_us);
            let delay = clamp_us(offset.saturating_sub(best));
            self.delays.push(delay);
            self.peak_us = delay;
        }
        let middle = self.delays.len() / 2;
        let median_delay_us = if self.delays.is_empty() {
            0
        } else {
            *self.delays.select_nth_unstable(middle).1
        };
        let report = ProbeReply::Report {
            probe_id: self.probe_id,
            step: self.step,
            last_seq: self.last_seq,
            received_bytes: self.received,
            step_bytes: self.step_bytes,
            step_elapsed_us: micros(self.step_first.unwrap_or(first), last_done),
            elapsed_us: micros(first, now),
            peak_delay_us: self.peak_us,
            median_delay_us,
        };
        self.delays.clear();
        self.peak_us = 0;
        Some(report)
    }

    pub(super) fn finished(&self) -> ProbeReply {
        ProbeReply::Finished {
            probe_id: self.probe_id,
            received_bytes: self.received,
            elapsed_us: self.elapsed_us(),
        }
    }

    pub(super) fn limit_reached(&self) -> ProbeReply {
        ProbeReply::LimitReached {
            probe_id: self.probe_id,
            received_bytes: self.received,
            elapsed_us: self.elapsed_us(),
        }
    }

    /// From the first record to the end of the last one.
    fn elapsed_us(&self) -> u64 {
        match (self.first, self.last_done) {
            (Some(first), Some(last)) => micros(first, last),
            _ => 0,
        }
    }
}

fn micros(from: Instant, to: Instant) -> u64 {
    to.saturating_duration_since(from).as_micros() as u64
}

fn offset_us(first: Instant, now: Instant, sent_us: u64) -> i64 {
    let sent = i64::try_from(sent_us).unwrap_or(i64::MAX);
    (micros(first, now) as i64).saturating_sub(sent)
}

fn clamp_us(delay: i64) -> u32 {
    u32::try_from(delay.max(0)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use mumina_protocol::ProbeRecordKind;

    use super::*;

    fn header(step: u16, seq: u32, sent_ms: u64) -> ProbeRecordHeader {
        ProbeRecordHeader {
            kind: ProbeRecordKind::Sample,
            step,
            seq,
            sent_us: 7_000_000 + sent_ms * 1_000,
            payload_len: 1_000 - PROBE_RECORD_HEADER_LEN as u32,
        }
    }

    #[test]
    fn a_lone_late_record_raises_the_peak_and_a_queue_the_median() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut meter = Meter::new(9);
        assert!(meter.report(at(0)).is_none(), "nothing arrived yet");
        // 10 ms on the way, one of them 80 ms.
        for i in 0..10u64 {
            let sent = i * 20;
            assert!(meter.begin(&header(1, i as u32, sent), at(sent + 10)));
            meter.complete(at(sent + if i == 5 { 80 } else { 10 }));
        }
        let Some(ProbeReply::Report {
            received_bytes,
            peak_delay_us,
            median_delay_us,
            last_seq,
            ..
        }) = meter.report(at(200))
        else {
            panic!("no report");
        };
        assert_eq!((received_bytes, last_seq), (10_000, 9));
        assert_eq!((peak_delay_us, median_delay_us), (70_000, 0));

        // A queue delays all of the next step.
        for i in 10..20u64 {
            let sent = i * 20;
            assert!(meter.begin(&header(2, i as u32, sent), at(sent + 60)));
            meter.complete(at(sent + 60));
        }
        let Some(ProbeReply::Report {
            step,
            step_bytes,
            received_bytes,
            step_elapsed_us,
            median_delay_us,
            ..
        }) = meter.report(at(450))
        else {
            panic!("no report");
        };
        assert_eq!((step, step_bytes, received_bytes), (2, 10_000, 20_000));
        assert_eq!((step_elapsed_us, median_delay_us), (180_000, 50_000));

        // Stuck half way: late although nothing is complete.
        assert!(meter.begin(&header(2, 20, 400), at(470)));
        let Some(ProbeReply::Report {
            median_delay_us, ..
        }) = meter.report(at(700))
        else {
            panic!("no report");
        };
        assert_eq!(median_delay_us, 290_000);
    }

    #[test]
    fn records_out_of_order_are_refused() {
        let now = Instant::now();
        let mut meter = Meter::new(1);
        assert!(meter.begin(&header(3, 50, 100), now));
        meter.complete(now);
        for wrong in [
            header(3, 50, 100),
            header(3, 52, 100),
            header(2, 51, 100),
            header(3, 51, 99),
        ] {
            assert!(!meter.begin(&wrong, now), "{wrong:?}");
        }
        // Absurd clocks do no harm.
        let mut far = header(4, 51, 0);
        far.sent_us = u64::MAX;
        assert!(meter.begin(&far, now));
        meter.complete(now);
        assert!(meter.report(now).is_some());
        assert!(meter.exceeds(1_000));
    }
}
