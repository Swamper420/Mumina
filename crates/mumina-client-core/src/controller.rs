//! High-level headless client controller orchestrating QUIC sessions, TOFU pinning,
//! live `AudioEngine` lifecycle, PTT hotkeys, and typed UI state/telemetry snapshots.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};

use directories::UserDirs;
use mumina_audio::{AudioDeviceInventory, AudioEngine, SoundCue, list_audio_devices};
use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::{ChannelId, PeerInfo, SessionId};
use tokio::sync::{Mutex, Notify, RwLock, broadcast};
use tokio::task::JoinHandle;
use tracing::warn;

use crate::hotkeys::{HotkeyBackend, create_hotkey_backend};
use crate::media_player::MediaPlayerHub;
use crate::models::ModelInstallStatus;
use crate::session::ClientSession;
use crate::settings::{ClientSettings, PeerPreference};
use crate::{ClientEngine, ClientError, ConnectionState};

mod bot_panel;
mod chat_cues;
mod cues;
mod extension;
mod files;
mod invite;
mod media_playback;
mod mic;
mod model_install;
mod screen_share;
mod share_audio;
mod sounds;
mod watch_party;

mod audio_settings;
mod chat;
mod connect;
mod runtime;
#[cfg(test)]
mod tests;
mod types;
pub use bot_panel::{BotPanelView, BotPanelsView, panel_request_timeout};
use cues::CueRouter;
use extension::SessionSignals;
pub use extension::{Cues, SessionSignal, install_cue_synth};
pub use files::{SharedFileView, SharedFilesView};
pub use invite::{
    ConnectCredential, InviteSecret, InviteUri, join_address, parse_invite_uri, split_address,
};
pub use mic::MicTake;
use screen_share::ActiveLocalShare;
pub use screen_share::{EncoderProbe, VideoCodecStatus};
pub use share_audio::{ShareAudioOptions, ShareAudioRequest};
pub use sounds::{SOUND_MAX, SavedSounds, SoundRecording, SoundView, SoundsView};
use watch_party::PartyPlayer;
pub use watch_party::WatchPartyPlayerView;

use crate::video::VideoSinkHub;

pub use types::{
    ClientSnapshot, ConnectRequest, ConnectResult, ControllerEvent, ModelAutoInstallState,
    ModelInstallSource, PeerView, VoiceTelemetry,
};

/// Where to go back to when the connection drops. This device is enrolled by then, so there is
/// no invite or code to keep.
#[derive(Debug, Clone)]
struct ReconnectTarget {
    host: String,
    port: u16,
    pinned_fingerprint: [u8; 32],
    last_channel_id: Option<ChannelId>,
}

struct ControllerState {
    engine: ClientEngine,
    downloads_dir: PathBuf,
    session: Option<Arc<ClientSession>>,
    audio: Option<AudioEngine>,
    hotkey: Box<dyn HotkeyBackend>,
    manual_ptt: Arc<AtomicBool>,
    active_channel_atomic: Arc<AtomicU16>,
    peer_overrides: HashMap<SessionId, PeerPreference>,
    /// Last known voice channel per peer session, used to trigger peer join/leave sound cues.
    peer_channels: HashMap<SessionId, Option<ChannelId>>,
    /// Bot peers in the roster; their audio skips automatic level normalization.
    bot_sessions: HashSet<SessionId>,
    self_muted: bool,
    self_deafened: bool,
    current_channel_id: Option<ChannelId>,
    connected_endpoint: Option<String>,
    rtt_ms: Option<u32>,
    audio_error: Option<String>,
    devices: AudioDeviceInventory,
    models: Vec<ModelInstallStatus>,
    loopback_active: bool,
    loopback_playback: bool,
    loopback_task: Option<JoinHandle<()>>,
    bundled_models_dir: Option<PathBuf>,
    model_auto_install_enabled: bool,
    model_auto_install: ModelAutoInstallState,
    local_speaking: bool,
    speaking_senders: Vec<SessionId>,
    last_telemetry: Arc<std::sync::Mutex<VoiceTelemetry>>,
    reconnect_target: Option<ReconnectTarget>,
    reconnect_task: Option<JoinHandle<()>>,
    server_requires_update: bool,
    local_share: Option<ActiveLocalShare>,
    watching: BTreeSet<SessionId>,
    local_video_preview: bool,
    screen_share_error: Option<String>,
    screen_share_notice: Option<String>,
    video_hub: Arc<VideoSinkHub>,
    party_player: Option<PartyPlayer>,
    known_watch_party_channels: BTreeSet<ChannelId>,
    /// The Files stream, opened when the library is first used.
    shared_files: Option<files::SharedFilesHandle>,
    /// The BotPanel stream, opened when bot panels are first read.
    bot_panels: Option<bot_panel::BotPanelsHandle>,
    cue_router: Arc<CueRouter>,
    signals: Arc<SessionSignals>,
    server_link: Arc<std::sync::Mutex<Option<InviteUri>>>,
    chat_cues: chat_cues::ChatCues,
    tasks: Vec<JoinHandle<()>>,
}

