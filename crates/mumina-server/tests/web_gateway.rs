//! End-to-end loopback tests for the optional `mumina-server --features web` gateway:
//! - `/api/info`, `/ca.mobileconfig`, `/setup`
//! - WebSocket Ed25519 invite auth, chat, voice datagram forwarding (audio-blind SFU)
//! - Authenticated HTTP `Range` (`206 Partial Content`) streaming over AEAD blobs

#![cfg(feature = "web")]

use std::net::{SocketAddr, TcpListener};
use std::time::Duration;

use bytes::{BufMut, Bytes, BytesMut};
use futures_util::{SinkExt, StreamExt};
use mumina_crypto::{IdentityKeypair, new_message_id};
use mumina_protocol::{
    AuthCredential, ChatFrame, ChatPost, ChunkUploadAck, ChunkUploadHeader, ChunkedUploadInit,
    ChunkedUploadInitResponse, ControlMessage, PROTOCOL_VERSION, StreamKind, UploadOptions,
    VoiceDatagram, VoiceFlags, decode_cbor_payload, encode_cbor_frame,
};
use mumina_server::web::ws::{
    TAG_CERT_FINGERPRINT, TAG_MEDIA_TOKEN, TAG_STREAM_DATA, TAG_STREAM_OPEN, TAG_VOICE,
};
use mumina_server::{MuminaServer, ServerConfig, init_data_dir, load_cert_and_key};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message as WsMessage;

fn free_loopback_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
    listener.local_addr().expect("addr").port()
}

fn ws_open_stream(stream_id: u32, kind: StreamKind) -> WsMessage {
    let mut buf = BytesMut::with_capacity(6);
    buf.put_u8(TAG_STREAM_OPEN);
    buf.put_u32(stream_id);
    buf.put_u8(kind.as_u8());
    WsMessage::Binary(buf.freeze())
}

fn ws_stream_data(stream_id: u32, payload: &[u8]) -> WsMessage {
    let mut buf = BytesMut::with_capacity(5 + payload.len());
    buf.put_u8(TAG_STREAM_DATA);
    buf.put_u32(stream_id);
    buf.put_slice(payload);
    WsMessage::Binary(buf.freeze())
}

async fn read_ws_cbor<T, S>(stream: &mut S, expected_stream: u32, acc: &mut Vec<u8>) -> T
where
    T: serde::de::DeserializeOwned,
    S: StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        if acc.len() >= 4 {
            let len = u32::from_be_bytes([acc[0], acc[1], acc[2], acc[3]]) as usize;
            if acc.len() >= 4 + len {
                let payload = acc[4..4 + len].to_vec();
                acc.drain(..4 + len);
                return decode_cbor_payload(&payload).expect("decode cbor");
            }
        }
        let msg = tokio::time::timeout(Duration::from_secs(5), stream.next())
            .await
            .expect("ws read timeout")
            .expect("ws eof")
            .expect("ws err");
        if let WsMessage::Binary(b) = msg
            && b.len() >= 5
            && b[0] == TAG_STREAM_DATA
        {
            let sid = u32::from_be_bytes([b[1], b[2], b[3], b[4]]);
            if sid == expected_stream {
                acc.extend_from_slice(&b[5..]);
            }
        }
    }
}

async fn raw_http_get(addr: SocketAddr, path: &str, extra_headers: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.expect("tcp connect");
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n{extra_headers}\r\n"
    );
    stream.write_all(req.as_bytes()).await.expect("write req");
    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).await.expect("read resp");
    String::from_utf8_lossy(&resp).into_owned()
}

