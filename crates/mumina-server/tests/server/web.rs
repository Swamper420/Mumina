//! Clients of the web gateway: one whose connection hangs, and viewers of a screen share.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use mumina_crypto::IdentityKeypair;
use mumina_protocol::{
    ChatFrame, ControlMessage, HistoryQuery, InviteKind, Role, SessionId, StreamKind,
    VIDEO_FRAME_HEADER_LEN, VideoFrame, decode_cbor_payload, encode_cbor_frame,
};
use mumina_server::web::ws::{
    TAG_CERT_FINGERPRINT, TAG_MEDIA_TOKEN, TAG_SHARE_AUDIO, TAG_STREAM_DATA, TAG_STREAM_OPEN,
    TAG_VIDEO_FRAME,
};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::mpsc;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

use crate::shares::{self, Received};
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

async fn start(tag: &str, behind_reverse_proxy: bool) -> (Server, SocketAddr) {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .unwrap()
        .port();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let server = Server::start(tag, |cfg| {
        cfg.web.enabled = true;
        cfg.web.listen_addr = addr;
        cfg.web.behind_reverse_proxy = behind_reverse_proxy;
    })
    .await;
    (server, addr)
}

#[tokio::test]
async fn a_web_client_that_stops_reading_leaves_the_roster() {
    let (server, addr) = start("web-stall", true).await;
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

/// A native client shares its screen, and a browser that sends `control` sees and hears it.
async fn share_to_browser(
    server: Server,
    control: mpsc::UnboundedSender<ControlMessage>,
    mut seen: Received,
) {
    let mut ann = server.join("ann", Role::Member).await;
    let presenter_session_id = ann.session_id;
    let from_ann = |frame: VideoFrame| VideoFrame {
        sender_id: presenter_session_id,
        ..frame
    };
    shares::join_voice(&mut ann).await;
    ann.send(shares::start(5, 0, shares::SIZE)).await;
    shares::started(&mut ann).await;
    let watch = true;
    let request = ControlMessage::WatchScreenShare {
        presenter_session_id,
        watch,
    };
    control.send(request).unwrap();
    shares::keyframe_asked(&mut ann).await;

    let large = VideoFrame {
        payload: Bytes::from(vec![0xA5; 1 << 20]),
        ..shares::key(5, 1)
    };
    let sent = [large, shares::delta(5, 2)];
    let mut pictures = shares::stream(&ann, StreamKind::VideoTrack, &sent).await;
    let mut sounds = shares::stream(&ann, StreamKind::ShareAudio, &[shares::sound(5, 1)]).await;
    for frame in sent {
        assert_eq!(seen.picture().await, from_ann(frame));
    }
    assert_eq!(seen.sound().await, from_ann(shares::sound(5, 1)));

    // Starting the pictures over leaves the sound alone.
    let request = ControlMessage::ResyncScreenShare {
        presenter_session_id,
    };
    control.send(request).unwrap();
    shares::keyframe_asked(&mut ann).await;
    shares::push(&mut pictures, &[shares::delta(5, 3), shares::key(5, 4)]).await;
    shares::push(&mut sounds, &[shares::sound(5, 2)]).await;
    assert_eq!(seen.picture().await.seq, 4);
    assert_eq!(seen.sound().await.seq, 2);
    drop(ann);
    let _ = std::fs::remove_dir_all(server.stop().await);
}

#[tokio::test]
async fn a_websocket_viewer_gets_pictures_and_sound() {
    let (server, addr) = start("web-share-ws", true).await;
    let role = Role::Member;
    let token = server.invite(InviteKind::NewAccount { role }).await;
    let mut ws = connect(addr).await;
    sign_in(&mut ws, &token, "browser").await;
    let (control, mut to_send) = mpsc::unbounded_channel::<ControlMessage>();
    let (picture_tx, pictures) = mpsc::unbounded_channel();
    let (sound_tx, sounds) = mpsc::unbounded_channel();
    let browser = tokio::spawn(async move {
        loop {
            tokio::select! {
                Some(message) = to_send.recv() => {
                    write(&mut ws, CONTROL, &encode_cbor_frame(&message).unwrap()).await;
                }
                message = read(&mut ws) => {
                    let tx = match message[0] {
                        TAG_VIDEO_FRAME => &picture_tx,
                        TAG_SHARE_AUDIO => &sound_tx,
                        _ => continue,
                    };
                    let _ = tx.send(VideoFrame::decode(Bytes::from(message).slice(1..)).unwrap());
                }
            }
        }
    });
    share_to_browser(server, control, Received { pictures, sounds }).await;
    browser.abort();
}

/// Trusts the CA the server made for its web gateway, as a phone that installed it.
async fn connect_webtransport(server: &Server, addr: SocketAddr) -> wtransport::Connection {
    let pem = std::fs::read(server.dir.join("mumina-ca.crt.pem")).unwrap();
    let mut roots = rustls::RootCertStore::empty();
    for certificate in rustls::pki_types::pem::PemObject::pem_slice_iter(&pem) {
        roots.add(certificate.unwrap()).unwrap();
    }
    // The provider of the gateway and of the workspace.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    tls.alpn_protocols = vec![b"h3".to_vec()];
    let config = wtransport::ClientConfig::builder()
        .with_bind_address(SocketAddr::from(([127, 0, 0, 1], 0)))
        .with_custom_tls(tls)
        .build();
    let endpoint = wtransport::Endpoint::client(config).unwrap();
    let url = format!("https://127.0.0.1:{}/wt", addr.port());
    endpoint.connect(url).await.unwrap()
}

async fn read_control(recv: &mut wtransport::RecvStream) -> ControlMessage {
    let length = recv.read_u32().await.unwrap();
    let mut payload = vec![0; length as usize];
    recv.read_exact(&mut payload).await.unwrap();
    decode_cbor_payload(&payload).unwrap()
}

/// Whole frames, until the server resets the stream or ends it.
async fn read_frame(recv: &mut wtransport::RecvStream) -> Option<VideoFrame> {
    let mut frame = vec![0; VIDEO_FRAME_HEADER_LEN];
    AsyncReadExt::read_exact(recv, &mut frame).await.ok()?;
    let length = u32::from_be_bytes(*frame.last_chunk().unwrap());
    frame.resize(VIDEO_FRAME_HEADER_LEN + length as usize, 0);
    let payload = &mut frame[VIDEO_FRAME_HEADER_LEN..];
    AsyncReadExt::read_exact(recv, payload).await.ok()?;
    Some(VideoFrame::decode(frame.into()).unwrap())
}

#[tokio::test]
async fn a_webtransport_viewer_gets_pictures_and_sound() {
    let (server, addr) = start("web-share-wt", false).await;
    let role = Role::Member;
    let token = server.invite(InviteKind::NewAccount { role }).await;
    let device = IdentityKeypair::generate();
    let conn = connect_webtransport(&server, addr).await;
    let (mut send, mut recv) = conn.open_bi().await.unwrap().await.unwrap();
    send.write_all(&[StreamKind::Control.as_u8()])
        .await
        .unwrap();
    let ControlMessage::ServerHello { nonce, .. } = read_control(&mut recv).await else {
        panic!("no greeting");
    };
    let auth = ControlMessage::ClientAuth {
        device_pubkey: device.public_key_bytes(),
        signature: device
            .sign_auth_challenge(&nonce, &server.fingerprint)
            .to_vec(),
        credential: redeem(&token, "browser"),
    };
    let auth = encode_cbor_frame(&auth).unwrap();
    send.write_all(&auth).await.unwrap();
    let answer = read_control(&mut recv).await;
    assert!(matches!(answer, ControlMessage::AuthOk { .. }));

    let (control, mut to_send) = mpsc::unbounded_channel::<ControlMessage>();
    let writer = tokio::spawn(async move {
        while let Some(message) = to_send.recv().await {
            let frame = encode_cbor_frame(&message).unwrap();
            send.write_all(&frame).await.unwrap();
        }
    });
    let reader = tokio::spawn(async move { while recv.read_u8().await.is_ok() {} });
    let (picture_tx, pictures) = mpsc::unbounded_channel();
    let (sound_tx, sounds) = mpsc::unbounded_channel();
    let media = tokio::spawn(async move {
        while let Ok(mut recv) = conn.accept_uni().await {
            let (picture_tx, sound_tx) = (picture_tx.clone(), sound_tx.clone());
            tokio::spawn(async move {
                let Ok(kind) = recv.read_u8().await else {
                    return;
                };
                let tx = match StreamKind::try_from(kind) {
                    Ok(StreamKind::VideoTrack) => picture_tx,
                    Ok(StreamKind::ShareAudio) => sound_tx,
                    // The media token.
                    _ => return,
                };
                while let Some(frame) = read_frame(&mut recv).await {
                    let _ = tx.send(frame);
                }
            });
        }
    });
    share_to_browser(server, control, Received { pictures, sounds }).await;
    for task in [writer, reader, media] {
        task.abort();
    }
}
