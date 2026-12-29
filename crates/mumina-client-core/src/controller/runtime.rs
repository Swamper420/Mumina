//! Background session event, ping, voice RX, and video RX runtime tasks.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mumina_audio::SoundCue;
use mumina_protocol::SocialEvent;
use tokio::sync::{RwLock, broadcast};
use tokio::task::JoinHandle;
use tracing::debug;

use super::connect::run_reconnect_loop;
use super::telemetry::spawn_telemetry_ticker;
use super::{
    ClientController, ControllerEvent, ControllerState, SessionSignal, VoiceRxRoute, join_address,
    peer_join_channel_cue,
};
use crate::ConnectionState;
use crate::chat::{ChatMessageDeletedEvent, to_chat_message_view};
use crate::session::{ClientSession, SessionEvent};
use crate::video::VideoSinkHub;

impl ClientController {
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
                            guard.screen.announced_share = Some(info.generation);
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
                        if session_id == sess_ctrl.session_id() {
                            guard.on_own_share_stopped();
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
                        let mut guard = state_ctrl.write().await;
                        guard.on_control_error(&message);
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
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
        let tick_task = spawn_telemetry_ticker(state, session, events_tx, video_hub);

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