impl ControllerState {
    fn clear_session_tasks(&mut self) {
        for handle in self.tasks.drain(..) {
            handle.abort();
        }
    }

    /// Stop trying to come back to the server, which has turned this device away.
    fn give_up_reconnecting(&mut self) {
        self.reconnect_target = None;
        *lock_link(&self.server_link) = None;
    }

    /// Change how loud a connected device plays here, and remember it for its next visit.
    /// Returns the preference from before.
    async fn edit_peer_preference(
        &mut self,
        session_id: SessionId,
        edit: impl FnOnce(&mut PeerPreference),
    ) -> PeerPreference {
        let peer = match &self.session {
            Some(session) => session.peer(session_id).await,
            None => None,
        };
        let before = self
            .peer_overrides
            .get(&session_id)
            .copied()
            .unwrap_or_default();
        let mut pref = before;
        edit(&mut pref);
        if pref.is_default() {
            self.peer_overrides.remove(&session_id);
        } else {
            self.peer_overrides.insert(session_id, pref);
        }
        if let Some(peer) = peer {
            let mut next = self.engine.settings().clone();
            next.set_peer_preference(&peer.account_id, &peer.device_label, pref);
            if let Err(err) = self.engine.update_settings(next) {
                warn!(error = %err, "failed to persist peer audio preference");
            }
        }
        before
    }

    /// Forget every watched stream and the watch-party player (disconnect / reconnect / session
    /// loss).
    fn reset_video_receive(&mut self) {
        self.leave_watch_party();
        self.watching.clear();
        self.video_hub.close_all();
        self.video_hub.set_session(None);
    }

    fn stop_local_screen_share(&mut self) -> bool {
        self.local_video_preview = false;
        if let Some(share) = self.local_share.take() {
            share.shutdown();
            true
        } else {
            false
        }
    }

    /// A stopped sender may still be draining queued frames. Leave its route
    /// disabled and give the replacement its own route to the joined channel.
    fn start_voice_route(&mut self) -> Arc<AtomicU16> {
        self.active_channel_atomic = Arc::new(AtomicU16::new(self.current_channel_id.unwrap_or(0)));
        Arc::clone(&self.active_channel_atomic)
    }

    fn stop_audio(&mut self) {
        self.active_channel_atomic.store(0, Ordering::Release);
        if self.current_channel_id.is_none() || self.reconnect_target.is_none() {
            self.manual_ptt.store(false, Ordering::Release);
        }
        if let Some(handle) = self.loopback_task.take() {
            handle.abort();
        }
        self.cue_router.set_audio_handle(None);
        if let Some(mut audio) = self.audio.take() {
            audio.stop();
        }
        self.loopback_active = false;
        self.local_speaking = false;
        self.speaking_senders.clear();
    }

    /// Enable monitoring without routing even the first silent-test frame to speakers.
    fn resume_loopback(&mut self) {
        if let Some(audio) = &self.audio {
            audio.set_loopback_playback(self.loopback_playback);
            audio.set_loopback_enabled(true);
            self.loopback_active = true;
        }
    }

    /// Play a sound cue when `ClientSettings::sound_cues` and the cue itself are on.
    fn play_cue(&self, cue: SoundCue) {
        self.cue_router.play(cue);
    }

    /// [`Self::play_cue`] for what others do: silent while deafened.
    fn announce(&self, cue: SoundCue) {
        if !self.self_deafened {
            self.play_cue(cue);
        }
    }

