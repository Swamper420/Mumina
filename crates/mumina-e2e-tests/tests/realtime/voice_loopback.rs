//! End-to-end Milestone 1 integration test:
//! Two headless clients authenticate over QUIC (TOFU + Ed25519 + invites),
//! join channel 1, exchange Opus-encoded voice datagrams through the SFU server,
//! decode via per-sender jitter buffer + mixer, and verify ping/disconnect/shutdown.

use std::f32::consts::TAU;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::support::{invite_credential, invite_token, open_store};
use mumina_audio::{
    BypassDenoiser, CaptureProcessor, EncodedVoiceFrame, INTERNAL_SAMPLE_RATE_HZ,
    JitterBufferConfig, JitterPacket, OpusConfig, OpusEncoder, VadGate, VoiceMixer, compute_rms_db,
};
use mumina_client_core::{
    ClientEngine, ClientError, ClientSession, ConnectParams, InviteKind, Role, SessionEvent,
};
use mumina_net::{PinnedFingerprintPolicy, generate_self_signed_cert};
use mumina_protocol::{AuthCredential, AuthErrorCode, VoiceFlags};
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn sine_frame(freq_hz: f32, amp: f32, start_sample: usize, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let t = (start_sample + i) as f32 / INTERNAL_SAMPLE_RATE_HZ as f32;
            amp * (TAU * freq_hz * t).sin()
        })
        .collect()
}

fn temp_client_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-loopback-{tag}-{}", std::process::id()))
}

