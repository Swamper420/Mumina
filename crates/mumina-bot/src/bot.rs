//! The `Bot` handle: connect, events, chat, voice and watch parties.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;

use mumina_client_core::{
    AccountEvent, AccountId, AccountRequest, AuthCredential, AuthErrorCode, BotPanels,
    BotPanelsStatus, ChatHistoryPageRaw, ClientError, ClientSession, ClientSettings, ConnectParams,
    IncomingPanelRequest, Role, SessionEvent, WatchPartyView, guess_mime_from_filename,
};
use mumina_crypto::{IdentityKeypair, format_cert_fingerprint};
use mumina_net::TofuProbePolicy;
use mumina_protocol::{
    AttachmentMetaDto, BotPanel, BotPanelResponse, ChannelId, ChannelInfo, ChatMessageDto,
    PeerInfo, SessionId, WatchPartyAction, WatchPartyState, is_watch_party_mime, suggest_username,
};
use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinHandle;
use tracing::{info, warn};

use crate::audio_file;
use crate::config::{BotAudioMode, BotConfig, KnownServers, ServerTarget};
use crate::voice::{ListenerMsg, VoiceListener, VoiceSpeaker};
use crate::{BOT_SAMPLE_RATE_HZ, BotError};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a watch-party start waits for the server to confirm it.
const PARTY_CONFIRM_TIMEOUT: Duration = Duration::from_secs(5);

/// One decoded voice packet from one speaker (48 kHz mono `f32`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceChunk {
    pub session_id: SessionId,
    pub channel_id: ChannelId,
    pub seq: u32,
    pub samples: Vec<f32>,
}

/// Everything a bot can react to.
#[derive(Debug, Clone, PartialEq)]
pub enum BotEvent {
    /// A new chat message in any channel (including the bot's own).
    Chat(ChatMessageDto),
    ChatEdited(ChatMessageDto),
    ChatDeleted {
        channel_id: ChannelId,
        message_id: i64,
    },
    PeerJoined(PeerInfo),
    /// A peer changed (channel, mute, ...). Also fires for the bot itself after joining.
    PeerUpdated(PeerInfo),
    PeerLeft {
        session_id: SessionId,
    },
    ChannelsChanged,
    /// Decoded speech (only when `BotConfig::receive_voice`).
    Voice(VoiceChunk),
    /// A speaker finished a talkspurt.
    VoiceEnded {
        session_id: SessionId,
    },
    WatchPartyUpdated(WatchPartyState),
    WatchPartyEnded {
        channel_id: ChannelId,
    },
    /// A streaming audio track started with [`Bot::start_track`] finished playing naturally.
    TrackFinished {
        track_id: u64,
    },
    /// A streaming audio track started with [`Bot::start_track`] failed to open or decode.
    TrackError {
        track_id: u64,
        message: String,
    },
    /// Someone sent a request to the bot's published panel (see [`Bot::publish_panel`]); answer
    /// it with [`Bot::respond_panel`].
    PanelRequest(IncomingPanelRequest),
    /// The server refused something the bot asked for.
    Error(String),
    /// The connection is gone; no further events follow.
    Disconnected {
        reason: String,
    },
}

/// A connected bot. All methods take `&self`; share it with `Arc<Bot>`.
pub struct Bot {
    session: Arc<ClientSession>,
    identity_fingerprint: String,
    nickname: String,
    audio_mode: BotAudioMode,
    channel: Arc<AtomicU16>,
    speaker: VoiceSpeaker,
    events: Mutex<mpsc::Receiver<BotEvent>>,
    /// Lets the panel stream add `PanelRequest` events without keeping the queue open.
    events_tx: mpsc::WeakSender<BotEvent>,
    /// The bot panel stream, opened by the first publish.
    panels: Mutex<Option<Arc<BotPanels>>>,
    panel_task: std::sync::Mutex<Option<JoinHandle<()>>>,
    tasks: Vec<JoinHandle<()>>,
}

