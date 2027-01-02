//! End-to-end bot tests against a real `MuminaServer` over loopback QUIC:
//! - a bot authenticates as a bot (BOT flag visible to everyone), TOFU pinning, `allow_bots`;
//! - it reads and sends chat;
//! - it speaks (a human session receives and decodes its Opus voice);
//! - it hears (a human's Opus voice arrives as decoded PCM `BotEvent::Voice`);
//! - it hosts a watch party that a desktop `ClientController` sees, controls (pause / seek),
//!   follows with a synced native player (when FFmpeg and a sound device exist), and that ends when stopped
//!   or when its channel empties.

mod support;

use std::f32::consts::TAU;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use mumina_audio::opus_codec::MAX_OPUS_PACKET_SAMPLES;
use mumina_audio::{EncodedVoiceFrame, OpusConfig, OpusDecoder, OpusEncoder, compute_rms_db};
use mumina_bot::audio_file::encode_wav_pcm16;
use mumina_bot::{Bot, BotConfig, BotError, BotEvent, WatchPartyAction};
use mumina_client_core::{
    AuthCredential, AuthErrorCode, ClientController, ClientEngine, ClientError, ClientSession,
    ConnectCredential, ConnectParams, ConnectRequest, ConnectResult, ControllerEvent, SessionEvent,
};
use mumina_crypto::format_cert_fingerprint;
use mumina_net::{PinnedFingerprintPolicy, generate_self_signed_cert};
use mumina_protocol::VoiceFlags;
use mumina_server::{MuminaServer, ServerConfig, ServerStore};
use tokio::sync::{broadcast, watch};

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-bot-e2e-{tag}-{}", std::process::id()))
}

fn tone(freq_hz: f32, seconds: f32) -> Vec<f32> {
    let n = (48_000.0 * seconds) as usize;
    (0..n)
        .map(|i| 0.4 * (TAU * freq_hz * i as f32 / 48_000.0).sin())
        .collect()
}

struct TestServer {
    port: u16,
    fingerprint: [u8; 32],
    store: ServerStore,
    shutdown: watch::Sender<bool>,
    handle: tokio::task::JoinHandle<Result<(), mumina_server::ServerError>>,
}

async fn start_server(tag: &str, allow_bots: bool) -> TestServer {
    let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("cert");
    let dir = temp_dir(tag);
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = ServerConfig::default_with_data_dir(dir);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    cfg.allow_bots = allow_bots;
    let store = support::open_store(&cfg);
    let server =
        MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone()).expect("bind");
    let port = server.local_addr().expect("addr").port();
    let (shutdown, rx) = watch::channel(false);
    let handle = tokio::spawn(async move { server.run(rx).await });
    TestServer {
        port,
        fingerprint: cert.fingerprint_sha256,
        store,
        shutdown,
        handle,
    }
}

/// A bot with an invite, which has not pinned the server.
async fn bot_config(server: &TestServer, tag: &str, nickname: &str) -> BotConfig {
    let dir = temp_dir(tag);
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = BotConfig::new(format!("127.0.0.1:{}", server.port), nickname, dir);
    let link = support::bot_invite(&server.store, server.port, &server.fingerprint).await;
    cfg.invite_uri = link.split('#').next().map(str::to_string);
    cfg
}

async fn next_bot_event<T>(bot: &Bot, mut pred: impl FnMut(BotEvent) -> Option<T>) -> T {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let ev = bot.next_event().await.expect("bot event stream ended");
            if let Some(v) = pred(ev) {
                return v;
            }
        }
    })
    .await
    .expect("timed out waiting for bot event")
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