#[tokio::test]
async fn two_client_quic_sfu_voice_loopback() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("self-signed cert");
    let expected_fp = cert.fingerprint_sha256;

    let mut cfg = ServerConfig::default_with_data_dir(temp_client_dir("server"));
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let server_addr = server.local_addr().expect("server local_addr");
    assert_eq!(server.cert_fingerprint_sha256(), expected_fp);

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_client_dir("alice");
    let dir_b = temp_client_dir("bob");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let alice_engine = ClientEngine::open_in_dir(&dir_a).expect("open alice");

    let bob_engine = ClientEngine::open_in_dir(&dir_b).expect("open bob");

    // 1. Wrong TOFU fingerprint must fail the TLS handshake.
    let bad_tofu = Arc::new(PinnedFingerprintPolicy {
        expected_sha256: [0xaa; 32],
    });
    let bad_tofu_res = alice_engine
        .connect(ConnectParams {
            server_addr,
            server_name: "localhost".to_string(),
            credential: AuthCredential::EnrolledDevice,
            tofu_policy: bad_tofu,
        })
        .await;
    assert!(matches!(bad_tofu_res, Err(ClientError::Net(_))));

    // 2. A device nobody enrolled is turned away.
    let good_tofu = Arc::new(PinnedFingerprintPolicy {
        expected_sha256: expected_fp,
    });
    let stranger_res = alice_engine
        .connect(ConnectParams {
            server_addr,
            server_name: "localhost".to_string(),
            credential: AuthCredential::EnrolledDevice,
            tofu_policy: Arc::clone(&good_tofu) as _,
        })
        .await;
    assert!(matches!(
        stranger_res,
        Err(ClientError::Auth {
            code: AuthErrorCode::NotEnrolled,
            ..
        })
    ));

    // 3. Connect Alice and Bob with valid TOFU pin and an invite each.
    let alice = alice_engine
        .connect(ConnectParams {
            server_addr,
            server_name: "localhost".to_string(),
            credential: invite_credential(&store, "Alice").await,
            tofu_policy: Arc::clone(&good_tofu) as _,
        })
        .await
        .expect("alice connect");
    let bob = bob_engine
        .connect(ConnectParams {
            server_addr,
            server_name: "localhost".to_string(),
            credential: invite_credential(&store, "Bob").await,
            tofu_policy: good_tofu,
        })
        .await
        .expect("bob connect");

    assert_ne!(alice.session_id(), bob.session_id());
    assert!(!alice.channels().await.is_empty());

    // 4. Both join channel 1 (Lobby).
    alice.join_channel(Some(1)).await.expect("alice join");
    bob.join_channel(Some(1)).await.expect("bob join");

    tokio::time::timeout(Duration::from_secs(3), async {
        while alice.current_channel().await != Some(1) {
            let _ = alice.recv_event().await;
        }
        while bob.current_channel().await != Some(1) {
            let _ = bob.recv_event().await;
        }
    })
    .await
    .expect("clients join channel 1");

    let generation = alice.restart_voice_stream();
    assert_ne!(generation, 0);
    // 5. Alice captures & encodes 15 x 20ms sine frames + 5 x 20ms silence through CaptureProcessor.
    let encoder = OpusEncoder::new(OpusConfig::default()).expect("opus encoder");
    let frame_samples = encoder.frame_samples();
    let vad = VadGate::new(-30.0, -40.0, 40, 20);
    let mut capture = CaptureProcessor::new(Box::new(BypassDenoiser), vad, encoder, 1.0);

    let mut sent_frames = 0usize;
    let mut saw_eos = false;
    for idx in 0..15 {
        let pcm = sine_frame(440.0, 0.4, idx * frame_samples, frame_samples);
        if let Some(frame) = capture.process_frame(&pcm, None).expect("capture active") {
            alice.send_voice_frame(1, frame).expect("send voice");
            sent_frames += 1;
        }
    }
    let silence = vec![0.0_f32; frame_samples];
    for _ in 0..5 {
        if let Some(frame) = capture
            .process_frame(&silence, None)
            .expect("capture silence")
        {
            if frame.flags.contains(VoiceFlags::END_OF_STREAM) {
                saw_eos = true;
            }
            alice.send_voice_frame(1, frame).expect("send trailing");
            sent_frames += 1;
        }
    }
    assert!(sent_frames >= 15);
    assert!(
        saw_eos,
        "expected END_OF_STREAM frame on silence transition"
    );

    // 6. Bob receives forwarded VoiceDatagrams and decodes via VoiceMixer.
    let mut mixer = VoiceMixer::new(frame_samples, JitterBufferConfig::default(), true);
    let mut received = 0usize;
    tokio::time::timeout(Duration::from_secs(3), async {
        while received < sent_frames {
            if let Some(dgram) = bob.recv_voice_datagram().await {
                assert_eq!(dgram.sender_id, alice.session_id());
                assert_eq!(dgram.channel_id, 1);
                assert_eq!(dgram.generation, generation);
                mixer
                    .push_packet(
                        dgram.sender_id,
                        JitterPacket {
                            generation: dgram.generation,
                            seq: dgram.seq,
                            timestamp: dgram.timestamp,
                            flags: dgram.flags,
                            payload: dgram.opus_payload,
                        },
                    )
                    .expect("push to mixer");
                received += 1;
                if dgram.flags.contains(VoiceFlags::END_OF_STREAM) {
                    break;
                }
            } else {
                break;
            }
        }
    })
    .await
    .expect("bob receive voice datagrams");
    assert!(
        received >= 10,
        "expected >= 10 forwarded frames, got {received}"
    );

    let mut out_pcm = vec![0.0_f32; frame_samples];
    let mut peak_rms = -100.0_f32;
    for _ in 0..received {
        mixer.mix_frame(&mut out_pcm).expect("mix frame");
        assert!(
            out_pcm
                .iter()
                .all(|&s| s.is_finite() && (-1.0..=1.0).contains(&s))
        );
        peak_rms = peak_rms.max(compute_rms_db(&out_pcm));
    }
    assert!(
        peak_rms > -25.0,
        "expected active decoded voice RMS > -25 dBFS, got {peak_rms}"
    );

    // 7. Verify Ping/Pong RTT telemetry.
    alice.ping(42).await.expect("send ping");
    let pong_ok = tokio::time::timeout(Duration::from_secs(2), async {
        while let Some(evt) = alice.recv_event().await {
            if let SessionEvent::Pong { nonce: 42, .. } = evt {
                return true;
            }
        }
        false
    })
    .await
    .expect("wait for pong");
    assert!(pong_ok);

    // 8. Clean disconnect & server shutdown.
    alice.disconnect().await;
    bob.disconnect().await;
    let _ = shutdown_tx.send(true);
    server_handle
        .await
        .expect("server join")
        .expect("server clean shutdown");

    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

