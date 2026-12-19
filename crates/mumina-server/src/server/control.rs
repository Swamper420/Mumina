//! Per-session `ControlMessage` dispatch.

use std::sync::Arc;
use std::time::Duration;

use mumina_protocol::{ControlMessage, SessionId};
use tokio::sync::{RwLock, mpsc};
use tracing::{debug, warn};

use crate::coop::Coop;
use crate::draw_game::{deliver, handle_draw_game_request};
use crate::state::{ScreenShareRequest, ServerState};
use crate::store::ServerStore;
use crate::watch_party::{broadcast_parties_ended, handle_watch_party_message};

use super::broadcast_control;
use super::video::spawn_watcher_stream;

pub(super) async fn handle_control_message(
    msg: ControlMessage,
    session_id: SessionId,
    state: &Arc<RwLock<ServerState>>,
    store: &ServerStore,
    coop: &Coop,
    control_tx: &mpsc::Sender<ControlMessage>,
) -> bool {
    match msg {
        ControlMessage::JoinChannel { channel_id } => {
            let update = {
                let mut guard = state.write().await;
                guard.join_channel(session_id, channel_id)
            };
            if let Some(upd) = update {
                if let Some((sid, cid)) = upd.stopped_share {
                    broadcast_control(
                        &upd.control_targets,
                        ControlMessage::ScreenShareStopped {
                            session_id: sid,
                            channel_id: cid,
                        },
                    )
                    .await;
                }
                broadcast_control(
                    &upd.control_targets,
                    ControlMessage::PeerUpdated(upd.peer.clone()),
                )
                .await;
                broadcast_parties_ended(&upd.control_targets, &upd.ended_parties).await;
                coop.set_channel(session_id, upd.peer.channel_id).await;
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
        ControlMessage::ServerMutePeer {
            session_id: target_id,
            muted,
        } => {
            let is_admin = state
                .read()
                .await
                .sessions
                .get(&session_id)
                .is_some_and(|s| s.peer.is_admin);
            if !is_admin {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Only server admins can server-mute peers".to_string(),
                    })
                    .await;
                return true;
            }
            let updated = state.write().await.set_server_muted(target_id, muted);
            if let Some((peer, targets)) = updated {
                broadcast_control(&targets, ControlMessage::PeerUpdated(peer)).await;
            } else {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Target peer is not connected".to_string(),
                    })
                    .await;
            }
        }
        ControlMessage::MovePeer {
            session_id: target_id,
            channel_id,
        } => {
            let is_admin = state
                .read()
                .await
                .sessions
                .get(&session_id)
                .is_some_and(|s| s.peer.is_admin);
            if !is_admin {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Only server admins can move peers".to_string(),
                    })
                    .await;
                return true;
            }
            let update = state.write().await.join_channel(target_id, channel_id);
            if let Some(upd) = update {
                if let Some((sid, cid)) = upd.stopped_share {
                    broadcast_control(
                        &upd.control_targets,
                        ControlMessage::ScreenShareStopped {
                            session_id: sid,
                            channel_id: cid,
                        },
                    )
                    .await;
                }
                broadcast_control(
                    &upd.control_targets,
                    ControlMessage::PeerUpdated(upd.peer.clone()),
                )
                .await;
                broadcast_parties_ended(&upd.control_targets, &upd.ended_parties).await;
                coop.set_channel(target_id, upd.peer.channel_id).await;
            } else {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Target peer or channel not found".to_string(),
                    })
                    .await;
            }
        }
        ControlMessage::KickPeer {
            session_id: target_id,
            reason,
        } => {
            let is_admin = state
                .read()
                .await
                .sessions
                .get(&session_id)
                .is_some_and(|s| s.peer.is_admin);
            if !is_admin {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Only server admins can kick peers".to_string(),
                    })
                    .await;
                return true;
            }
            if target_id == session_id {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "You cannot kick yourself".to_string(),
                    })
                    .await;
                return true;
            }
            let target = state.read().await.kick_target(target_id);
            if let Some((target_conn, target_tx)) = target {
                let msg = reason
                    .map(|r| r.trim().to_string())
                    .filter(|r| !r.is_empty())
                    .unwrap_or_else(|| "Kicked by server administrator".to_string());
                let _ = target_tx
                    .send(ControlMessage::Kicked {
                        reason: msg.clone(),
                    })
                    .await;
                // Give the control writer a brief moment to flush the Kicked frame before closing.
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                    target_conn.close(0u32.into(), msg.as_bytes());
                });
            } else {
                let _ = control_tx
                    .send(ControlMessage::ControlError {
                        message: "Target peer is not connected".to_string(),
                    })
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
                    let removed = state.write().await.remove_channel(deleted_id);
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
                    broadcast_parties_ended(&removed.control_targets, &removed.ended_parties).await;
                    for peer in removed.evicted {
                        coop.set_channel(peer.session_id, peer.channel_id).await;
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
                    let orphaned = state.write().await.close_orphaned_draw_games();
                    deliver(orphaned).await;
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
        ControlMessage::SetNickname { nickname } => {
            let update = {
                let mut guard = state.write().await;
                guard.rename(session_id, nickname).map(|p| {
                    let games = guard.rename_player(session_id, &p.nickname);
                    let parties = guard.rename_presenter(session_id, &p.nickname);
                    (p, guard.all_control_txs(), games, parties)
                })
            };
            if let Some((peer, targets, games, parties)) = update {
                if let Err(e) = store
                    .upsert_known_peer(peer.pubkey, peer.nickname.clone(), peer.is_bot)
                    .await
                {
                    warn!(error=%e,"could not save updated nickname");
                }
                coop.rename(session_id, &peer.nickname).await;
                broadcast_control(&targets, ControlMessage::PeerUpdated(peer)).await;
                deliver(games).await;
                for party in parties {
                    broadcast_control(&targets, ControlMessage::WatchPartyUpdated(party)).await;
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
            width,
            height,
            fps,
            codec,
            source_name,
            encoder_name,
            bitrate_kbps,
            has_audio,
        } => {
            let res = {
                let mut guard = state.write().await;
                guard.start_screen_share(
                    session_id,
                    ScreenShareRequest {
                        width,
                        height,
                        fps,
                        codec,
                        source_name,
                        encoder_name,
                        bitrate_kbps,
                        has_audio,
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
            let stopped = {
                let mut guard = state.write().await;
                guard.stop_screen_share(session_id)
            };
            if let Some((channel_id, updated_peer, targets)) = stopped {
                if let Some(peer) = updated_peer {
                    broadcast_control(&targets, ControlMessage::PeerUpdated(peer)).await;
                }
                broadcast_control(
                    &targets,
                    ControlMessage::ScreenShareStopped {
                        session_id,
                        channel_id,
                    },
                )
                .await;
            }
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
            handle_watch_party_message(&msg, session_id, state, store, control_tx).await;
        }
        ControlMessage::DrawGame(request) => {
            handle_draw_game_request(request, session_id, state, control_tx, store, coop).await;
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
