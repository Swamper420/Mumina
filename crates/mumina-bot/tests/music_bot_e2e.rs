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
use mumina_bot::music::{AsyncMusicCache, MusicBotCore, MusicEngineConfig};
use mumina_bot::{Bot, BotConfig, BotEvent, ChatMessageDto};
use mumina_client_core::{ClientEngine, ClientSession, ConnectParams, SessionEvent};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::{PinnedFingerprintPolicy, generate_self_signed_cert};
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
        .attachment
        .as_ref()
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
        np_msg.attachment.as_ref().map(|a| a.media_id.as_str()),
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
