//! End-to-end test of the JSON-lines bridge (`mumina_bot::bridge`) against a real `MuminaServer`
//! over loopback QUIC. The test plays the parent process (e.g. the Python Mumina Butler) through
//! in-memory pipes and checks that it:
//! - receives `ready` with the roster and channel, then chat with the sender's session;
//! - sends chat a human receives, and gets `result` / `error` for commands;
//! - speaks base64 s16le PCM that a human hears as Opus;
//! - hears a human's voice as base64 s16le PCM `voice` events;
//! - quits cleanly.

mod support;

use std::f32::consts::TAU;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use mumina_audio::opus_codec::MAX_OPUS_PACKET_SAMPLES;
use mumina_audio::{EncodedVoiceFrame, OpusConfig, OpusDecoder, OpusEncoder, compute_rms_db};
use mumina_bot::bridge::{
    BridgeEvent, BridgeExit, decode_pcm_s16le_b64, encode_pcm_s16le_b64, run_bridge,
};
use mumina_bot::{Bot, BotConfig};
use mumina_client_core::{ClientEngine, ClientSession, ConnectParams, SessionEvent};
use mumina_net::{PinnedFingerprintPolicy, generate_self_signed_cert};
use mumina_protocol::VoiceFlags;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-bridge-e2e-{tag}-{}", std::process::id()))
}

fn tone(freq_hz: f32, seconds: f32) -> Vec<f32> {
    let n = (48_000.0 * seconds) as usize;
    (0..n)
        .map(|i| 0.4 * (TAU * freq_hz * i as f32 / 48_000.0).sin())
        .collect()
}

/// The parent's side of the bridge pipes.
struct Parent {
    out: Lines<BufReader<DuplexStream>>,
    input: DuplexStream,
}

impl Parent {
    async fn send(&mut self, json: serde_json::Value) {
        let mut line = serde_json::to_vec(&json).expect("json");
        line.push(b'\n');
        self.input.write_all(&line).await.expect("write command");
    }

    async fn next_event(&mut self) -> BridgeEvent {
        let line = self
            .out
            .next_line()
            .await
            .expect("read event")
            .expect("bridge output ended");
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("bad event line {line}: {e}"))
    }

    async fn wait_for<T>(&mut self, mut pred: impl FnMut(BridgeEvent) -> Option<T>) -> T {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(v) = pred(self.next_event().await) {
                    return v;
                }
            }
        })
        .await
        .expect("timed out waiting for bridge event")
    }
}

