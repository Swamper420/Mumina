//! Per-sender adaptive jitter buffer with reordering, PLC triggers, and clean EOS drain.
//!
//! The delay follows the connection: [`arrival::ArrivalStats`] measures how late packets run and
//! the buffer holds just enough audio to cover that, between the configured minimum and maximum.
//!
//! - **Growing** is immediate. When nothing has arrived in time the buffer conceals the gap but
//!   keeps waiting for the same packet, so late speech is played late instead of being lost.
//! - **Shrinking** is slow, and done by the mixer because it needs decoded audio: once the delay
//!   has been too long for a while, [`JitterBuffer::shrink_due`] asks it to skip some.

mod arrival;

use std::collections::BTreeMap;

use bytes::Bytes;
use mumina_protocol::VoiceFlags;

use arrival::ArrivalStats;

/// Delay used until a sender's connection has been measured, in milliseconds.
const START_DELAY_MS: f64 = 40.0;
/// Held on top of the measured lateness: covers the mixer thread's own scheduling.
const MARGIN_MS: f64 = 5.0;
/// The delay is compared with the target once per this much played audio.
const REVIEW_MS: f64 = 500.0;

/// Jitter buffer limits in milliseconds. The delay in between adapts to the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JitterBufferConfig {
    pub min_delay_ms: u16,
    pub max_delay_ms: u16,
    pub frame_ms: u16,
}

impl Default for JitterBufferConfig {
    fn default() -> Self {
        Self {
            min_delay_ms: 20,
            max_delay_ms: 160,
            frame_ms: 20,
        }
    }
}

/// Single queued voice packet inside a jitter buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitterPacket {
    pub generation: u32,
    pub seq: u32,
    pub timestamp: u32,
    pub flags: VoiceFlags,
    pub payload: Bytes,
}

/// Output of popping one frame from the jitter buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JitterPop {
    Packet(JitterPacket),
    Plc,
    Silence,
}

/// Telemetry counters for a per-sender jitter buffer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JitterStats {
    pub packets_pushed: u64,
    pub packets_popped: u64,
    pub late_dropped: u64,
    pub overflow_dropped: u64,
    /// Every concealed frame, whether its packet was lost or only late.
    pub plc_frames: u64,
    /// The part of `plc_frames` that only waited for a late packet: nothing was lost.
    pub waited_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayoutState {
    Idle,
    Buffering,
    Playing,
}

/// What the last review of the playout delay asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Adjustment {
    None,
    /// By this many milliseconds.
    Shrink(f64),
    Grow,
}

/// Per-sender sequence-ordered jitter buffer.
///
/// Times are milliseconds on any steady clock, as long as every call uses the same one.
pub struct JitterBuffer {
    config: JitterBufferConfig,
    state: PlayoutState,
    packets: BTreeMap<u32, JitterPacket>,
    next_seq: u32,
    eos_seen: bool,
    /// Frames concealed in a row while waiting for `next_seq` to arrive.
    waited: u32,
    arrival: ArrivalStats,
    /// Shortest delay since the last review. The shortest one matters because it is the one
    /// closest to running dry.
    lowest_delay_ms: f64,
    reviewed_ms: f64,
    adjustment: Adjustment,
    stats: JitterStats,
}

impl JitterBuffer {
    #[must_use]
    pub fn new(config: JitterBufferConfig) -> Self {
        Self {
            config,
            state: PlayoutState::Idle,
            packets: BTreeMap::new(),
            next_seq: 0,
            eos_seen: false,
            waited: 0,
            arrival: ArrivalStats::new(),
            lowest_delay_ms: f64::INFINITY,
            reviewed_ms: 0.0,
            adjustment: Adjustment::None,
            stats: JitterStats::default(),
        }
    }

    #[must_use]
    pub fn stats(&self) -> JitterStats {
        self.stats
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.state != PlayoutState::Idle || !self.packets.is_empty()
    }

