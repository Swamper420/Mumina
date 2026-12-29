//! Per-sender adaptive jitter buffer with reordering, RED injection, Opus FEC hints, PLC
//! triggers, and clean EOS drain.
//!
//! Tuned for robustness-first, hassle-free operation:
//! - **Growing** is fast and proactive: late/waited packets immediately add a decaying safety
//!   boost, and [`JitterBuffer::grow_due`] asks the mixer to time-stretch audio via WSOLA
//!   *before* an underrun hits.
//! - **Shrinking** is conservative: the buffer waits for sustained calm playout before asking
//!   the mixer to smoothly cut spare delay via pitch-matched splicing.
//! - **Loss & reordering recovery**: RED copies injected via [`JitterBuffer::push_redundant`]
//!   fill gaps losslessly; remaining single-packet gaps yield [`JitterPop::Fec`] when the next
//!   packet is already queued, falling back to [`JitterPop::Plc`] only when neither is available.

mod arrival;

use std::collections::BTreeMap;

use bytes::Bytes;
use mumina_protocol::VoiceFlags;

use arrival::ArrivalStats;

/// Extra startup delay above one frame until a sender's connection has been measured, in ms.
const START_EXTRA_MS: f64 = 20.0;
/// Safety margin held on top of measured lateness (covers OS scheduling + mixer jitter).
const MARGIN_MS: f64 = 10.0;
/// The delay is compared with the target once per this much played audio.
const REVIEW_MS: f64 = 500.0;
/// Clean played audio required after a spike before shrinking delay back down.
const CALM_BEFORE_SHRINK_MS: f64 = 6_000.0;
/// Cap on the fast-attack safety boost added on repeated late/waited packets.
const MAX_SPIKE_BOOST_MS: f64 = 60.0;
/// How much safety boost decays per review once calm.
const BOOST_DECAY_STEP_MS: f64 = 2.0;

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
            min_delay_ms: 25,
            max_delay_ms: 240,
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
    /// Missing frame recovered using Opus in-band FEC (LBRR) carried by the following packet.
    Fec(Bytes),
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
    /// Frames healed losslessly by a piggybacked RED copy.
    pub red_recovered: u64,
    /// Missing frames recovered using Opus in-band FEC from the following packet.
    pub fec_recovered: u64,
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

struct QueuedPacket {
    packet: JitterPacket,
    from_red: bool,
}

/// Per-sender sequence-ordered jitter buffer.
///
/// Times are milliseconds on any steady clock, as long as every call uses the same one.
pub struct JitterBuffer {
    config: JitterBufferConfig,
    state: PlayoutState,
    packets: BTreeMap<u32, QueuedPacket>,
    next_seq: u32,
    eos_seen: bool,
    /// Frames concealed in a row while waiting for `next_seq` to arrive.
    waited: u32,
    arrival: ArrivalStats,
    /// Fast-attack / slow-decay headroom added when late or waited packets occur.
    spike_boost_ms: f64,
    /// Clean speech played since the last late or waited event.
    calm_ms: f64,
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
            spike_boost_ms: 0.0,
            calm_ms: CALM_BEFORE_SHRINK_MS,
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

