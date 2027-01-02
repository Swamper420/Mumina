//! End-to-end integration tests for stereo bot audio and `mumina-music-bot` against a real
//! `MuminaServer` over loopback QUIC:
//! - stereo Opus music transmission preserves left/right separation through the SFU and `VoiceMixer`;
//! - all music-bot commands (`!url`, `!playlist {url} {offset}`, `!yplay`, `!play`/`!p [{num}]`,
//!   `!pause`, `!stop`, `!skip`, `!volume`, `!now`/`!np`, `!queue`, `!cache`) work end-to-end;
//! - downloaded songs are saved locally and replayed from disk without re-downloading when
//!   requested again (even via a different URL variant).

mod audio;
mod commands;
mod manage;
mod panel;
mod resolver;
#[path = "../support/mod.rs"]
mod support;
use resolver::MockResolver;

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
    AuthCredential, BotPanels, ClientEngine, ClientError, ClientSession, ConnectParams, Role,
    SessionEvent, TransferObserver,
};
use mumina_net::{PinnedFingerprintPolicy, generate_self_signed_cert};
use mumina_protocol::{
    BotPanel, BotPanelRequest, BotPanelResponse, MusicClear, MusicDuplicates, MusicLibrarySort,
    MusicPanel, MusicPlacement, MusicPlaylistKind, MusicReleaseInfo, MusicReleaseKind, MusicRepeat,
    MusicRequest, MusicResponse, MusicSource, MusicStatus,
};
use mumina_server::{MuminaServer, ServerConfig, ServerStore};
use tokio::sync::watch;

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
    store: ServerStore,
    shutdown: watch::Sender<bool>,
    handle: tokio::task::JoinHandle<Result<(), mumina_server::ServerError>>,
    dir: PathBuf,
}

impl TestServer {
    async fn start(tag: &str) -> Self {
        let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("cert");
        let dir = temp_dir(tag);
        let mut cfg = ServerConfig::default_with_data_dir(dir.clone());
        cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
        cfg.allow_bots = true;
        let store = support::open_store(&cfg);
        let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
            .expect("bind");
        let port = server.local_addr().expect("addr").port();
        let (shutdown, rx) = watch::channel(false);
        let handle = tokio::spawn(async move { server.run(rx).await });
        Self {
            port,
            fingerprint: cert.fingerprint_sha256,
            store,
            shutdown,
            handle,
            dir,
        }
    }

    async fn bot_invite(&self) -> String {
        support::bot_invite(&self.store, self.port, &self.fingerprint).await
    }

    async fn stop(self) {
        let _ = self.shutdown.send(true);
        let _ = self.handle.await;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn connect_human(server: &TestServer, tag: &str, name: &str) -> (ClientSession, PathBuf) {
    let credential = support::human(&server.store, name).await;
    connect_as(server, tag, credential).await
}

async fn connect_admin(server: &TestServer, tag: &str, name: &str) -> (ClientSession, PathBuf) {
    let credential = support::person(&server.store, name, Role::Admin).await;
    connect_as(server, tag, credential).await
}

async fn connect_as(
    server: &TestServer,
    tag: &str,
    credential: AuthCredential,
) -> (ClientSession, PathBuf) {
    let dir = temp_dir(tag);
    let engine = ClientEngine::open_in_dir(&dir).expect("open client");
    let session = engine
        .connect(ConnectParams {
            server_addr: SocketAddr::from(([127, 0, 0, 1], server.port)),
            server_name: "localhost".into(),
            credential,
            tofu_policy: Arc::new(PinnedFingerprintPolicy {
                expected_sha256: server.fingerprint,
            }),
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
