//! How much mixed voice waits in the ring between the mixer thread and the device callback.
//!
//! Every frame in that ring is delay, but too few of them crackle. So it starts lean and learns:
//! each time the device runs out, it holds a little more from then on.

use crate::INTERNAL_SAMPLE_RATE_HZ;

/// Audio mixed at a time, whatever Opus frame duration anyone uses. Small steps keep the ring
/// short and let packets arrive later.
pub(super) const MIX_MS: usize = 5;
pub(super) const MIX_FRAMES: usize = INTERNAL_SAMPLE_RATE_HZ as usize * MIX_MS / 1000;

/// Allowance for the mixer thread waking up late: one timer tick on Windows.
const START_SLACK_MS: usize = 16;
const SLACK_STEP_MS: usize = 5;
const MAX_SLACK_MS: usize = 60;
/// Sustained clean playback required before shrinking previously grown slack by one step (60 s).
const CALM_STEPS_BEFORE_SHRINK: u32 = 60_000 / MIX_MS as u32;

/// Fill levels in frames at the device's rate.
#[derive(Debug, Clone, Copy)]
pub(super) struct PlaybackBuffer {
    callback: usize,
    mix: usize,
    floor_slack: usize,
    slack: usize,
    calm_steps: u32,
    rate: usize,
}

impl PlaybackBuffer {
    pub fn depth_ms(&self, frames: usize) -> u32 {
        (frames * 1000 / self.rate) as u32
    }

    /// `buffer_ms` is the user's buffer setting: a larger one holds more from the start.
    pub fn new(device_rate: u32, callback_frames: usize, buffer_ms: u16) -> Self {
        let rate = device_rate as usize;
        let slack_ms = usize::from(buffer_ms).clamp(START_SLACK_MS, MAX_SLACK_MS);
        let slack = rate * slack_ms / 1000;
        Self {
            callback: callback_frames.max(512),
            mix: rate * MIX_MS / 1000,
            floor_slack: slack,
            slack,
            calm_steps: 0,
            rate,
        }
    }

    /// Below this the device could run dry before the next scheduled step: see [`MixClock::due`].
    ///
    /// [`MixClock::due`]: super::mix_clock::MixClock::due
    pub fn low(&self) -> usize {
        // A device whose clock runs fast keeps the ring at this level, so it has to last for a
        // whole callback without the mixer thread waking up.
        self.slack.max(self.callback)
    }

    /// At or above this nothing more is mixed. It holds one callback, the step that may be just
    /// about to be mixed, and the slack.
    pub fn target(&self) -> usize {
        self.callback + self.mix + self.slack
    }

    /// The device ran out of audio. Returns the frames of silence to queue so the larger buffer
    /// takes effect at once.
    pub fn grow(&mut self) -> usize {
        self.calm_steps = 0;
        let before = self.slack;
        self.slack =
            (before + self.rate * SLACK_STEP_MS / 1000).min(self.rate * MAX_SLACK_MS / 1000);
        self.slack - before
    }

    /// Record one clean mix step without underruns. After sustained calm playback, slowly decays
    /// previously grown slack back toward `floor_slack` so a one-time CPU spike does not leave
    /// permanent extra latency for the rest of the session.
    pub fn note_clean_step(&mut self) {
        if self.slack <= self.floor_slack {
            self.calm_steps = 0;
            return;
        }
        self.calm_steps = self.calm_steps.saturating_add(1);
        if self.calm_steps >= CALM_STEPS_BEFORE_SHRINK {
            self.calm_steps = 0;
            let step = self.rate * SLACK_STEP_MS / 1000;
            self.slack = self.slack.saturating_sub(step).max(self.floor_slack);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::mix_clock::simulation::{self, Timing};
    use super::*;

    /// Interruptions per ten seconds of a minute of playback.
    fn gaps(buffer: &mut PlaybackBuffer, callback: usize, timing: Timing) -> Vec<u32> {
        simulation::gaps(timing, MIX_FRAMES, callback, |ran_dry| {
            let silence = if ran_dry { buffer.grow() } else { 0 };
            (buffer.low(), buffer.target(), silence)
        })
    }

    const fn timing(tick_us: u64, stall_ms: u64) -> Timing {
        Timing {
            tick: Duration::from_micros(tick_us),
            stall: Duration::from_millis(stall_ms),
        }
    }

    #[test]
    fn a_punctual_mixer_never_runs_dry() {
        for callback in [128, 480, 512, 1024, 2048] {
            let mut buffer = PlaybackBuffer::new(48_000, callback, 10);
            assert_eq!(
                gaps(&mut buffer, callback, timing(0, 0)),
                [0; 6],
                "{callback}"
            );
        }
    }

    /// v9.1.0 and v9.2.0 mixed one step per wake-up when they fell behind, so on Windows they
    /// never caught up and crackled all the time.
    #[test]
    fn the_coarse_windows_timer_does_not_crackle() {
        for callback in [480, 960, 1056] {
            let mut buffer = PlaybackBuffer::new(48_000, callback, 10);
            let gaps = gaps(&mut buffer, callback, timing(15_625, 0));
            assert!(gaps[0] <= 2, "{callback}: {gaps:?}");
            assert_eq!(gaps[1..], [0; 5], "{callback}");
        }
    }

    #[test]
    fn a_struggling_computer_gets_a_larger_buffer_and_then_no_gaps() {
        for callback in [192, 512, 960] {
            for stall in [12, 25, 40] {
                let mut buffer = PlaybackBuffer::new(48_000, callback, 10);
                let lean = buffer.target();
                let gaps = gaps(&mut buffer, callback, timing(0, stall));
                // Each one taught it to hold more.
                let total = gaps.iter().sum::<u32>();
                assert!(total <= 7, "{callback}, {stall}: {gaps:?}");
                assert_eq!(gaps[3..], [0; 3], "{callback}, {stall}");
                assert_eq!(buffer.target() > lean, total > 0);
            }
        }
    }

    #[test]
    fn growth_is_bounded() {
        let mut buffer = PlaybackBuffer::new(48_000, 512, 10);
        for _ in 0..100 {
            buffer.grow();
        }
        assert_eq!(buffer.low(), 48 * MAX_SLACK_MS);
        assert_eq!(buffer.grow(), 0);
    }

    #[test]
    fn grown_slack_decays_slowly_after_sustained_calm_playback() {
        let mut buffer = PlaybackBuffer::new(48_000, 512, 10);
        let initial = buffer.target();
        buffer.grow();
        buffer.grow();
        assert!(buffer.target() > initial);
        // Almost a minute is not enough to shrink yet.
        for _ in 0..CALM_STEPS_BEFORE_SHRINK - 1 {
            buffer.note_clean_step();
        }
        let after_two_grows = buffer.target();
        assert!(after_two_grows > initial);
        // Reaching 60 s shrinks by one 5 ms step; another 60 s returns to initial floor.
        buffer.note_clean_step();
        assert!(buffer.target() < after_two_grows);
        for _ in 0..CALM_STEPS_BEFORE_SHRINK {
            buffer.note_clean_step();
        }
        assert_eq!(buffer.target(), initial);
    }
}
