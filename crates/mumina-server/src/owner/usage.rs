//! Measures traffic, voice time and load. Only totals: nobody's voice time is kept by name.

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mumina_net::quinn;

use super::system;
use crate::state::ServerState;
use crate::store::usage::HourUsage;
use crate::transport::PeerConn;

/// How often `sample` is meant to be called.
pub(crate) const SAMPLE_EVERY: Duration = Duration::from_secs(10);

/// Who is here right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Presence {
    pub(crate) people: u32,
    pub(crate) in_voice: u32,
    pub(crate) bots: u32,
}

/// The load over the last sample.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Load {
    pub(crate) bytes_in_per_sec: u64,
    pub(crate) bytes_out_per_sec: u64,
    pub(crate) cpu_permille: u32,
}

#[derive(Default)]
pub(crate) struct Usage {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// Counters of each open connection when they were last read.
    connections: std::collections::HashMap<usize, (u64, u64)>,
    web: (u64, u64),
    cpu_ms: u64,
    sampled_at: Option<Instant>,
    load: Load,
    /// Not in the database yet.
    pending: HourUsage,
    voice_ms: u64,
}

pub(crate) fn presence(state: &ServerState) -> Presence {
    let mut people = HashSet::new();
    let mut in_voice = HashSet::new();
    let mut bots = 0;
    for session in state.sessions.values() {
        if session.peer.is_bot {
            bots += 1;
            continue;
        }
        people.insert(session.peer.account_id);
        if session.peer.channel_id.is_some() {
            in_voice.insert(session.peer.account_id);
        }
    }
    let count = |set: &HashSet<_>| u32::try_from(set.len()).unwrap_or(u32::MAX);
    Presence {
        people: count(&people),
        in_voice: count(&in_voice),
        bots,
    }
}

impl Usage {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn load(&self) -> Load {
        self.lock().load
    }

    /// Count what happened since the last sample.
    pub(crate) fn sample(&self, state: &ServerState) {
        let mut open = Vec::new();
        for session in state.sessions.values() {
            let quic: Option<&quinn::Connection> = match &session.conn {
                PeerConn::Quic(conn) => Some(conn),
                #[cfg(feature = "web")]
                PeerConn::Web(_) => None,
            };
            for conn in quic.into_iter().chain(&session.voice_conn) {
                let stats = conn.stats();
                open.push((conn.stable_id(), (stats.udp_rx.bytes, stats.udp_tx.bytes)));
            }
        }
        #[cfg(feature = "web")]
        let web = crate::web::traffic::totals();
        #[cfg(not(feature = "web"))]
        let web = (0, 0);
        self.lock().add(
            open,
            web,
            system::cpu_time_ms(),
            presence(state),
            Instant::now(),
        );
    }

    /// Take what has to be added to the database.
    pub(crate) fn take_pending(&self) -> HourUsage {
        let mut inner = self.lock();
        let mut pending = std::mem::take(&mut inner.pending);
        pending.voice_secs = inner.voice_ms / 1000;
        inner.voice_ms %= 1000;
        pending
    }
}

impl Inner {
    fn add(
        &mut self,
        open: Vec<(usize, (u64, u64))>,
        web: (u64, u64),
        cpu_ms: u64,
        presence: Presence,
        now: Instant,
    ) {
        let first = self.sampled_at.is_none();
        let elapsed = self
            .sampled_at
            .replace(now)
            .map_or(Duration::ZERO, |last| now.duration_since(last));
        let (mut bytes_in, mut bytes_out) = (
            web.0.saturating_sub(self.web.0),
            web.1.saturating_sub(self.web.1),
        );
        self.web = web;
        let before = std::mem::take(&mut self.connections);
        for (id, (rx, tx)) in open {
            let (old_rx, old_tx) = before.get(&id).copied().unwrap_or_default();
            bytes_in += rx.saturating_sub(old_rx);
            bytes_out += tx.saturating_sub(old_tx);
            self.connections.insert(id, (rx, tx));
        }
        let cpu = cpu_ms.saturating_sub(std::mem::replace(&mut self.cpu_ms, cpu_ms));
        self.pending.bytes_in += bytes_in;
        self.pending.bytes_out += bytes_out;
        self.pending.peak_people = self.pending.peak_people.max(presence.people);
        // Somebody alone in a channel is not talking to anyone, but does use it.
        // After sleeping, the machine must not count the night as voice time.
        let counted = elapsed.min(SAMPLE_EVERY * 3);
        self.voice_ms +=
            u64::from(presence.in_voice) * u64::try_from(counted.as_millis()).unwrap_or(0);
        let ms = u64::try_from(elapsed.as_millis()).unwrap_or(0);
        if first || ms == 0 {
            return;
        }
        self.load = Load {
            bytes_in_per_sec: bytes_in * 1000 / ms,
            bytes_out_per_sec: bytes_out * 1000 / ms,
            cpu_permille: u32::try_from(cpu * 1000 / ms / u64::from(system::cores()))
                .unwrap_or(1000)
                .min(1000),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_counts_once_and_voice_time_adds_up() {
        let usage = Usage::default();
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let two = Presence {
            people: 3,
            in_voice: 2,
            bots: 1,
        };
        let add = |open: Vec<_>, web, presence, now| usage.lock().add(open, web, 0, presence, now);
        add(vec![(1, (100, 200))], (0, 0), two, at(0));
        add(vec![(1, (150, 1200)), (2, (10, 0))], (5, 7), two, at(10));
        assert_eq!(usage.load().bytes_out_per_sec, 100);
        // Connection 1 is gone, and the counters of 2 went on.
        add(vec![(2, (30, 0))], (5, 7), Presence::default(), at(20));
        let sum = usage.take_pending();
        assert_eq!((sum.bytes_in, sum.bytes_out), (100 + 60 + 5 + 20, 1207));
        assert_eq!((sum.voice_secs, sum.peak_people), (20, 3));
        assert_eq!(usage.take_pending(), HourUsage::default());
        add(vec![], (5, 7), two, at(100_000));
        assert_eq!(usage.take_pending().voice_secs, 60, "a sleeping machine");
    }
}
