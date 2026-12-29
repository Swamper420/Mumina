//! Runs an upload test against the server: sends the generated stream at the rates that
//! [`Measurement`] asks for, and feeds it the server's reports.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use mumina_protocol::{MAX_PROBE_BYTES, PROBE_RECORD_HEADER_LEN, ProbeRefusal, ProbeReply};
use tokio::sync::mpsc;
use tracing::{debug, info};

use super::measure::{Arrived, DEADLINE, Measurement, Offer, SHAPE_FPS, Shape};
use super::setup::TestFailure;
use crate::ClientSession;

/// Payload of one record. Small enough for a fine delay reading at low rates.
const RECORD_BYTES: u64 = 8 * 1024;
/// A single write that blocks for this long is a stall.
const STALL: Duration = Duration::from_millis(120);
/// What may be on its way, in time at the offered rate. More only fills buffers.
const IN_FLIGHT_MS: u64 = 700;
/// Voice may get this much slower, for no longer than [`VOICE_PATIENCE`].
const VOICE_SLACK_MS: u32 = 150;
const VOICE_PATIENCE: Duration = Duration::from_millis(1_000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestError {
    pub reason: TestFailure,
    pub retry_after: Duration,
}

impl From<TestFailure> for TestError {
    fn from(reason: TestFailure) -> Self {
        Self {
            reason,
            retry_after: Duration::ZERO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub pct: u8,
    pub reached_kbps: u32,
}

/// Measure the upload to the server in bit/s. Dropping the future cancels the test.
///
/// `enough_bps` is a rate above which the exact number does not matter.
pub async fn run(
    session: &ClientSession,
    enough_bps: Option<u64>,
    mut progress: impl FnMut(Progress),
) -> Result<u64, TestError> {
    let probe_id = u32::from_le_bytes(mumina_crypto::random_bytes::<4>());
    let (mut writer, mut replies) = session
        .open_upload_probe(probe_id)
        .await
        .map_err(|_| TestFailure::Disconnected)?;

    // Reading is not cancel safe, so it gets a task that ends with the stream.
    let (reply_tx, mut reply_rx) = mpsc::channel(16);
    let reader = AbortOnDrop(tokio::spawn(async move {
        while let Ok(Some(reply)) = replies.next().await {
            if reply_tx.send(reply).await.is_err() {
                break;
            }
        }
    }));
    let accepted = tokio::time::timeout(Duration::from_secs(5), reply_rx.recv())
        .await
        .map_err(|_| TestFailure::TimedOut)?;
    match accepted {
        Some(ProbeReply::Accepted { probe_id: id }) if id == probe_id => {}
        Some(ProbeReply::Refused {
            reason,
            retry_after_ms,
            ..
        }) => {
            return Err(TestError {
                reason: match reason {
                    ProbeRefusal::ServerBusy => TestFailure::ServerBusy,
                    ProbeRefusal::AlreadyRunning | ProbeRefusal::Cooldown => TestFailure::TooSoon,
                    ProbeRefusal::Version => TestFailure::ServerMismatch,
                },
                retry_after: Duration::from_millis(retry_after_ms.into()),
            });
        }
        Some(_) => return Err(TestFailure::ServerMismatch.into()),
        None => return Err(TestFailure::Disconnected.into()),
    }

    // Writes block when the link is full, and must not be dropped half way.
    let (record_tx, mut record_rx) = mpsc::unbounded_channel::<(u16, usize)>();
    let stalls = Arc::new(AtomicU32::new(0));
    let broken = Arc::new(AtomicBool::new(false));
    let (w_stalls, w_broken) = (Arc::clone(&stalls), Arc::clone(&broken));
    let sender = AbortOnDrop(tokio::spawn(async move {
        let mut last_step = 0;
        while let Some((step, bytes)) = record_rx.recv().await {
            let begun = Instant::now();
            last_step = step;
            if writer.send_sample(step, bytes).await.is_err() {
                w_broken.store(true, Ordering::Release);
                return;
            }
            if begun.elapsed() > STALL {
                w_stalls.fetch_add(1, Ordering::Relaxed);
            }
        }
        let _ = writer.finish(last_step).await;
    }));

    let begun = Instant::now();
    let mut test = Measurement::new(enough_bps, MAX_PROBE_BYTES - 256 * 1024);
    let mut shape = Shape::new();
    let mut voice = VoiceWatch::new(session, begun);
    let mut ticks = tokio::time::interval(Duration::from_secs(1) / SHAPE_FPS);
    // After a hiccup the missed pictures follow at once, as they would from an encoder.
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Burst);
    let (mut sent, mut arrived, mut stalls_seen) = (0u64, 0u64, 0u32);
    let (mut reached_kbps, mut pictures) = (0, 0u64);
    let result = loop {
        tokio::select! {
            biased;
            reply = reply_rx.recv() => {
                let now = begun.elapsed();
                match reply {
                    Some(ProbeReply::Report { step, received_bytes, step_bytes, step_elapsed_us,
                        median_delay_us, .. }) => {
                        arrived = received_bytes;
                        let report = Arrived {
                            step,
                            total_bytes: received_bytes,
                            step_bytes,
                            step_elapsed_us,
                            median_delay_us,
                        };
                        debug!(?report, offer = ?test.offer(), "upload test report");
                        test.on_report(report, now);
                        if let Offer::Send { bps, .. } = test.offer() {
                            reached_kbps = reached_kbps.max((bps / 1_000) as u32);
                        }
                        progress(Progress { pct: test.progress_pct(now), reached_kbps });
                    }
                    Some(ProbeReply::LimitReached { .. }) => break Err(TestFailure::TimedOut),
                    Some(_) => {}
                    None => break Err(TestFailure::Disconnected),
                }
            }
            _ = ticks.tick() => {}
        }
        let now = begun.elapsed();
        test.on_time(now, sent, arrived);
        while stalls_seen < stalls.load(Ordering::Relaxed) {
            stalls_seen += 1;
            test.on_stall();
        }
        if broken.load(Ordering::Acquire) {
            break Err(TestFailure::Disconnected);
        }
        if voice.impaired(session) {
            break Err(TestFailure::VoiceImpaired);
        }
        match test.offer() {
            Offer::Done(result) => break result,
            Offer::Pause => {}
            Offer::Send { step, bps } => {
                // One picture per tick, also when a report woke us.
                if due_by(now) <= pictures {
                    continue;
                }
                pictures += 1;
                let (picture, sound) = shape.next(bps);
                if sent.saturating_sub(arrived) > bps / 8_000 * IN_FLIGHT_MS + 64 * 1024 {
                    continue;
                }
                for mut left in [picture, sound] {
                    while left > 0 {
                        let part = left.min(RECORD_BYTES);
                        left -= part;
                        let payload = part.saturating_sub(PROBE_RECORD_HEADER_LEN as u64);
                        sent += payload + PROBE_RECORD_HEADER_LEN as u64;
                        let _ = record_tx.send((step, payload as usize));
                    }
                }
            }
        }
        if now > DEADLINE + Duration::from_secs(1) {
            break Err(TestFailure::TimedOut);
        }
    };
    drop(record_tx);
    if result.is_ok() {
        // Say goodbye properly. The server frees our place either way.
        let _ = tokio::time::timeout(Duration::from_millis(500), sender.join()).await;
    }
    drop(reader);
    info!(?result, took = ?begun.elapsed(), sent, "upload test finished");
    result.map_err(Into::into)
}

/// Pictures due by `now`.
fn due_by(now: Duration) -> u64 {
    now.as_micros() as u64 * u64::from(SHAPE_FPS) / 1_000_000 + 1
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl AbortOnDrop {
    async fn join(mut self) {
        let _ = (&mut self.0).await;
    }
}

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Notices when the test makes voice late.
struct VoiceWatch {
    baseline_ms: u32,
    late_since: Option<Instant>,
    checked: Instant,
}

impl VoiceWatch {
    fn new(session: &ClientSession, now: Instant) -> Self {
        Self {
            baseline_ms: session.network_stats().quic_rtt_ms,
            late_since: None,
            checked: now,
        }
    }

    fn impaired(&mut self, session: &ClientSession) -> bool {
        let now = Instant::now();
        if now - self.checked < Duration::from_millis(100) {
            return false;
        }
        self.checked = now;
        let rtt = session.network_stats().quic_rtt_ms;
        self.baseline_ms = self.baseline_ms.min(rtt);
        if rtt <= self.baseline_ms + VOICE_SLACK_MS {
            self.late_since = None;
            return false;
        }
        now - *self.late_since.get_or_insert(now) > VOICE_PATIENCE
    }
}
