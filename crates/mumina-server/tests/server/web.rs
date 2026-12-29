//! A web client whose connection hangs, seen by everybody else.

use std::net::SocketAddr;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use mumina_crypto::IdentityKeypair;
use mumina_protocol::{
    ChatFrame, ControlMessage, HistoryQuery, InviteKind, Role, SessionId, StreamKind,
    decode_cbor_payload, encode_cbor_frame,
};
use mumina_server::web::ws::{
    TAG_CERT_FINGERPRINT, TAG_MEDIA_TOKEN, TAG_STREAM_DATA, TAG_STREAM_OPEN,
};
use tokio::net::{TcpSocket, TcpStream};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

use crate::support::{Server, redeem};

const CONTROL: u32 = 1;
const CHAT: u32 = 2;

async fn open(ws: &mut WebSocketStream<TcpStream>, id: u32, kind: StreamKind) {
    let mut message = vec![TAG_STREAM_OPEN];
    message.extend(id.to_be_bytes());
    message.push(kind.as_u8());
    ws.send(Message::Binary(message.into())).await.unwrap();
}

async fn write(ws: &mut WebSocketStream<TcpStream>, id: u32, frame: &[u8]) {
    let mut message = vec![TAG_STREAM_DATA];
    message.extend(id.to_be_bytes());
    message.extend(frame);
    ws.send(Message::Binary(message.into())).await.unwrap();
}

async fn read(ws: &mut WebSocketStream<TcpStream>) -> Vec<u8> {
    let next = tokio::time::timeout(Duration::from_secs(10), ws.next()).await;
    match next.expect("timed out").expect("closed").unwrap() {
        Message::Binary(bytes) => bytes.to_vec(),
        other => panic!("unexpected message {other:?}"),
    }
}

/// A socket with little room, so that it is soon full when nobody reads.
async fn connect(addr: SocketAddr) -> WebSocketStream<TcpStream> {
    for _ in 0..100 {
        let socket = TcpSocket::new_v4().unwrap();
        socket.set_recv_buffer_size(16 * 1024).unwrap();
        if let Ok(stream) = socket.connect(addr).await {
            let url = format!("ws://{addr}/ws");
            let (ws, _) = tokio_tungstenite::client_async(url, stream).await.unwrap();
            return ws;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the web gateway did not start");
}

/// Sign in as somebody new and wait until streams may be opened.
async fn sign_in(ws: &mut WebSocketStream<TcpStream>, token: &str, name: &str) -> SessionId {
    let device = IdentityKeypair::generate();
    let mut certificate = [0; 32];
    let mut control = Vec::new();
    let mut session = None;
    open(ws, CONTROL, StreamKind::Control).await;
    loop {
        let message = read(ws).await;
        match message[0] {
            TAG_CERT_FINGERPRINT => certificate.copy_from_slice(&message[1..]),
            TAG_MEDIA_TOKEN => return session.expect("signed in before the token"),
            TAG_STREAM_DATA => control.extend_from_slice(&message[5..]),
            _ => {}
        }
        while let Some((length, rest)) = control.split_first_chunk::<4>() {
            let length = u32::from_be_bytes(*length) as usize;
            if rest.len() < length {
                break;
            }
            let frame: ControlMessage = decode_cbor_payload(&rest[..length]).unwrap();
            control.drain(..4 + length);
            match frame {
                ControlMessage::ServerHello { nonce, .. } => {
                    let auth = ControlMessage::ClientAuth {
                        device_pubkey: device.public_key_bytes(),
                        signature: device.sign_auth_challenge(&nonce, &certificate).to_vec(),
                        credential: redeem(token, name),
                    };
                    write(ws, CONTROL, &encode_cbor_frame(&auth).unwrap()).await;
                }
                ControlMessage::AuthOk { session_id, .. } => session = Some(session_id),
                ControlMessage::AuthErr { reason, .. } => panic!("{reason}"),
                _ => {}
            }
        }
    }
}

#[tokio::test]
async fn a_web_client_that_stops_reading_leaves_the_roster() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .unwrap()
        .port();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let server = Server::start("web-stall", |cfg| {
        cfg.web.enabled = true;
        cfg.web.listen_addr = addr;
        cfg.web.behind_reverse_proxy = true;
    })
    .await;
    let mut watcher = server.join("watcher", Role::Member).await;
    for _ in 0..32 {
        let body = "x".repeat(14 * 1024);
        let author = watcher.account_id;
        let added = server
            .store
            .insert_message(1, author, "Watcher".into(), body, None);
        added.await.unwrap();
    }

    let role = Role::Member;
    let token = server.invite(InviteKind::NewAccount { role }).await;
    let mut ws = connect(addr).await;
    let stalled = sign_in(&mut ws, &token, "phone").await;
    open(&mut ws, CHAT, StreamKind::Chat).await;
    // Far more history than the sockets and queues in between can hold (about 28 MB).
    for request_id in 0..64 {
        let request = ChatFrame::FetchHistory {
            request_id,
            channel_id: 1,
            query: HistoryQuery::Before(None),
            limit: 32,
        };
        write(&mut ws, CHAT, &encode_cbor_frame(&request).unwrap()).await;
    }

    // The socket stays open and unread, like that of a phone that lost its network.
    watcher
        .until("the stalled client to leave", |message| match message {
            ControlMessage::PeerLeft { session_id } if session_id == stalled => Some(()),
            _ => None,
        })
        .await;
    drop(ws);
    drop(watcher);
    let _ = std::fs::remove_dir_all(server.stop().await);
}