async fn next_session_event<T>(
    session: &ClientSession,
    mut pred: impl FnMut(SessionEvent) -> Option<T>,
) -> T {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let ev = session.recv_event().await.expect("session ended");
            if let Some(v) = pred(ev) {
                return v;
            }
        }
    })
    .await
    .expect("timed out waiting for session event")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bridge_relays_chat_voice_and_commands() {
    // Server.
    let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("cert");
    let server_dir = temp_dir("server");
    let _ = std::fs::remove_dir_all(&server_dir);
    let mut cfg = ServerConfig::default_with_data_dir(server_dir);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    cfg.allow_bots = true;
    let store = support::open_store(&cfg);
    let server =
        MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone()).expect("bind");
    let port = server.local_addr().expect("addr").port();
    let (shutdown, shutdown_rx) = watch::channel(false);
    let server_task = tokio::spawn(async move { server.run(shutdown_rx).await });

    // Alice: a headless human in channel 1.
    let alice_dir = temp_dir("alice");
    let _ = std::fs::remove_dir_all(&alice_dir);
    let alice_engine = ClientEngine::open_in_dir(&alice_dir).expect("alice engine");
    let alice = alice_engine
        .connect(ConnectParams {
            server_addr: SocketAddr::from(([127, 0, 0, 1], port)),
            server_name: "localhost".into(),
            credential: support::human(&store, "Alice").await,
            tofu_policy: Arc::new(PinnedFingerprintPolicy {
                expected_sha256: cert.fingerprint_sha256,
            }),
        })
        .await
        .expect("alice connect");
    alice.join_channel(Some(1)).await.expect("alice join");

    // The bridged bot, in channel 1 before the bridge starts (as the binary does).
    let bot_dir = temp_dir("butler");
    let _ = std::fs::remove_dir_all(&bot_dir);
    // The invite link alone says where the server is and which certificate it has.
    let mut bot_cfg = BotConfig::new("", "Butler", bot_dir);
    bot_cfg.invite_uri = Some(support::bot_invite(&store, port, &cert.fingerprint_sha256).await);
    let bot = Arc::new(Bot::connect(bot_cfg).await.expect("bot connect"));
    bot.join_channel(Some(1)).await.expect("bot join");
    let bot_session = bot.session_id();

    let (bridge_in, parent_in) = tokio::io::duplex(1 << 20);
    let (parent_out, bridge_out) = tokio::io::duplex(1 << 20);
    let bridge = tokio::spawn(run_bridge(
        Arc::clone(&bot),
        BufReader::new(bridge_in),
        bridge_out,
    ));
    let mut parent = Parent {
        out: BufReader::new(parent_out).lines(),
        input: parent_in,
    };

    let alice_account = hex::encode(alice.account_id());

    // 1. `ready` comes first, with the roster (bot included) and the channel.
    let ready = parent.next_event().await;
    let BridgeEvent::Ready {
        protocol,
        session_id,
        account_id,
        nickname,
        channel_id,
        channels,
        peers,
        ..
    } = ready
    else {
        panic!("first event must be ready, got {ready:?}");
    };
    assert_eq!(protocol, mumina_bot::bridge::BRIDGE_PROTOCOL_VERSION);
    assert_eq!(session_id, bot_session);
    assert_eq!(account_id, hex::encode(bot.account_id()));
    assert_eq!(nickname, "Butler");
    assert_eq!(channel_id, Some(1));
    assert!(channels.iter().any(|c| c.id == 1));
    assert!(
        peers
            .iter()
            .any(|p| p.session_id == bot_session && p.is_bot)
    );
    assert!(peers.iter().any(|p| p.account_id == alice_account
        && p.nickname == "Alice"
        && p.channel_id == Some(1)
        && !p.is_bot));

    // 2. Chat in: Alice's message arrives with her session id.
    alice
        .send_chat_message(1, "?ping".into(), None)
        .await
        .expect("alice chat");
    let alice_id = alice.session_id();
    let (account, sender, is_own) = parent
        .wait_for(|ev| match ev {
            BridgeEvent::Chat {
                body,
                sender_account,
                sender_session,
                is_own,
                channel_id: 1,
                ..
            } if body == "?ping" => Some((sender_account, sender_session, is_own)),
            _ => None,
        })
        .await;
    assert_eq!(account, alice_account);
    assert_eq!(sender, Some(alice_id));
    assert!(!is_own);

    // 3. Chat out, with a result for the command id; own messages are flagged.
    parent
        .send(serde_json::json!({"cmd": "send_message", "id": 7, "body": "Pong!"}))
        .await;
    let reply = next_session_event(&alice, |ev| match ev {
        SessionEvent::ChatMessage(m) if m.body == "Pong!" => Some(m),
        _ => None,
    })
    .await;
    assert_eq!(reply.sender_nickname, "Butler");
    // The command worker waits for the server receipt. The independent event
    // pump can deliver the committed chat broadcast before that worker wakes.
    let (mut confirmed, mut echoed) = (false, false);
    parent
        .wait_for(|ev| {
            match ev {
                BridgeEvent::Result { id: 7, ok, error } => {
                    assert!(ok, "send_message failed: {error:?}");
                    confirmed = true;
                }
                BridgeEvent::Chat { body, is_own, .. } if body == "Pong!" => {
                    assert!(is_own);
                    echoed = true;
                }
                _ => {}
            }
            (confirmed && echoed).then_some(())
        })
        .await;

    // 4. Bad input is reported, not fatal; unknown channels fail with a result.
    parent
        .input
        .write_all(b"this is not json\n")
        .await
        .expect("write");
    parent
        .wait_for(|ev| match ev {
            BridgeEvent::Error { message } if message.starts_with("invalid command") => Some(()),
            _ => None,
        })
        .await;
    parent
        .send(serde_json::json!({"cmd": "join_channel", "id": 8, "channel": "No Such Room"}))
        .await;
    parent
        .wait_for(|ev| match ev {
            BridgeEvent::Result { id: 8, ok, .. } => {
                assert!(!ok);
                Some(())
            }
            _ => None,
        })
        .await;

    // 5. Speak: base64 s16le PCM goes out as real-time Opus that Alice decodes.
    parent
        .send(serde_json::json!({"cmd": "speak", "pcm": encode_pcm_s16le_b64(&tone(440.0, 0.4))}))
        .await;
    let mut decoder = OpusDecoder::new(960).expect("decoder");
    let mut pcm = vec![0.0_f32; MAX_OPUS_PACKET_SAMPLES];
    let (mut frames, mut loudest) = (0usize, -100.0_f32);
    tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(d) = alice.recv_voice_datagram().await {
            assert_eq!(d.sender_id, bot_session);
            let (primary, _) =
                mumina_protocol::decode_red_payload(d.flags, d.opus_payload).expect("red decode");
            let n = decoder.decode_packet(&primary, &mut pcm).expect("decode");
            loudest = loudest.max(compute_rms_db(&pcm[..n]));
            frames += 1;
            if d.flags.contains(VoiceFlags::END_OF_STREAM) {
                break;
            }
        }
    })
    .await
    .expect("alice hears the bridged bot");
    assert_eq!(frames, 20, "0.4 s = 20 frames of 20 ms");
    assert!(loudest > -20.0, "bridged tone RMS {loudest} dBFS");

    // 6. Hear: Alice's Opus arrives as base64 s16le PCM, then voice_ended.
    let mut encoder = OpusEncoder::new(OpusConfig::default()).expect("encoder");
    let alice_tone = tone(330.0, 0.2);
    let mut packet = vec![0u8; 1500];
    let chunks: Vec<&[f32]> = alice_tone.chunks(960).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let len = encoder.encode_frame(chunk, &mut packet).expect("encode");
        let last = i + 1 == chunks.len();
        alice
            .send_voice_frame(
                1,
                EncodedVoiceFrame {
                    flags: if last {
                        VoiceFlags::END_OF_STREAM
                    } else {
                        VoiceFlags::NONE
                    },
                    seq: i as u32,
                    timestamp: (i * 960) as u32,
                    opus_payload: packet[..len].to_vec().into(),
                },
            )
            .expect("alice voice");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let mut heard = Vec::new();
    parent
        .wait_for(|ev| match ev {
            BridgeEvent::Voice {
                session_id,
                channel_id,
                pcm,
                ..
            } if session_id == alice_id => {
                assert_eq!(channel_id, 1);
                heard.extend(decode_pcm_s16le_b64(&pcm).expect("voice pcm"));
                None
            }
            BridgeEvent::VoiceEnded { session_id } if session_id == alice_id => Some(()),
            _ => None,
        })
        .await;
    assert!(heard.len() >= 960 * 8, "bridge forwarded most frames");
    assert!(compute_rms_db(&heard[960..]) > -20.0);

    // 7. Peers leaving are reported.
    alice.close();
    parent
        .wait_for(|ev| match ev {
            BridgeEvent::PeerLeft { session_id } if session_id == alice_id => Some(()),
            _ => None,
        })
        .await;

    // 8. Quit ends the bridge cleanly.
    parent.send(serde_json::json!({"cmd": "quit"})).await;
    let exit = tokio::time::timeout(Duration::from_secs(5), bridge)
        .await
        .expect("bridge exits")
        .expect("bridge task")
        .expect("bridge result");
    assert_eq!(exit, BridgeExit::Quit);

    let _ = shutdown.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(5), server_task).await;
}