impl Bot {
    /// Load (or create) the bot identity, verify the server certificate (pinned, invite link or
    /// TOFU) and sign in. A bot the server does not know yet redeems its invite.
    pub async fn connect(config: BotConfig) -> Result<Self, BotError> {
        let identity_path = config.identity_path();
        let known_path = config.known_servers_path();
        let (identity, mut known) = tokio::task::spawn_blocking(move || {
            if let Some(parent) = identity_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let identity = IdentityKeypair::load_or_create(&identity_path)?;
            let known = KnownServers::load(&known_path)?;
            Ok::<_, BotError>((identity, known))
        })
        .await
        .map_err(|e| BotError::Task(e.to_string()))??;

        let (target, token) = config.resolve()?;
        let explicit = config
            .fingerprint
            .as_deref()
            .map(mumina_crypto::parse_cert_fingerprint)
            .transpose()?;
        let pinned = explicit
            .or(target.fingerprint)
            .or_else(|| known.get(&target.key()));

        let addrs: Vec<SocketAddr> = tokio::net::lookup_host((target.host.as_str(), target.port))
            .await
            .map_err(|e| BotError::Config(format!("cannot resolve {}: {e}", target.host)))?
            .collect();
        if addrs.is_empty() {
            return Err(BotError::Config(format!("{} has no address", target.host)));
        }

        let mut settings = ClientSettings::default();
        settings.nickname.clone_from(&config.nickname);
        let invite = token.map(|token| AuthCredential::RedeemInvite {
            token,
            username: suggest_username(&config.nickname),
            display_name: config.nickname.clone(),
            device_label: settings.device_label.clone(),
        });
        let sign_in = SignIn {
            identity: &identity,
            settings: &settings,
            target: &target,
            invite,
            trust_on_first_use: config.trust_on_first_use,
        };

        let mut last_err: Option<BotError> = None;
        for addr in addrs {
            match sign_in.connect(addr, pinned).await {
                Ok((session, fingerprint)) => {
                    if pinned.is_none() || known.get(&target.key()) != Some(fingerprint) {
                        known.insert(target.key(), fingerprint);
                        let path = config.known_servers_path();
                        let saved = tokio::task::spawn_blocking(move || known.save(&path)).await;
                        if !matches!(saved, Ok(Ok(()))) {
                            warn!("could not save the server pin to known_servers.txt");
                        }
                    }
                    let bot = Self::start(session, &identity, &config)?;
                    bot.check_account().await;
                    return Ok(bot);
                }
                // `Config` covers timeouts too: the next address may still work.
                Err(err) if err.is_fatal() && !matches!(err, BotError::Config(_)) => {
                    return Err(err);
                }
                Err(err) => last_err = Some(err),
            }
        }
        Err(last_err.unwrap_or_else(|| BotError::Config("connection failed".into())))
    }

