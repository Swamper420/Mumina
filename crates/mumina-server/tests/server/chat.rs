//! Exercise search and post acknowledgements on the same live QUIC stream.
use crate::support::Server;
use mumina_net::{quinn, read_cbor_frame, write_stream_kind};
use mumina_protocol::{ChatFrame, ChatPost, HistoryQuery, Role, StreamKind, encode_cbor_frame};
use std::time::{Duration, Instant};

fn search(request_id: u64, query: &str) -> Vec<u8> {
    encode_cbor_frame(&ChatFrame::FetchHistory {
        request_id,
        channel_id: 1,
        query: HistoryQuery::Search {
            query: query.into(),
            before: None,
        },
        limit: 100,
    })
    .unwrap()
}

async fn read(recv: &mut quinn::RecvStream) -> ChatFrame {
    tokio::time::timeout(Duration::from_secs(10), read_cbor_frame(recv))
        .await
        .expect("timed out")
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn post_ack_is_not_serialized_behind_a_no_hit_scan() {
    let server = Server::start("search", |_| {}).await;
    let client = server.join("alice", Role::Member).await;
    for _ in 0..250 {
        server
            .store
            .insert_message(
                1,
                client.account_id,
                "Alice".into(),
                // Long bodies keep the scans below busy while the other request is handled.
                "Common ".repeat(1000),
                None,
            )
            .await
            .unwrap();
    }
    let (mut send, mut recv) = client.conn.open_bi().await.unwrap();
    write_stream_kind(&mut send, StreamKind::Chat)
        .await
        .unwrap();
    let start = Instant::now();
    send.write_all(&search(1, "common")).await.unwrap();
    loop {
        match read(&mut recv).await {
            ChatFrame::HistoryPage {
                request_id: 1,
                messages,
                has_more,
                ..
            } => {
                eprintln!("First search page over loopback in {:?}", start.elapsed());
                assert!(has_more);
                assert_eq!(messages.len(), 32);
                assert!(messages.windows(2).all(|m| m[0].id < m[1].id));
                break;
            }
            ChatFrame::Error { message, .. } => panic!("{message}"),
            _ => {}
        }
    }

    // One write keeps both requests together even on fast release builds.
    let mut requests = search(2, "zzzzzzzzzz");
    requests.extend(
        encode_cbor_frame(&ChatFrame::SendMessage {
            request_id: 3,
            post: ChatPost {
                channel_id: 1,
                client_id: mumina_crypto::new_message_id(),
                body: "Posted while scanning".into(),
                attachment_ids: vec![],
                reply_to: None,
                mentions: vec![],
            },
        })
        .unwrap(),
    );
    let start = Instant::now();
    send.write_all(&requests).await.unwrap();
    let mut committed = false;
    loop {
        match read(&mut recv).await {
            ChatFrame::Committed { request_id: 3, .. } => {
                eprintln!("Post acknowledged in {:?}", start.elapsed());
                committed = true;
            }
            ChatFrame::HistoryPage {
                request_id: 2,
                messages,
                has_more,
                ..
            } => {
                eprintln!("No-hit scan finished in {:?}", start.elapsed());
                assert!(committed);
                assert!(!has_more && messages.is_empty());
                break;
            }
            ChatFrame::Error { message, .. } => panic!("{message}"),
            _ => {}
        }
    }
    let mut replacement = search(4, "zzzzzzzzzz");
    replacement.extend(search(5, "common"));
    send.write_all(&replacement).await.unwrap();
    let mut cancelled = false;
    loop {
        match read(&mut recv).await {
            ChatFrame::Error {
                request_id: Some(4),
                message,
            } => {
                assert!(message.contains("superseded"));
                cancelled = true;
            }
            ChatFrame::HistoryPage {
                request_id: 5,
                messages,
                ..
            } => {
                assert!(cancelled);
                assert_eq!(messages.len(), 32);
                break;
            }
            other => panic!("unexpected search response {other:?}"),
        }
    }

    drop(client);
    let _ = std::fs::remove_dir_all(server.stop().await);
}
