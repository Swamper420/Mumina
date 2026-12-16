//! End-to-end Milestone 1 integration test:
//! Two headless clients authenticate over QUIC (TOFU + Ed25519 + Argon2id),
//! join channel 1, exchange Opus-encoded voice datagrams through the SFU server,
//! decode via per-sender jitter buffer + mixer, and verify ping/disconnect/shutdown.

use std::f32::consts::TAU;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use mumina_audio::{
    BypassDenoiser, CaptureProcessor, INTERNAL_SAMPLE_RATE_HZ, JitterBufferConfig, JitterPacket,
    OpusConfig, OpusEncoder, VadGate, VoiceMixer, compute_rms_db,
};
use mumina_client_core::{ClientEngine, ClientError, ConnectParams, SessionEvent};
use mumina_crypto::hash_password;
use mumina_net::{PinnedFingerprintPolicy, generate_self_signed_cert};
use mumina_protocol::VoiceFlags;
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
    let password = "mumina-test-password";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");

    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("self-signed cert");
    let expected_fp = cert.fingerprint_sha256;

    let mut cfg = ServerConfig::default_with_data_dir(temp_client_dir("server"), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let server_addr = server.local_addr().expect("server local_addr");
    assert_eq!(server.cert_fingerprint_sha256(), expected_fp);

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_client_dir("alice");
    let dir_b = temp_client_dir("bob");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let mut alice_engine = ClientEngine::open_in_dir(&dir_a).expect("open alice");
    let mut alice_settings = alice_engine.settings().clone();
    alice_settings.nickname = "Alice".to_string();
    alice_engine
        .update_settings(alice_settings)
        .expect("save alice settings");

    let mut bob_engine = ClientEngine::open_in_dir(&dir_b).expect("open bob");
    let mut bob_settings = bob_engine.settings().clone();
    bob_settings.nickname = "Bob".to_string();
    bob_engine
        .update_settings(bob_settings)
        .expect("save bob settings");

    // 1. Wrong TOFU fingerprint must fail the TLS handshake.
    let bad_tofu = Arc::new(PinnedFingerprintPolicy {
        expected_sha256: [0xaa; 32],
    });
    let bad_tofu_res = alice_engine
        .connect(ConnectParams {
            server_addr,
            server_name: "localhost".to_string(),
            password: Some(password.to_string()),
            tofu_policy: bad_tofu,
            is_bot: false,
        })
        .await;
    assert!(matches!(bad_tofu_res, Err(ClientError::Net(_))));

    // 2. Wrong password must be rejected with AuthRejected.
    let good_tofu = Arc::new(PinnedFingerprintPolicy {
        expected_sha256: expected_fp,
    });
    let bad_pw_res = alice_engine
        .connect(ConnectParams {
            server_addr,
            server_name: "localhost".to_string(),
            password: Some("wrong-password".to_string()),
            tofu_policy: Arc::clone(&good_tofu) as _,
            is_bot: false,
        })
        .await;
    assert!(matches!(bad_pw_res, Err(ClientError::AuthRejected(_))));

    // 3. Connect Alice and Bob with valid TOFU pin and password.
    let alice = alice_engine
        .connect(ConnectParams {
            server_addr,
            server_name: "localhost".to_string(),
            password: Some(password.to_string()),
            tofu_policy: Arc::clone(&good_tofu) as _,
            is_bot: false,
        })
        .await
        .expect("alice connect");
    let bob = bob_engine
        .connect(ConnectParams {
            server_addr,
            server_name: "localhost".to_string(),
            password: Some(password.to_string()),
            tofu_policy: good_tofu,
            is_bot: false,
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
