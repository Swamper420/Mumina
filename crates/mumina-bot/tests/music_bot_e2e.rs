//! End-to-end integration tests for stereo bot audio and `mumina-music-bot` against a real
//! `MuminaServer` over loopback QUIC:
//! - stereo Opus music transmission preserves left/right separation through the SFU and `VoiceMixer`;
//! - all music-bot commands (`!url`, `!playlist {url} {offset}`, `!yplay`, `!play`/`!p [{num}]`,
//!   `!pause`, `!stop`, `!skip`, `!volume`, `!now`/`!np`, `!queue`, `!cache`) work end-to-end;
//! - downloaded songs are saved locally and replayed from disk without re-downloading when
//!   requested again (even via a different URL variant).

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use mumina_audio::{
    JitterBufferConfig, JitterPacket, OpusFrameDuration, VoiceMixer, opus_packet_channels,
};
use mumina_bot::audio_file::encode_wav_stereo_pcm16;
use mumina_bot::music::ytdlp::{
    BoxFuture, DownloadedMedia, MediaResolver, ResolvedPlaylist, ResolvedTrack,
};
use mumina_bot::music::{
    AsyncMusicCache, MusicBotCore, MusicEngineConfig, ResolvedChannel, ResolvedChannelReleases,
    ResolvedRelease,
};
use mumina_bot::{Bot, BotConfig, BotEvent, ChatMessageDto, SessionId};
use mumina_client_core::{
    BotPanels, ClientEngine, ClientError, ClientSession, ConnectParams, SessionEvent,
    TransferObserver,
};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::{PinnedFingerprintPolicy, generate_self_signed_cert};
use mumina_protocol::{
    BotPanel, BotPanelRequest, BotPanelResponse, MusicLibrarySort, MusicPanel, MusicPlacement,
    MusicRepeat, MusicRequest, MusicResponse, MusicSource, MusicStatus,
};
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

const PASSWORD: &str = "music-bot-test-password";

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mumina-music-e2e-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Generate a stereo 48 kHz WAV with `left_hz` on L and `right_hz` (0.0 = silent) on R.
fn stereo_tone_wav(left_hz: f32, right_hz: f32, seconds: f32) -> Vec<u8> {
    let frames = (48_000.0 * seconds) as usize;
    let mut pcm = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t = i as f32 / 48_000.0;
        let l = if left_hz > 0.0 {
            0.4 * (TAU * left_hz * t).sin()
        } else {
            0.0
        };
        let r = if right_hz > 0.0 {
            0.4 * (TAU * right_hz * t).sin()
        } else {
            0.0
        };
        pcm.push(l);
        pcm.push(r);
    }
    encode_wav_stereo_pcm16(&pcm, 48_000)
}

struct TestServer {
    port: u16,
    fingerprint: [u8; 32],
    shutdown: watch::Sender<bool>,
    handle: tokio::task::JoinHandle<Result<(), mumina_server::ServerError>>,
    dir: PathBuf,
}

impl TestServer {
    async fn start(tag: &str) -> Self {
        let pw_hash = tokio::task::spawn_blocking(|| hash_password(PASSWORD))
            .await
            .expect("hash task")
            .expect("hash");
        let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("cert");
        let dir = temp_dir(tag);
        let mut cfg = ServerConfig::default_with_data_dir(dir.clone(), pw_hash);
        cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
        cfg.allow_bots = true;
        let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind");
        let port = server.local_addr().expect("addr").port();
        let (shutdown, rx) = watch::channel(false);
        let handle = tokio::spawn(async move { server.run(rx).await });
        Self {
            port,
            fingerprint: cert.fingerprint_sha256,
            shutdown,
            handle,
            dir,
        }
    }