async fn wait_for_snapshot<T>(
    rx: &mut broadcast::Receiver<ControllerEvent>,
    mut pred: impl FnMut(&mumina_client_core::ClientSnapshot) -> Option<T>,
) -> T {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match rx.recv().await {
                Ok(ControllerEvent::StateChanged(snap)) => {
                    if let Some(v) = pred(&snap) {
                        return v;
                    }
                }
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("controller events closed"),
            }
        }
    })
    .await
    .expect("timed out waiting for controller snapshot")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bot_hears_speaks_chats_and_hosts_synced_watch_party() {
    let server = start_server("main", true).await;
    let fp_text = format_cert_fingerprint(&server.fingerprint);

    // Alice: a raw headless human session (sends voice, chats).
    let alice_dir = temp_dir("alice");
    let _ = std::fs::remove_dir_all(&alice_dir);
    let alice_engine = ClientEngine::open_in_dir(&alice_dir).expect("alice engine");
    let alice = alice_engine
        .connect(ConnectParams {
            server_addr: SocketAddr::from(([127, 0, 0, 1], server.port)),
            server_name: "localhost".into(),
            credential: support::human(&server.store, "Alice").await,
            tofu_policy: Arc::new(PinnedFingerprintPolicy {
                expected_sha256: server.fingerprint,
            }),
        })
        .await
        .expect("alice connect");

    // Bob: the full desktop controller (what the UI drives).
    let bob_dir = temp_dir("bob");
    let _ = std::fs::remove_dir_all(&bob_dir);
    let bob = ClientController::open_in_dir(&bob_dir).expect("bob controller");
    let mut bob_rx = bob.subscribe_events();
    let AuthCredential::RedeemInvite {
        token,
        username,
        display_name,
        ..
    } = support::human(&server.store, "Bob").await
    else {
        unreachable!("people join with an invite");
    };
    let bob_credential = ConnectCredential::Invite {
        token,
        username,
        display_name,
    };
    let res = bob
        .connect(ConnectRequest {
            address: format!("127.0.0.1:{}", server.port),
            credential: bob_credential,
            expected_fingerprint: Some(fp_text.clone()),
            save_bookmark: false,
            bookmark_label: None,
        })
        .await
        .expect("bob connect");
    assert!(matches!(res, ConnectResult::Connected { .. }));
    // Bob's controller opens the machine's real microphone: on a desktop with a mic, voice
    // activation would transmit room noise and break the "only the bot speaks" checks below.
    // Bob only listens and drives the watch party, so keep him muted.
    bob.set_mute(true).await.expect("bob mute");

    // The bot, pinned through an explicit fingerprint.
    let mut cfg = bot_config(&server, "partybot", "PartyBot").await;
    cfg.fingerprint = Some(fp_text.clone());
    let bot = Bot::connect(cfg).await.expect("bot connect");
    assert_eq!(bot.nickname(), "PartyBot");

    // 1. Everyone sees the BOT flag.
    let joined = next_session_event(&alice, |ev| match ev {
        SessionEvent::PeerJoined(p) if p.session_id == bot.session_id() => Some(p),
        _ => None,
    })
    .await;
    assert!(joined.is_bot);
    assert!(
        !alice
            .peers()
            .await
            .iter()
            .any(|p| p.is_bot && p.display_name == "Alice")
    );
    let bob_view = wait_for_snapshot(&mut bob_rx, |snap| {
        snap.peers
            .iter()
            .find(|p| p.session_id == bot.session_id())
            .cloned()
    })
    .await;
    assert!(bob_view.is_bot);

    // 2. Everyone joins channel 1.
    bot.join_channel(Some(1)).await.expect("bot join");
    alice.join_channel(Some(1)).await.expect("alice join");
    bob.join_channel(Some(1)).await.expect("bob join");
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let in_channel = bot
                .peers()
                .await
                .iter()
                .filter(|p| p.channel_id == Some(1))
                .count();
            if in_channel == 3 && alice.current_channel().await == Some(1) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("all three in channel 1");

    // 3. The bot reads chat and answers.
    alice
        .send_chat_message(1, "!hello bot".into(), None)
        .await
        .expect("alice chat");
    let heard = next_bot_event(&bot, |ev| match ev {
        BotEvent::Chat(m) if m.body == "!hello bot" => Some(m),
        _ => None,
    })
    .await;
    assert_ne!(heard.sender_pubkey, bot.account_id());
    bot.send_message("hello Alice").await.expect("bot reply");
    let reply = next_session_event(&alice, |ev| match ev {
        SessionEvent::ChatMessage(m) if m.body == "hello Alice" => Some(m),
        _ => None,
    })
    .await;
    assert_eq!(reply.sender_pubkey, bot.account_id());
    assert_eq!(reply.sender_nickname, "PartyBot");
    let page = bot.history(1, None, 10).await.expect("history");
    assert!(page.messages.iter().any(|m| m.body == "hello Alice"));

    // 4. The bot speaks; Alice receives and decodes it in real time.
    bot.speak(tone(440.0, 0.4));
    assert!(bot.is_speaking());
    let started = std::time::Instant::now();
    let mut decoder = OpusDecoder::new(960).expect("decoder");
    let mut pcm = vec![0.0_f32; MAX_OPUS_PACKET_SAMPLES];
    let (mut frames, mut loudest, mut saw_eos) = (0usize, -100.0_f32, false);
    tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(d) = alice.recv_voice_datagram().await {
            assert_eq!(d.sender_id, bot.session_id(), "server stamps the bot's id");
            let (primary, _) =
                mumina_protocol::decode_red_payload(d.flags, d.opus_payload).expect("red decode");
            let n = decoder.decode_packet(&primary, &mut pcm).expect("decode");
            loudest = loudest.max(compute_rms_db(&pcm[..n]));
            frames += 1;
            if d.flags.contains(VoiceFlags::END_OF_STREAM) {
                saw_eos = true;
                break;
            }
        }
    })
    .await
    .expect("alice hears the bot");
    assert_eq!(frames, 20, "0.4 s = 20 frames of 20 ms");
    assert!(saw_eos);
    assert!(loudest > -20.0, "bot tone RMS {loudest} dBFS");
    assert!(
        started.elapsed() >= Duration::from_millis(300),
        "speech is paced in real time, not burst"
    );
    bot.finish_speaking().await;
    assert!(!bot.is_speaking());

    // 5. The bot hears Alice as decoded PCM.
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
    let alice_id = alice.session_id();
    let mut heard_samples = Vec::new();
    next_bot_event(&bot, |ev| match ev {
        BotEvent::Voice(chunk) if chunk.session_id == alice_id => {
            assert_eq!(chunk.channel_id, 1);
            heard_samples.extend(chunk.samples);
            None
        }
        BotEvent::VoiceEnded { session_id } if session_id == alice_id => Some(()),
        _ => None,
    })
    .await;
    assert!(heard_samples.len() >= 960 * 8, "bot decoded most frames");
    assert!(compute_rms_db(&heard_samples[960..]) > -20.0);

    // 6. Watch party hosted by the bot from a local file.
    let media_dir = temp_dir("media");
    let _ = std::fs::remove_dir_all(&media_dir);
    std::fs::create_dir_all(&media_dir).expect("media dir");
    let clip = media_dir.join("party-clip.wav");
    std::fs::write(&clip, encode_wav_pcm16(&tone(220.0, 6.0), 48_000)).expect("write clip");
    let meta = bot
        .host_watch_party(&clip, "Watch party: party-clip.wav")
        .await
        .expect("host party");
    assert_eq!(meta.mime_type, "audio/wav");

    let party = wait_for_snapshot(&mut bob_rx, |snap| {
        snap.watch_parties
            .iter()
            .find(|p| p.channel_id == 1)
            .cloned()
    })
    .await;
    assert_eq!(party.media.media_id, meta.media_id);
    assert_eq!(party.host_session_id, bot.session_id());
    assert_eq!(party.host_nickname, "PartyBot");
    assert_eq!(party.duration_ms, Some(6_000), "bot probed the duration");
    assert!(party.playing);
    let bot_party = bot.watch_party().await.expect("bot sees its party");
    assert_eq!(bot_party.media.media_id, meta.media_id);

    // Bob (desktop) follows the party with a synced native player when FFmpeg is present. The
    // clip is audio-only, and the player only decodes audio when it can open an output device
    // (headless CI has no sound card), so that is required too.
    let can_play = mumina_client_core::media_playback_status().is_ok()
        && mumina_audio::MediaAudioOutput::open(None, 20).is_ok();
    if can_play {
        let info = bob
            .join_watch_party(320, 240, mumina_client_core::DecodedPixelFormat::I420)
            .await
            .expect("bob joins the party player");
        assert!(info.has_audio);
        assert_eq!(info.duration_ms, Some(6_000));
        tokio::time::sleep(Duration::from_millis(900)).await;
        let status = bob
            .media_player_status(info.player_id)
            .expect("player status");
        let expected = bot.watch_party().await.expect("party").position_ms;
        assert!(status.playing, "party player follows 'playing'");
        assert!(
            status.position_ms.abs_diff(expected) < 700,
            "player {} ms vs party {} ms",
            status.position_ms,
            expected
        );
        let snap = bob.snapshot().await;
        assert_eq!(
            snap.watch_party_player.as_ref().map(|p| p.player.player_id),
            Some(info.player_id)
        );
    } else {
        eprintln!(
            "FFmpeg or audio output unavailable: skipping the synced player part of the test"
        );
    }

    // 7. Bob pauses and seeks for everyone; the bot sees each change.
    bob.watch_party_control(WatchPartyAction::Pause)
        .await
        .expect("bob pause");
    let bob_id = bob.snapshot().await.session_id.expect("bob session");
    let paused = next_bot_event(&bot, |ev| match ev {
        BotEvent::WatchPartyUpdated(s) if !s.playing => Some(s),
        _ => None,
    })
    .await;
    assert_eq!(paused.changed_by, bob_id);
    bob.watch_party_control(WatchPartyAction::Seek { position_ms: 4_000 })
        .await
        .expect("bob seek");
    let seeked = next_bot_event(&bot, |ev| match ev {
        BotEvent::WatchPartyUpdated(s) if s.position_ms == 4_000 => Some(s),
        _ => None,
    })
    .await;
    assert!(!seeked.playing && seeked.revision > paused.revision);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(bot.watch_party().await.expect("party").position_ms, 4_000);

    if can_play {
        tokio::time::sleep(Duration::from_millis(700)).await;
        let player_id = bob
            .snapshot()
            .await
            .watch_party_player
            .expect("still joined")
            .player
            .player_id;
        let status = bob.media_player_status(player_id).expect("status");
        assert!(!status.playing, "party pause pauses the local player");
        assert!(
            status.position_ms.abs_diff(4_000) < 500,
            "parked at the party position, got {}",
            status.position_ms
        );
    }

    // 8. The bot ends the party; Bob's snapshot and player follow.
    bot.stop_watch_party().await.expect("stop");
    wait_for_snapshot(&mut bob_rx, |snap| {
        (snap.watch_parties.is_empty() && snap.watch_party_player.is_none()).then_some(())
    })
    .await;

    // 9. A party also ends when its channel empties.
    bot.start_watch_party(&meta.media_id, false)
        .await
        .expect("restart party from attachment");
    wait_for_snapshot(&mut bob_rx, |snap| {
        (!snap.watch_parties.is_empty()).then_some(())
    })
    .await;
    alice.join_channel(None).await.expect("alice leaves");
    bob.join_channel(None).await.expect("bob leaves");
    bot.join_channel(None).await.expect("bot leaves");
    wait_for_snapshot(&mut bob_rx, |snap| {
        snap.watch_parties.is_empty().then_some(())
    })
    .await;

    // 10. Party commands outside a channel fail locally.
    assert!(matches!(
        bot.stop_watch_party().await,
        Err(BotError::NotInChannel)
    ));

    bot.disconnect().await;
    bob.disconnect().await;
    alice.disconnect().await;
    let _ = server.shutdown.send(true);
    server.handle.await.expect("join").expect("server shutdown");
    for dir in [alice_dir, bob_dir, media_dir] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[tokio::test]