/// Say `word` in `channel` for a while: datagrams may get lost.
async fn say(speaker: &ClientSession, channel: u16, word: &'static [u8]) {
    for seq in 0..10 {
        let frame = EncodedVoiceFrame {
            flags: VoiceFlags::NONE,
            seq,
            timestamp: seq * 960,
            opus_payload: word.to_vec().into(),
        };
        speaker
            .send_voice_frame(channel, frame)
            .expect("send voice");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The words that arrive until nothing has for a while, each only once in a row.
async fn hear(listener: &ClientSession) -> Vec<Vec<u8>> {
    let mut words: Vec<Vec<u8>> = Vec::new();
    while let Ok(Some(dgram)) =
        tokio::time::timeout(Duration::from_millis(400), listener.recv_voice_datagram()).await
    {
        words.push(dgram.opus_payload.to_vec());
        words.dedup();
    }
    words
}

#[tokio::test]
async fn a_moved_talker_is_heard_only_in_the_new_channel() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("self-signed cert");
    let expected_sha256 = cert.fingerprint_sha256;
    let dir = temp_client_dir("moved");
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = ServerConfig::default_with_data_dir(dir.join("server"));
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let server_addr = server.local_addr().expect("server local_addr");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(server.run(shutdown_rx));

    let mut sessions = Vec::new();
    for (name, role, channel) in [
        ("admin", Role::Admin, None),
        ("talker", Role::Member, Some(1)),
        ("before", Role::Member, Some(1)),
        ("after", Role::Member, Some(2)),
    ] {
        let credential = AuthCredential::RedeemInvite {
            token: invite_token(&store, InviteKind::NewAccount { role }).await,
            username: name.to_string(),
            display_name: name.to_string(),
            device_label: "Test".to_string(),
        };
        let session = ClientEngine::open_in_dir(&dir.join(name))
            .expect("open engine")
            .connect(ConnectParams {
                server_addr,
                server_name: "localhost".to_string(),
                credential,
                tofu_policy: Arc::new(PinnedFingerprintPolicy { expected_sha256 }),
            })
            .await
            .expect("connect");
        session.join_channel(channel).await.expect("join");
        in_channel(&session, channel).await;
        sessions.push(session);
    }
    let [admin, talker, before, after] = &sessions[..] else {
        unreachable!("four signed in");
    };

    say(talker, 1, b"hello").await;
    assert_eq!(hear(before).await, [b"hello"]);

    admin
        .move_peer(talker.session_id(), Some(2))
        .await
        .expect("move the talker");
    in_channel(talker, Some(2)).await;
    // What was still queued for the old channel, then speech for the new one.
    say(talker, 1, b"late").await;
    talker.restart_voice_stream();
    say(talker, 2, b"moved").await;
    assert_eq!(hear(after).await, [b"moved"]);
    assert!(hear(before).await.is_empty());

    for session in sessions {
        session.disconnect().await;
    }
    let _ = shutdown_tx.send(true);
    server_handle
        .await
        .expect("server join")
        .expect("server clean shutdown");
    let _ = std::fs::remove_dir_all(&dir);
}

async fn in_channel(session: &ClientSession, channel: Option<u16>) {
    tokio::time::timeout(Duration::from_secs(3), async {
        while session.current_channel().await != channel {
            session.recv_event().await.expect("session ended");
        }
    })
    .await
    .expect("the server confirms the channel");
}