    #[must_use]
    pub fn buffered_packets(&self) -> usize {
        self.packets.len()
    }

    #[cfg(test)]
    pub(crate) fn next_seq(&self) -> u32 {
        self.next_seq
    }

    /// Duration of one packet from this sender, in milliseconds.
    #[must_use]
    pub fn frame_ms(&self) -> u16 {
        self.config.frame_ms
    }

    fn frame(&self) -> f64 {
        f64::from(self.config.frame_ms.max(1))
    }

    /// `max_delay_ms` in whole packets.
    fn max_frames(&self) -> u32 {
        u32::from((self.config.max_delay_ms / self.config.frame_ms.max(1)).max(2))
    }

    /// Update the sender's packet duration so delay targets stay in milliseconds when the
    /// sender uses (or switches to) a different Opus frame duration than the local client.
    pub fn set_frame_ms(&mut self, frame_ms: u16) {
        let frame_ms = frame_ms.max(1);
        if frame_ms != self.config.frame_ms {
            self.config.frame_ms = frame_ms;
            self.arrival.start_talkspurt();
            self.restart_review();
        }
    }

    /// The delay aimed for: one packet plus the lateness this connection usually shows.
    #[must_use]
    pub fn target_delay_ms(&self) -> f64 {
        let min = f64::from(self.config.min_delay_ms);
        let max = f64::from(self.config.max_delay_ms).max(min);
        let target = if self.arrival.is_settled() {
            self.frame() + self.arrival.usual_lateness_ms() + MARGIN_MS
        } else {
            START_DELAY_MS.max(self.frame() + self.arrival.worst_lateness_ms())
        };
        target.clamp(min, max)
    }

    /// Delay of `next_seq` if it is played now, counting the packet itself.
    fn delay_ms(&self, now_ms: f64) -> Option<f64> {
        let frame = self.frame();
        self.arrival
            .playout_delay_ms(self.next_seq, now_ms, frame)
            .map(|delay| delay + frame)
    }

    /// Insert an incoming voice packet, reordering by `seq` and bounding max delay.
    pub fn push(&mut self, packet: JitterPacket, now_ms: f64) {
        self.stats.packets_pushed += 1;

        if self.state == PlayoutState::Idle {
            self.state = PlayoutState::Buffering;
            self.next_seq = packet.seq;
            self.eos_seen = false;
            self.waited = 0;
            self.arrival.start_talkspurt();
            self.restart_review();
        }
        self.arrival.record(
            packet.seq,
            now_ms,
            self.frame(),
            f64::from(self.config.max_delay_ms),
        );
        if packet.seq < self.next_seq {
            if self.state == PlayoutState::Playing {
                self.stats.late_dropped += 1;
                return;
            }
            self.next_seq = packet.seq;
        }

        if packet.flags.contains(VoiceFlags::END_OF_STREAM) {
            self.eos_seen = true;
        }

        self.packets.insert(packet.seq, packet);

        let max_frames = self.max_frames() as usize;
        while self.packets.len() > max_frames {
            if let Some((dropped_seq, _)) = self.packets.pop_first() {
                self.stats.overflow_dropped += 1;
                if self.state == PlayoutState::Playing
                    && dropped_seq >= self.next_seq
                    && let Some(&new_head) = self.packets.keys().next()
                {
                    self.next_seq = new_head;
                    self.waited = 0;
                    self.restart_review();
                }
            }
        }
    }

