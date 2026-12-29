//! Lock-free audio-blind SFU voice routing table and channel quality advisor.
//!
//! `VoiceRouter` decouples the per-packet voice forwarding hot path from `ServerState`'s main
//! async `RwLock`. The routing snapshot is rebuilt only when channel membership, mute/deafen
//! state, or dedicated `VoiceBind` connections change.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

use bytes::{Bytes, BytesMut};
use mumina_protocol::{ChannelId, SessionId, VoiceDatagram};
use tracing::debug;

use crate::transport::PeerConn;

/// Quality reports older than this are ignored when computing channel advice.
const REPORT_TTL: Duration = Duration::from_secs(8);
/// Hold elevated 2x RED advice at least this long after conditions calm down to prevent flapping.
const DEESCALATE_HOLD: Duration = Duration::from_secs(10);
/// Minimum interval between repeated unchanged-depth advice updates while elevated.
const ELEVATED_REFRESH: Duration = Duration::from_secs(5);

/// Escalate to 2x RED when any listener reports >= 1.5% loss or >= 6 late drops/min.
const ESCALATE_LOSS_X10: u16 = 15;
const ESCALATE_LATE_PER_MIN: u16 = 6;
/// Return to 1x RED once every listener is <= 0.5% loss and <= 1 late drop/min.
const CALM_LOSS_X10: u16 = 5;
const CALM_LATE_PER_MIN: u16 = 1;

/// Pre-resolved forwarding target list for one active, non-server-muted speaker.
#[derive(Clone)]
pub(crate) struct VoiceSenderRoute {
    pub(crate) channel_id: ChannelId,
    pub(crate) targets: Arc<[PeerConn]>,
}

/// Immutable snapshot of all voice forwarding routes across the server.
#[derive(Default)]
pub(crate) struct VoiceRoutingTable {
    pub(crate) senders: HashMap<SessionId, VoiceSenderRoute>,
}

#[derive(Debug, Clone, Copy)]
struct ListenerReport {
    channel_id: ChannelId,
    loss_pct_x10: u16,
    late_per_min: u16,
    updated_at: Instant,
}

#[derive(Debug, Clone, Copy)]
struct ChannelAdviceState {
    depth: u8,
    elevated_until: Instant,
    last_sent_at: Instant,
}

#[derive(Default)]
struct QualityTracker {
    reports: HashMap<SessionId, ListenerReport>,
    channels: HashMap<ChannelId, ChannelAdviceState>,
}

/// Shared SFU voice router safe to query concurrently from every QUIC/Web datagram task.
#[derive(Default)]
pub(crate) struct VoiceRouter {
    table: RwLock<Arc<VoiceRoutingTable>>,
    quality: Mutex<QualityTracker>,
}

impl VoiceRouter {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Atomically replace the routing snapshot after a membership or `VoiceBind` mutation.
    pub(crate) fn replace(&self, next: VoiceRoutingTable) {
        *self.table.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(next);
    }

    /// Forward one raw wire voice datagram from `sender_id` without acquiring `ServerState`'s
    /// async lock. Validates protocol version + channel, stamps the authenticated `sender_id`
    /// in-place, and fans out to every non-deafened peer in the channel.
    pub(crate) fn forward_raw(&self, sender_id: SessionId, raw: Bytes) {
        let Ok(channel_id) = VoiceDatagram::peek_channel(&raw) else {
            return;
        };
        let table = Arc::clone(&self.table.read().unwrap_or_else(PoisonError::into_inner));
        let Some(route) = table.senders.get(&sender_id) else {
            return;
        };
        if route.channel_id != channel_id || route.targets.is_empty() {
            return;
        }
        let encoded = match raw.try_into_mut() {
            Ok(mut owned) => {
                VoiceDatagram::stamp_sender_id(&mut owned, sender_id);
                owned.freeze()
            }
            Err(shared) => {
                let mut copied = BytesMut::from(shared.as_ref());
                VoiceDatagram::stamp_sender_id(&mut copied, sender_id);
                copied.freeze()
            }
        };
        for target in route.targets.iter() {
            if let Err(err) = target.send_datagram(encoded.clone()) {
                debug!(sender_id, error = %err, "datagram forward skipped");
            }
        }
    }

