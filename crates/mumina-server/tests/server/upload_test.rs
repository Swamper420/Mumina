//! Upload tests before a screen share: what they count, and that nobody can misuse them.

use std::time::Duration;

use mumina_net::{
    ProbeReplyReader, ProbeWriter, open_probe, quinn, read_cbor_frame, write_cbor_frame,
    write_stream_kind,
};
use mumina_protocol::{
    MAX_PROBE_BYTES, MAX_PROBE_RECORD_BYTES, PROBE_RECORD_HEADER_LEN, PROBE_VERSION,
    ProbeRecordHeader, ProbeRecordKind, ProbeRefusal, ProbeReply, ProbeStart, Role, StreamKind,
};
use tokio::time::Instant;

use crate::accounts::clean_up;
use crate::support::{Client, Server};

const SOON: Duration = Duration::from_secs(5);

async fn next(replies: &mut ProbeReplyReader) -> ProbeReply {
    let reply = tokio::time::timeout(SOON, replies.next()).await;
    reply
        .expect("a reply in time")
        .expect("reply")
        .expect("open")
}

/// Start a test and expect to be let in.
async fn begin(client: &Client, id: u32) -> (ProbeWriter, ProbeReplyReader) {
    let (writer, mut replies) = open_probe(&client.conn, id).await.expect("open");
    assert_eq!(
        next(&mut replies).await,
        ProbeReply::Accepted { probe_id: id }
    );
    (writer, replies)
}

