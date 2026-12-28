//! How much mixed voice waits in the ring between the mixer thread and the device callback.
//!
//! Every frame in that ring is delay, but too few of them crackle. So it starts lean and learns:
//! each time the device runs out, it holds a little more from then on.

use crate::INTERNAL_SAMPLE_RATE_HZ;

/// Audio mixed at a time, whatever Opus frame duration anyone uses. Small steps keep the ring
/// short and let packets arrive later.
pub(super) const MIX_MS: usize = 5;
pub(super) const MIX_FRAMES: usize = INTERNAL_SAMPLE_RATE_HZ as usize * MIX_MS / 1000;

/// Allowance for the mixer thread waking up late.
#[cfg(target_os = "linux")]
const START_SLACK_MS: usize = 10;
/// Timed waits can overshoot by a whole 15.6 ms timer tick on Windows.
#[cfg(not(target_os = "linux"))]
const START_SLACK_MS: usize = 16;
const SLACK_STEP_MS: usize = 5;
const MAX_SLACK_MS: usize = 60;

/// Fill levels in frames at the device's rate.
#[derive(Debug, Clone, Copy)]
pub(super) struct PlaybackBuffer {
    callback: usize,
    mix: usize,
    slack: usize,
    rate: usize,
}

impl PlaybackBuffer {
    /// `buffer_ms` is the user's buffer setting: a larger one holds more from the start.
    pub fn new(device_rate: u32, callback_frames: usize, buffer_ms: u16) -> Self {
        let rate = device_rate as usize;
        Self {
            callback: callback_frames.max(512),
            mix: rate * MIX_MS / 1000,
            slack: rate * START_SLACK_MS.max(usize::from(buffer_ms.min(60))) / 1000,
            rate,
        }
    }

    /// Below this, right after a callback, the next one could run dry: mix without waiting for
    /// the schedule.
    pub const fn low(&self) -> usize {
        self.slack
    }

    /// At or above this nothing more is mixed. It holds one callback, the step that may be just
    /// about to be mixed, and the slack.
    pub const fn target(&self) -> usize {
        self.callback + self.mix + self.slack
    }

    /// The device ran out of audio. Returns the frames of silence to queue so the larger buffer
    /// takes effect at once.
    pub fn grow(&mut self) -> usize {
        let before = self.slack;
        self.slack =
            (before + self.rate * SLACK_STEP_MS / 1000).min(self.rate * MAX_SLACK_MS / 1000);
        self.slack - before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steps through a second of device callbacks with a mixer that wakes up to `late_ms` late.
    fn gaps(buffer: &mut PlaybackBuffer, callback: usize, late_ms: usize, learn: bool) -> usize {
        let step = buffer.rate / 1000;
        let mut queued = buffer.target();
        let (mut next_mix, mut wake, mut gaps) = (0, 0, 0);
        for ms in 0..10_000 {
            if ms * step / callback != (ms + 1) * step / callback {
                if queued < callback {
                    gaps += 1;
                    if learn {
                        queued += buffer.grow();
                    }
                }
                queued = queued.saturating_sub(callback);
            }
            if ms < wake {
                continue;
            }
            while ms >= next_mix || queued < buffer.low() {
                if queued < buffer.target() {
                    queued += buffer.mix;
                }
                next_mix = next_mix.max(ms) + MIX_MS;
            }
            wake = if ms % 97 == 0 { ms + late_ms } else { ms + 1 };
        }
        gaps
    }

    #[test]
    fn a_punctual_mixer_never_runs_dry() {
        for callback in [128, 480, 512, 1024, 2048] {
            let mut buffer = PlaybackBuffer::new(48_000, callback, 10);
            assert_eq!(gaps(&mut buffer, callback, 1, false), 0, "{callback}");
        }
    }

    #[test]
    fn a_struggling_computer_gets_a_larger_buffer_and_then_no_gaps() {
        let mut buffer = PlaybackBuffer::new(48_000, 512, 10);
        let lean = buffer.target();
        assert!(gaps(&mut buffer, 512, 30, true) > 0);
        assert!(buffer.target() > lean);
        assert_eq!(gaps(&mut buffer, 512, 30, false), 0);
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
}
