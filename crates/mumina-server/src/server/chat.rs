//! Authenticated chat stream, shared channel history and social updates.
use std::collections::HashSet;

use super::*;
use crate::state::send_bulk;
use mumina_protocol::{AccountId, ChannelId, ChatFrame, Mention, SocialEvent};

/// Everyone who is online, once each however many devices they use.
fn roster(state: &ServerState) -> Vec<Mention> {
    let mut seen = HashSet::new();
    state
        .sessions
        .values()
        .filter(|s| seen.insert(s.peer.account_id))
        .map(|s| Mention {
            nickname: s.peer.display_name.clone(),
            pubkey: s.peer.account_id,
        })
        .collect()
}

pub(crate) async fn broadcast_chat(targets: &[crate::state::ChatTarget], msg: ChatFrame) {
    for tx in targets {
        tx.send(msg.clone());
    }
}

pub(crate) async fn handle_chat_stream(
    mut send: PeerSend,
    mut recv: PeerRecv,
    session_id: SessionId,
    account: AccountId,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
) {
    let (chat_tx, mut chat_rx) = mpsc::channel::<ChatFrame>(128);
    let typing = Arc::new(crate::state::Typing::default());
    let Some(conn) =
        state
            .write()
            .await
            .attach_chat_stream(session_id, chat_tx.clone(), typing.clone())
    else {
        return;
    };
    let writer_task = tokio::spawn(async move {
        loop {
            let frame = tokio::select! {
                biased;
                frame = chat_rx.recv() => match frame { Some(frame) => frame, None => break },
                event = typing.recv() => event,
            };
            if send.write_frame_or_stall(&frame).await.is_err() {
                conn.close(b"chat write failed, reconnect to resync");
                return;
            }
        }
        send.finish().await;
    });

    match store.avatars().await {
        Ok(avatars) => {
            for (pubkey, rgba) in avatars {
                if !send_bulk(&chat_tx, ChatFrame::AvatarChanged { pubkey, rgba }).await {
                    break;
                }
            }
        }
        Err(e) => {
            let _ = chat_tx
                .send(ChatFrame::Error {
                    request_id: None,
                    message: e.to_string(),
                })
                .await;
        }
    }
    match store.emoji_catalog().await {
        Ok(catalog) => {
            let _ = chat_tx
                .send(ChatFrame::Social(SocialEvent::EmojiCatalog(catalog)))
                .await;
        }
        Err(e) => {
            let _ = chat_tx
                .send(ChatFrame::Error {
                    request_id: None,
                    message: e.to_string(),
                })
                .await;
        }
    }
    match store.read_states(account).await {
        Ok(states) => {
            let _ = chat_tx
                .send(ChatFrame::Social(SocialEvent::ReadState(states)))
                .await;
        }
        Err(e) => {
            let _ = chat_tx
                .send(ChatFrame::Error {
                    request_id: None,
                    message: e.to_string(),
                })
                .await;
        }
    }
    let (search_tx, search_rx) = mpsc::channel(1);
    let search_task = tokio::spawn(search::run(store.clone(), chat_tx.clone(), search_rx));
    let mut typing_channel: Option<ChannelId> = None;
    let mut typing_nickname = String::new();
    while let Ok(Some(frame)) = recv.read_cbor_frame::<ChatFrame>().await {
        // Looked up each time: the role can change, and a kicked session has no say.
        let is_admin = match state.read().await.sessions.get(&session_id) {
            Some(session) => session.peer.is_admin,
            None => break,
        };
        match frame {
            ChatFrame::SetAvatar { rgba } => match store.set_avatar(account, rgba.clone()).await {
                Ok(()) => {
                    let targets = state.read().await.all_chat_txs();
                    let event = ChatFrame::AvatarChanged {
                        pubkey: account,
                        rgba,
                    };
                    broadcast_chat(&targets, event).await;
                }
                Err(e) => {
                    let _ = chat_tx
                        .send(ChatFrame::Error {
                            request_id: None,
                            message: e.to_string(),
                        })
                        .await;
                }
            },
            ChatFrame::SetPin {
                channel_id,
                message_id,
                pinned,
            } => match store.set_pin(channel_id, message_id, pinned).await {
                Ok(()) => {
                    let targets = state.read().await.all_chat_txs();
                    broadcast_chat(
                        &targets,
                        ChatFrame::PinChanged {
                            channel_id,
                            message_id,
                            pinned,
                        },
                    )
                    .await;
                }
                Err(e) => {
                    let _ = chat_tx
                        .send(ChatFrame::Error {
                            request_id: None,
                            message: e.to_string(),
                        })
                        .await;
                }
            },
            ChatFrame::SetReaction {
                channel_id,
                message_id,
                emoji,
                selected,
            } => {
                let _order = store.reaction_order.lock().await;
                let event = store
                    .react(channel_id, message_id, account, emoji, selected)
                    .await
                    .map(|reactions| SocialEvent::Reactions {
                        channel_id,
                        message_id,
                        reactions,
                    });
                publish(&state, &chat_tx, event).await;
            }
            ChatFrame::SetEmoji {
                name,
                frame_delay_ms,
                frames,
            } => {
                let _order = store.reaction_order.lock().await;
                let event = store
                    .set_emoji(account, is_admin, name, frame_delay_ms, frames)
                    .await
                    .map(SocialEvent::Emoji);
                publish(&state, &chat_tx, event).await;
            }
            ChatFrame::CreateVideoEmoji { name, media_id } => {
                let _order = store.reaction_order.lock().await;
                let event = store
                    .create_video_emoji(account, is_admin, name, media_id)
                    .await
                    .map(SocialEvent::Emoji);
                publish(&state, &chat_tx, event).await;
            }
            ChatFrame::FetchEmojis { names } => match store.emojis_by_names(names).await {
                Ok(emojis) => {
                    for emoji in emojis {
                        let frame = ChatFrame::Social(SocialEvent::Emoji(emoji));
                        if !send_bulk(&chat_tx, frame).await {
                            break;
                        }
                    }
                }
                Err(e) => {
                    let _ = chat_tx
                        .send(ChatFrame::Error {
                            request_id: None,
                            message: e.to_string(),
                        })
                        .await;
                }
            },
            ChatFrame::SetTyping { channel_id, typing } => {
                let info = {
                    let guard = state.read().await;
                    if !guard.has_channel(channel_id) {
                        None
                    } else {
                        guard.sessions.get(&session_id).map(|s| {
                            (
                                s.peer.display_name.clone(),
                                guard.chat_txs_of_others(account),
                            )
                        })
                    }
                };
                if let Some((nickname, targets)) = info {
                    if typing {
                        if let Some(prev_ch) = typing_channel
                            && prev_ch != channel_id
                        {
                            broadcast_chat(
                                &targets,
                                ChatFrame::Social(SocialEvent::Typing {
                                    channel_id: prev_ch,
                                    pubkey: account,
                                    nickname: nickname.clone(),
                                    typing: false,
                                }),
                            )
                            .await;
                        }
                        typing_channel = Some(channel_id);
                        typing_nickname = nickname.clone();
                    } else if typing_channel == Some(channel_id) {
                        typing_channel = None;
                    }
                    broadcast_chat(
                        &targets,
                        ChatFrame::Social(SocialEvent::Typing {
                            channel_id,
                            pubkey: account,
                            nickname,
                            typing,
                        }),
                    )
                    .await;
                }
            }
            ChatFrame::MarkRead {
                channel_id,
                last_read_message_id,
            } => {
                if !state.read().await.has_channel(channel_id) {
                    continue;
                }
                match store
                    .mark_read(account, channel_id, last_read_message_id)
                    .await
                {
                    Ok(read_state) => {
                        let targets = state.read().await.chat_txs_of(account);
                        broadcast_chat(
                            &targets,
                            ChatFrame::Social(SocialEvent::ReadState(vec![read_state])),
                        )
                        .await;
                    }
                    Err(e) => {
                        let _ = chat_tx
                            .send(ChatFrame::Error {
                                request_id: None,
                                message: e.to_string(),
                            })
                            .await;
                    }
                }
            }
            ChatFrame::FetchEditHistory {
                request_id,
                message_id,
            } => match store.edit_history(message_id).await {
                Ok(edits) => {
                    let _ = chat_tx
                        .send(ChatFrame::EditHistory {
                            request_id,
                            message_id,
                            edits,
                        })
                        .await;
                }
                Err(e) => {
                    let _ = chat_tx
                        .send(ChatFrame::Error {
                            request_id: Some(request_id),
                            message: e.to_string(),
                        })
                        .await;
                }
            },
            ChatFrame::SendMessage { request_id, post } => {
                let context = {
                    let guard = state.read().await;
                    let Some(session) = guard.sessions.get(&session_id) else {
                        break;
                    };
                    guard
                        .has_channel(post.channel_id)
                        .then(|| (session.peer.display_name.clone(), roster(&guard)))
                };
                let result = match context {
                    Some((name, peers)) => store.commit_post(account, name, post, peers).await,
                    None => Err(ServerError::Store("Unknown channel".into())),
                };
                match result {
                    Ok((message_id, new)) => {
                        let _ = chat_tx
                            .send(ChatFrame::Committed {
                                request_id,
                                message_id,
                            })
                            .await;
                        if let Some(dto) = new {
                            if typing_channel == Some(dto.channel_id) {
                                typing_channel = None;
                            }
                            let targets = state.read().await.all_chat_txs();
                            broadcast_chat(&targets, ChatFrame::MessageBroadcast(dto)).await;
                        }
                    }
                    Err(e) => {
                        let _ = chat_tx
                            .send(ChatFrame::Error {
                                request_id: Some(request_id),
                                message: e.to_string(),
                            })
                            .await;
                    }
                }
            }
            ChatFrame::EditMessage {
                message_id,
                body,
                mentions,
            } => {
                let peers = roster(&*state.read().await);
                match store
                    .edit_with_roster(message_id, account, body, peers, mentions)
                    .await
                {
                    Ok(dto) => {
                        let targets = state.read().await.all_chat_txs();
                        broadcast_chat(&targets, ChatFrame::MessageUpdated(dto)).await;
                    }
                    Err(err) => {
                        let _ = chat_tx
                            .send(ChatFrame::Error {
                                request_id: None,
                                message: err.to_string(),
                            })
                            .await;
                    }
                }
            }
            ChatFrame::DeleteMessage { message_id } => {
                match store.delete_message(message_id, account, is_admin).await {
                    Ok((channel_id, msg_id, deleted_at_unix_ms)) => {
                        let targets = state.read().await.all_chat_txs();
                        broadcast_chat(
                            &targets,
                            ChatFrame::MessageDeleted {
                                channel_id,
                                message_id: msg_id,
                                deleted_at_unix_ms,
                            },
                        )
                        .await;
                    }
                    Err(err) => {
                        let _ = chat_tx
                            .send(ChatFrame::Error {
                                request_id: None,
                                message: err.to_string(),
                            })
                            .await;
                    }
                }
            }
            ChatFrame::FetchHistory {
                request_id,
                channel_id,
                query,
                limit,
            } => {
                if !state.read().await.has_channel(channel_id) {
                    let _ = chat_tx
                        .send(ChatFrame::Error {
                            request_id: Some(request_id),
                            message: format!("unknown channel_id {channel_id}"),
                        })
                        .await;
                    continue;
                }
                let request = search::HistoryRequest {
                    request_id,
                    channel_id,
                    query,
                    limit,
                };
                if matches!(request.query, mumina_protocol::HistoryQuery::Search { .. }) {
                    if search_tx.send(request).await.is_err() {
                        break;
                    }
                } else if chat_tx
                    .send(request.reply(&store, || false).await)
                    .await
                    .is_err()
                {
                    break;
                }
            }
            other => {
                debug!(
                    session_id,
                    ?other,
                    "ignoring unexpected chat frame from client"
                );
            }
        }
    }

    if let Some(channel_id) = typing_channel.take() {
        let targets = state.read().await.chat_txs_of_others(account);
        broadcast_chat(
            &targets,
            ChatFrame::Social(SocialEvent::Typing {
                channel_id,
                pubkey: account,
                nickname: typing_nickname,
                typing: false,
            }),
        )
        .await;
    }
    state.write().await.detach_chat_stream(session_id);
    search_task.abort();
    writer_task.abort();
}

async fn publish(
    state: &RwLock<ServerState>,
    sender: &mpsc::Sender<ChatFrame>,
    event: Result<SocialEvent, ServerError>,
) {
    match event {
        Ok(event) => {
            let targets = state.read().await.all_chat_txs();
            broadcast_chat(&targets, ChatFrame::Social(event)).await;
        }
        Err(e) => {
            let _ = sender
                .send(ChatFrame::Error {
                    request_id: None,
                    message: e.to_string(),
                })
                .await;
        }
    }
}
