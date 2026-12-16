//! Authenticated chat stream, shared channel history and social updates.
use super::*;
use mumina_protocol::{ChannelId, ChatFrame, Mention, SocialEvent};

fn roster(state: &ServerState) -> Vec<Mention> {
    state
        .sessions
        .values()
        .map(|s| Mention {
            nickname: s.peer.nickname.clone(),
            pubkey: s.peer.pubkey,
        })
        .collect()
}

async fn broadcast_chat(targets: &[mpsc::Sender<ChatFrame>], msg: ChatFrame) {
    for tx in targets {
        let _ = tx.send(msg.clone()).await;
    }
}

pub(super) async fn handle_chat_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    session_id: SessionId,
    pubkey: PublicKeyBytes,
    is_admin: bool,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
) {
    let (chat_tx, mut chat_rx) = mpsc::channel::<ChatFrame>(128);
    {
        let mut guard = state.write().await;
        if !guard.attach_chat_stream(session_id, chat_tx.clone()) {
            return;
        }
    }

    let writer_task = tokio::spawn(async move {
        while let Some(frame) = chat_rx.recv().await {
            if write_cbor_frame(&mut send, &frame).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    });

    match store.avatars().await {
        Ok(avatars) => {
            for (pubkey, rgba) in avatars {
                if chat_tx
                    .send(ChatFrame::AvatarChanged { pubkey, rgba })
                    .await
                    .is_err()
                {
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
    match store.read_states(pubkey).await {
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
    let mut typing_channel: Option<ChannelId> = None;
    let mut typing_nickname = String::new();
    while let Ok(Some(frame)) = read_cbor_frame::<ChatFrame>(&mut recv).await {
        match frame {
            ChatFrame::SetAvatar { rgba } => match store.set_avatar(pubkey, rgba.clone()).await {
                Ok(()) => {
                    let targets = state.read().await.all_chat_txs();
                    broadcast_chat(&targets, ChatFrame::AvatarChanged { pubkey, rgba }).await;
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
                    .react(channel_id, message_id, pubkey, emoji, selected)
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
                    .set_emoji(pubkey, is_admin, name, frame_delay_ms, frames)
                    .await
                    .map(SocialEvent::Emoji);
                publish(&state, &chat_tx, event).await;
            }
            ChatFrame::CreateVideoEmoji { name, media_id } => {
                let _order = store.reaction_order.lock().await;
                let event = store
                    .create_video_emoji(pubkey, is_admin, name, media_id)
                    .await
                    .map(SocialEvent::Emoji);
                publish(&state, &chat_tx, event).await;
            }
            ChatFrame::FetchEmojis { names } => match store.emojis_by_names(names).await {
                Ok(emojis) => {
                    for emoji in emojis {
                        if chat_tx
                            .send(ChatFrame::Social(SocialEvent::Emoji(emoji)))
                            .await
                            .is_err()
                        {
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
                        guard
                            .sessions
                            .get(&session_id)
                            .map(|s| (s.peer.nickname.clone(), guard.other_chat_txs(session_id)))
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
                                    pubkey,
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
                            pubkey,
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
                    .mark_read(pubkey, channel_id, last_read_message_id)
                    .await
                {
                    Ok(read_state) => {
                        let targets = state.read().await.chat_txs_for_pubkey(pubkey);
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
                        .then(|| (session.peer.nickname.clone(), roster(&guard)))
                };
                let result = match context {
                    Some((name, peers)) => store.commit_post(pubkey, name, post, peers).await,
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
                    .edit_with_roster(message_id, pubkey, body, peers, mentions)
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
                match store.delete_message(message_id, pubkey, is_admin).await {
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
                match store.history_page(channel_id, query, limit).await {
                    Ok((messages, has_more)) => {
                        let _ = chat_tx
                            .send(ChatFrame::HistoryPage {
                                request_id,
                                channel_id,
                                messages,
                                has_more,
                            })
                            .await;
                    }
                    Err(err) => {
                        let _ = chat_tx
                            .send(ChatFrame::Error {
                                request_id: Some(request_id),
                                message: err.to_string(),
                            })
                            .await;
                    }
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
        let targets = state.read().await.other_chat_txs(session_id);
        broadcast_chat(
            &targets,
            ChatFrame::Social(SocialEvent::Typing {
                channel_id,
                pubkey,
                nickname: typing_nickname,
                typing: false,
            }),
        )
        .await;
    }
    state.write().await.detach_chat_stream(session_id);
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
