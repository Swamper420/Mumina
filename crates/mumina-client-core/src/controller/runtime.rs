//! Diagnostic export and background session/audio/telemetry runtime tasks.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mumina_audio::{MixerTelemetry, SoundCue};
use mumina_protocol::SocialEvent;
use tokio::sync::{RwLock, broadcast};
use tokio::task::JoinHandle;
use tracing::debug;

use super::connect::run_reconnect_loop;
use super::screen_share::ActiveLocalShare;
use super::{
    ClientController, ControllerEvent, ControllerState, SessionSignal, VoiceRxRoute,
    VoiceTelemetry, join_address, peer_join_channel_cue,
};
use crate::chat::{ChatMessageDeletedEvent, to_chat_message_view};
use crate::diagnostics::{
    DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms, read_log_tail, write_diagnostic_bundle,
};
use crate::session::{ClientSession, SessionEvent};
use crate::video::{VideoSinkHub, VideoStreamTelemetry};
use crate::{ClientError, ConnectionState};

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

    pub(super) fn spawn_session_tasks(
        state: Arc<RwLock<ControllerState>>,
        events_tx: broadcast::Sender<ControllerEvent>,
        video_hub: Arc<VideoSinkHub>,
        voice_rx_route: Arc<VoiceRxRoute>,
        session: Arc<ClientSession>,
    ) -> Vec<JoinHandle<()>> {
        video_hub.set_session(Some(Arc::clone(&session)));

        // 1. Control Event Pump
        let state_ctrl = Arc::clone(&state);
        let sess_ctrl = Arc::clone(&session);
        let tx_ctrl = events_tx.clone();
        let hub_ctrl = Arc::clone(&video_hub);
        let ctrl_task = tokio::spawn(async move {
            while let Some(evt) = sess_ctrl.recv_event().await {
                match evt {
                    SessionEvent::PeerJoined(peer) => {
                        let mut guard = state_ctrl.write().await;
                        if !guard
                            .session
                            .as_ref()
                            .is_some_and(|s| Arc::ptr_eq(s, &sess_ctrl))
                        {
                            break;
                        }
                        let peer_sid = peer.session_id;
                        let peer_ch = peer.channel_id;
                        let channel_join_cue = peer_join_channel_cue(&peer);
                        guard.hydrate_peer_preferences(&[peer]);
                        let next_channel = guard.voice.current_channel_id;
                        if peer_sid != sess_ctrl.session_id() && !guard.voice.self_deafened {
                            if next_channel.is_some() && peer_ch == next_channel {
                                guard.play_cue(channel_join_cue);
                            } else {
                                guard.play_cue(SoundCue::PeerJoinedServer);
                            }
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::PeerUpdated(peer) => {
                        let mut guard = state_ctrl.write().await;
                        if !guard
                            .session
                            .as_ref()
                            .is_some_and(|s| Arc::ptr_eq(s, &sess_ctrl))
                        {
                            break;
                        }
                        let prev_peer_ch = guard
                            .social
                            .peer_channels
                            .insert(peer.session_id, peer.channel_id)
                            .flatten();
                        if peer.session_id == sess_ctrl.session_id()
                            && guard
                                .voice
                                .pending_joins
                                .settled_by(peer.channel_id, Instant::now())
                        {
                            let next = peer.channel_id;
                            Self::transition_voice(&mut guard, &sess_ctrl, next, false).await;
                        }
                        let next_channel = guard.voice.current_channel_id;
                        if peer.session_id != sess_ctrl.session_id()
                            && !guard.voice.self_deafened
                            && prev_peer_ch != peer.channel_id
                            && let Some(my_ch) = next_channel
                        {
                            if peer.channel_id == Some(my_ch) {
                                guard.play_cue(peer_join_channel_cue(&peer));
                            } else if prev_peer_ch == Some(my_ch) {
                                guard.play_cue(SoundCue::PeerLeft);
                            }
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::PeerLeft { session_id } => {
                        let mut guard = state_ctrl.write().await;
                        guard.social.peer_overrides.remove(&session_id);
                        let prev_peer_ch = guard.social.peer_channels.remove(&session_id).flatten();
                        if let Some(audio) = &guard.voice.audio {
                            audio.remove_sender(session_id);
                        }
                        if guard.screen.watching.remove(&session_id) {
                            hub_ctrl.close_sink(session_id);
                        }
                        if session_id != sess_ctrl.session_id() {
                            let was_here = prev_peer_ch.is_some()
                                && prev_peer_ch == guard.voice.current_channel_id;
                            guard.announce(if was_here {
                                SoundCue::PeerLeft
                            } else {
                                SoundCue::PeerLeftServer
                            });
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ScreenShareStarted(info) => {
                        let mut guard = state_ctrl.write().await;
                        if info.session_id == sess_ctrl.session_id() {
                            let waiting = &mut guard.screen.unannounced_shares;
                            *waiting = waiting.saturating_sub(1);
                        }
                        if !guard.voice.self_deafened
                            && guard.voice.current_channel_id == Some(info.channel_id)
                        {
                            guard.play_cue(SoundCue::ScreenShareStart);
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ScreenShareUpdated(_) => {
                        let guard = state_ctrl.read().await;
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ScreenShareStopped {
                        session_id,
                        channel_id,
                    } => {
                        let mut guard = state_ctrl.write().await;
                        if session_id != sess_ctrl.session_id()
                            && guard.voice.current_channel_id == Some(channel_id)
                        {
                            guard.announce(SoundCue::ScreenShareStop);
                        }
                        if guard.screen.watching.remove(&session_id) {
                            hub_ctrl.close_sink(session_id);
                        }
                        // Our own stop and a channel change have ended the share here already.
                        if session_id == sess_ctrl.session_id()
                            && guard.screen.unannounced_shares == 0
                            && guard.stop_local_screen_share()
                        {
                            guard.screen.screen_share_notice = None;
                            guard.screen.screen_share_error =
                                Some("An admin stopped your screen share.".to_string());
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::WatchPartyUpdated(party) => {
                        let mut guard = state_ctrl.write().await;
                        if guard
                            .social
                            .known_watch_party_channels
                            .insert(party.channel_id)
                            && !guard.voice.self_deafened
                            && guard.voice.current_channel_id == Some(party.channel_id)
                        {
                            guard.play_cue(SoundCue::WatchPartyStart);
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::WatchPartyEnded { channel_id } => {
                        let mut guard = state_ctrl.write().await;
                        if guard.social.known_watch_party_channels.remove(&channel_id)
                            && guard.voice.current_channel_id == Some(channel_id)
                        {
                            guard.announce(SoundCue::WatchPartyEnd);
                        }
                        if guard
                            .social
                            .party_player
                            .as_ref()
                            .is_some_and(|p| p.channel_id() == channel_id)
                        {
                            guard.leave_watch_party();
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::Account(event) => {
                        let _ = tx_ctrl.send(ControllerEvent::Account(event));
                    }
                    SessionEvent::CapabilitiesUpdated(_) => {
                        let snap = state_ctrl.read().await.build_snapshot().await;
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::RequestVideoKeyframe => {
                        let guard = state_ctrl.read().await;
                        if let Some(local) = &guard.screen.local_share {
                            local.request_keyframe();
                        }
                    }
                    SessionEvent::VideoUplinkReport {
                        generation,
                        queue_delay_ms,
                        delivered_bytes,
                        ..
                    } => {
                        let guard = state_ctrl.read().await;
                        if let Some(local) = &guard.screen.local_share {
                            local.on_uplink_report(generation, queue_delay_ms, delivered_bytes);
                        }
                    }
                    SessionEvent::ChannelCreated(_)
                    | SessionEvent::ChannelUpdated(_)
                    | SessionEvent::ChannelsReordered(_) => {
                        let guard = state_ctrl.read().await;
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::Kicked { reason } => {
                        {
                            let mut guard = state_ctrl.write().await;
                            guard.give_up_reconnecting();
                        }
                        let _ = tx_ctrl.send(ControllerEvent::ChatError {
                            message: format!("Kicked from server: {reason}"),
                        });
                    }
                    SessionEvent::ChannelDeleted { channel_id } => {
                        let mut guard = state_ctrl.write().await;
                        if let Some(target) = &mut guard.reconnect_target
                            && target.last_channel_id == Some(channel_id)
                        {
                            target.last_channel_id = None;
                        }
                        if guard.voice.current_channel_id == Some(channel_id) {
                            guard.voice.current_channel_id = None;
                            guard.voice.pending_joins = Default::default();
                            guard.stop_local_screen_share();
                            guard.stop_audio();
                            guard.voice.audio_error = None;
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ControlError { message } => {
                        // A refused share is never announced.
                        state_ctrl.write().await.screen.unannounced_shares = 0;
                        let _ = tx_ctrl.send(ControllerEvent::ChatError { message });
                    }
                    SessionEvent::Pong { rtt, .. } => {
                        let mut guard = state_ctrl.write().await;
                        guard.rtt_ms = Some(rtt.as_millis() as u32);
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ChatMessage(dto) => {
                        let view = {
                            let mut guard = state_ctrl.write().await;
                            let view = to_chat_message_view(dto, &sess_ctrl.account_id());
                            let router = Arc::clone(&guard.cue_router);
                            let on = |cue| router.level(cue).is_some();
                            if let Some(cue) =
                                guard.social.chat_cues.message(&view, Instant::now(), on)
                            {
                                guard.announce(cue);
                            }
                            view
                        };
                        let _ = tx_ctrl.send(ControllerEvent::ChatMessage(view));
                    }
                    SessionEvent::Social(event) => {
                        if let SocialEvent::Reactions {
                            message_id,
                            reactions,
                            ..
                        } = &event
                        {
                            let mut guard = state_ctrl.write().await;
                            let me = sess_ctrl.account_id();
                            let now = Instant::now();
                            let cue =
                                guard
                                    .social
                                    .chat_cues
                                    .reacted(*message_id, reactions, &me, now);
                            if let Some(cue) = cue {
                                guard.announce(cue);
                            }
                        }
                        let _ = tx_ctrl.send(ControllerEvent::Social(event));
                    }
                    SessionEvent::PinChanged {
                        channel_id,
                        message_id,
                        pinned,
                    } => {
                        let _ = tx_ctrl.send(ControllerEvent::PinChanged {
                            channel_id,
                            message_id,
                            pinned,
                        });
                    }
                    SessionEvent::AvatarChanged { fingerprint, rgba } => {
                        let _ = tx_ctrl.send(ControllerEvent::AvatarChanged { fingerprint, rgba });
                    }
                    SessionEvent::ChatMessageUpdated(dto) => {
                        let view = to_chat_message_view(dto, &sess_ctrl.account_id());
                        let _ = tx_ctrl.send(ControllerEvent::ChatMessageUpdated(view));
                    }
                    SessionEvent::ChatMessageDeleted {
                        channel_id,
                        message_id,
                        deleted_at_unix_ms,
                    } => {
                        let _ = tx_ctrl.send(ControllerEvent::ChatMessageDeleted(
                            ChatMessageDeletedEvent {
                                channel_id,
                                message_id,
                                deleted_at_unix_ms,
                            },
                        ));
                    }
                    SessionEvent::ChatError { message } => {
                        let _ = tx_ctrl.send(ControllerEvent::ChatError { message });
                    }
                    SessionEvent::ChannelVoiceAdvice {
                        recommended_red_depth,
                        ..
                    } => {
                        let guard = state_ctrl.read().await;
                        if let Some(audio) = &guard.voice.audio {
                            let settings = guard.engine.settings();
                            let depth = settings
                                .voice_redundancy
                                .resolve_depth(recommended_red_depth);
                            audio.set_effective_bitrate_kbps(
                                super::audio_settings::effective_voice_bitrate_kbps(
                                    settings.opus_bitrate_kbps,
                                    settings.opus_frame_duration,
                                    depth,
                                ),
                            );
                        }
                    }
                    SessionEvent::Disconnected { reason } => {
                        debug!(reason = %reason, "session control stream ended");
                        let snap = {
                            let mut guard = state_ctrl.write().await;
                            guard.stop_local_screen_share();
                            guard.reset_video_receive();
                            guard.signals.send(&SessionSignal::Ended);
                            guard.voice.manual_ptt.store(false, Ordering::Release);
                            guard.stop_audio();
                            if guard.session.take().is_some() {
                                guard.announce(SoundCue::Disconnect);
                            }
                            guard.voice.current_channel_id = None;
                            guard.forget_voice_requests();
                            guard.connected_endpoint = None;
                            guard.rtt_ms = None;
                            if let Some(target) = guard.reconnect_target.clone() {
                                let server_label = join_address(&target.host, target.port);
                                guard.engine.set_connection(ConnectionState::Connecting {
                                    server: server_label,
                                });
                                if let Some(prev) = guard.reconnect_task.take() {
                                    prev.abort();
                                }
                                let state_reconn = Arc::clone(&state_ctrl);
                                let tx_reconn = tx_ctrl.clone();
                                let hub_reconn = Arc::clone(&hub_ctrl);
                                guard.reconnect_task = Some(tokio::spawn(async move {
                                    run_reconnect_loop(state_reconn, tx_reconn, hub_reconn, target)
                                        .await;
                                }));
                            } else {
                                guard.engine.set_connection(ConnectionState::Disconnected);
                            }
                            guard.build_snapshot().await
                        };
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                        break;
                    }
                }
            }
        });

        // 2. Periodic Ping / RTT Loop (5 s)
        let sess_ping = Arc::clone(&session);
        let ping_task = tokio::spawn(async move {
            let mut nonce: u64 = 1;
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            loop {
                interval.tick().await;
                if sess_ping.ping(nonce).await.is_err() {
                    break;
                }
                nonce = nonce.wrapping_add(1);
            }
        });

        // 3. Voice Datagram RX Pump (lock-free hot path: never acquires ControllerState's RwLock)
        let sess_rx = Arc::clone(&session);
        let sess_ptr = Arc::as_ptr(&session) as usize;
        let voice_rx_task = tokio::spawn(async move {
            while let Some(received) = sess_rx.recv_voice_datagram_timed().await {
                voice_rx_route.dispatch(sess_ptr, received);
            }
        });

        // 3b. Video Track RX Pump
        let sess_vrx = Arc::clone(&session);
        let hub_rx = Arc::clone(&video_hub);
        let video_rx_task = tokio::spawn(async move {
            // Frames for presenters we are not watching are ignored by the hub (no open sink).
            while let Some(received) = sess_vrx.recv_video_frame().await {
                hub_rx.push_remote(received);
            }
        });
        let sess_arx = Arc::clone(&session);
        let hub_arx = Arc::clone(&video_hub);
        let share_audio_rx_task = tokio::spawn(async move {
            while let Some(packet) = sess_arx.recv_share_audio().await {
                hub_arx.push_remote_audio(packet);
            }
        });

        // 4. PTT Sync & Speaking/Telemetry Ticker (15 ms PTT sync, ~60 ms telemetry or instant edge)
        let state_tick = Arc::clone(&state);
        let sess_tick = Arc::clone(&session);
        let tx_tick = events_tx.clone();
        let hub_tick = Arc::clone(&video_hub);
        let tick_task = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(15));
            let mut tick_count: u32 = 0;
            let mut last_hotkey = state_tick.read().await.voice.hotkey.status();
            let mut warned_size = false;
            let mut warned_transport = false;
            let mut prev_bw_at = Instant::now();
            let mut prev_quality_at = Instant::now();
            let mut prev_late_dropped: u64 = 0;
            let mut prev_packets_lost: u64 = 0;
            let mut prev_packets_total: u64 = 0;
            let mut prev_tx_bytes: u64 = 0;
            let mut prev_rx_bytes: u64 = 0;
            let mut prev_vtx_bytes: u64 = 0;
            let mut prev_vrx_bytes: u64 = 0;
            let mut prev_vframes: u64 = 0;
            let mut cached_tx_kbps: f32 = 0.0;
            let mut cached_rx_kbps: f32 = 0.0;
            let mut cached_video_tx_kbps: f32 = 0.0;
            let mut cached_video_rx_kbps: f32 = 0.0;
            let mut cached_video_fps: f32 = 0.0;
            let mut cached_video_streams: Vec<VideoStreamTelemetry> = Vec::new();

            loop {
                interval.tick().await;
                tick_count = tick_count.wrapping_add(1);

                let net_stats = sess_tick.network_stats();
                // One notice per cause per connection. Stats retain the totals.
                if !warned_size && net_stats.oversized_voice > 0 {
                    warned_size = true;
                    let _ = tx_tick.send(ControllerEvent::VoiceWarning {
                        message: "Voice packets are too large. Lower the bitrate or frame \
                                  duration in Audio settings."
                            .into(),
                    });
                }
                if !warned_transport && net_stats.failed_voice > 0 {
                    warned_transport = true;
                    let _ = tx_tick.send(ControllerEvent::VoiceWarning {
                        message:
                            "Voice packets could not be sent. Check the connection and Live Stats."
                                .into(),
                    });
                }
                let (
                    local_speaking,
                    input_level_db,
                    input_peak_db,
                    pre_denoise_level_db,
                    denoiser_inference_ms,
                    loopback_active,
                    speaking_senders,
                    rtt_ms,
                    mixer_telemetry,
                    video_encode_ms,
                    total_vframes,
                    last_telemetry_arc,
                    mut changed,
                ) = {
                    let guard = state_tick.read().await;
                    if !guard
                        .session
                        .as_ref()
                        .is_some_and(|s| Arc::ptr_eq(s, &sess_tick))
                    {
                        break;
                    }
                    let pressed = guard.voice.hotkey.is_pressed()
                        || guard.voice.manual_ptt.load(Ordering::Acquire);
                    let effective_rtt = guard.rtt_ms.or(Some(net_stats.quic_rtt_ms));
                    let video_encode_ms =
                        guard.screen.local_share.as_ref().map_or((0.0, 0, 0), |l| {
                            (l.last_encode_ms(), l.target_kbps(), l.frames_dropped())
                        });
                    let total_vframes = guard
                        .screen
                        .local_share
                        .as_ref()
                        .map_or(0, ActiveLocalShare::frames_sent);
                    if let Some(audio) = &guard.voice.audio {
                        audio.set_ptt_pressed(pressed);
                        let ls = audio.local_speaking();
                        let lvl = audio.input_level_db();
                        let peak = audio.input_peak_db();
                        let pre_lvl = audio.pre_denoise_level_db();
                        let inf_ms = audio.denoiser_inference_ms();
                        let ss = audio.speaking_senders();
                        let mixer = audio.mixer_telemetry();
                        let edge = ls != guard.voice.local_speaking
                            || ss != guard.voice.speaking_senders
                            || guard.device_changed()
                            || guard.voice.mute_untold;
                        (
                            ls,
                            lvl,
                            peak,
                            pre_lvl,
                            inf_ms,
                            guard.voice.loopback_active,
                            ss,
                            effective_rtt,
                            mixer,
                            video_encode_ms,
                            total_vframes,
                            Arc::clone(&guard.voice.last_telemetry),
                            edge,
                        )
                    } else {
                        let edge = guard.voice.local_speaking
                            || !guard.voice.speaking_senders.is_empty()
                            || guard.voice.mute_untold;
                        (
                            false,
                            -100.0,
                            -100.0,
                            -100.0,
                            0.0,
                            guard.voice.loopback_active,
                            Vec::new(),
                            effective_rtt,
                            MixerTelemetry::default(),
                            video_encode_ms,
                            total_vframes,
                            Arc::clone(&guard.voice.last_telemetry),
                            edge,
                        )
                    }
                };

                if tick_count.is_multiple_of(60) {
                    let status = state_tick.read().await.voice.hotkey.status();
                    changed |= status != last_hotkey;
                    last_hotkey = status;
                }
                let now = Instant::now();
                let dt_secs = now.duration_since(prev_bw_at).as_secs_f32();
                if dt_secs >= 0.25 {
                    let tx_delta = net_stats.voice_tx_bytes.saturating_sub(prev_tx_bytes);
                    let rx_delta = net_stats.voice_rx_bytes.saturating_sub(prev_rx_bytes);
                    let vtx_delta = net_stats.video_tx_bytes.saturating_sub(prev_vtx_bytes);
                    let vrx_delta = net_stats.video_rx_bytes.saturating_sub(prev_vrx_bytes);
                    let vf_delta = total_vframes.saturating_sub(prev_vframes);
                    cached_tx_kbps = (tx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                    cached_rx_kbps = (rx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                    cached_video_tx_kbps = (vtx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                    cached_video_rx_kbps = (vrx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                    cached_video_streams = hub_tick.telemetry();
                    cached_video_fps = if total_vframes > 0 {
                        vf_delta as f32 / dt_secs
                    } else {
                        cached_video_streams
                            .iter()
                            .filter(|s| !s.local_preview)
                            .map(|s| s.fps)
                            .fold(0.0, f32::max)
                    };
                    prev_tx_bytes = net_stats.voice_tx_bytes;
                    prev_rx_bytes = net_stats.voice_rx_bytes;
                    prev_vtx_bytes = net_stats.video_tx_bytes;
                    prev_vrx_bytes = net_stats.video_rx_bytes;
                    prev_vframes = total_vframes;
                    prev_bw_at = now;
                }

                if changed {
                    let mut guard = state_tick.write().await;
                    if !guard
                        .session
                        .as_ref()
                        .is_some_and(|s| Arc::ptr_eq(s, &sess_tick))
                    {
                        break;
                    }
                    if !guard.voice.self_muted
                        && guard.voice.audio.as_ref().is_some_and(|a| a.listen_only())
                    {
                        guard.voice.self_muted = true;
                        guard.voice.mute_untold = true;
                    }
                    if std::mem::take(&mut guard.voice.mute_untold) {
                        let _ = sess_tick
                            .set_voice_state(guard.voice.self_muted, guard.voice.self_deafened)
                            .await;
                    }
                    guard.voice.local_speaking = local_speaking;
                    guard.voice.speaking_senders.clone_from(&speaking_senders);
                    guard.device_change_told();
                    let snap = guard.build_snapshot().await;
                    drop(guard);
                    let _ = tx_tick.send(ControllerEvent::StateChanged(Box::new(snap)));
                }

                if changed || tick_count.is_multiple_of(4) {
                    let active_talkers = u16::from(local_speaking)
                        + u16::try_from(speaking_senders.len()).unwrap_or(0);
                    let (in_voice, drops, capture_overruns, playback_depth_ms, playback_underruns) = {
                        let guard = state_tick.read().await;
                        let in_voice = guard.voice.current_channel_id.is_some();
                        let (d, co, pd, pu) =
                            guard.voice.audio.as_ref().map_or((0, 0, 0, 0), |a| {
                                (
                                    a.queue_drops(),
                                    a.capture_overruns(),
                                    a.playback_depth_ms(),
                                    a.playback_underruns(),
                                )
                            });
                        (in_voice, d, co, pd, pu)
                    };
                    if in_voice {
                        let q_dt = now.duration_since(prev_quality_at).as_secs_f32();
                        if q_dt >= 2.0 {
                            let cur_lost = mixer_telemetry
                                .plc_frames
                                .saturating_sub(mixer_telemetry.waited_frames)
                                + mixer_telemetry.fec_recovered
                                + mixer_telemetry.red_recovered
                                + mixer_telemetry.late_dropped
                                + mixer_telemetry.overflow_dropped;
                            let cur_total = mixer_telemetry
                                .packets_popped
                                .saturating_sub(mixer_telemetry.red_recovered)
                                + cur_lost;
                            let d_lost = cur_lost.saturating_sub(prev_packets_lost);
                            let d_total = cur_total.saturating_sub(prev_packets_total);
                            let d_late = mixer_telemetry
                                .late_dropped
                                .saturating_sub(prev_late_dropped);
                            let loss_x10 = if d_total > 0 {
                                ((d_lost as f32 / d_total as f32) * 1000.0)
                                    .round()
                                    .clamp(0.0, 1000.0) as u16
                            } else {
                                0
                            };
                            let late_per_min =
                                ((d_late as f32 / q_dt) * 60.0).round().clamp(0.0, 6000.0) as u16;
                            sess_tick.send_voice_quality_report(loss_x10, late_per_min);
                            prev_packets_lost = cur_lost;
                            prev_packets_total = cur_total;
                            prev_late_dropped = mixer_telemetry.late_dropped;
                            prev_quality_at = now;
                        }
                    }
                    let telemetry = VoiceTelemetry {
                        oversized_voice: net_stats.oversized_voice,
                        failed_voice: net_stats.failed_voice,
                        voice_queue_drops: net_stats.dropped_voice + u64::from(drops),
                        capture_overruns,
                        playback_depth_ms,
                        playback_underruns,
                        voice_transport_dedicated: net_stats.voice_transport_dedicated,
                        local_speaking,
                        input_level_db,
                        input_peak_db,
                        pre_denoise_level_db,
                        denoiser_inference_ms,
                        loopback_active,
                        speaking_session_ids: speaking_senders,
                        rtt_ms,
                        jitter_ms: mixer_telemetry.avg_jitter_buffer_ms,
                        jitter_target_ms: mixer_telemetry.avg_jitter_target_ms,
                        measured_jitter_ms: mixer_telemetry.measured_jitter_ms,
                        packet_loss_pct: mixer_telemetry.packet_loss_pct,
                        tx_kbps: cached_tx_kbps,
                        rx_kbps: cached_rx_kbps,
                        active_talkers,
                        red_recovered: mixer_telemetry.red_recovered,
                        fec_recovered: mixer_telemetry.fec_recovered,
                        plc_frames: mixer_telemetry.plc_frames,
                        late_dropped: mixer_telemetry.late_dropped,
                        video_tx_kbps: cached_video_tx_kbps,
                        video_rx_kbps: cached_video_rx_kbps,
                        video_encode_ms: video_encode_ms.0,
                        video_fps: cached_video_fps,
                        video_target_kbps: video_encode_ms.1,
                        video_dropped_frames: video_encode_ms.2,
                        video_streams: cached_video_streams.clone(),
                    };
                    if let Ok(mut lt) = last_telemetry_arc.lock() {
                        *lt = telemetry.clone();
                    }
                    let _ = tx_tick.send(ControllerEvent::VoiceTelemetry(telemetry));
                }
            }
        });

        vec![
            ctrl_task,
            ping_task,
            voice_rx_task,
            video_rx_task,
            share_audio_rx_task,
            tick_task,
        ]
    }
}