async fn bot_tofu_pinning_and_server_bot_policy() {
    let server = start_server("tofu", true).await;

    // Unknown certificate and no TOFU: refused, showing the fingerprint to pin.
    let cfg = bot_config(&server, "tofu-bot", "TofuBot").await;
    match Bot::connect(cfg.clone()).await {
        Err(BotError::UnknownFingerprint { observed }) => {
            assert_eq!(observed, format_cert_fingerprint(&server.fingerprint));
        }
        Err(other) => panic!("expected UnknownFingerprint, got {other}"),
        Ok(_) => panic!("expected UnknownFingerprint, got a connection"),
    }

    // TOFU pins it in known_servers.txt; the next connect uses the pin.
    let mut tofu = cfg.clone();
    tofu.trust_on_first_use = true;
    let bot = Bot::connect(tofu).await.expect("tofu connect");
    bot.disconnect().await;
    let pins = std::fs::read_to_string(cfg.known_servers_path()).expect("pins written");
    assert!(pins.contains(&format_cert_fingerprint(&server.fingerprint)));
    let bot = Bot::connect(cfg.clone()).await.expect("pinned reconnect");
    let id_fp = bot.identity_fingerprint().to_string();
    let account_id = bot.account_id();
    bot.disconnect().await;

    // A wrong explicit pin is a mismatch, never a silent connect.
    let mut wrong = cfg.clone();
    wrong.fingerprint = Some(format_cert_fingerprint(&[0xAB; 32]));
    assert!(matches!(
        Bot::connect(wrong).await,
        Err(BotError::FingerprintMismatch { .. })
    ));

    // The identity and the account are stable across runs, and the invite is not needed again. A
    // new name in the configuration becomes the account's display name.
    let mut renamed = cfg.clone();
    renamed.invite_uri = None;
    renamed.nickname = "Tofu 2".into();
    let bot = Bot::connect(renamed).await.expect("start without invite");
    assert_eq!(bot.identity_fingerprint(), id_fp);
    assert_eq!(bot.account_id(), account_id);
    let own = bot.session_id();
    next_bot_event(&bot, |ev| match ev {
        BotEvent::PeerUpdated(p) if p.session_id == own && p.display_name == "Tofu 2" => Some(()),
        _ => None,
    })
    .await;
    assert_eq!(bot.session().account().username, "tofubot");
    bot.disconnect().await;

    // A bot that never had an account says what it needs.
    let mut stranger = bot_config(&server, "stranger-bot", "Stranger").await;
    stranger.fingerprint = Some(format_cert_fingerprint(&server.fingerprint));
    stranger.invite_uri = None;
    match Bot::connect(stranger).await {
        Err(err @ BotError::NoAccount) => assert!(err.is_fatal()),
        Err(other) => panic!("expected NoAccount, got {other}"),
        Ok(_) => panic!("expected NoAccount, got a connection"),
    }

    let _ = server.shutdown.send(true);
    let _ = server.handle.await;

    // A server with allow_bots = false rejects bots (but not people).
    let strict = start_server("strict", false).await;
    let mut cfg = bot_config(&strict, "strict-bot", "NopeBot").await;
    cfg.fingerprint = Some(format_cert_fingerprint(&strict.fingerprint));
    match Bot::connect(cfg).await {
        Err(BotError::Client(ClientError::Auth { code, reason })) => {
            assert_eq!(code, AuthErrorCode::Other);
            assert!(reason.contains("bots"), "reason: {reason}");
        }
        Err(other) => panic!("expected a refused sign-in, got {other}"),
        Ok(_) => panic!("expected a refused sign-in, got a connection"),
    }
    let _ = strict.shutdown.send(true);
    let _ = strict.handle.await;
    for tag in ["tofu", "tofu-bot", "stranger-bot", "strict", "strict-bot"] {
        let _ = std::fs::remove_dir_all(temp_dir(tag));
    }
}