    /// Pop the next frame for audio playback (`Packet`, `Plc`, or `Silence`).
    pub fn pop(&mut self, now_ms: f64) -> JitterPop {
        if self.state == PlayoutState::Idle {
            return JitterPop::Silence;
        }

        if self.state == PlayoutState::Buffering {
            let Some(&first_seq) = self.packets.keys().next() else {
                return JitterPop::Silence;
            };
            self.next_seq = first_seq;
            let waited_enough = self
                .delay_ms(now_ms)
                .is_none_or(|delay| delay >= self.target_delay_ms());
            if !waited_enough && !self.eos_seen {
                return JitterPop::Silence;
            }
            self.state = PlayoutState::Playing;
        }

        let Some(&first_seq) = self.packets.keys().next() else {
            if self.eos_seen || self.waited >= self.max_frames() {
                self.state = PlayoutState::Idle;
                self.eos_seen = false;
                self.waited = 0;
                return JitterPop::Silence;
            }
            // Lost or late? Only the next arrival can tell, so hold the position until then.
            self.waited += 1;
            self.stats.plc_frames += 1;
            self.stats.waited_frames += 1;
            return JitterPop::Plc;
        };

        let missing = first_seq.saturating_sub(self.next_seq);
        if missing > 0 {
            // Missing for good. What was concealed while waiting already stood in for some.
            let already_concealed = self.waited.min(missing);
            self.stats.waited_frames -= u64::from(already_concealed);
            self.next_seq = if missing > self.max_frames() {
                first_seq
            } else {
                self.next_seq + already_concealed
            };
        }
        if self.waited > 0 {
            self.waited = 0;
            self.restart_review();
        }

        if let Some(pkt) = self.packets.remove(&self.next_seq) {
            self.review_delay(now_ms);
            self.next_seq = self.next_seq.wrapping_add(1);
            self.stats.packets_popped += 1;
            if pkt.flags.contains(VoiceFlags::END_OF_STREAM) && self.packets.is_empty() {
                self.state = PlayoutState::Idle;
                self.eos_seen = false;
            }
            return JitterPop::Packet(pkt);
        }

        self.next_seq = self.next_seq.wrapping_add(1);
        self.stats.plc_frames += 1;
        JitterPop::Plc
    }

    fn restart_review(&mut self) {
        self.lowest_delay_ms = f64::INFINITY;
        self.reviewed_ms = 0.0;
        self.adjustment = Adjustment::None;
    }

    /// Compare the delay at which `next_seq` is being played with the target.
    fn review_delay(&mut self, now_ms: f64) {
        if let Some(delay) = self.delay_ms(now_ms) {
            self.lowest_delay_ms = self.lowest_delay_ms.min(delay);
        }
        self.reviewed_ms += self.frame();
        if self.reviewed_ms < REVIEW_MS || !self.lowest_delay_ms.is_finite() {
            return;
        }
        let lowest = self.lowest_delay_ms;
        let target = self.target_delay_ms();
        self.restart_review();
        // The gap between the two thresholds keeps small variations from being chased.
        if lowest >= target + 2.0 * MARGIN_MS {
            self.adjustment = Adjustment::Shrink(lowest - target);
        } else if lowest < target - MARGIN_MS {
            self.adjustment = Adjustment::Grow;
        }
    }

    /// The delay has been this many milliseconds too long: play that much audio less, taking the
    /// next packet early to make up for it. Call [`Self::adjusted`] when starting on it.
    #[must_use]
    pub fn shrink_due(&self) -> Option<f64> {
        match self.adjustment {
            Adjustment::Shrink(ms)
                if self.state == PlayoutState::Playing
                    && self.packets.contains_key(&self.next_seq) =>
            {
                Some(ms)
            }
            _ => None,
        }
    }

    /// The delay is too short for this connection: play one packet's worth of filler at the next
    /// quiet moment, before a late packet forces a gap into the speech.
    #[must_use]
    pub fn grow_due(&self) -> bool {
        self.adjustment == Adjustment::Grow && self.state == PlayoutState::Playing
    }

    /// The caller is acting on [`Self::shrink_due`] or [`Self::grow_due`].
    pub fn adjusted(&mut self) {
        self.restart_review();
    }

    /// Forget all queued audio (the sender's stream restarted). What was learned about the
    /// connection stays.
    pub fn reset(&mut self) {
        self.state = PlayoutState::Idle;
        self.packets.clear();
        self.next_seq = 0;
        self.eos_seen = false;
        self.waited = 0;
        self.restart_review();
    }
}