#[tokio::test]
async fn web_gateway_auth_chat_voice_and_http_range_media() {
    let dir = std::env::temp_dir().join(format!(
        "mumina-web-test-{}-{}",
        std::process::id(),
        free_loopback_port()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let init = init_data_dir(&dir, vec!["localhost".into(), "127.0.0.1".into()]).expect("init");
    let mut cfg = ServerConfig::load(&dir.join("mumina-server.toml")).expect("load cfg");
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let web_port = free_loopback_port();
    cfg.web.enabled = true;
    cfg.web.listen_addr = SocketAddr::from(([127, 0, 0, 1], web_port));
    // Use plain HTTP in this loopback test so tokio-tungstenite & raw HTTP can test without CA trust plumbing.
    cfg.web.behind_reverse_proxy = true;
    cfg.public_host = Some("127.0.0.1".into());

    let (cert_der, key_der) = load_cert_and_key(&cfg).expect("load cert");
    let server = MuminaServer::bind(cfg.clone(), cert_der, key_der).expect("bind server");
    let expected_fp_hex = hex::encode(server.cert_fingerprint_sha256());

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_task = tokio::spawn(server.run(shutdown_rx));
    tokio::time::sleep(Duration::from_millis(120)).await;

    let web_addr = SocketAddr::from(([127, 0, 0, 1], web_port));

    // 1. Verify `/api/info` and `/setup`.
    let info_resp = raw_http_get(web_addr, "/api/info", "").await;
    assert!(info_resp.starts_with("HTTP/1.1 200 OK"), "{info_resp}");
    assert!(info_resp.contains(&expected_fp_hex), "{info_resp}");
    assert!(
        info_resp.contains(&format!("\"protocol_version\":{PROTOCOL_VERSION}")),
        "{info_resp}"
    );

    let setup_resp = raw_http_get(web_addr, "/setup", "").await;
    assert!(setup_resp.starts_with("HTTP/1.1 200 OK"), "{setup_resp}");
    assert!(setup_resp.contains("Mumina Web"), "{setup_resp}");

    // 2. Connect WebSocket client 1 (admin via bootstrap invite).
    let ws_url = format!("ws://127.0.0.1:{web_port}/ws");
    let (ws1, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("ws1 connect");
    let (mut sink1, mut stream1) = ws1.split();

    // First message is TAG_CERT_FINGERPRINT (32 bytes).
    let fp_msg = stream1.next().await.unwrap().unwrap();
    let WsMessage::Binary(fp_bytes) = fp_msg else {
        panic!("expected binary fp frame");
    };
    assert_eq!(fp_bytes.len(), 33);
    assert_eq!(fp_bytes[0], TAG_CERT_FINGERPRINT);
    let mut cert_sha256 = [0u8; 32];
    cert_sha256.copy_from_slice(&fp_bytes[1..33]);

    // Open Control stream (id=1).
    sink1
        .send(ws_open_stream(1, StreamKind::Control))
        .await
        .unwrap();
    let mut acc1 = Vec::new();
    let hello: ControlMessage = read_ws_cbor(&mut stream1, 1, &mut acc1).await;
    let ControlMessage::ServerHello { nonce, .. } = hello else {
        panic!("expected ServerHello, got {hello:?}");
    };

    let kp1 = IdentityKeypair::generate();
    let sig1 = kp1.sign_auth_challenge(&nonce, &cert_sha256);
    let auth1 = ControlMessage::ClientAuth {
        device_pubkey: kp1.public_key_bytes(),
        signature: sig1.to_vec(),
        credential: AuthCredential::RedeemInvite {
            token: init.admin_invite_token,
            username: "alice".into(),
            display_name: "Alice".into(),
            device_label: "iPhone".into(),
        },
    };
    sink1
        .send(ws_stream_data(1, &encode_cbor_frame(&auth1).unwrap()))
        .await
        .unwrap();

    let auth_ok: ControlMessage = read_ws_cbor(&mut stream1, 1, &mut acc1).await;
    let ControlMessage::AuthOk {
        session_id: sid1,
        channels,
        capabilities,
        ..
    } = auth_ok
    else {
        panic!("expected AuthOk, got {auth_ok:?}");
    };
    assert!(capabilities.web_url.is_some());
    let default_ch = channels[0].id;

    // Wait for TAG_MEDIA_TOKEN.
    let media_token = loop {
        let msg = tokio::time::timeout(Duration::from_secs(5), stream1.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let WsMessage::Binary(b) = msg
            && !b.is_empty()
            && b[0] == TAG_MEDIA_TOKEN
        {
            break String::from_utf8(b[1..].to_vec()).unwrap();
        }
    };
    assert_eq!(media_token.len(), 64);

    // 3. Open Chat stream (id=2) and send a message.
    sink1
        .send(ws_open_stream(2, StreamKind::Chat))
        .await
        .unwrap();
    let send_chat = ChatFrame::SendMessage {
        request_id: 1,
        post: ChatPost {
            client_id: new_message_id(),
            channel_id: default_ch,
            body: "hello from iPhone PWA".into(),
            attachment_ids: vec![],
            reply_to: None,
            mentions: vec![],
        },
    };
    sink1
        .send(ws_stream_data(2, &encode_cbor_frame(&send_chat).unwrap()))
        .await
        .unwrap();
    let mut chat_acc = Vec::new();
    let got_msg = loop {
        let frame: ChatFrame = read_ws_cbor(&mut stream1, 2, &mut chat_acc).await;
        if let ChatFrame::MessageBroadcast(m) = frame {
            break m;
        }
    };
    assert_eq!(got_msg.body, "hello from iPhone PWA");

    // 4. Upload a small media blob on stream id=3 and fetch it via HTTP Range (`206 Partial Content`).
    let payload = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let content_sha256: [u8; 32] = Sha256::digest(payload).into();
    sink1
        .send(ws_open_stream(3, StreamKind::MediaUploadChunked))
        .await
        .unwrap();
    let init_up = ChunkedUploadInit {
        options: UploadOptions::default(),
        channel_id: default_ch,
        filename: "clip.txt".into(),
        mime_type: "text/plain".into(),
        byte_len: payload.len() as u64,
        content_sha256,
        chunk_size: 64 * 1024,
        resume_upload_id: None,
    };
    sink1
        .send(ws_stream_data(3, &encode_cbor_frame(&init_up).unwrap()))
        .await
        .unwrap();
    let mut up_acc = Vec::new();
    let up_resp: ChunkedUploadInitResponse = read_ws_cbor(&mut stream1, 3, &mut up_acc).await;
    assert!(matches!(up_resp, ChunkedUploadInitResponse::Ready { .. }));

    let hdr = ChunkUploadHeader {
        offset: 0,
        len: payload.len() as u32,
        chunk_sha256: content_sha256,
    };
    let mut chunk_msg = encode_cbor_frame(&hdr).unwrap();
    chunk_msg.extend_from_slice(payload);
    sink1.send(ws_stream_data(3, &chunk_msg)).await.unwrap();
    let ack: ChunkUploadAck = read_ws_cbor(&mut stream1, 3, &mut up_acc).await;
    let ChunkUploadAck::Complete(meta) = ack else {
        panic!("expected upload Complete, got {ack:?}");
    };

    // Unauthorized request is rejected.
    let unauth = raw_http_get(web_addr, &format!("/api/media/{}", meta.media_id), "").await;
    assert!(unauth.starts_with("HTTP/1.1 401"), "{unauth}");

    // Authorized Range request returns 206 Partial Content with exact bytes [10..20].
    let ranged = raw_http_get(
        web_addr,
        &format!("/api/media/{}?token={media_token}", meta.media_id),
        "Range: bytes=10-19\r\n",
    )
    .await;
    assert!(
        ranged.starts_with("HTTP/1.1 206 Partial Content"),
        "{ranged}"
    );
    assert!(ranged.contains("content-range: bytes 10-19/36"), "{ranged}");
    assert!(ranged.ends_with("ABCDEFGHIJ"), "{ranged}");

    // A member's file must not become a page of the app's origin, whole or in ranges.
    let whole = raw_http_get(
        web_addr,
        &format!("/api/media/{}?token={media_token}", meta.media_id),
        "",
    )
    .await;
    assert!(whole.starts_with("HTTP/1.1 200 OK"), "{whole}");
    for resp in [&whole, &ranged] {
        assert!(resp.contains("x-content-type-options: nosniff"), "{resp}");
        assert!(
            resp.contains("content-security-policy: sandbox; default-src 'none'"),
            "{resp}"
        );
        assert!(
            resp.contains("content-disposition: attachment; filename=\"clip.txt\""),
            "{resp}"
        );
    }

    // 5. Voice datagram forwarding between two WebSocket sessions (verifying audio-blind SFU).
    // Join default channel on session 1, create a pairing code, connect session 2 with it.
    let join = ControlMessage::JoinChannel {
        channel_id: Some(default_ch),
    };
    sink1
        .send(ws_stream_data(1, &encode_cbor_frame(&join).unwrap()))
        .await
        .unwrap();
    let pair_req = ControlMessage::Account(mumina_protocol::AccountRequest::CreateDevicePairing);
    sink1
        .send(ws_stream_data(1, &encode_cbor_frame(&pair_req).unwrap()))
        .await
        .unwrap();
    let pair_code = loop {
        let msg: ControlMessage = read_ws_cbor(&mut stream1, 1, &mut acc1).await;
        if let ControlMessage::AccountEvent(mumina_protocol::AccountEvent::PairingCreated {
            code,
            ..
        }) = msg
        {
            break code;
        }
    };

    let (ws2, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("ws2 connect");
    let (mut sink2, mut stream2) = ws2.split();
    let _ = stream2.next().await; // cert fp
    sink2
        .send(ws_open_stream(1, StreamKind::Control))
        .await
        .unwrap();
    let mut acc2 = Vec::new();
    let ControlMessage::ServerHello { nonce: nonce2, .. } =
        read_ws_cbor(&mut stream2, 1, &mut acc2).await
    else {
        panic!("expected ServerHello 2");
    };
    let kp2 = IdentityKeypair::generate();
    let auth2 = ControlMessage::ClientAuth {
        device_pubkey: kp2.public_key_bytes(),
        signature: kp2.sign_auth_challenge(&nonce2, &cert_sha256).to_vec(),
        credential: AuthCredential::PairDevice {
            code: pair_code,
            device_label: "iPad".into(),
        },
    };
    sink2
        .send(ws_stream_data(1, &encode_cbor_frame(&auth2).unwrap()))
        .await
        .unwrap();
    let auth_ok2: ControlMessage = read_ws_cbor(&mut stream2, 1, &mut acc2).await;
    assert!(matches!(auth_ok2, ControlMessage::AuthOk { .. }));
    sink2
        .send(ws_stream_data(1, &encode_cbor_frame(&join).unwrap()))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(80)).await;

    // Session 1 sends a voice datagram with spoofed sender_id=999; Session 2 must receive it with sender_id=sid1.
    let dgram = VoiceDatagram {
        version: PROTOCOL_VERSION,
        flags: VoiceFlags::NONE,
        channel_id: default_ch,
        sender_id: 999,
        generation: 1,
        seq: 42,
        timestamp: 960,
        opus_payload: Bytes::from_static(b"fake-opus-frame"),
    };
    let mut vmsg = BytesMut::new();
    vmsg.put_u8(TAG_VOICE);
    vmsg.put_slice(&dgram.encode());
    sink1.send(WsMessage::Binary(vmsg.freeze())).await.unwrap();

    let received_voice = loop {
        let msg = tokio::time::timeout(Duration::from_secs(5), stream2.next())
            .await
            .expect("voice recv timeout")
            .unwrap()
            .unwrap();
        if let WsMessage::Binary(b) = msg
            && !b.is_empty()
            && b[0] == TAG_VOICE
        {
            break VoiceDatagram::decode(b.slice(1..)).unwrap();
        }
    };
    assert_eq!(received_voice.sender_id, sid1);
    assert_eq!(received_voice.seq, 42);
    assert_eq!(received_voice.opus_payload.as_ref(), b"fake-opus-frame");

    // 6. Verify local Root CA + Apple `.mobileconfig` generation directly.
    let tls = mumina_server::web::ca::load_or_create_web_tls(&cfg).expect("generate local CA");
    let ca_der = tls.local_ca_der.expect("local CA DER");
    let plist = mumina_server::web::ca::build_ios_mobileconfig(&cfg.server_name, &ca_der);
    assert!(plist.contains("com.apple.security.root"));
    assert!(plist.contains("mumina-ca.cer"));

    let _ = shutdown_tx.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(5), server_task).await;
    let _ = std::fs::remove_dir_all(&dir);
}
