//! Per-sender adaptive jitter buffer with reordering, PLC triggers, and clean EOS drain.

use std::collections::BTreeMap;

use bytes::Bytes;
use mumina_protocol::VoiceFlags;

/// Jitter buffer sizing parameters in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JitterBufferConfig {
    pub min_delay_ms: u16,
    pub target_delay_ms: u16,
    pub max_delay_ms: u16,
    pub frame_ms: u16,
}

impl Default for JitterBufferConfig {
    fn default() -> Self {
        Self {
            min_delay_ms: 20,
            target_delay_ms: 40,
            max_delay_ms: 160,
            frame_ms: 20,
        }
    }
}

/// A packet this many sequence numbers behind the playout head cannot be ordinary reordering
/// (that is ≥ 80 ms even at 2.5 ms frames); it means the sender restarted its stream.
const STREAM_RESTART_SEQ_GAP: u32 = 32;

/// Single queued voice packet inside a jitter buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitterPacket {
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
    pub plc_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayoutState {
    Idle,
    Buffering,
    Playing,
}

/// Per-sender sequence-ordered jitter buffer.
pub struct JitterBuffer {
    config: JitterBufferConfig,
    state: PlayoutState,
    packets: BTreeMap<u32, JitterPacket>,
    next_seq: u32,
    eos_seen: bool,
    consecutive_plc: u32,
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
            consecutive_plc: 0,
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

    /// Duration of one packet from this sender, in milliseconds.
    #[must_use]
    pub fn frame_ms(&self) -> u16 {
        self.config.frame_ms
    }

    /// Update the sender's packet duration so delay targets stay in milliseconds when the
    /// sender uses (or switches to) a different Opus frame duration than the local client.
    pub fn set_frame_ms(&mut self, frame_ms: u16) {
        self.config.frame_ms = frame_ms.max(1);
    }

    /// Insert an incoming voice packet, reordering by `seq` and bounding max delay.
    pub fn push(&mut self, packet: JitterPacket) {
        self.stats.packets_pushed += 1;

        if self.state == PlayoutState::Idle {
            self.state = PlayoutState::Buffering;
            self.next_seq = packet.seq;
            self.eos_seen = false;
            self.consecutive_plc = 0;
        } else if self.state == PlayoutState::Playing && packet.seq < self.next_seq {
            if self.next_seq - packet.seq <= STREAM_RESTART_SEQ_GAP {
                self.stats.late_dropped += 1;
                return;
            }
            // Far behind the playout head: the sender restarted its capture pipeline (e.g. after
            // an Opus settings change) and its sequence numbers began again. Resynchronise
            // instead of discarding its new stream as "late".
            self.packets.clear();
            self.state = PlayoutState::Buffering;
            self.next_seq = packet.seq;
            self.eos_seen = false;
            self.consecutive_plc = 0;
        } else if self.state == PlayoutState::Buffering && packet.seq < self.next_seq {
            self.next_seq = packet.seq;
        }

        if packet.flags.contains(VoiceFlags::END_OF_STREAM) {
            self.eos_seen = true;
        }

        self.packets.insert(packet.seq, packet);

        let frame_ms = self.config.frame_ms.max(1);
        let max_frames = usize::from((self.config.max_delay_ms / frame_ms).max(2));
        while self.packets.len() > max_frames {
            if let Some((dropped_seq, _)) = self.packets.pop_first() {
                self.stats.overflow_dropped += 1;
                if self.state == PlayoutState::Playing
                    && dropped_seq >= self.next_seq
                    && let Some(&new_head) = self.packets.keys().next()
                {
                    self.next_seq = new_head;
                }
            }
        }
    }

    /// Pop the next frame for audio playback (`Packet`, `Plc`, or `Silence`).
    pub fn pop(&mut self) -> JitterPop {
        let frame_ms = self.config.frame_ms.max(1);
        let target_frames = usize::from((self.config.target_delay_ms / frame_ms).max(1));
        let max_plc_frames = u32::from((self.config.max_delay_ms / frame_ms).clamp(2, 10));

        if self.state == PlayoutState::Buffering {
            let ready =
                self.packets.len() >= target_frames || (self.eos_seen && !self.packets.is_empty());
            if !ready {
                return JitterPop::Silence;
            }
            if let Some(&first_seq) = self.packets.keys().next() {
                self.next_seq = first_seq;
            }
            self.state = PlayoutState::Playing;
            self.consecutive_plc = 0;
        }

        if self.state == PlayoutState::Idle {
            return JitterPop::Silence;
        }

        if let Some(pkt) = self.packets.remove(&self.next_seq) {
            self.next_seq = self.next_seq.wrapping_add(1);
            self.consecutive_plc = 0;
            self.stats.packets_popped += 1;
            if pkt.flags.contains(VoiceFlags::END_OF_STREAM) && self.packets.is_empty() {
                self.state = PlayoutState::Idle;
                self.eos_seen = false;
            }
            return JitterPop::Packet(pkt);
        }

        if self.packets.is_empty() && (self.eos_seen || self.consecutive_plc >= max_plc_frames) {
            self.state = PlayoutState::Idle;
            self.eos_seen = false;
            self.consecutive_plc = 0;
            return JitterPop::Silence;
        }

        self.next_seq = self.next_seq.wrapping_add(1);
        self.consecutive_plc += 1;
        self.stats.plc_frames += 1;
        JitterPop::Plc
    }

    pub fn reset(&mut self) {
        self.state = PlayoutState::Idle;
        self.packets.clear();
        self.next_seq = 0;
        self.eos_seen = false;
        self.consecutive_plc = 0;
    }
}
