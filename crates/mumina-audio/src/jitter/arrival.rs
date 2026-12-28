//! Measures how late one sender's packets arrive, to size its jitter buffer.
//!
//! A packet's *transit* is its arrival time minus its position in the stream. The clocks of the
//! two computers are unrelated, so only differences count: the quickest recent packet is the
//! baseline, and every other packet's *lateness* is how much longer it took.

/// Speech covered by one bucket, in milliseconds.
const BUCKET_MS: f64 = 1_000.0;
/// Seconds of speech remembered. Repeated spikes further apart than this are not worth
/// permanent delay.
const BUCKETS: usize = 12;

#[derive(Debug, Clone, Copy)]
struct Bucket {
    min_transit_ms: f64,
    max_late_ms: f64,
    media_ms: f64,
}

impl Bucket {
    const EMPTY: Self = Self {
        min_transit_ms: f64::INFINITY,
        max_late_ms: 0.0,
        media_ms: 0.0,
    };
}

/// Lateness of the last [`BUCKETS`] seconds of received speech. Time without packets does not
/// age it, so what was learned about a connection survives pauses.
#[derive(Debug)]
pub(super) struct ArrivalStats {
    buckets: [Bucket; BUCKETS],
    current: usize,
    completed: usize,
    /// Sequence number all stream positions are relative to; `None` before a talkspurt's first
    /// packet.
    anchor_seq: Option<u32>,
    baseline_ms: f64,
}

impl ArrivalStats {
    pub fn new() -> Self {
        Self {
            buckets: [Bucket::EMPTY; BUCKETS],
            current: 0,
            completed: 0,
            anchor_seq: None,
            baseline_ms: f64::INFINITY,
        }
    }

    /// Sequence numbers do not advance during silence, so transits of two talkspurts cannot be
    /// compared. The measured latenesses stay valid.
    pub fn start_talkspurt(&mut self) {
        self.anchor_seq = None;
        self.baseline_ms = f64::INFINITY;
        for bucket in &mut self.buckets {
            bucket.min_transit_ms = f64::INFINITY;
        }
    }

    fn position_ms(anchor: u32, seq: u32, frame_ms: f64) -> f64 {
        f64::from(seq.wrapping_sub(anchor).cast_signed()) * frame_ms
    }

    /// Note a packet's arrival. A packet later than `max_late_ms` says the stream was
    /// interrupted, which no buffer could have hidden, so it only starts a new baseline.
    pub fn record(&mut self, seq: u32, now_ms: f64, frame_ms: f64, max_late_ms: f64) {
        let mut anchor = *self.anchor_seq.get_or_insert(seq);
        let mut transit = now_ms - Self::position_ms(anchor, seq, frame_ms);
        if transit - self.baseline_ms > max_late_ms {
            self.start_talkspurt();
            self.anchor_seq = Some(seq);
            anchor = seq;
            transit = now_ms - Self::position_ms(anchor, seq, frame_ms);
        }

        let bucket = &mut self.buckets[self.current];
        if transit < self.baseline_ms {
            // Quicker than any before, so the earlier packets were later than they seemed.
            if self.baseline_ms.is_finite() {
                bucket.max_late_ms += self.baseline_ms - transit;
            }
            self.baseline_ms = transit;
        }
        bucket.min_transit_ms = bucket.min_transit_ms.min(transit);
        bucket.max_late_ms = bucket.max_late_ms.max(transit - self.baseline_ms);
        bucket.media_ms += frame_ms;

        if bucket.media_ms >= BUCKET_MS {
            self.current = (self.current + 1) % BUCKETS;
            self.completed = (self.completed + 1).min(BUCKETS - 1);
            self.buckets[self.current] = Bucket::EMPTY;
            // The quickest packet may just have been forgotten (route change, clock drift).
            self.baseline_ms = self
                .buckets
                .iter()
                .map(|b| b.min_transit_ms)
                .fold(f64::INFINITY, f64::min);
        }
    }

    /// Lateness worth covering: the second-worst second. One lone spike is not paid for with
    /// lasting delay; a repeated one is.
    pub fn usual_lateness_ms(&self) -> f64 {
        let (mut worst, mut second) = (0.0_f64, 0.0_f64);
        for late in self.buckets.iter().map(|b| b.max_late_ms) {
            if late > worst {
                second = worst;
                worst = late;
            } else if late > second {
                second = late;
            }
        }
        second
    }

    pub fn worst_lateness_ms(&self) -> f64 {
        self.buckets
            .iter()
            .map(|b| b.max_late_ms)
            .fold(0.0, f64::max)
    }

    /// Whether enough speech was heard to trust [`Self::usual_lateness_ms`].
    pub fn is_settled(&self) -> bool {
        self.completed >= 2
    }

    /// How long after the quickest possible arrival `seq` would be played if it were played now.
    pub fn playout_delay_ms(&self, seq: u32, now_ms: f64, frame_ms: f64) -> Option<f64> {
        let anchor = self.anchor_seq?;
        self.baseline_ms
            .is_finite()
            .then(|| now_ms - self.baseline_ms - Self::position_ms(anchor, seq, frame_ms))
    }
}
