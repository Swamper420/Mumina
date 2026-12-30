//! Controller snapshot assembly, lock-free voice RX routing, and diagnostic bundle export.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};

use mumina_audio::{JitterPacket, SoundCue, VoicePacketSink};
use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::{ChannelId, PeerInfo, SessionId};

use super::screen_share::ActiveLocalShare;
use super::watch_party::PartyPlayer;
use super::{ClientController, ClientSnapshot, ControllerState, PeerView};
use crate::diagnostics::{
    DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms, read_log_tail, write_diagnostic_bundle,
};
use crate::session::ClientSession;
use crate::settings::PeerPreference;
use crate::{ClientError, ConnectionState};

/// Lock-free incoming voice datagram route shared between `ControllerState` and `voice_rx_task`.
/// Updated only when an `AudioEngine` starts, switches channels, or stops—never touched by chat,
/// pings, settings, or snapshots.
pub(super) struct VoiceRxRoute {
    channel_id: AtomicU16,
    session_ptr: AtomicUsize,
    sink: std::sync::RwLock<Option<VoicePacketSink>>,
}

impl VoiceRxRoute {
    pub(super) fn new() -> Self {
        Self {
            channel_id: AtomicU16::new(0),
            session_ptr: AtomicUsize::new(0),
            sink: std::sync::RwLock::new(None),
        }
    }

    pub(super) fn bind(
        &self,
        session: &Arc<ClientSession>,
        channel_id: Option<ChannelId>,
        sink: Option<VoicePacketSink>,
    ) {
        self.channel_id
            .store(channel_id.unwrap_or(0), Ordering::Release);
        self.session_ptr
            .store(Arc::as_ptr(session) as usize, Ordering::Release);
        *self
            .sink
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = sink;
    }

    pub(super) fn clear(&self) {
        self.channel_id.store(0, Ordering::Release);
        self.session_ptr.store(0, Ordering::Release);
        *self
            .sink
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    pub(super) fn dispatch(
        &self,
        session_ptr: usize,
        received: crate::session::ReceivedVoiceDatagram,
    ) {
        let dgram = received.datagram;
        if dgram.channel_id == 0
            || self.channel_id.load(Ordering::Acquire) != dgram.channel_id
            || self.session_ptr.load(Ordering::Acquire) != session_ptr
        {
            return;
        }
        let guard = self
            .sink
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(sink) = guard.as_ref() {
            sink.push_remote_packet_at(
                dgram.sender_id,
                JitterPacket {
                    generation: dgram.generation,
                    seq: dgram.seq,
                    timestamp: dgram.timestamp,
                    flags: dgram.flags,
                    payload: dgram.opus_payload,
                },
                received.arrived_at,
            );
        }
    }
}

impl ControllerState {
    pub(super) async fn build_snapshot(&self) -> ClientSnapshot {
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

        let speaking_set: HashSet<SessionId> =
            self.voice.speaking_senders.iter().copied().collect();
        let peers = raw_peers
            .into_iter()
            .map(|p| {
                to_peer_view(
                    p,
                    session_id,
                    &speaking_set,
                    self.voice.local_speaking,
                    &self.social.peer_overrides,
                )
            })
            .collect();

        let device_messages = self.device_messages();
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

        let denoiser_status = match &self.voice.audio {
            Some(audio) => audio.denoiser_status(),
            None => self.engine.denoiser_status(),
        };

        let local_screen_sharing = self.screen.local_share.as_ref().map(|local| {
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
                .map(|s| s.capabilities())
                .unwrap_or_default(),
            connection,
            session_id,
            server_name,
            max_upload_bytes,
            current_channel_id: self.voice.current_channel_id,
            channels,
            peers,
            self_muted: self.voice.self_muted,
            self_deafened: self.voice.self_deafened,
            bots_muted: self.voice.bots_muted,
            shortcut_status: self.voice.shortcuts.status(),
            denoiser_status,
            models: self.model.models.clone(),
            loopback_active: self.voice.loopback_active,
            loopback_playback: self.voice.loopback_playback,
            model_auto_install: self.model.model_auto_install.clone(),
            hotkey_status: self.voice.hotkey.status(),
            settings,
            devices: self.voice.devices.clone(),
            audio_error: self.voice.audio_error.clone().or(device_messages.error),
            audio_notice: device_messages.notice,
            active_screen_shares,
            local_screen_sharing,
            watching_session_ids: self.screen.watching.iter().copied().collect(),
            local_share_encoder: self
                .screen
                .local_share
                .as_ref()
                .map(ActiveLocalShare::encoder_info),
            local_share_status: self
                .screen
                .local_share
                .as_ref()
                .map(ActiveLocalShare::status),
            screen_share_notice: self.screen.screen_share_notice.clone(),
            local_video_preview: self.screen.local_video_preview,
            screen_share_error: self.screen.screen_share_error.clone(),
            watch_parties,
            watch_party_player: self.social.party_player.as_ref().map(PartyPlayer::view),
            server_requires_update: self.server_requires_update,
        }
    }
}

impl ClientController {
    /// Export a redacted JSON diagnostic bundle into the client log directory.
    pub async fn export_diagnostic_bundle(&self) -> Result<DiagnosticBundleInfo, ClientError> {
        let (snapshot, telemetry, log_dir) = {
            let guard = self.state.read().await;
            let snapshot = guard.build_snapshot().await;
            let telemetry = guard
                .voice
                .last_telemetry
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();
            let log_dir = guard.engine.log_dir();
            (snapshot, telemetry, log_dir)
        };

        tokio::task::spawn_blocking(move || {
            let recent_logs = read_log_tail(&log_dir.join("mumina.log"), 200);
            let bundle = DiagnosticBundle {
                app_version: snapshot.app_version,
                os: std::env::consts::OS.to_string(),
                arch: std::env::consts::ARCH.to_string(),
                created_at_unix_ms: now_unix_ms(),
                identity_fingerprint: snapshot.identity_fingerprint,
                connection: snapshot.connection,
                server_name: snapshot.server_name,
                current_channel_id: snapshot.current_channel_id,
                denoiser_status: snapshot.denoiser_status,
                hotkey_status: snapshot.hotkey_status,
                devices: snapshot.devices,
                models: snapshot.models,
                settings: snapshot.settings,
                telemetry,
                recent_logs,
            };
            write_diagnostic_bundle(&log_dir, &bundle)
        })
        .await
        .map_err(|e| ClientError::InvalidInput(format!("diagnostics task panicked: {e}")))?
    }
}

pub(super) fn peer_join_channel_cue(peer: &PeerInfo) -> SoundCue {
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
        is_superuser: peer.is_superuser,
        speaking,
        local_volume_pct: ov.volume_pct,
        local_muted: ov.muted,
        screen_share_volume_pct: ov.screen_share_volume_pct,
        screen_share_muted: ov.screen_share_muted,
        screen_sharing: peer.screen_sharing,
        is_bot: peer.is_bot,
    }
}