    async fn stop(self) {
        let _ = self.shutdown.send(true);
        let _ = self.handle.await;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn connect_human(server: &TestServer, tag: &str, name: &str) -> (ClientSession, PathBuf) {
    let dir = temp_dir(tag);
    let mut engine = ClientEngine::open_in_dir(&dir).expect("open client");
    let mut settings = engine.settings().clone();
    settings.nickname = name.to_string();
    engine.update_settings(settings).expect("save settings");
    let session = engine
        .connect(ConnectParams {
            server_addr: SocketAddr::from(([127, 0, 0, 1], server.port)),
            server_name: "localhost".into(),
            password: Some(PASSWORD.into()),
            tofu_policy: Arc::new(PinnedFingerprintPolicy {
                expected_sha256: server.fingerprint,
            }),
            is_bot: false,
        })
        .await
        .expect("human connect");
    session.join_channel(Some(1)).await.expect("human join");
    tokio::time::timeout(Duration::from_secs(3), async {
        while session.current_channel().await != Some(1) {
            let _ = session.recv_event().await;
        }
    })
    .await
    .expect("human channel join confirmed");
    (session, dir)
}

async fn wait_bot_message(human: &ClientSession, bot_pk: [u8; 32], needle: &str) -> ChatMessageDto {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match human.recv_event().await.expect("session ended") {
                SessionEvent::ChatMessage(msg)
                    if msg.sender_pubkey == bot_pk && msg.body.contains(needle) =>
                {
                    return msg;
                }
                _ => {}
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for bot reply containing {needle:?}"))
}

async fn wait_bot_reply(human: &ClientSession, bot_pk: [u8; 32], needle: &str) -> String {
    wait_bot_message(human, bot_pk, needle).await.body
}

fn synthetic_cover_jpeg(width: usize, height: usize) -> Vec<u8> {
    let mut rgb = vec![0u8; width * height * 3];
    for y in 0..height {
        for x in 0..width {
            let i = (y * width + x) * 3;
            rgb[i] = (x * 255 / width) as u8;
            rgb[i + 1] = (y * 255 / height) as u8;
            rgb[i + 2] = 180;
        }
    }
    let mut out = Vec::new();
    mumina_video::JpegEncoder::new(82).encode_rgb(&rgb, width, height, &mut out);
    out
}

#[tokio::test]
async fn stereo_bot_voice_preserves_left_right_separation_end_to_end() {
    let server = TestServer::start("stereo-srv").await;
    let (human, human_dir) = connect_human(&server, "stereo-human", "Listener").await;

    let bot_dir = temp_dir("stereo-bot");
    let mut cfg = BotConfig::new_music(
        format!("127.0.0.1:{}", server.port),
        "StereoBot",
        bot_dir.clone(),
    );
    cfg.password = Some(PASSWORD.into());
    cfg.fingerprint = Some(format_cert_fingerprint(&server.fingerprint));

    let bot = Bot::connect(cfg).await.expect("bot connect");
    bot.join_channel(Some(1)).await.expect("bot join");

    // Write a 0.6s stereo WAV with 440 Hz strictly on the left channel and silence on the right.
    let wav_path = bot_dir.join("left_only.wav");
    std::fs::write(&wav_path, stereo_tone_wav(440.0, 0.0, 0.6)).expect("write wav");
    bot.start_track(1, wav_path);

    let frame_samples = OpusFrameDuration::Ms20.samples();
    let mut mixer = VoiceMixer::new(frame_samples, JitterBufferConfig::default(), true);
    let mut stereo_packets = 0usize;

    tokio::time::timeout(Duration::from_secs(4), async {
        while stereo_packets < 15 {
            let dgram = human
                .recv_voice_datagram()
                .await
                .expect("voice datagram from bot");
            assert_eq!(dgram.sender_id, bot.session_id());
            assert_eq!(
                opus_packet_channels(&dgram.opus_payload),
                Some(2),
                "music bot must transmit true 2-channel stereo Opus packets"
            );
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
                .expect("push packet");
            stereo_packets += 1;
        }
    })
    .await
    .expect("receive stereo packets from bot");

    let mut out = vec![0.0_f32; frame_samples * 2];
    let mut left_energy = 0.0_f32;
    let mut right_energy = 0.0_f32;
    for tick in 0..stereo_packets {
        mixer.mix_frame_stereo(&mut out).expect("mix stereo");
        if tick >= 3 {
            for lr in out.as_chunks::<2>().0 {
                left_energy += lr[0] * lr[0];
                right_energy += lr[1] * lr[1];
            }
        }
    }
    assert!(
        left_energy > 40.0 && left_energy > right_energy * 50.0,
        "expected strong L/R stereo separation over QUIC SFU, left={left_energy}, right={right_energy}"
    );

    bot.disconnect().await;
    human.disconnect().await;
    server.stop().await;
    let _ = std::fs::remove_dir_all(&bot_dir);
    let _ = std::fs::remove_dir_all(&human_dir);
}

struct MockResolver {
    tracks: HashMap<String, (ResolvedTrack, Vec<u8>)>,
    resolve_calls: AtomicUsize,
    download_calls: AtomicUsize,
    search_calls: AtomicUsize,
    playlist_calls: AtomicUsize,
}

impl MockResolver {
    fn new() -> Self {
        let mut tracks = HashMap::new();
        tracks.insert(
            "https://www.youtube.com/watch?v=aaaaaaaaaaa".into(),
            (
                ResolvedTrack {
                    canonical_key: "youtube:aaaaaaaaaaa".into(),
                    source_url: "https://www.youtube.com/watch?v=aaaaaaaaaaa".into(),
                    title: "Alpha Track".into(),
                    uploader: Some("Alpha Artist".into()),
                    duration_ms: Some(5_000),
                    thumbnail_url: None,
                },
                stereo_tone_wav(440.0, 0.0, 5.0),
            ),
        );
        tracks.insert(
            "https://www.youtube.com/watch?v=bbbbbbbbbbb".into(),
            (
                ResolvedTrack {
                    canonical_key: "youtube:bbbbbbbbbbb".into(),
                    source_url: "https://www.youtube.com/watch?v=bbbbbbbbbbb".into(),
                    title: "Synthwave Chill".into(),
                    uploader: Some("Retro Artist".into()),
                    duration_ms: Some(4_000),
                    thumbnail_url: None,
                },
                stereo_tone_wav(0.0, 660.0, 4.0),
            ),
        );
        tracks.insert(
            "https://soundcloud.com/dj/track-2".into(),
            (
                ResolvedTrack {
                    canonical_key: "soundcloud:track-2".into(),
                    source_url: "https://soundcloud.com/dj/track-2".into(),
                    title: "Playlist Song Two".into(),
                    uploader: Some("DJ Mix".into()),
                    duration_ms: Some(3_000),
                    thumbnail_url: None,
                },
                stereo_tone_wav(520.0, 520.0, 3.0),
            ),
        );
        tracks.insert(
            "https://soundcloud.com/dj/track-3".into(),
            (
                ResolvedTrack {
                    canonical_key: "soundcloud:track-3".into(),
                    source_url: "https://soundcloud.com/dj/track-3".into(),
                    title: "Playlist Song Three".into(),
                    uploader: Some("DJ Mix".into()),
                    duration_ms: Some(3_000),
                    thumbnail_url: None,
                },
                stereo_tone_wav(330.0, 660.0, 3.0),
            ),
        );
        Self {
            tracks,
            resolve_calls: AtomicUsize::new(0),
            download_calls: AtomicUsize::new(0),
            search_calls: AtomicUsize::new(0),
            playlist_calls: AtomicUsize::new(0),
        }
    }
}

impl MediaResolver for MockResolver {
    fn resolve_url<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<ResolvedTrack, String>> {
        Box::pin(async move {
            self.resolve_calls.fetch_add(1, Ordering::SeqCst);
            let canonical = if url.contains("aaaaaaaaaaa") {
                "https://www.youtube.com/watch?v=aaaaaaaaaaa"
            } else {
                url
            };
            self.tracks
                .get(canonical)
                .map(|(t, _)| t.clone())
                .ok_or_else(|| format!("unknown url: {url}"))
        })
    }

    fn search_youtube<'a>(
        &'a self,
        _keywords: &'a str,
    ) -> BoxFuture<'a, Result<ResolvedTrack, String>> {
        Box::pin(async move {
            self.search_calls.fetch_add(1, Ordering::SeqCst);
            Ok(self.tracks["https://www.youtube.com/watch?v=bbbbbbbbbbb"]
                .0
                .clone())
        })
    }

    fn search_youtube_many<'a>(
        &'a self,
        _keywords: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedTrack>, String>> {
        Box::pin(async move {
            self.search_calls.fetch_add(1, Ordering::SeqCst);
            let all = vec![
                self.tracks["https://www.youtube.com/watch?v=bbbbbbbbbbb"]
                    .0
                    .clone(),
                self.tracks["https://www.youtube.com/watch?v=aaaaaaaaaaa"]
                    .0
                    .clone(),
            ];
            Ok(all.into_iter().take(limit).collect())
        })
    }

    fn resolve_playlist<'a>(
        &'a self,
        _url: &'a str,
        offset: usize,
        _max_items: usize,
    ) -> BoxFuture<'a, Result<ResolvedPlaylist, String>> {
        Box::pin(async move {
            self.playlist_calls.fetch_add(1, Ordering::SeqCst);
            let all = vec![
                self.tracks["https://www.youtube.com/watch?v=aaaaaaaaaaa"]
                    .0
                    .clone(),
                self.tracks["https://soundcloud.com/dj/track-2"].0.clone(),
                self.tracks["https://soundcloud.com/dj/track-3"].0.clone(),
            ];
            let start = offset.saturating_sub(1);
            let entries = all.into_iter().skip(start).collect::<Vec<_>>();
            Ok(ResolvedPlaylist {
                title: Some("Roadtrip Mix".into()),
                entries,
            })
        })
    }

    fn search_channels<'a>(
        &'a self,
        _query: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedChannel>, String>> {
        Box::pin(async move {
            let channels = vec![ResolvedChannel {
                id: "UC_mock_artist".into(),
                name: "Mock Artist".into(),
                url: "https://www.youtube.com/@MockArtist".into(),
                subscribers: Some(125_000),
                description: Some("Official artist channel".into()),
            }];
            Ok(channels.into_iter().take(limit).collect())
        })
    }

    fn resolve_channel_releases<'a>(
        &'a self,
        _channel_url: &'a str,
        max_releases: usize,
    ) -> BoxFuture<'a, Result<ResolvedChannelReleases, String>> {
        Box::pin(async move {
            let releases = vec![ResolvedRelease {
                title: "Roadtrip Mix".into(),
                url: "https://www.youtube.com/playlist?list=PLroadtrip".into(),
                track_count: Some(3),
                thumbnail_url: None,
            }];
            Ok(ResolvedChannelReleases {
                channel_name: "Mock Artist".into(),
                releases: releases.into_iter().take(max_releases).collect(),
            })
        })
    }

    fn download_audio<'a>(
        &'a self,
        url: &'a str,
        tmp_dir: &'a Path,
        stem: &'a str,
    ) -> BoxFuture<'a, Result<DownloadedMedia, String>> {
        Box::pin(async move {
            self.download_calls.fetch_add(1, Ordering::SeqCst);
            let (_, bytes) = self
                .tracks
                .get(url)
                .ok_or_else(|| format!("cannot download {url}"))?;
            let audio_path = tmp_dir.join(format!("{stem}.wav"));
            std::fs::write(&audio_path, bytes).map_err(|e| e.to_string())?;
            let thumb_path = tmp_dir.join(format!("{stem}.jpg"));
            std::fs::write(&thumb_path, synthetic_cover_jpeg(800, 450))
                .map_err(|e| e.to_string())?;
            Ok(DownloadedMedia {
                audio_path,
                thumbnail_path: Some(thumb_path),
            })
        })
    }
}