    /// Record a listener's periodic quality report and return `Some((max_loss_pct_x10, depth))`
    /// when channel speakers should receive an updated `ChannelVoiceAdvice`.
    pub(crate) fn record_quality_report(
        &self,
        channel_id: ChannelId,
        reporter: SessionId,
        loss_pct_x10: u16,
        late_per_min: u16,
    ) -> Option<(u16, u8)> {
        self.record_quality_report_at(
            channel_id,
            reporter,
            loss_pct_x10,
            late_per_min,
            Instant::now(),
        )
    }

    fn record_quality_report_at(
        &self,
        channel_id: ChannelId,
        reporter: SessionId,
        loss_pct_x10: u16,
        late_per_min: u16,
        now: Instant,
    ) -> Option<(u16, u8)> {
        let mut tracker = self.quality.lock().unwrap_or_else(PoisonError::into_inner);
        tracker.reports.insert(
            reporter,
            ListenerReport {
                channel_id,
                loss_pct_x10: loss_pct_x10.min(1000),
                late_per_min,
                updated_at: now,
            },
        );
        tracker
            .reports
            .retain(|_, r| now.saturating_duration_since(r.updated_at) <= REPORT_TTL);

        let (mut max_loss, mut max_late) = (0_u16, 0_u16);
        for report in tracker
            .reports
            .values()
            .filter(|r| r.channel_id == channel_id)
        {
            max_loss = max_loss.max(report.loss_pct_x10);
            max_late = max_late.max(report.late_per_min);
        }

        let state = tracker
            .channels
            .entry(channel_id)
            .or_insert(ChannelAdviceState {
                depth: 1,
                elevated_until: now,
                last_sent_at: now.checked_sub(ELEVATED_REFRESH).unwrap_or(now),
            });

        let should_escalate = max_loss >= ESCALATE_LOSS_X10 || max_late >= ESCALATE_LATE_PER_MIN;
        let is_calm = max_loss <= CALM_LOSS_X10 && max_late <= CALM_LATE_PER_MIN;

        let prev_depth = state.depth;
        if should_escalate {
            state.depth = 2;
            state.elevated_until = now + DEESCALATE_HOLD;
        } else if state.depth > 1 && is_calm && now >= state.elevated_until {
            state.depth = 1;
        }

        let changed = state.depth != prev_depth;
        let refresh = state.depth > 1
            && now.saturating_duration_since(state.last_sent_at) >= ELEVATED_REFRESH;
        if changed || refresh {
            state.last_sent_at = now;
            Some((max_loss, state.depth))
        } else {
            None
        }
    }

    /// Drop any saved quality reports from `session_id` when they leave a channel or disconnect.
    pub(crate) fn remove_reporter(&self, session_id: SessionId) {
        let mut tracker = self.quality.lock().unwrap_or_else(PoisonError::into_inner);
        tracker.reports.remove(&session_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_advice_escalates_fast_and_deescalates_with_hysteresis() {
        let router = VoiceRouter::new();
        let t0 = Instant::now();

        // Calm reports stay at default 1x RED without spamming advice.
        assert_eq!(router.record_quality_report_at(1, 10, 0, 0, t0), None);

        // Loss >= 1.5% escalates immediately to 2x RED.
        assert_eq!(
            router.record_quality_report_at(1, 10, 20, 0, t0 + Duration::from_secs(1)),
            Some((20, 2))
        );

        // Calm report right away holds 2x RED during hysteresis window.
        assert_eq!(
            router.record_quality_report_at(1, 10, 0, 0, t0 + Duration::from_secs(4)),
            None
        );

        // Once the hold expires and reports stay calm, it steps back to 1x RED.
        assert_eq!(
            router.record_quality_report_at(1, 10, 0, 0, t0 + Duration::from_secs(12)),
            Some((0, 1))
        );
    }
}