    fn hydrate_peer_preferences(&mut self, peers: &[PeerInfo]) {
        for peer in peers {
            self.peer_channels.insert(peer.session_id, peer.channel_id);
            let pref = self
                .engine
                .settings()
                .peer_preference(&peer.account_id, &peer.device_label);
            if pref.is_default() {
                self.peer_overrides.remove(&peer.session_id);
            } else {
                self.peer_overrides.insert(peer.session_id, pref);
            }
            // Session ids can be reused, so record bot-ness both ways on every join.
            if peer.is_bot {
                self.bot_sessions.insert(peer.session_id);
            } else {
                self.bot_sessions.remove(&peer.session_id);
            }
            if let Some(audio) = &self.audio {
                audio.set_sender_gain(peer.session_id, f32::from(pref.volume_pct) / 100.0);
                audio.set_sender_muted(peer.session_id, pref.muted);
                audio.set_sender_normalization(peer.session_id, !peer.is_bot);
            }
            self.video_hub.audio.set_level(
                peer.session_id,
                pref.screen_share_volume_pct,
                pref.screen_share_muted,
            );
        }
    }

    async fn build_snapshot(&self) -> ClientSnapshot {
        let settings = self.engine.settings().clone();
        let (session_id, server_name, max_upload_bytes, channels, raw_peers, active_screen_shares) =
            match &self.session {
                Some(sess) => (
                    Some(sess.session_id()),
                    Some(sess.server_name().to_string()),
                    Some(sess.max_upload_bytes()),
                    sess.channels().await,
                    sess.peers().await,
                    sess.screen_shares().await,
                ),
                None => (None, None, None, Vec::new(), Vec::new(), Vec::new()),
            };
        let watch_parties = match &self.session {
            Some(sess) => sess.watch_parties().await,
            None => Vec::new(),
        };

        let speaking_set: HashSet<SessionId> = self.speaking_senders.iter().copied().collect();
        let peers = raw_peers
            .into_iter()
            .map(|p| {
                to_peer_view(
                    p,
                    session_id,
                    &speaking_set,
                    self.local_speaking,
                    &self.peer_overrides,
                )
            })
            .collect();

        let connection = match (&self.session, &self.connected_endpoint) {
            (Some(_), Some(ep)) => ConnectionState::Connected {
                server: ep.clone(),
                rtt_ms: self.rtt_ms.unwrap_or(0),
            },
            _ => match self.engine.connection() {
                ConnectionState::Connecting { server } => ConnectionState::Connecting {
                    server: server.clone(),
                },
                _ => ConnectionState::Disconnected,
            },
        };

        let denoiser_status = match &self.audio {
            Some(audio) => audio.denoiser_status(),
            None => self.engine.denoiser_status(),
        };

        let local_screen_sharing = self.local_share.as_ref().map(|local| {
            active_screen_shares
                .iter()
                .find(|s| s.session_id == local.info.session_id)
                .cloned()
                .unwrap_or_else(|| local.info.clone())
        });

        ClientSnapshot {
            server_fingerprint: self.session.as_ref().map(|s| s.server_cert_fingerprint()),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            identity_fingerprint: self.engine.identity_fingerprint(),
            account: self.session.as_ref().map(|s| s.account()),
            capabilities: self
                .session
                .as_ref()
                .map(|s| s.capabilities().clone())
                .unwrap_or_default(),
            connection,
            session_id,
            server_name,
            max_upload_bytes,
            current_channel_id: self.current_channel_id,
            channels,
            peers,
            self_muted: self.self_muted,
            self_deafened: self.self_deafened,
            denoiser_status,
            models: self.models.clone(),
            loopback_active: self.loopback_active,
            loopback_playback: self.loopback_playback,
            model_auto_install: self.model_auto_install.clone(),
            hotkey_status: self.hotkey.status(),
            settings,
            devices: self.devices.clone(),
            audio_error: self.audio_error.clone(),
            active_screen_shares,
            local_screen_sharing,
            watching_session_ids: self.watching.iter().copied().collect(),
            local_share_encoder: self
                .local_share
                .as_ref()
                .and_then(ActiveLocalShare::encoder_info),
            screen_share_notice: self.screen_share_notice.clone(),
            local_video_preview: self.local_video_preview,
            screen_share_error: self.screen_share_error.clone(),
            watch_parties,
            watch_party_player: self.party_player.as_ref().map(PartyPlayer::view),
            server_requires_update: self.server_requires_update,
        }
    }
}

