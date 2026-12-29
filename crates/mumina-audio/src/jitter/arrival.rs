//! Measures how late one sender's packets arrive, to size its jitter buffer.
//!
//! A packet's *transit* is its arrival time minus its position in the stream. The clocks of the
//! two computers are unrelated, so only differences count: the quickest recent packet is the
//! baseline, and every other packet's *lateness* is how much longer it took.
//!
//! Spikes are remembered for [`BUCKETS`] seconds of speech so periodic Wi-Fi/WAN hiccups every
//! 20–35 seconds remain covered, while the transit baseline only looks back [`BASELINE_BUCKETS`]
//! seconds so crystal clock drift and route changes settle smoothly.

/// Speech covered by one bucket, in milliseconds.
const BUCKET_MS: f64 = 1_000.0;
/// Seconds of speech remembered for spike coverage (covers periodic 20–35 s hiccups).
const BUCKETS: usize = 45;
/// Recent seconds used for the minimum-transit baseline (keeps ±150 ppm clock drift tight).
const BASELINE_BUCKETS: usize = 15;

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
    /// Last observed `(seq, timestamp)` for detecting non-contiguous DTX timestamp jumps.
    last_seq_ts: Option<(u32, u32)>,
    baseline_ms: f64,
}

impl ArrivalStats {
    pub fn new() -> Self {
        Self {
            buckets: [Bucket::EMPTY; BUCKETS],
            current: 0,
            completed: 0,
            anchor_seq: None,
            last_seq_ts: None,
            baseline_ms: f64::INFINITY,
        }
    }

    /// Sequence numbers do not advance during silence, so transits of two talkspurts cannot be
    /// compared. The measured latenesses stay valid.
    pub fn start_talkspurt(&mut self) {
        self.anchor_seq = None;
        self.last_seq_ts = None;
        self.baseline_ms = f64::INFINITY;
        for bucket in &mut self.buckets {
            bucket.min_transit_ms = f64::INFINITY;
        }
    }

    fn position_ms(anchor: u32, seq: u32, frame_ms: f64) -> f64 {
        f64::from(seq.wrapping_sub(anchor).cast_signed()) * frame_ms
    }

    fn recompute_recent_baseline(&self) -> f64 {
        let mut min_t = f64::INFINITY;
        for step in 0..BASELINE_BUCKETS {
            let idx = (self.current + BUCKETS - step) % BUCKETS;
            min_t = min_t.min(self.buckets[idx].min_transit_ms);
        }
        min_t
    }

    /// Note a primary packet's arrival. A packet later than `max_late_ms` says the stream was
    /// interrupted, which no buffer could have hidden, so it starts a new baseline.
    pub fn record(
        &mut self,
        seq: u32,
        timestamp: u32,
        now_ms: f64,
        frame_ms: f64,
        max_late_ms: f64,
    ) {
        // Detect DTX silence gaps where the 48 kHz timestamp jumped far ahead of `seq * frame_ms`
        // (only when the sender actually advances timestamps).
        if let Some((prev_seq, prev_ts)) = self.last_seq_ts
            && timestamp != prev_ts
        {
            let d_seq = seq.wrapping_sub(prev_seq).cast_signed();
            let d_ts = timestamp.wrapping_sub(prev_ts).cast_signed();
            if d_seq > 0 && d_ts > 0 {
                let expected_ts = f64::from(d_seq) * frame_ms * 48.0;
                let actual_ts = f64::from(d_ts);
                if (actual_ts - expected_ts).abs() > frame_ms * 48.0 * 1.5 {
                    self.start_talkspurt();
                }
            }
        }
        self.last_seq_ts = Some((seq, timestamp));

        let mut anchor = *self.anchor_seq.get_or_insert(seq);
        let mut transit = now_ms - Self::position_ms(anchor, seq, frame_ms);
        if transit - self.baseline_ms > max_late_ms {
            self.start_talkspurt();
            self.anchor_seq = Some(seq);
            self.last_seq_ts = Some((seq, timestamp));
            anchor = seq;
            transit = now_ms - Self::position_ms(anchor, seq, frame_ms);
        }

        let bucket = &mut self.buckets[self.current];
        if transit < self.baseline_ms {
            // Quicker than any before, so earlier packets in this bucket were later than they seemed.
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
            // Recompute baseline from the recent window so clock drift and route changes track.
            self.baseline_ms = self.recompute_recent_baseline();
        }
    }

    /// Lateness worth covering: the second-worst second in the 45 s window. One freak lone spike
    /// is not paid for forever; any spike that recurs within 45 s stays covered.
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

    /// Measured recent jitter for diagnostics/telemetry.
    pub fn recent_jitter_ms(&self) -> f64 {
        if self.is_settled() {
            self.usual_lateness_ms()
        } else {
            self.worst_lateness_ms()
        }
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
