//! Per-session `ControlMessage` dispatch.

use mumina_protocol::{ControlMessage, SessionId};
use tokio::sync::mpsc;
use tracing::{debug, warn};

use crate::games::Games;
use crate::state::{JoinChannelUpdate, ScreenShareRequest};

use super::broadcast_control;
use super::video::spawn_watcher_stream;

/// Tell everyone that a peer changed channels.
pub(super) async fn announce_move(update: JoinChannelUpdate, games: &Games) {
    let targets = &update.control_targets;
    if let Some((session_id, channel_id)) = update.stopped_share {
        let stopped = ControlMessage::ScreenShareStopped {
            session_id,
            channel_id,
        };
        broadcast_control(targets, stopped).await;
    }
    let (session_id, channel_id) = (update.peer.session_id, update.peer.channel_id);
    broadcast_control(targets, ControlMessage::PeerUpdated(update.peer)).await;
    games.moved(session_id, channel_id).await;
}

/// End the screen share of `session_id` and tell everyone. `false` when there is none.
pub(super) async fn stop_screen_share(session_id: SessionId, shared: &super::Shared) -> bool {
    let stopped = shared.state.write().await.stop_screen_share(session_id);
    let Some((channel_id, peer, targets)) = stopped else {
        return false;
    };
    if let Some(peer) = peer {
        broadcast_control(&targets, ControlMessage::PeerUpdated(peer)).await;
    }
    let stopped = ControlMessage::ScreenShareStopped {
        session_id,
        channel_id,
    };
    broadcast_control(&targets, stopped).await;
    true
}