async fn refusal(client: &Client) -> (ProbeRefusal, u32) {
    let (_writer, mut replies) = open_probe(&client.conn, 77).await.expect("open");
    match next(&mut replies).await {
        ProbeReply::Refused {
            probe_id: 77,
            reason,
            retry_after_ms,
        } => (reason, retry_after_ms),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Wait until the server has noticed that the test of `client` is over.
async fn at_rest(client: &Client) {
    let deadline = Instant::now() + SOON;
    while refusal(client).await.0 != ProbeRefusal::Cooldown {
        assert!(Instant::now() < deadline, "the place was never freed");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The server hung up on the test without an answer.
async fn dropped(mut replies: ProbeReplyReader) {
    let end = tokio::time::timeout(SOON, async {
        while let Ok(Some(reply)) = replies.next().await {
            assert!(matches!(reply, ProbeReply::Report { .. }), "{reply:?}");
        }
    });
    end.await.expect("the server gives up on it");
}

#[tokio::test]
async fn a_test_counts_every_byte_and_the_next_one_has_to_wait() {
    let server = Server::start("probe-count", |_| {}).await;
    let ann = server.join("ann", Role::Member).await;
    let (mut writer, mut replies) = begin(&ann, 5).await;
    let mut sent = [0u64; 3];
    for step in [1u16, 2] {
        for _ in 0..30 {
            let bytes = writer.send_sample(step, 4_000).await.expect("sample");
            sent[usize::from(step)] += bytes as u64;
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    assert_eq!(sent[1], 30 * (4_000 + PROBE_RECORD_HEADER_LEN as u64));
    // One report must cover everything before the end is asked for.
    let mut steps = Vec::new();
    loop {
        let ProbeReply::Report {
            probe_id: 5,
            step,
            last_seq,
            received_bytes,
            step_bytes,
            step_elapsed_us,
            elapsed_us,
            peak_delay_us,
            median_delay_us,
        } = next(&mut replies).await
        else {
            panic!("expected a report");
        };
        assert!(median_delay_us <= peak_delay_us && step_elapsed_us <= elapsed_us);
        steps.push(step);
        if last_seq == 59 {
            assert_eq!((received_bytes, step_bytes), (sent[1] + sent[2], sent[2]));
            assert!(step_elapsed_us >= 200_000, "{step_elapsed_us}");
            break;
        }
    }
    assert!(steps.contains(&1), "{steps:?}");
    writer.finish(2).await.expect("finish");
    let last = loop {
        match next(&mut replies).await {
            ProbeReply::Report { .. } => {}
            other => break other,
        }
    };
    let ProbeReply::Finished {
        probe_id: 5,
        received_bytes,
        elapsed_us,
    } = last
    else {
        panic!("expected the totals, got {last:?}");
    };
    assert_eq!(received_bytes, sent[1] + sent[2]);
    assert!(elapsed_us >= 500_000, "{elapsed_us}");
    assert!(replies.next().await.expect("clean end").is_none());

    let (reason, wait) = refusal(&ann).await;
    assert_eq!(reason, ProbeRefusal::Cooldown);
    assert!((1..=3_000).contains(&wait), "{wait}");
    tokio::time::sleep(Duration::from_millis(u64::from(wait) + 20)).await;
    begin(&ann, 6).await;
    clean_up(server).await;
}

#[tokio::test]
async fn one_test_per_account_and_two_per_server_until_they_end() {
    let server = Server::start("probe-places", |_| {}).await;
    let ann = server.join("ann", Role::Member).await;
    let bob = server.join("bob", Role::Member).await;
    let cat = server.join("cat", Role::Member).await;
    let ann_too = server.log_in(&ann.device).await.expect("another session");
    let (anns, _ann_replies) = begin(&ann, 1).await;
    let (mut bobs, _bob_replies) = begin(&bob, 2).await;
    assert_eq!(refusal(&ann_too).await.0, ProbeRefusal::AlreadyRunning);
    let (reason, wait) = refusal(&cat).await;
    assert_eq!(reason, ProbeRefusal::ServerBusy);
    assert!((1..=10_000).contains(&wait), "{wait}");

    // Given up: the place is free, and only this account has to wait.
    anns.cancel();
    at_rest(&ann_too).await;
    let (_cats, _cat_replies) = begin(&cat, 3).await;

    // Gone in the middle of a record.
    bobs.send_sample(1, 50_000).await.expect("sample");
    let half = tokio::time::timeout(Duration::ZERO, bobs.send_sample(1, 60_000)).await;
    drop(half);
    bob.conn.close(0u32.into(), b"gone");
    let dan = server.join("dan", Role::Member).await;
    let deadline = Instant::now() + SOON;
    loop {
        let (writer, mut replies) = open_probe(&dan.conn, 4).await.expect("open");
        if let ProbeReply::Accepted { .. } = next(&mut replies).await {
            break;
        }
        assert!(Instant::now() < deadline, "bob's place was never freed");
        writer.cancel();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    clean_up(server).await;
}

async fn raw_start(
    conn: &quinn::Connection,
    version: u16,
) -> (quinn::SendStream, quinn::RecvStream) {
    let (mut send, recv) = conn.open_bi().await.expect("open");
    write_stream_kind(&mut send, StreamKind::VideoProbe)
        .await
        .expect("kind");
    let probe_id = 8;
    write_cbor_frame(&mut send, &ProbeStart { probe_id, version })
        .await
        .expect("start");
    (send, recv)
}

#[tokio::test]
async fn whoever_breaks_the_rules_is_cut_off() {
    let server = Server::start("probe-rules", |_| {}).await;
    let newer = server.join("newer", Role::Member).await;
    let (_send, mut recv) = raw_start(&newer.conn, PROBE_VERSION + 1).await;
    assert_eq!(
        read_cbor_frame(&mut recv).await.expect("reply"),
        Some(ProbeReply::Refused {
            probe_id: 8,
            reason: ProbeRefusal::Version,
            retry_after_ms: 0,
        })
    );

    // A start message that claims to be a megabyte.
    let (mut send, mut recv) = newer.conn.open_bi().await.expect("open");
    let mut claim = vec![StreamKind::VideoProbe.as_u8()];
    claim.extend((1024u32 * 1024).to_be_bytes());
    send.write_all(&claim).await.expect("claim");
    let refused = tokio::time::timeout(SOON, read_cbor_frame::<ProbeReply>(&mut recv)).await;
    assert!(refused.expect("in time").is_err());

    let sample = |seq, step, payload_len| ProbeRecordHeader {
        kind: ProbeRecordKind::Sample,
        step,
        seq,
        sent_us: u64::from(seq),
        payload_len,
    };
    let too_long = MAX_PROBE_RECORD_BYTES as u32 + 1;
    let broken = [
        ("long", vec![sample(0, 1, too_long)]),
        ("skipped", vec![sample(0, 1, 0), sample(2, 1, 0)]),
        ("stale", vec![sample(0, 2, 0), sample(1, 1, 0)]),
    ];
    let mut clients = vec![newer];
    for (name, records) in broken {
        let client = server.join(name, Role::Member).await;
        let (mut send, mut recv) = raw_start(&client.conn, PROBE_VERSION).await;
        let accepted = read_cbor_frame::<ProbeReply>(&mut recv).await;
        assert!(matches!(accepted, Ok(Some(ProbeReply::Accepted { .. }))));
        for record in records {
            send.write_all(&record.encode()).await.expect("record");
        }
        let end = tokio::time::timeout(SOON, async {
            while let Ok(Some(reply)) = read_cbor_frame(&mut recv).await {
                assert!(
                    matches!(reply, ProbeReply::Report { .. }),
                    "{name}: {reply:?}"
                );
            }
        });
        end.await.expect(name);
        at_rest(&client).await;
        clients.push(client);
    }

    // Without signing in there is no test at all.
    let (_endpoint, stranger) = server.dial().await;
    let (_writer, mut replies) = open_probe(&stranger, 1).await.expect("open");
    let reply = tokio::time::timeout(SOON, replies.next()).await;
    assert!(!matches!(reply.expect("in time"), Ok(Some(_))));
    clean_up(server).await;
}

#[tokio::test]
async fn bytes_and_time_are_limited() {
    let server = Server::start("probe-limits", |_| {}).await;
    let fast = server.join("fast", Role::Member).await;
    let slow = server.join("slow", Role::Member).await;

    let flood = async {
        let (mut writer, mut replies) = begin(&fast, 1).await;
        let mut sent = 0;
        let send = async {
            while writer.send_sample(1, MAX_PROBE_RECORD_BYTES).await.is_ok() {
                sent += 1;
                assert!(sent < 1_000, "nobody stops it");
            }
        };
        let read = async {
            loop {
                let reply = replies.next().await.expect("reply").expect("open");
                if let ProbeReply::LimitReached { received_bytes, .. } = reply {
                    break received_bytes;
                }
            }
        };
        let ((), received) = tokio::join!(send, read);
        let record = (MAX_PROBE_RECORD_BYTES + PROBE_RECORD_HEADER_LEN) as u64;
        assert_eq!(received, MAX_PROBE_BYTES / record * record);
    };
    let trickle = async {
        let began = Instant::now();
        let (mut writer, mut replies) = begin(&slow, 2).await;
        // It reads none of the reports meanwhile.
        while writer.send_sample(1, 100).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert!(began.elapsed() < Duration::from_secs(13), "nobody stops it");
        }
        assert!(began.elapsed() >= Duration::from_secs(9));
        let mut reports = 0;
        loop {
            match next(&mut replies).await {
                ProbeReply::Report { .. } => reports += 1,
                ProbeReply::LimitReached { elapsed_us, .. } => {
                    assert!(
                        (9_000_000..11_000_000).contains(&elapsed_us),
                        "{elapsed_us}"
                    );
                    break;
                }
                other => panic!("unexpected {other:?}"),
            }
        }
        assert!((30..=40).contains(&reports), "{reports} reports");
    };
    tokio::join!(flood, trickle);
    clean_up(server).await;
}

#[tokio::test]
async fn a_half_finished_test_is_let_go() {
    let server = Server::start("probe-half", |_| {}).await;
    let ann = server.join("ann", Role::Member).await;
    let (send, replies) = {
        let (mut writer, replies) = begin(&ann, 1).await;
        writer.send_sample(1, 10).await.expect("sample");
        (writer, replies)
    };
    drop(send);
    dropped(replies).await;
    at_rest(&ann).await;
    clean_up(server).await;
}