fn peer_join_channel_cue(peer: &PeerInfo) -> SoundCue {
    if peer.is_bot {
        return SoundCue::BotJoinedChannel;
    }
    match peer.display_name.trim().to_ascii_lowercase().as_str() {
        "kalle" => SoundCue::PeerJoinedKalle,
        "linuxinvuosi2026" => SoundCue::PeerJoinedLinuxinvuosi2026,
        "tappi" => SoundCue::PeerJoinedTappi,
        "tomu" => SoundCue::PeerJoinedTomu,
        _ => SoundCue::PeerJoined,
    }
}

fn to_peer_view(
    peer: PeerInfo,
    local_session_id: Option<SessionId>,
    speaking_set: &HashSet<SessionId>,
    local_speaking: bool,
    overrides: &HashMap<SessionId, PeerPreference>,
) -> PeerView {
    let ov = overrides.get(&peer.session_id).copied().unwrap_or_default();
    let speaking = if Some(peer.session_id) == local_session_id {
        local_speaking
    } else {
        speaking_set.contains(&peer.session_id)
    };
    PeerView {
        pubkey: peer.account_id,
        session_id: peer.session_id,
        pubkey_fingerprint: format_pubkey_fingerprint(&peer.account_id),
        username: peer.username,
        nickname: peer.display_name,
        device_label: peer.device_label,
        channel_id: peer.channel_id,
        self_muted: peer.self_muted,
        self_deafened: peer.self_deafened,
        server_muted: peer.server_muted,
        is_admin: peer.is_admin,
        speaking,
        local_volume_pct: ov.volume_pct,
        local_muted: ov.muted,
        screen_share_volume_pct: ov.screen_share_volume_pct,
        screen_share_muted: ov.screen_share_muted,
        screen_sharing: peer.screen_sharing,
        is_bot: peer.is_bot,
    }
}

/// Thread-safe, GUI-independent client controller for Desktop Voice MVP and headless tests.
pub struct ClientController {
    state: Arc<RwLock<ControllerState>>,
    manual_ptt: Arc<AtomicBool>,
    connect_lock: Mutex<()>,
    /// Wakes an in-flight `connect` so it gives up (Cancel button, Disconnect, newer request).
    connect_cancel: Notify,
    events_tx: broadcast::Sender<ControllerEvent>,
    video_hub: Arc<VideoSinkHub>,
    media_players: Arc<MediaPlayerHub>,
    /// Live upload speed cap in bytes/sec (`0` = unlimited), synced with `ClientSettings`.
    upload_limit_bps: Arc<AtomicU64>,
    /// Live download speed cap in bytes/sec (`0` = unlimited), synced with `ClientSettings`.
    download_limit_bps: Arc<AtomicU64>,
    /// Lock-free sound cue router shared with `ControllerState` for instant UI feedback.
    cue_router: Arc<CueRouter>,
    signals: Arc<SessionSignals>,
    /// Address and certificate of the current server, for [`Self::share_uri`].
    server_link: Arc<std::sync::Mutex<Option<InviteUri>>>,
}