pub(super) async fn handle_control_message(
    msg: ControlMessage,
    session_id: SessionId,
    shared: &super::Shared,
    control_tx: &mpsc::Sender<ControlMessage>,
) -> bool {
    let super::Shared {
        state,
        store,
        games,
        accounts,
        parties,
        ..
    } = shared;
    match msg {
        ControlMessage::JoinChannel { channel_id } => {
            let update = parties
                .membership(state, |s| s.join_channel(session_id, channel_id))
                .await;
            if let Some(update) = update {
                announce_move(update, games).await;
            }
        }
        ControlMessage::CreateChannel { name, description } => {
            let allowed = state.read().await.can_manage_channels(session_id);
            if !allowed {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Only server admins can create channels".to_string(),
                    })
                    .await;
                return true;
            }
            match store.create_channel(name, description).await {
                Ok(channel) => {
                    let targets = state.write().await.add_channel(channel.clone());
                    broadcast_control(&targets, ControlMessage::ChannelCreated(channel)).await;
                }
                Err(err) => {
                    let _ = control_tx
                        .send(ControlMessage::ControlError {
                            message: err.to_string(),
                        })
                        .await;
                }
            }
        }
        ControlMessage::UpdateChannel {
            channel_id,
            name,
            description,
        } => {
            let allowed = state.read().await.can_manage_channels(session_id);
            if !allowed {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Only server admins can edit channels".to_string(),
                    })
                    .await;
                return true;
            }
            match store.update_channel(channel_id, name, description).await {
                Ok(channel) => {
                    let targets = state.write().await.update_channel(channel.clone());
                    broadcast_control(&targets, ControlMessage::ChannelUpdated(channel)).await;
                }
                Err(err) => {
                    let _ = control_tx
                        .send(ControlMessage::ControlError {
                            message: err.to_string(),
                        })
                        .await;
                }
            }
        }
        ControlMessage::ReorderChannels { channel_ids } => {
            let allowed = state.read().await.can_manage_channels(session_id);
            if !allowed {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Only server admins can reorder channels".to_string(),
                    })
                    .await;
                return true;
            }
            match store.reorder_channels(channel_ids).await {
                Ok(channels) => {
                    let targets = state.write().await.reorder_channels(channels.clone());
                    broadcast_control(&targets, ControlMessage::ChannelsReordered { channels })
                        .await;
                }
                Err(err) => {
                    let _ = control_tx
                        .send(ControlMessage::ControlError {
                            message: err.to_string(),
                        })
                        .await;
                }
            }
        }
        ControlMessage::ServerMutePeer { .. }
        | ControlMessage::MovePeer { .. }
        | ControlMessage::KickPeer { .. }
        | ControlMessage::StopPeerScreenShare { .. } => {
            if let Err(message) =
                super::moderation::handle(msg, session_id, shared, control_tx).await
            {
                let _ = control_tx
                    .send(ControlMessage::ControlError { message })
                    .await;
            }
        }
        ControlMessage::DeleteChannel { channel_id } => {
            let allowed = state.read().await.can_manage_channels(session_id);
            if !allowed {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Only server admins can delete channels".to_string(),
                    })
                    .await;
                return true;
            }
            match store.delete_channel(channel_id).await {
                Ok(deleted_id) => {
                    let removed = parties
                        .membership(state, |s| s.remove_channel(deleted_id))
                        .await;
                    for (sid, cid) in removed.stopped_shares {
                        broadcast_control(
                            &removed.control_targets,
                            ControlMessage::ScreenShareStopped {
                                session_id: sid,
                                channel_id: cid,
                            },
                        )
                        .await;
                    }
                    for peer in removed.evicted {
                        games.moved(peer.session_id, peer.channel_id).await;
                        broadcast_control(
                            &removed.control_targets,
                            ControlMessage::PeerUpdated(peer),
                        )
                        .await;
                    }
                    broadcast_control(
                        &removed.control_targets,
                        ControlMessage::ChannelDeleted {
                            channel_id: deleted_id,
                        },
                    )
                    .await;
                }
                Err(err) => {
                    let _ = control_tx
                        .send(ControlMessage::ControlError {
                            message: err.to_string(),
                        })
                        .await;
                }
            }
        }
        ControlMessage::VoiceStateUpdate {
            self_muted,
            self_deafened,
        } => {
            let update = {
                let mut guard = state.write().await;
                guard.update_voice_state(session_id, self_muted, self_deafened)
            };
            if let Some((updated_peer, targets)) = update {
                broadcast_control(&targets, ControlMessage::PeerUpdated(updated_peer)).await;
            }
        }
        ControlMessage::StartScreenShare {
            generation,
            format_rev,
            width,
            height,
            fps,
            codec,
            source_name,
            encoder_name,
            bitrate_kbps,
            has_audio,
            codec_profile,
        } => {
            let res = {
                let mut guard = state.write().await;
                guard.start_screen_share(
                    session_id,
                    ScreenShareRequest {
                        generation,
                        format_rev,
                        width,
                        height,
                        fps,
                        codec,
                        source_name,
                        encoder_name,
                        bitrate_kbps,
                        has_audio,
                        codec_profile,
                    },
                )
            };
            match res {
                Ok((info, updated_peer, targets)) => {
                    broadcast_control(&targets, ControlMessage::PeerUpdated(updated_peer)).await;
                    broadcast_control(&targets, ControlMessage::ScreenShareStarted(info)).await;
                }
                Err(message) => {
                    let _ = control_tx
                        .send(ControlMessage::ControlError { message })
                        .await;
                }
            }
        }
        ControlMessage::StopScreenShare => {
            stop_screen_share(session_id, shared).await;
        }
        ControlMessage::WatchScreenShare {
            presenter_session_id,
            watch,
        } => {
            let res = {
                let mut guard = state.write().await;
                guard.set_watching_screen_share(session_id, presenter_session_id, watch)
            };
            match res {
                Ok(change) => {
                    if let Some(sub) = change.subscription {
                        spawn_watcher_stream(sub);
                    }
                    for info in change.updated_shares {
                        broadcast_control(
                            &change.control_targets,
                            ControlMessage::ScreenShareUpdated(info),
                        )
                        .await;
                    }
                }
                Err(message) => {
                    let _ = control_tx
                        .send(ControlMessage::ControlError { message })
                        .await;
                }
            }
        }
        ControlMessage::RequestScreenShareKeyframe {
            presenter_session_id,
        } => {
            let gate = state
                .read()
                .await
                .keyframe_gate_for_watcher(session_id, presenter_session_id);
            if let Some(gate) = gate {
                gate.request();
            }
        }
        ControlMessage::ResyncScreenShare {
            presenter_session_id,
        } => {
            let sub = state
                .write()
                .await
                .resync_watcher(session_id, presenter_session_id);
            if let Some(sub) = sub {
                debug!(
                    session_id,
                    presenter_session_id, "watcher video stream resynced"
                );
                spawn_watcher_stream(sub);
            }
        }
        ControlMessage::StartWatchParty { .. }
        | ControlMessage::WatchPartyControl { .. }
        | ControlMessage::WatchPartyQueue(_)
        | ControlMessage::StopWatchParty { .. } => {
            parties
                .handle(&msg, session_id, state, store, control_tx)
                .await;
        }
        ControlMessage::Account(request) => {
            accounts.handle(request, session_id, control_tx).await;
        }
        ControlMessage::Ping { nonce } => {
            if control_tx
                .send(ControlMessage::Pong { nonce })
                .await
                .is_err()
            {
                return false;
            }
        }
        ControlMessage::RequestVoiceToken => {
            if let Some(token) = state.write().await.rotate_voice_token(session_id)
                && control_tx
                    .send(ControlMessage::VoiceToken { token })
                    .await
                    .is_err()
            {
                return false;
            }
        }
        ControlMessage::VoiceQualityReport {
            loss_pct_x10,
            late_per_min,
        } => {
            let channel_and_targets = {
                let guard = state.read().await;
                guard
                    .session_channel_id(session_id)
                    .map(|cid| (cid, guard.channel_control_targets(cid)))
            };
            if let Some((channel_id, targets)) = channel_and_targets
                && let Some((max_loss_pct_x10, recommended_red_depth)) = shared
                    .voice_router
                    .record_quality_report(channel_id, session_id, loss_pct_x10, late_per_min)
            {
                broadcast_control(
                    &targets,
                    ControlMessage::ChannelVoiceAdvice {
                        max_loss_pct_x10,
                        recommended_red_depth,
                    },
                )
                .await;
            }
        }
        other => {
            warn!(
                session_id,
                ?other,
                "ignoring unexpected control message from client"
            );
        }
    }
    true
}