#[tokio::test]
async fn music_bot_commands_caching_and_stereo_playback_e2e() {
    let server = TestServer::start("music-srv").await;
    let (human, human_dir) = connect_human(&server, "music-human", "DJHuman").await;

    let bot_dir = temp_dir("music-bot");
    let cache = AsyncMusicCache::open(&bot_dir.join("music-cache"), None).expect("open cache");
    let resolver = Arc::new(MockResolver::new());
    let core = Arc::new(
        MusicBotCore::new(
            MusicEngineConfig {
                prefix: "!".into(),
                default_volume_pct: 50,
                max_playlist_items: 50,
                prefetch_next: false, // deterministic download count assertions
                thumbnails: true,
                normalize_loudness: true,
                autostop_when_empty: true,
                announce_tracks: true,
            },
            cache,
            Arc::clone(&resolver) as _,
        )
        .await,
    );

    let mut cfg = BotConfig::new_music(
        format!("127.0.0.1:{}", server.port),
        "MusicBot",
        bot_dir.clone(),
    );
    cfg.password = Some(PASSWORD.into());
    cfg.fingerprint = Some(format_cert_fingerprint(&server.fingerprint));

    let bot = Arc::new(Bot::connect(cfg).await.expect("bot connect"));
    bot.join_channel(Some(1)).await.expect("bot join");
    let bot_pk = bot.public_key();
    let engine = core.attach(Arc::clone(&bot), 1).await;

    // Pump bot events in the background just like the real binary.
    let pump_bot = Arc::clone(&bot);
    let pump_engine = engine.clone();
    let pump_task = tokio::spawn(async move {
        while let Some(ev) = pump_bot.next_event().await {
            if matches!(ev, BotEvent::Disconnected { .. }) {
                break;
            }
            pump_engine.handle_event(ev).await;
        }
    });

    // 1. !url adds Alpha Track, downloads once, caches locally (with 512px thumbnail & loudness
    //    gain), and starts stereo playback with thumbnail attached in chat.
    human
        .send_chat_message(1, "!url https://youtu.be/aaaaaaaaaaa".into(), None)
        .await
        .expect("send !url");
    let play_msg = wait_bot_message(&human, bot_pk, "Playing (#1/1): Alpha Track").await;
    assert!(play_msg.body.contains("Alpha Track"));
    let play_att = play_msg
        .attachments
        .first()
        .expect("Playing announcement should attach 512px thumbnail");
    assert_eq!(play_att.mime_type, "image/jpeg");
    assert_eq!(resolver.resolve_calls.load(Ordering::SeqCst), 1);
    assert_eq!(resolver.download_calls.load(Ordering::SeqCst), 1);

    // Verify loudness gain & cached thumbnail were persisted in SQLite.
    let cached_alpha = core
        .cache()
        .lookup_by_key("youtube:aaaaaaaaaaa".into())
        .await
        .expect("cache lookup")
        .expect("cached alpha");
    assert!(cached_alpha.gain_db.is_some());
    assert!(
        cached_alpha
            .thumb_path
            .as_ref()
            .is_some_and(|p| p.is_file())
    );

    // Verify stereo voice datagrams are actively arriving from the music bot.
    let dgram = tokio::time::timeout(Duration::from_secs(3), human.recv_voice_datagram())
        .await
        .expect("datagram timeout")
        .expect("datagram");
    assert_eq!(opus_packet_channels(&dgram.opus_payload), Some(2));

    // 2. !now / !np displays current song and reuses the uploaded thumbnail media_id.
    human
        .send_chat_message(1, "!np".into(), None)
        .await
        .expect("send !np");
    let np_msg = wait_bot_message(&human, bot_pk, "Now playing (#1/1): Alpha Track").await;
    assert!(np_msg.body.contains("vol 50%"));
    assert_eq!(
        np_msg.attachments.first().map(|a| a.media_id.as_str()),
        Some(play_att.media_id.as_str()),
        "!np should reuse the uploaded thumbnail attachment instead of re-uploading"
    );

    // 3. !volume gets and updates volume immediately.
    human
        .send_chat_message(1, "!volume".into(), None)
        .await
        .expect("send !volume");
    wait_bot_reply(&human, bot_pk, "Volume: 50%").await;

    human
        .send_chat_message(1, "!volume 80".into(), None)
        .await
        .expect("send !volume 80");
    wait_bot_reply(&human, bot_pk, "Volume set to 80%.").await;
    assert_eq!(bot.volume_pct(), 80);

    // 4. !pause pauses, !p resumes.
    human
        .send_chat_message(1, "!pause".into(), None)
        .await
        .expect("send !pause");
    wait_bot_reply(&human, bot_pk, "Paused: Alpha Track").await;
    assert!(bot.is_paused());

    human
        .send_chat_message(1, "!p".into(), None)
        .await
        .expect("send !p");
    wait_bot_reply(&human, bot_pk, "Resumed: Alpha Track").await;
    assert!(!bot.is_paused());

    // 5. !yplay adds first YouTube search result to playlist (#2).
    human
        .send_chat_message(1, "!yplay synthwave chill".into(), None)
        .await
        .expect("send !yplay");
    wait_bot_reply(&human, bot_pk, "Queued #2: Synthwave Chill").await;
    assert_eq!(resolver.search_calls.load(Ordering::SeqCst), 1);

    // 6. !playlist with offset=2 adds items starting from #2 of the playlist (#3 and #4).
    human
        .send_chat_message(
            1,
            "!playlist https://youtube.com/playlist?list=PLTEST 2".into(),
            None,
        )
        .await
        .expect("send !playlist");
    let pl_reply = wait_bot_reply(&human, bot_pk, "Added 2 tracks from \"Roadtrip Mix\"").await;
    assert!(pl_reply.contains("starting at #2"));
    assert!(pl_reply.contains("queue #3-#4"));

    // 7. !queue shows all 4 playlist entries with current marker.
    human
        .send_chat_message(1, "!queue".into(), None)
        .await
        .expect("send !queue");
    let q_reply = wait_bot_reply(&human, bot_pk, "Playlist (4 tracks").await;
    assert!(q_reply.contains("▶ 1. Alpha Track"));
    assert!(q_reply.contains("2. Synthwave Chill"));
    assert!(q_reply.contains("3. Playlist Song Two"));
    assert!(q_reply.contains("4. Playlist Song Three"));

    // 8. !skip jumps to #2 (Synthwave Chill) and downloads it.
    human
        .send_chat_message(1, "!skip".into(), None)
        .await
        .expect("send !skip");
    wait_bot_reply(&human, bot_pk, "Playing (#2/4): Synthwave Chill").await;
    assert_eq!(resolver.download_calls.load(Ordering::SeqCst), 2);

    // 9. !play 1 jumps back to #1 (Alpha Track) from local cache without re-downloading!
    human
        .send_chat_message(1, "!play 1".into(), None)
        .await
        .expect("send !play 1");
    let replay = wait_bot_reply(&human, bot_pk, "Playing (#1/4): Alpha Track").await;
    assert!(
        replay.contains("[saved]"),
        "replaying cached song must indicate local cache hit: {replay}"
    );
    assert_eq!(
        resolver.download_calls.load(Ordering::SeqCst),
        2,
        "must NOT re-download already cached song"
    );

    // 10. Requesting the same YouTube video via a different URL variant hits cache OFFLINE
    // (zero additional resolve_url or download_audio calls!).
    human
        .send_chat_message(
            1,
            "!url https://music.youtube.com/watch?v=aaaaaaaaaaa&t=30".into(),
            None,
        )
        .await
        .expect("send !url variant");
    let queued_cached = wait_bot_reply(&human, bot_pk, "Queued #5: Alpha Track").await;
    assert!(queued_cached.contains("[saved]"));
    assert_eq!(resolver.resolve_calls.load(Ordering::SeqCst), 1);
    assert_eq!(resolver.download_calls.load(Ordering::SeqCst), 2);

    // 11. !cache lists saved songs, and leaving the voice channel triggers auto-stop!
    human
        .send_chat_message(1, "!cache".into(), None)
        .await
        .expect("send !cache");
    let cache_reply = wait_bot_reply(&human, bot_pk, "Saved songs (2 total").await;
    assert!(cache_reply.contains("Alpha Track"));
    assert!(cache_reply.contains("Synthwave Chill"));

    // Last human leaves the voice channel -> bot automatically stops playback!
    human.join_channel(None).await.expect("human leave voice");
    wait_bot_reply(
        &human,
        bot_pk,
        "Everyone left the channel — stopped playback.",
    )
    .await;
    tokio::time::timeout(Duration::from_secs(2), async {
        while bot.is_speaking() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("bot should stop speaking after empty-channel autostop");

    // Rejoin, resume with !play, and verify explicit !stop still works.
    human.join_channel(Some(1)).await.expect("human rejoin");
    human
        .send_chat_message(1, "!play".into(), None)
        .await
        .expect("send !play");
    wait_bot_reply(&human, bot_pk, "Playing (#1/5): Alpha Track").await;

    human
        .send_chat_message(1, "!stop".into(), None)
        .await
        .expect("send !stop");
    wait_bot_reply(&human, bot_pk, "Stopped playback.").await;

    pump_task.abort();
    drop(engine);
    if let Ok(bot) = Arc::try_unwrap(bot) {
        bot.disconnect().await;
    }
    human.disconnect().await;
    server.stop().await;
    let _ = std::fs::remove_dir_all(&bot_dir);
    let _ = std::fs::remove_dir_all(&human_dir);
}

#[test]
fn audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists() {
    use mumina_bot::audio_file::AudioTrackStream;
    use std::process::Command;

    if mumina_video::media_playback_status().is_err() {
        return;
    }
    if Command::new("ffmpeg").arg("-version").output().is_err() {
        return;
    }

    let dir = temp_dir("ffmpeg-stereo");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let wav_path = dir.join("src.wav");
    std::fs::write(&wav_path, stereo_tone_wav(440.0, 0.0, 0.5)).expect("write wav");

    for (name, args) in [
        ("track.mp3", vec!["-c:a", "libmp3lame", "-b:a", "192k"]),
        ("track.webm", vec!["-c:a", "libopus", "-b:a", "128k"]),
    ] {
        let out_path = dir.join(name);
        let status = Command::new("ffmpeg")
            .arg("-y")
            .arg("-loglevel")
            .arg("error")
            .arg("-i")
            .arg(&wav_path)
            .args(&args)
            .arg(&out_path)
            .status()
            .expect("run ffmpeg");
        if !status.success() {
            // Skip codec if this host's ffmpeg binary wasn't built with that encoder.
            continue;
        }

        let mut stream = AudioTrackStream::open(&out_path)
            .unwrap_or_else(|e| panic!("AudioTrackStream failed to open {name}: {e}"));
        let mut pcm = Vec::new();
        while stream.next_chunk(&mut pcm).expect("decode chunk") {}
        assert!(
            pcm.len() > 20_000,
            "{name}: expected ~0.5s stereo PCM, got {}",
            pcm.len()
        );
        let left_e: f32 = pcm.as_chunks::<2>().0.iter().map(|lr| lr[0] * lr[0]).sum();
        let right_e: f32 = pcm.as_chunks::<2>().0.iter().map(|lr| lr[1] * lr[1]).sum();
        assert!(
            left_e > 500.0 && left_e > right_e * 50.0,
            "{name}: expected stereo L/R separation, left={left_e}, right={right_e}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

async fn wait_panel(
    panels: &BotPanels,
    bot: SessionId,
    what: &str,
    pred: impl Fn(&MusicPanel) -> bool,
) -> MusicPanel {
    let mut revision = panels.revision();
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            if let Some(live) = panels.panel(bot) {
                let BotPanel::Music(music) = live.panel;
                if pred(&music) {
                    return music;
                }
            }
            revision.changed().await.expect("panel stream open");
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for the panel to show {what}"))
}

async fn ask(panels: &BotPanels, bot: SessionId, request: MusicRequest) -> BotPanelResponse {
    panels
        .request(
            bot,
            BotPanelRequest::Music(request),
            Duration::from_secs(10),
        )
        .await
        .expect("the bot answers")
}

fn done_text(response: BotPanelResponse) -> String {
    match response {
        BotPanelResponse::Done { message } => message.unwrap_or_default(),
        other => panic!("expected Done, got {other:?}"),
    }
}

fn titles(panel: &MusicPanel) -> Vec<&str> {
    panel.queue.iter().map(|t| t.title.as_str()).collect()
}

#[tokio::test]
async fn music_player_panel_controls_queue_playlists_and_history_e2e() {
    let server = TestServer::start("panel-srv").await;
    let (human, human_dir) = connect_human(&server, "panel-human", "PanelUser").await;

    let bot_dir = temp_dir("panel-bot");
    let cache = AsyncMusicCache::open(&bot_dir.join("music-cache"), None).expect("open cache");
    let resolver = Arc::new(MockResolver::new());
    let core = Arc::new(
        MusicBotCore::new(
            MusicEngineConfig {
                prefetch_next: false,
                announce_tracks: false,
                ..MusicEngineConfig::default()
            },
            cache,
            Arc::clone(&resolver) as _,
        )
        .await,
    );
    let mut cfg = BotConfig::new_music(
        format!("127.0.0.1:{}", server.port),
        "PanelBot",
        bot_dir.clone(),
    );
    cfg.password = Some(PASSWORD.into());
    cfg.fingerprint = Some(format_cert_fingerprint(&server.fingerprint));
    let bot = Arc::new(Bot::connect(cfg).await.expect("bot connect"));
    bot.join_channel(Some(1)).await.expect("bot join");
    let bot_id = bot.session_id();
    let engine = core.attach(Arc::clone(&bot), 1).await;
    let pump_bot = Arc::clone(&bot);
    let pump_engine = engine.clone();
    let pump_task = tokio::spawn(async move {
        while let Some(ev) = pump_bot.next_event().await {
            if matches!(ev, BotEvent::Disconnected { .. }) {
                break;
            }
            pump_engine.handle_event(ev).await;
        }
    });

    // The bot publishes an idle player as soon as it is attached.
    let panels = human.open_bot_panels().await.expect("open panels");
    let idle = wait_panel(&panels, bot_id, "an idle player", |p| {
        p.status == MusicStatus::Stopped
    })
    .await;
    assert!(idle.queue.is_empty());
    assert_eq!(idle.volume_pct, 50);
    assert_eq!(idle.command_prefix, "!");

    // A link starts playing at once when the bot is idle.
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::Enqueue {
                source: MusicSource::Link {
                    url: "https://youtu.be/aaaaaaaaaaa".into(),
                },
                placement: MusicPlacement::End,
            },
        )
        .await,
    );
    assert_eq!(reply, "Playing \"Alpha Track\".");
    let playing = wait_panel(&panels, bot_id, "Alpha Track playing", |p| {
        p.status == MusicStatus::Playing && p.current.as_ref().is_some_and(|t| t.has_thumbnail)
    })
    .await;
    let alpha = playing.current.expect("current");
    assert_eq!(alpha.title, "Alpha Track");
    assert_eq!(alpha.artist.as_deref(), Some("Alpha Artist"));
    assert_eq!(
        alpha.requested_by, "PanelUser",
        "the server vouches for the sender"
    );
    assert_eq!(alpha.key, "youtube:aaaaaaaaaaa");

    // A search result goes right after the current song.
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::Enqueue {
                source: MusicSource::Search {
                    query: "chill synthwave".into(),
                },
                placement: MusicPlacement::Next,
            },
        )
        .await,
    );
    assert!(reply.contains("Synthwave Chill"), "{reply}");
    wait_panel(&panels, bot_id, "two queued songs", |p| p.queue_total == 2).await;

    // Cover art comes back as a JPEG.
    match ask(
        &panels,
        bot_id,
        MusicRequest::Thumbnail {
            key: alpha.key.clone(),
            max_px: 96,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::Thumbnail { key, jpeg }) => {
            assert_eq!(key, alpha.key);
            assert_eq!(&jpeg[..2], &[0xff, 0xd8], "JPEG magic");
        }
        other => panic!("expected a thumbnail, got {other:?}"),
    }

    // Transport and volume, reflected in the panel.
    done_text(ask(&panels, bot_id, MusicRequest::Pause).await);
    wait_panel(&panels, bot_id, "paused", |p| {
        p.status == MusicStatus::Paused
    })
    .await;
    done_text(ask(&panels, bot_id, MusicRequest::SetVolume { pct: 30 }).await);
    done_text(ask(&panels, bot_id, MusicRequest::SetRepeat(MusicRepeat::All)).await);
    let before = wait_panel(&panels, bot_id, "volume 30 and repeat all", |p| {
        p.volume_pct == 30 && p.repeat == MusicRepeat::All
    })
    .await;

    // Reorder: the current song keeps playing while it moves.
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::MoveQueued {
                entry_id: before.queue_ids[1],
                revision: before.queue_revision,
                to: 0,
            },
        )
        .await,
    );
    let moved = wait_panel(&panels, bot_id, "Synthwave first", |p| {
        titles(p) == ["Synthwave Chill", "Alpha Track"]
    })
    .await;
    assert_eq!(moved.current_index, Some(1));
    assert_eq!(moved.queue_ids[0], before.queue_ids[1]);
    let page = ask(
        &panels,
        bot_id,
        MusicRequest::QueuePage {
            revision: moved.queue_revision,
            offset: 1,
            limit: 1,
        },
    )
    .await;
    assert!(
        matches!(page,BotPanelResponse::Music(MusicResponse::QueuePage{tracks,..}) if tracks.len()==1 && tracks[0].title=="Alpha Track")
    );
    let stale = panels
        .request(
            bot_id,
            BotPanelRequest::Music(MusicRequest::RemoveQueued {
                entry_ids: vec![before.queue_ids[0]],
                revision: before.queue_revision,
            }),
            Duration::from_secs(5),
        )
        .await;
    assert!(
        matches!(stale,Err(ClientError::BotPanel(message)) if message.contains("Queue changed"))
    );

    // YouTube search returns multiple results and marks cached tracks.
    let found = match ask(
        &panels,
        bot_id,
        MusicRequest::Search {
            query: "synthwave".into(),
            limit: 5,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::SearchResults { query, tracks }) => {
            assert_eq!(query, "synthwave");
            tracks
        }
        other => panic!("expected search results, got {other:?}"),
    };
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].title, "Synthwave Chill");
    assert_eq!(found[1].title, "Alpha Track");
    assert!(found[1].cached);

    // Save the queue as a playlist.
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::CreatePlaylist {
                name: "Favourites".into(),
                from_queue: true,
            },
        )
        .await,
    );
    assert_eq!(reply, "Saved 2 songs as \"Favourites\".");
    let lists = match ask(&panels, bot_id, MusicRequest::Playlists).await {
        BotPanelResponse::Music(MusicResponse::Playlists(lists)) => lists,
        other => panic!("expected playlists, got {other:?}"),
    };
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0].name, "Favourites");
    assert_eq!(lists[0].track_count, 2);
    assert_eq!(lists[0].created_by, "PanelUser");
    let duplicate = panels
        .request(
            bot_id,
            BotPanelRequest::Music(MusicRequest::CreatePlaylist {
                name: "favourites".into(),
                from_queue: false,
            }),
            Duration::from_secs(10),
        )
        .await;
    assert!(
        matches!(&duplicate, Err(ClientError::BotPanel(msg)) if msg.contains("already exists")),
        "{duplicate:?}"
    );

    // Artist channel search, release listing, and one-step playlist creation from a release link.
    let channels = match ask(
        &panels,
        bot_id,
        MusicRequest::SearchChannels {
            query: "Mock Artist".into(),
            limit: 5,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::Channels { channels, .. }) => channels,
        other => panic!("expected channels, got {other:?}"),
    };
    assert_eq!(channels.len(), 1);
    assert_eq!(channels[0].name, "Mock Artist");

    let (ch_name, releases) = match ask(
        &panels,
        bot_id,
        MusicRequest::ChannelReleases {
            channel_url: channels[0].url.clone(),
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::ChannelReleases {
            channel_name,
            releases,
        }) => (channel_name, releases),
        other => panic!("expected releases, got {other:?}"),
    };
    assert_eq!(ch_name, "Mock Artist");
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].title, "Roadtrip Mix");

    let imported = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::CreatePlaylistFromLink {
                name: "Mock Artist - Roadtrip Mix".into(),
                url: releases[0].url.clone(),
            },
        )
        .await,
    );
    assert_eq!(imported, "Saved 3 songs as \"Mock Artist - Roadtrip Mix\".");

    // History and library list what played and what is saved.
    match ask(
        &panels,
        bot_id,
        MusicRequest::History {
            offset: 0,
            limit: 50,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::History { entries, total }) => {
            assert_eq!(total, 1);
            assert_eq!(entries[0].track.title, "Alpha Track");
            assert!(entries[0].track.cached);
            assert_eq!(entries[0].track.requested_by, "PanelUser");
        }
        other => panic!("expected history, got {other:?}"),
    }
    let library_id = match ask(
        &panels,
        bot_id,
        MusicRequest::Library {
            query: "alpha".into(),
            sort: MusicLibrarySort::MostPlayed,
            offset: 0,
            limit: 50,
        },
    )
    .await
    {
        BotPanelResponse::Music(MusicResponse::Library { entries, total, .. }) => {
            assert_eq!(total, 1);
            assert_eq!(entries[0].play_count, 1);
            entries[0].id
        }
        other => panic!("expected library, got {other:?}"),
    };

    // A saved song downloads in pieces, byte for byte.
    let copy_path = bot_dir.join("alpha-copy");
    let progress = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&progress);
    let observer = TransferObserver {
        on_progress: Some(Arc::new(move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
        })),
        ..TransferObserver::default()
    };
    let copy = panels
        .download_song_file(bot_id, &alpha.key, &copy_path, &observer)
        .await
        .expect("download the saved song");
    let original = stereo_tone_wav(440.0, 0.0, 5.0);
    assert_eq!(copy.file_name, "Alpha Artist - Alpha Track.wav");
    assert_eq!(copy.byte_len, original.len() as u64);
    assert!(
        std::fs::read(&copy_path).expect("read the copy") == original,
        "the copy matches the bot's file"
    );
    assert!(
        progress.load(Ordering::SeqCst) >= 2,
        "a song larger than one chunk reports progress per chunk"
    );
    let missing = panels
        .download_song_file(bot_id, "youtube:notsaved000", &copy_path, &observer)
        .await;
    assert!(
        matches!(&missing, Err(ClientError::BotPanel(msg)) if msg.contains("not saved")),
        "{missing:?}"
    );

    // Clear, then play the saved playlist and a library song "now".
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::ClearQueue {
                revision: moved.queue_revision,
            },
        )
        .await,
    );
    wait_panel(&panels, bot_id, "an empty queue", |p| {
        p.queue_total == 0 && p.status == MusicStatus::Stopped
    })
    .await;
    let reply = done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::Enqueue {
                source: MusicSource::Playlist {
                    playlist_id: lists[0].id,
                },
                placement: MusicPlacement::End,
            },
        )
        .await,
    );
    assert_eq!(reply, "Playing 2 songs.");
    done_text(
        ask(
            &panels,
            bot_id,
            MusicRequest::Enqueue {
                source: MusicSource::Library {
                    track_id: library_id,
                },
                placement: MusicPlacement::Now,
            },
        )
        .await,
    );
    let now = wait_panel(&panels, bot_id, "Alpha playing now", |p| {
        p.queue_total == 3 && p.current_index == Some(1) && p.status == MusicStatus::Playing
    })
    .await;
    assert_eq!(
        titles(&now),
        ["Synthwave Chill", "Alpha Track", "Alpha Track"]
    );
    assert_eq!(
        resolver.download_calls.load(Ordering::SeqCst),
        2,
        "saved songs replay from the cache"
    );

    // Requests to sessions without a panel fail cleanly, and people cannot publish panels.
    let human_id = human.session_id();
    let refused = panels
        .request(
            human_id,
            BotPanelRequest::Music(MusicRequest::Pause),
            Duration::from_secs(5),
        )
        .await;
    assert!(
        matches!(refused, Err(ClientError::BotPanel(_))),
        "{refused:?}"
    );
    panels
        .publish(BotPanel::Music(MusicPanel::default()))
        .await
        .expect("frame sent");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(panels.panel(human_id).is_none(), "only bots publish panels");

    // The panel disappears when the bot leaves.
    pump_task.abort();
    drop(engine);
    if let Ok(bot) = Arc::try_unwrap(bot) {
        bot.disconnect().await;
    }
    let mut revision = panels.revision();
    tokio::time::timeout(Duration::from_secs(8), async {
        while panels.panel(bot_id).is_some() {
            revision.changed().await.expect("panel stream open");
        }
    })
    .await
    .expect("the bot's panel is removed when it disconnects");

    human.disconnect().await;
    server.stop().await;
    let _ = std::fs::remove_dir_all(&bot_dir);
    let _ = std::fs::remove_dir_all(&human_dir);
}
