//! One-way delay growth estimation without clock synchronisation.
//!
//! `offset = local_arrival_ms - sender_timestamp_ms`. The minimum offset over a sliding window is
//! the uncongested baseline; `offset - baseline` is the current queueing delay.

/// Width of each half of the sliding minimum window.
const HALF_WINDOW_MS: u64 = 5_000;

#[derive(Debug, Clone)]
pub struct DelayEstimator {
    bucket_start_ms: u64,
    bucket_min: i64,
    previous_min: Option<i64>,
}

impl Default for DelayEstimator {
    fn default() -> Self {
        Self::new()
    }
}

impl DelayEstimator {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bucket_start_ms: 0,
            bucket_min: i64::MAX,
            previous_min: None,
        }
    }

    /// Record a frame and return its queueing delay estimate in milliseconds.
    pub fn observe(&mut self, now_ms: u64, sender_timestamp_ms: u32) -> u32 {
        let offset = now_ms as i64 - i64::from(sender_timestamp_ms);
        if now_ms.saturating_sub(self.bucket_start_ms) >= HALF_WINDOW_MS {
            self.previous_min = (self.bucket_min != i64::MAX).then_some(self.bucket_min);
            self.bucket_start_ms = now_ms;
            self.bucket_min = i64::MAX;
        }
        self.bucket_min = self.bucket_min.min(offset);
        let baseline = self
            .previous_min
            .map_or(self.bucket_min, |p| p.min(self.bucket_min));
        (offset - baseline).clamp(0, i64::from(u32::MAX)) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_queue_growth_and_ignores_constant_clock_offset() {
        let mut est = DelayEstimator::new();
        // Sender clock is 1_000_000 ms ahead: constant offsets must read as zero delay.
        for i in 0..50u64 {
            let d = est.observe(i * 16, (1_000_000 + i * 16) as u32);
            assert_eq!(d, 0);
        }
        // Queue builds by 10 ms per frame.
        let mut last = 0;
        for i in 50..100u64 {
            last = est.observe(i * 16 + (i - 50) * 10, (1_000_000 + i * 16) as u32);
        }
        assert!(last >= 480, "delay {last}");
    }
}