    /// Measured recent arrival lateness (jitter) in milliseconds for telemetry.
    #[must_use]
    pub fn measured_jitter_ms(&self) -> f64 {
        self.arrival.recent_jitter_ms()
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

    /// The delay aimed for: one packet plus measured lateness, safety margin, and any active
    /// fast-attack spike boost, bounded within `[effective_min, max_delay_ms]`.
    #[must_use]
    pub fn target_delay_ms(&self) -> f64 {
        let min = f64::from(self.config.min_delay_ms).max(self.frame() + MARGIN_MS);
        let max = f64::from(self.config.max_delay_ms).max(min);
        let base = if self.arrival.is_settled() {
            self.frame() + self.arrival.usual_lateness_ms() + MARGIN_MS
        } else {
            let start = (self.frame() + START_EXTRA_MS).max(min);
            start.max(self.frame() + self.arrival.worst_lateness_ms())
        };
        (base + self.spike_boost_ms).clamp(min, max)
    }

    /// Delay of `next_seq` if it is played now, counting the packet itself.
    fn delay_ms(&self, now_ms: f64) -> Option<f64> {
        let frame = self.frame();
        self.arrival
            .playout_delay_ms(self.next_seq, now_ms, frame)
            .map(|delay| delay + frame)
    }

    fn note_lateness_event(&mut self) {
        self.calm_ms = 0.0;
        self.spike_boost_ms = (self.spike_boost_ms + self.frame()).min(MAX_SPIKE_BOOST_MS);
        if self.state == PlayoutState::Playing {
            self.adjustment = Adjustment::Grow;
        }
    }

    fn trim_overflow(&mut self) {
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

    /// Insert an incoming primary voice packet, reordering by `seq` and bounding max delay.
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
            packet.timestamp,
            now_ms,
            self.frame(),
            f64::from(self.config.max_delay_ms),
        );
        if packet.seq < self.next_seq {
            if self.state == PlayoutState::Playing {
                self.stats.late_dropped += 1;
                self.note_lateness_event();
                return;
            }
            self.next_seq = packet.seq;
        }

        if packet.flags.contains(VoiceFlags::END_OF_STREAM) {
            self.eos_seen = true;
        }

        // If a RED copy already filled this slot, upgrade it to a primary arrival so RED recovery
        // is only credited when the primary packet actually never made it in time.
        self.packets.insert(
            packet.seq,
            QueuedPacket {
                packet,
                from_red: false,
            },
        );
        self.trim_overflow();
    }

    /// Inject a redundant prior frame unpacked from a `VoiceFlags::HAS_RED` datagram.
    ///
    /// Never modifies arrival statistics or late-drop counters; fills only missing unplayed slots.
    pub fn push_redundant(&mut self, packet: JitterPacket) {
        if self.state == PlayoutState::Idle {
            return;
        }
        if packet.seq < self.next_seq {
            if self.state == PlayoutState::Playing {
                return;
            }
            self.next_seq = packet.seq;
        }
        if self.packets.contains_key(&packet.seq) {
            return;
        }
        if packet.flags.contains(VoiceFlags::END_OF_STREAM) {
            self.eos_seen = true;
        }
        self.packets.insert(
            packet.seq,
            QueuedPacket {
                packet,
                from_red: true,
            },
        );
        self.trim_overflow();
    }

    /// Pop the next frame for audio playback (`Packet`, `Fec`, `Plc`, or `Silence`).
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
            if self.waited == 0 {
                self.note_lateness_event();
            }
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

        if let Some(queued) = self.packets.remove(&self.next_seq) {
            if queued.from_red {
                self.stats.red_recovered += 1;
            }
            self.calm_ms += self.frame();
            self.review_delay(now_ms);
            self.next_seq = self.next_seq.wrapping_add(1);
            self.stats.packets_popped += 1;
            if queued.packet.flags.contains(VoiceFlags::END_OF_STREAM) && self.packets.is_empty() {
                self.state = PlayoutState::Idle;
                self.eos_seen = false;
            }
            return JitterPop::Packet(queued.packet);
        }

        // Packet `next_seq` is lost: if `next_seq + 1` is already queued, try Opus in-band FEC
        // (LBRR) before falling back to blind PLC.
        let lookahead_seq = self.next_seq.wrapping_add(1);
        self.next_seq = lookahead_seq;
        if let Some(next_pkt) = self.packets.get(&lookahead_seq)
            && !next_pkt.packet.payload.is_empty()
            && !next_pkt.packet.flags.contains(VoiceFlags::DTX)
        {
            self.stats.fec_recovered += 1;
            return JitterPop::Fec(next_pkt.packet.payload.clone());
        }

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
        if self.calm_ms >= CALM_BEFORE_SHRINK_MS && self.spike_boost_ms > 0.0 {
            self.spike_boost_ms = (self.spike_boost_ms - BOOST_DECAY_STEP_MS).max(0.0);
        }
        let lowest = self.lowest_delay_ms;
        let target = self.target_delay_ms();
        self.restart_review();
        // Hysteresis keeps small variations from being chased; shrinking waits for sustained calm.
        if lowest < target - MARGIN_MS * 0.5 {
            self.adjustment = Adjustment::Grow;
        } else if self.calm_ms >= CALM_BEFORE_SHRINK_MS && lowest >= target + MARGIN_MS {
            self.adjustment = Adjustment::Shrink(lowest - target);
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

    /// The delay is too short for this connection: lengthen audio smoothly via WSOLA stretch
    /// (or quiet filler) before a late packet forces a gap into speech or music.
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