fn lock_link(
    link: &std::sync::Mutex<Option<InviteUri>>,
) -> std::sync::MutexGuard<'_, Option<InviteUri>> {
    link.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl ClientController {
    pub fn open_default() -> Result<Self, ClientError> {
        let engine = ClientEngine::open_default()?;
        let downloads_dir = UserDirs::new()
            .and_then(|u| u.download_dir().map(Path::to_path_buf))
            .unwrap_or_else(|| engine.config_dir().join("downloads"));
        Ok(Self::from_engine(engine, downloads_dir))
    }

    pub fn open_in_dir(config_dir: &Path) -> Result<Self, ClientError> {
        let engine = ClientEngine::open_in_dir(config_dir)?;
        let downloads_dir = config_dir.join("downloads");
        Ok(Self::from_engine(engine, downloads_dir))
    }

    fn from_engine(engine: ClientEngine, downloads_dir: PathBuf) -> Self {
        let settings = engine.settings().clone();
        let manual_ptt = Arc::new(AtomicBool::new(false));
        let hotkey = create_hotkey_backend(
            settings.linux_hotkey_mode,
            &settings.ptt_hotkey,
            Arc::new(AtomicBool::new(false)),
        );
        let devices = list_audio_devices();
        let models = engine.model_manager().list_models();
        let (events_tx, _) = broadcast::channel(1024);
        let video_hub = VideoSinkHub::new();
        video_hub.set_prefer_hardware_decode(settings.video_hardware_decode);
        video_hub
            .audio
            .set_output_device(settings.output_device_id.clone());
        let sound_dir = engine.config_dir().join("sounds");
        let cue_router = Arc::new(CueRouter::new(&settings, Some(sound_dir.clone())));
        if let Some(pack) = settings
            .sound_pack
            .as_deref()
            .and_then(|id| crate::sound_pack::PackFolder::new(&sound_dir).load(id))
        {
            cue_router.set_pack(pack.clips);
        }

        let signals = Arc::new(SessionSignals::default());
        let server_link = Arc::new(std::sync::Mutex::new(None));
        let state = ControllerState {
            engine,
            downloads_dir,
            session: None,
            audio: None,
            hotkey,
            manual_ptt: Arc::clone(&manual_ptt),
            active_channel_atomic: Arc::new(AtomicU16::new(0)),
            peer_overrides: HashMap::new(),
            peer_channels: HashMap::new(),
            bot_sessions: HashSet::new(),
            self_muted: false,
            self_deafened: false,
            current_channel_id: None,
            connected_endpoint: None,
            rtt_ms: None,
            audio_error: None,
            devices,
            models,
            loopback_active: false,
            loopback_playback: true,
            loopback_task: None,
            bundled_models_dir: None,
            model_auto_install_enabled: false,
            model_auto_install: ModelAutoInstallState::Idle,
            local_speaking: false,
            speaking_senders: Vec::new(),
            last_telemetry: Arc::new(std::sync::Mutex::new(VoiceTelemetry::default())),
            reconnect_target: None,
            reconnect_task: None,
            server_requires_update: false,
            local_share: None,
            watching: BTreeSet::new(),
            local_video_preview: false,
            screen_share_error: None,
            screen_share_notice: None,
            video_hub: Arc::clone(&video_hub),
            party_player: None,
            known_watch_party_channels: BTreeSet::new(),
            shared_files: None,
            bot_panels: None,
            cue_router: Arc::clone(&cue_router),
            signals: Arc::clone(&signals),
            server_link: Arc::clone(&server_link),
            chat_cues: chat_cues::ChatCues::default(),
            tasks: Vec::new(),
        };

        let upload_limit_bps = Arc::new(AtomicU64::new(
            u64::from(settings.upload_speed_limit_kib_s) * 1024,
        ));
        let download_limit_bps = Arc::new(AtomicU64::new(
            u64::from(settings.download_speed_limit_kib_s) * 1024,
        ));
        Self {
            state: Arc::new(RwLock::new(state)),
            manual_ptt,
            connect_lock: Mutex::new(()),
            connect_cancel: Notify::new(),
            events_tx,
            video_hub,
            media_players: Arc::new(MediaPlayerHub::new()),
            upload_limit_bps,
            download_limit_bps,
            cue_router,
            signals,
            server_link,
        }
    }

    /// Play a UI or notification sound cue immediately without blocking the caller.
    ///
    /// Safe to invoke directly from the desktop UI thread; respects `ClientSettings::sound_cues`.
    pub fn play_cue_now(&self, cue: SoundCue) {
        self.cue_router.play(cue);
    }

    /// Play a sound cue synchronously until finished (used on app shutdown for `SoundCue::AppClose`).
    pub fn play_cue_blocking(&self, cue: SoundCue) {
        self.cue_router.play_blocking(cue);
    }

    #[must_use]
    pub fn subscribe_events(&self) -> broadcast::Receiver<ControllerEvent> {
        self.events_tx.subscribe()
    }

    pub async fn snapshot(&self) -> ClientSnapshot {
        self.state.read().await.build_snapshot().await
    }

    pub async fn settings(&self) -> ClientSettings {
        self.state.read().await.engine.settings().clone()
    }

    /// The audio devices found by the last [`Self::refresh_devices`] (or at startup).
    pub async fn devices(&self) -> AudioDeviceInventory {
        self.state.read().await.devices.clone()
    }

    pub async fn refresh_devices(&self) -> AudioDeviceInventory {
        // Device enumeration talks to the OS audio stack and can take a while.
        let devices = tokio::task::spawn_blocking(list_audio_devices)
            .await
            .unwrap_or_default();
        let mut guard = self.state.write().await;
        guard.devices = devices.clone();
        let snap = guard.build_snapshot().await;
        drop(guard);
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
        devices
    }
}