    fn start(
        session: ClientSession,
        identity: &IdentityKeypair,
        config: &BotConfig,
    ) -> Result<Self, BotError> {
        let session = Arc::new(session);
        let channel = Arc::new(AtomicU16::new(0));
        let (events_tx, events_rx) = mpsc::channel::<BotEvent>(1024);
        let speaker = VoiceSpeaker::spawn(
            Arc::clone(&session),
            Arc::clone(&channel),
            config.audio_mode,
            config.voice_bitrate_kbps,
            events_tx.clone(),
        )?;
        let listener = if config.receive_voice {
            Some(Arc::new(VoiceListener::spawn(events_tx.clone())?))
        } else {
            None
        };

        let events_weak = events_tx.downgrade();
        let mut tasks = Vec::new();
        tasks.push(tokio::spawn(pump_session_events(
            Arc::clone(&session),
            Arc::clone(&channel),
            listener.clone(),
            events_tx,
        )));
        let voice_session = Arc::clone(&session);
        tasks.push(tokio::spawn(async move {
            while let Some(dgram) = voice_session.recv_voice_datagram().await {
                if let Some(listener) = &listener {
                    listener.push(ListenerMsg::Packet(dgram));
                }
            }
        }));
        // Keep the control stream alive and RTT (used for party sync) fresh.
        let ping_session = Arc::clone(&session);
        tasks.push(tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            let mut nonce = 1u64;
            loop {
                interval.tick().await;
                if ping_session.ping(nonce).await.is_err() {
                    break;
                }
                nonce = nonce.wrapping_add(1);
            }
        }));

        info!(
            session_id = session.session_id(),
            server = session.server_name(),
            "bot connected"
        );
        Ok(Self {
            session,
            identity_fingerprint: identity.fingerprint(),
            nickname: config.nickname.clone(),
            audio_mode: config.audio_mode,
            channel,
            speaker,
            events: Mutex::new(events_rx),
            events_tx: events_weak,
            panels: Mutex::new(None),
            panel_task: std::sync::Mutex::new(None),
            tasks,
        })
    }

    /// Bring the account in line with the configuration.
    async fn check_account(&self) {
        let account = self.session.account();
        if account.role != Role::Bot {
            warn!("this is not a bot account, so people see no BOT badge; use a bot invite");
        }
        let display_name = self.nickname.trim();
        if account.display_name != display_name {
            let request = AccountRequest::SetDisplayName {
                display_name: display_name.to_string(),
            };
            if let Err(err) = self.session.account_request(request).await {
                warn!(error = %err, "could not change the bot's name");
            }
        }
    }

    // ---- identity & roster ------------------------------------------------------------------

    #[must_use]
    pub fn session_id(&self) -> SessionId {
        self.session.session_id()
    }

    #[must_use]
    pub fn nickname(&self) -> &str {
        &self.nickname
    }

    /// The bot's account (compare with `ChatMessageDto::sender_pubkey`).
    #[must_use]
    pub fn account_id(&self) -> AccountId {
        self.session.account_id()
    }

    /// Short fingerprint of the bot's Ed25519 identity, the key of this device.
    #[must_use]
    pub fn identity_fingerprint(&self) -> &str {
        &self.identity_fingerprint
    }

    #[must_use]
    pub fn server_name(&self) -> &str {
        self.session.server_name()
    }

    /// The underlying session, for anything this API does not cover.
    #[must_use]
    pub fn session(&self) -> &Arc<ClientSession> {
        &self.session
    }

    pub async fn channels(&self) -> Vec<ChannelInfo> {
        self.session.channels().await
    }

    pub async fn peers(&self) -> Vec<PeerInfo> {
        self.session.peers().await
    }

    pub async fn current_channel(&self) -> Option<ChannelId> {
        self.session.current_channel().await
    }

    /// Wait for the next event (`None` once the bot is disconnected and drained).
    pub async fn next_event(&self) -> Option<BotEvent> {
        self.events.lock().await.recv().await
    }

    // ---- channels ---------------------------------------------------------------------------

    /// Join a voice channel (`None` leaves voice) and wait until the server confirms it.
    pub async fn join_channel(&self, channel_id: Option<ChannelId>) -> Result<(), BotError> {
        self.session.join_channel(channel_id).await?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while self.session.current_channel().await != channel_id {
            if tokio::time::Instant::now() >= deadline {
                return Err(BotError::Config(format!(
                    "server did not move the bot to channel {channel_id:?}"
                )));
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        self.channel
            .store(channel_id.unwrap_or(0), Ordering::Release);
        Ok(())
    }

    /// Find a channel by id (`"2"`) or case-insensitive name.
    pub async fn find_channel(&self, name_or_id: &str) -> Option<ChannelInfo> {
        let wanted = name_or_id.trim();
        let channels = self.channels().await;
        if let Ok(id) = wanted.parse::<ChannelId>()
            && let Some(c) = channels.iter().find(|c| c.id == id)
        {
            return Some(c.clone());
        }
        channels
            .into_iter()
            .find(|c| c.name.eq_ignore_ascii_case(wanted))
    }

    async fn require_channel(&self) -> Result<ChannelId, BotError> {
        self.current_channel().await.ok_or(BotError::NotInChannel)
    }

    // ---- chat -------------------------------------------------------------------------------

    /// Send a message to the bot's current channel.
    pub async fn send_message(&self, body: impl Into<String>) -> Result<(), BotError> {
        let channel_id = self.require_channel().await?;
        self.send_message_to(channel_id, body).await
    }

    pub async fn send_message_to(
        &self,
        channel_id: ChannelId,
        body: impl Into<String>,
    ) -> Result<(), BotError> {
        self.send_message_with_attachment(channel_id, body, None)
            .await
    }

    /// Send a chat message to `channel_id`, optionally attaching an already-uploaded `media_id`.
    pub async fn send_message_with_attachment(
        &self,
        channel_id: ChannelId,
        body: impl Into<String>,
        attachment_id: Option<String>,
    ) -> Result<(), BotError> {
        self.session
            .send_chat_message(channel_id, body.into(), attachment_id)
            .await?;
        Ok(())
    }

    /// Upload a file and post it to `channel_id` with an optional caption.
    pub async fn send_file(
        &self,
        channel_id: ChannelId,
        path: &Path,
        caption: impl Into<String>,
    ) -> Result<AttachmentMetaDto, BotError> {
        let meta = self
            .session
            .upload_media_file(channel_id, path, None)
            .await?;
        self.session
            .send_chat_message(channel_id, caption.into(), Some(meta.media_id.clone()))
            .await?;
        Ok(meta)
    }

    pub async fn edit_message(&self, message_id: i64, body: String) -> Result<(), BotError> {
        Ok(self.session.edit_chat_message(message_id, body).await?)
    }

    pub async fn delete_message(&self, message_id: i64) -> Result<(), BotError> {
        Ok(self.session.delete_chat_message(message_id).await?)
    }

    /// One page of history, newest first (`before_id` pages further back).
    pub async fn history(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        limit: u16,
    ) -> Result<ChatHistoryPageRaw, BotError> {
        Ok(self
            .session
            .fetch_chat_history(channel_id, before_id, limit)
            .await?)
    }

    /// Download and verify an attachment into memory.
    pub async fn download(&self, media_id: &str) -> Result<Vec<u8>, BotError> {
        Ok(self.session.download_media_bytes(media_id).await?.bytes)
    }

    // ---- voice & stereo music ---------------------------------------------------------------

    /// Configured audio transmission mode (`VoiceMono` or `MusicStereo`).
    #[must_use]
    pub const fn audio_mode(&self) -> BotAudioMode {
        self.audio_mode
    }

    /// Queue 48 kHz mono PCM to be spoken in the current voice channel, in real time, after
    /// anything already queued. Returns immediately.
    pub fn speak(&self, samples: Vec<f32>) {
        self.speaker.speak(samples);
    }

    /// Queue 48 kHz interleaved stereo PCM (`[L0, R0, L1, R1, ...]`) to be played in the current
    /// voice channel in real time. Returns immediately.
    ///
    /// When the bot was connected in [`BotAudioMode::MusicStereo`], full stereo separation is
    /// transmitted over Opus; in [`BotAudioMode::VoiceMono`], samples are downmixed to mono.
    pub fn speak_stereo(&self, interleaved_samples: Vec<f32>) {
        self.speaker.speak_stereo(interleaved_samples);
    }

    /// Decode an audio (or video) file and queue its sound. Returns the queued duration.
    /// Preserves stereo when connected in [`BotAudioMode::MusicStereo`].
    /// WAV always works; other formats need the bundled FFmpeg libraries.
    pub async fn play_audio_file(&self, path: &Path) -> Result<Duration, BotError> {
        let path = path.to_path_buf();
        match self.audio_mode {
            BotAudioMode::VoiceMono => {
                let samples =
                    tokio::task::spawn_blocking(move || audio_file::decode_audio_file(&path))
                        .await
                        .map_err(|e| BotError::Task(e.to_string()))??;
                let duration =
                    Duration::from_secs_f64(samples.len() as f64 / f64::from(BOT_SAMPLE_RATE_HZ));
                self.speak(samples);
                Ok(duration)
            }
            BotAudioMode::MusicStereo => {
                let samples = tokio::task::spawn_blocking(move || {
                    audio_file::decode_audio_file_stereo(&path)
                })
                .await
                .map_err(|e| BotError::Task(e.to_string()))??;
                let frames = samples.len() / 2;
                let duration =
                    Duration::from_secs_f64(frames as f64 / f64::from(BOT_SAMPLE_RATE_HZ));
                self.speak_stereo(samples);
                Ok(duration)
            }
        }
    }

    /// Start streaming a local audio (or video) file incrementally on the dedicated speaker thread.
    ///
    /// Replaces any currently playing track or queued speech. Emits [`BotEvent::TrackFinished`]
    /// when the file finishes naturally, or [`BotEvent::TrackError`] if opening/decoding fails.
    pub fn start_track(&self, track_id: u64, path: std::path::PathBuf) {
        self.speaker.play_track(track_id, path, 0.0);
    }

    /// Like [`Self::start_track`], applying a per-track loudness normalization offset in dB.
    pub fn start_track_with_gain(
        &self,
        track_id: u64,
        path: std::path::PathBuf,
        track_gain_db: f32,
    ) {
        self.speaker.play_track(track_id, path, track_gain_db);
    }

    /// Pause streaming/queued audio playback while keeping exact position for [`Self::resume_playback`].
    pub fn pause_playback(&self) {
        self.speaker.pause();
    }

    /// Resume paused playback smoothly.
    pub fn resume_playback(&self) {
        self.speaker.resume();
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.speaker.is_paused()
    }

    /// Seek the currently streaming track to `position_ms`.
    pub fn seek_playback(&self, position_ms: u64) {
        self.speaker.seek(position_ms);
    }

    /// Set output volume percentage (`0..=100`). Takes effect immediately with click-free ramping.
    pub fn set_volume_pct(&self, volume_pct: u8) {
        self.speaker.set_volume_pct(volume_pct);
    }

    #[must_use]
    pub fn volume_pct(&self) -> u8 {
        self.speaker.volume_pct()
    }

    /// Current playback elapsed time for the active streaming track.
    #[must_use]
    pub fn playback_position(&self) -> Duration {
        Duration::from_millis(self.speaker.playback_position_ms())
    }

    /// Identifier of the currently streaming track, if any.
    #[must_use]
    pub fn active_track_id(&self) -> Option<u64> {
        self.speaker.active_track_id()
    }

    /// Drop everything still queued / stop any streaming track and end the talkspurt.
    pub fn stop_speaking(&self) {
        self.speaker.stop();
    }

    #[must_use]
    pub fn is_speaking(&self) -> bool {
        self.speaker.is_speaking()
    }

    /// Audio still waiting to be spoken.
    #[must_use]
    pub fn queued_speech(&self) -> Duration {
        Duration::from_millis(self.speaker.queued_ms())
    }

    /// Wait until everything queued has been spoken.
    pub async fn finish_speaking(&self) {
        while self.is_speaking() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Mute/deafen flags shown to everyone (a deafened bot receives no voice).
    pub async fn set_voice_state(&self, muted: bool, deafened: bool) -> Result<(), BotError> {
        Ok(self.session.set_voice_state(muted, deafened).await?)
    }

    // ---- watch parties ----------------------------------------------------------------------

    /// The party in the bot's current channel, with its position now.
    pub async fn watch_party(&self) -> Option<WatchPartyView> {
        let channel_id = self.current_channel().await?;
        self.session
            .watch_party(channel_id)
            .await
            .map(|p| p.to_view())
    }

    /// Upload a local video/audio file, post it in the current channel and start a watch party
    /// with it: everyone in the channel plays it at the same time.
    pub async fn host_watch_party(
        &self,
        path: &Path,
        caption: impl Into<String>,
    ) -> Result<AttachmentMetaDto, BotError> {
        let channel_id = self.require_channel().await?;
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        if !is_watch_party_mime(&guess_mime_from_filename(&filename)) {
            return Err(BotError::Config(format!(
                "{filename} is not a video or audio file"
            )));
        }
        let probe_path = path.to_path_buf();
        let duration_ms = tokio::task::spawn_blocking(move || {
            std::fs::read(&probe_path)
                .ok()
                .and_then(audio_file::probe_duration_ms)
        })
        .await
        .map_err(|e| BotError::Task(e.to_string()))?;
        let meta = self.send_file(channel_id, path, caption).await?;
        self.session
            .start_watch_party(meta.media_id.clone(), duration_ms)
            .await?;
        self.await_party_confirmed(channel_id, &meta.media_id)
            .await?;
        Ok(meta)
    }

    /// Wait until the server's `WatchPartyUpdated` for `media_id` has reached this bot, so
    /// [`Self::watch_party`] reflects the party once a start call returns. Polls the session's
    /// registry instead of consuming events, which belong to the caller's `next_event` loop.
    async fn await_party_confirmed(
        &self,
        channel_id: ChannelId,
        media_id: &str,
    ) -> Result<(), BotError> {
        let deadline = tokio::time::Instant::now() + PARTY_CONFIRM_TIMEOUT;
        loop {
            if self
                .session
                .watch_party(channel_id)
                .await
                .is_some_and(|p| p.state.media.media_id == media_id)
            {
                return Ok(());
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(BotError::Task(
                    "the server did not confirm the watch party within 5 s".into(),
                ));
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Start a party with an attachment already on the server. When `probe` is set, the bot
    /// downloads it once to learn its duration (needs FFmpeg).
    pub async fn start_watch_party(&self, media_id: &str, probe: bool) -> Result<(), BotError> {
        let channel_id = self.require_channel().await?;
        let duration_ms = if probe {
            let bytes = self.download(media_id).await?;
            tokio::task::spawn_blocking(move || audio_file::probe_duration_ms(bytes))
                .await
                .map_err(|e| BotError::Task(e.to_string()))?
        } else {
            None
        };
        self.session
            .start_watch_party(media_id.to_string(), duration_ms)
            .await?;
        self.await_party_confirmed(channel_id, media_id).await
    }

    pub async fn control_watch_party(&self, action: WatchPartyAction) -> Result<(), BotError> {
        self.require_channel().await?;
        Ok(self.session.control_watch_party(action).await?)
    }

    pub async fn stop_watch_party(&self) -> Result<(), BotError> {
        self.require_channel().await?;
        Ok(self.session.stop_watch_party().await?)
    }

    // ---- panels -----------------------------------------------------------------------------

    /// Publish (or replace) the bot's panel: structured UI that clients draw (a music player
    /// ...). Requests people send to it arrive as [`BotEvent::PanelRequest`].
    pub async fn publish_panel(&self, panel: BotPanel) -> Result<(), BotError> {
        Ok(self.panel_stream().await?.publish(panel).await?)
    }

    /// Take the bot's panel down.
    pub async fn retract_panel(&self) -> Result<(), BotError> {
        let panels = self.panels.lock().await.clone();
        match panels {
            Some(panels) => Ok(panels.retract().await?),
            None => Ok(()),
        }
    }

    /// Answer a [`BotEvent::PanelRequest`].
    pub async fn respond_panel(
        &self,
        request: &IncomingPanelRequest,
        response: BotPanelResponse,
    ) -> Result<(), BotError> {
        Ok(self
            .panel_stream()
            .await?
            .respond(request.from_session_id, request.request_id, response)
            .await?)
    }

    async fn panel_stream(&self) -> Result<Arc<BotPanels>, BotError> {
        let mut guard = self.panels.lock().await;
        if let Some(panels) = guard.as_ref() {
            match panels.status() {
                BotPanelsStatus::Loading | BotPanelsStatus::Ready => return Ok(Arc::clone(panels)),

                BotPanelsStatus::Failed(_) => {}
            }
        }
        let panels = Arc::new(self.session.open_bot_panels().await?);
        let forward = Arc::clone(&panels);
        let events = self.events_tx.clone();
        let task = tokio::spawn(async move {
            while let Some(request) = forward.next_incoming().await {
                let Some(tx) = events.upgrade() else {
                    break;
                };
                if tx.send(BotEvent::PanelRequest(request)).await.is_err() {
                    break;
                }
            }
        });
        let old = self
            .panel_task
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .replace(task);
        if let Some(old) = old {
            old.abort();
        }
        *guard = Some(Arc::clone(&panels));
        Ok(panels)
    }

    // ---- lifecycle --------------------------------------------------------------------------

    /// Close the connection and stop all background work.
    pub async fn disconnect(self) {
        self.speaker.stop();
        for task in &self.tasks {
            task.abort();
        }
        self.session.close();
    }
}

impl Drop for Bot {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
        if let Some(task) = self
            .panel_task
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            task.abort();
        }
    }
}

/// Everything one sign-in needs, whichever address of the server it goes to.
struct SignIn<'a> {
    identity: &'a IdentityKeypair,
    settings: &'a ClientSettings,
    target: &'a ServerTarget,
    /// Redeemed when the server does not know the bot yet.
    invite: Option<AuthCredential>,
    trust_on_first_use: bool,
}

impl SignIn<'_> {
    /// Returns the session and the certificate fingerprint of the server.
    async fn connect(
        &self,
        addr: SocketAddr,
        pinned: Option<[u8; 32]>,
    ) -> Result<(ClientSession, [u8; 32]), BotError> {
        let fingerprint = match pinned {
            Some(fingerprint) => fingerprint,
            None => self.probe(addr).await?,
        };
        let known = self
            .attempt(addr, fingerprint, AuthCredential::EnrolledDevice)
            .await;
        let session = match (known, &self.invite) {
            (Err(BotError::NoAccount), Some(invite)) => {
                info!("redeeming the bot's invite");
                self.attempt(addr, fingerprint, invite.clone()).await?
            }
            (known, _) => known?,
        };
        Ok((session, fingerprint))
    }

    /// Learn the fingerprint of an unknown server. The probe policy accepts no certificate, so
    /// nothing is sent to the server.
    async fn probe(&self, addr: SocketAddr) -> Result<[u8; 32], BotError> {
        let policy = Arc::new(TofuProbePolicy::probe());
        let result = self
            .session(addr, Arc::clone(&policy), AuthCredential::EnrolledDevice)
            .await?;
        let Some(observed) = policy.observed() else {
            return Err(result.err().map_or_else(
                || BotError::Config("server presented no certificate".into()),
                Into::into,
            ));
        };
        let shown = format_cert_fingerprint(&observed);
        if !self.trust_on_first_use {
            return Err(BotError::UnknownFingerprint { observed: shown });
        }
        info!(fingerprint = %shown, server = %self.target.key(), "trusting server certificate on first use");
        Ok(observed)
    }

    async fn attempt(
        &self,
        addr: SocketAddr,
        expected: [u8; 32],
        credential: AuthCredential,
    ) -> Result<ClientSession, BotError> {
        let policy = Arc::new(TofuProbePolicy::pinned(expected));
        let result = self.session(addr, Arc::clone(&policy), credential).await?;
        result.map_err(|err| match policy.observed() {
            Some(actual) if actual != expected => BotError::FingerprintMismatch {
                expected: format_cert_fingerprint(&expected),
                actual: format_cert_fingerprint(&actual),
            },
            _ => match err {
                ClientError::Auth {
                    code: AuthErrorCode::NotEnrolled,
                    ..
                } => BotError::NoAccount,
                err => err.into(),
            },
        })
    }

    /// The outer error is a timeout.
    async fn session(
        &self,
        addr: SocketAddr,
        tofu_policy: Arc<TofuProbePolicy>,
        credential: AuthCredential,
    ) -> Result<Result<ClientSession, ClientError>, BotError> {
        let params = ConnectParams {
            server_addr: addr,
            server_name: self.target.host.clone(),
            credential,
            tofu_policy,
        };
        let connecting = ClientSession::connect(self.identity, self.settings, params);
        tokio::time::timeout(CONNECT_TIMEOUT, connecting)
            .await
            .map_err(|_| BotError::Config(format!("timed out connecting to {addr}")))
    }
}

async fn pump_session_events(
    session: Arc<ClientSession>,
    channel: Arc<AtomicU16>,
    listener: Option<Arc<VoiceListener>>,
    events: mpsc::Sender<BotEvent>,
) {
    let own_id = session.session_id();
    while let Some(evt) = session.recv_event().await {
        let out = match evt {
            SessionEvent::PeerJoined(peer) => BotEvent::PeerJoined(peer),
            SessionEvent::PeerUpdated(peer) => {
                if peer.session_id == own_id {
                    channel.store(peer.channel_id.unwrap_or(0), Ordering::Release);
                }
                BotEvent::PeerUpdated(peer)
            }
            SessionEvent::PeerLeft { session_id } => {
                if let Some(listener) = &listener {
                    listener.push(ListenerMsg::Forget(session_id));
                }
                BotEvent::PeerLeft { session_id }
            }
            SessionEvent::ChannelCreated(_)
            | SessionEvent::ChannelUpdated(_)
            | SessionEvent::ChannelDeleted { .. }
            | SessionEvent::ChannelsReordered(_) => BotEvent::ChannelsChanged,
            SessionEvent::ControlError { message } | SessionEvent::ChatError { message } => {
                BotEvent::Error(message)
            }
            SessionEvent::ChatMessage(msg) => BotEvent::Chat(msg),
            SessionEvent::ChatMessageUpdated(msg) => BotEvent::ChatEdited(msg),
            SessionEvent::ChatMessageDeleted {
                channel_id,
                message_id,
                ..
            } => BotEvent::ChatDeleted {
                channel_id,
                message_id,
            },
            SessionEvent::WatchPartyUpdated(state) => BotEvent::WatchPartyUpdated(state),
            SessionEvent::WatchPartyEnded { channel_id } => {
                BotEvent::WatchPartyEnded { channel_id }
            }
            SessionEvent::Disconnected { reason } => {
                channel.store(0, Ordering::Release);
                let _ = events.send(BotEvent::Disconnected { reason }).await;
                return;
            }
            SessionEvent::Account(AccountEvent::Error { message }) => BotEvent::Error(message),
            // Bots do not present screen shares, manage accounts or care about RTT pongs.
            SessionEvent::Social(_)
            | SessionEvent::PinChanged { .. }
            | SessionEvent::AvatarChanged { .. }
            | SessionEvent::Pong { .. }
            | SessionEvent::ScreenShareStarted(_)
            | SessionEvent::ScreenShareUpdated(_)
            | SessionEvent::ScreenShareStopped { .. }
            | SessionEvent::RequestVideoKeyframe
            | SessionEvent::VideoUplinkReport { .. }
            | SessionEvent::Kicked { .. }
            | SessionEvent::Account(_) => continue,
        };
        if events.send(out).await.is_err() {
            return;
        }
    }
    let _ = events
        .send(BotEvent::Disconnected {
            reason: "session closed".into(),
        })
        .await;
}
