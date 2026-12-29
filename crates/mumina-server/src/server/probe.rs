//! Upload tests (`StreamKind::VideoProbe`): count what arrives, say so, keep nothing.
//!
//! The payload is thrown away as it comes in. No other state of the server is touched, and
//! nothing about a test is logged.

mod meter;
mod slots;

use std::sync::Arc;
use std::time::Duration;

use mumina_net::{
    NetError, PROBE_ABORT_CODE, ProbeRecordReader, STREAM_PRIORITY_CONTROL, quinn,
    read_cbor_frame_within, write_cbor_frame,
};
use mumina_protocol::{
    AccountId, MAX_PROBE_BYTES, MAX_PROBE_DURATION_MS, PROBE_REPORT_INTERVAL_MS, PROBE_VERSION,
    ProbeRecordHeader, ProbeRecordKind, ProbeRefusal, ProbeReply, ProbeStart,
};
use tokio::time::{Instant, MissedTickBehavior};

use meter::Meter;
pub(crate) use slots::ProbeSlots;

/// More than an encoded [`ProbeStart`] takes.
const MAX_START_BYTES: usize = 128;
/// How long the client has to say what it wants, and to take a reply.
const PATIENCE: Duration = Duration::from_secs(2);

/// What arrived next on the stream.
enum Input {
    Header(Option<ProbeRecordHeader>),
    PayloadDone,
}

/// Why a test ended before the client was done.
enum End {
    /// Nobody is waiting for an answer.
    Silent,
    Limit,
}

pub(super) async fn handle_probe_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    account: AccountId,
    slots: Arc<ProbeSlots>,
) {
    let _ = send.set_priority(STREAM_PRIORITY_CONTROL);
    let start = read_cbor_frame_within::<ProbeStart>(&mut recv, MAX_START_BYTES);
    let start = match tokio::time::timeout(PATIENCE, start).await {
        Ok(Ok(Some(start))) => start,
        _ => {
            let _ = send.reset(PROBE_ABORT_CODE.into());
            let _ = recv.stop(PROBE_ABORT_CODE.into());
            return;
        }
    };
    let probe_id = start.probe_id;
    let admitted = if start.version == PROBE_VERSION {
        slots.acquire(account, Instant::now())
    } else {
        Err((ProbeRefusal::Version, Duration::ZERO))
    };
    // Freed however this function ends, also when its task is dropped.
    let _slot = match admitted {
        Ok(slot) => slot,
        Err((reason, wait)) => {
            let refused = ProbeReply::Refused {
                probe_id,
                reason,
                retry_after_ms: u32::try_from(wait.as_millis()).unwrap_or(u32::MAX),
            };
            let _ = recv.stop(PROBE_ABORT_CODE.into());
            if reply(&mut send, &refused).await {
                let _ = send.finish();
            }
            return;
        }
    };

    let deadline = Instant::now() + Duration::from_millis(MAX_PROBE_DURATION_MS);
    let mut records = ProbeRecordReader::new(recv);
    let mut meter = Meter::new(probe_id);
    let last = match measure(&mut send, &mut records, &mut meter, deadline).await {
        Ok(()) => meter.finished(),
        Err(End::Limit) => meter.limit_reached(),
        Err(End::Silent) => {
            records.stop();
            let _ = send.reset(PROBE_ABORT_CODE.into());
            return;
        }
    };
    records.stop();
    if reply(&mut send, &last).await {
        let _ = send.finish();
    }
}

/// `false` when the client does not take it in time.
async fn reply(send: &mut quinn::SendStream, message: &ProbeReply) -> bool {
    matches!(
        tokio::time::timeout(PATIENCE, write_cbor_frame(send, message)).await,
        Ok(Ok(()))
    )
}

/// Run until the client says that it is done.
async fn measure(
    send: &mut quinn::SendStream,
    records: &mut ProbeRecordReader,
    meter: &mut Meter,
    deadline: Instant,
) -> Result<(), End> {
    let probe_id = meter.probe_id();
    if !reply(send, &ProbeReply::Accepted { probe_id }).await {
        return Err(End::Silent);
    }
    let mut ticks = tokio::time::interval(Duration::from_millis(PROBE_REPORT_INTERVAL_MS));
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    ticks.tick().await;
    let mut in_payload = false;
    loop {
        let next = async {
            if in_payload {
                records.skip_payload().await.map(|()| Input::PayloadDone)
            } else {
                records.next_header().await.map(Input::Header)
            }
        };
        let input: Result<Input, NetError> = tokio::select! {
            biased;
            () = tokio::time::sleep_until(deadline) => return Err(End::Limit),
            _ = ticks.tick() => {
                if let Some(report) = meter.report(Instant::now())
                    && !reply(send, &report).await
                {
                    return Err(End::Silent);
                }
                continue;
            }
            input = next => input,
        };
        match input {
            Ok(Input::Header(Some(header))) => {
                if !meter.begin(&header, Instant::now()) {
                    return Err(End::Silent);
                }
                match header.kind {
                    ProbeRecordKind::Finish => return Ok(()),
                    ProbeRecordKind::Cancel => return Err(End::Silent),
                    ProbeRecordKind::Sample if meter.exceeds(MAX_PROBE_BYTES) => {
                        return Err(End::Limit);
                    }
                    ProbeRecordKind::Sample => in_payload = true,
                }
            }
            Ok(Input::PayloadDone) => {
                in_payload = false;
                meter.complete(Instant::now());
            }
            // Ended without `Finish`, reset, broken or disconnected.
            Ok(Input::Header(None)) | Err(_) => return Err(End::Silent),
        }
    }
}
