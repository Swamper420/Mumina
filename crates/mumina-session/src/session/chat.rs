//! Chat, social, emoji, avatar, moderation, and history methods on `ClientSession`.

use std::sync::atomic::Ordering;
use std::time::Duration;

use mumina_protocol::{ChannelId, ChatFrame, ControlMessage, SessionId};
use tokio::sync::oneshot;

use super::ClientSession;
use super::types::ChatHistoryPageRaw;
use crate::ClientError;

impl ClientSession {
    pub async fn send_chat_message(
        &self,
        channel_id: ChannelId,
        body: String,
        attachment_id: Option<String>,
    ) -> Result<(), ClientError> {
        self.send_chat_reply(channel_id, body, attachment_id, None)
            .await
    }

    pub async fn set_avatar(&self, rgba: Vec<u8>) -> Result<(), ClientError> {
        if !rgba.is_empty() && rgba.len() != mumina_protocol::AVATAR_BYTES {
            return Err(ClientError::InvalidInput("Invalid avatar size".into()));
        }
        self.chat_tx
            .send(ChatFrame::SetAvatar { rgba })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn set_chat_pin(
        &self,
        channel_id: ChannelId,
        message_id: i64,
        pinned: bool,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::SetPin {
                channel_id,
                message_id,
                pinned,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn send_chat_reply(
        &self,
        channel_id: ChannelId,
        body: String,
        attachment_id: Option<String>,
        reply_to: Option<i64>,
    ) -> Result<(), ClientError> {
        self.send_post(mumina_protocol::ChatPost {
            client_id: crate::new_message_id(),
            reply_to,
            channel_id,
            body,
            attachment_ids: attachment_id.into_iter().collect(),
            mentions: vec![],
        })
        .await
        .map(|_| ())
    }

    pub async fn set_server_emoji(
        &self,
        name: String,
        frame_delay_ms: u16,
        frames: Vec<Vec<u8>>,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::SetEmoji {
                name,
                frame_delay_ms,
                frames,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn create_video_emoji(
        &self,
        name: String,
        media_id: String,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::CreateVideoEmoji { name, media_id })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn fetch_emojis(&self, names: Vec<String>) -> Result<(), ClientError> {
        if names.is_empty() {
            return Ok(());
        }
        self.chat_tx
            .send(ChatFrame::FetchEmojis { names })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn reorder_channels(&self, channel_ids: Vec<ChannelId>) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::ReorderChannels { channel_ids })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn server_mute_peer(
        &self,
        session_id: SessionId,
        muted: bool,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::ServerMutePeer { session_id, muted })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn move_peer(
        &self,
        session_id: SessionId,
        channel_id: Option<ChannelId>,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::MovePeer {
                session_id,
                channel_id,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    /// End the screen share of a peer. An older server would drop us for asking.
    pub async fn stop_peer_screen_share(&self, session_id: SessionId) -> Result<(), ClientError> {
        self.require_moderation()?;
        self.send_control(ControlMessage::StopPeerScreenShare { session_id })
            .await
    }

    pub async fn kick_peer(
        &self,
        session_id: SessionId,
        reason: Option<String>,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::KickPeer { session_id, reason })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn set_typing(&self, channel_id: ChannelId, typing: bool) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::SetTyping { channel_id, typing })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn mark_channel_read(
        &self,
        channel_id: ChannelId,
        last_read_message_id: i64,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::MarkRead {
                channel_id,
                last_read_message_id,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn fetch_edit_history(
        &self,
        message_id: i64,
    ) -> Result<Vec<mumina_protocol::MessageEdit>, ClientError> {
        let request_id = self.next_chat_req_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending_edit_history
            .lock()
            .await
            .insert(request_id, tx);
        if self
            .chat_tx
            .send(ChatFrame::FetchEditHistory {
                request_id,
                message_id,
            })
            .await
            .is_err()
        {
            self.pending_edit_history.lock().await.remove(&request_id);
            return Err(ClientError::ChannelClosed);
        }
        match tokio::time::timeout(Duration::from_secs(10), rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(ClientError::ChannelClosed),
            Err(_) => {
                self.pending_edit_history.lock().await.remove(&request_id);
                Err(ClientError::ChatError(
                    "Edit history request timed out".into(),
                ))
            }
        }
    }

    pub async fn set_reaction(
        &self,
        channel_id: ChannelId,
        message_id: i64,
        emoji: String,
        selected: bool,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::SetReaction {
                channel_id,
                message_id,
                emoji,
                selected,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    /// Wait for SQLite commit. Reusing the post after an uncertain delivery is safe.
    pub async fn send_post(&self, post: mumina_protocol::ChatPost) -> Result<i64, ClientError> {
        let request_id = self.next_chat_req_id.fetch_add(1, Ordering::Relaxed);
        let (tx, mut rx) = oneshot::channel();
        self.pending_posts.lock().await.insert(request_id, tx);
        let frame = ChatFrame::SendMessage { request_id, post };
        let result = async {
            for _ in 0..2 {
                tokio::time::timeout(Duration::from_secs(5), self.chat_tx.send(frame.clone()))
                    .await
                    .map_err(|_| ClientError::ChatError("Chat queue timed out".into()))?
                    .map_err(|_| ClientError::ChannelClosed)?;
                if let Ok(ack) = tokio::time::timeout(Duration::from_secs(5), &mut rx).await {
                    return ack.map_err(|_| ClientError::ChannelClosed)?;
                }
            }
            Err(ClientError::ChatError("Delivery unconfirmed".into()))
        }
        .await;
        self.pending_posts.lock().await.remove(&request_id);
        result
    }

    pub async fn edit_chat_message(
        &self,
        message_id: i64,
        body: String,
    ) -> Result<(), ClientError> {
        self.edit_with_mentions(message_id, body, vec![]).await
    }

    pub async fn edit_with_mentions(
        &self,
        message_id: i64,
        body: String,
        mentions: Vec<mumina_protocol::Mention>,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::EditMessage {
                message_id,
                body,
                mentions,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn delete_chat_message(&self, message_id: i64) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::DeleteMessage { message_id })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn fetch_chat_history(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        limit: u16,
    ) -> Result<ChatHistoryPageRaw, ClientError> {
        self.query_chat_history(
            channel_id,
            mumina_protocol::HistoryQuery::Before(before_id),
            limit,
        )
        .await
    }
    pub async fn query_chat_history(
        &self,
        channel_id: ChannelId,
        query: mumina_protocol::HistoryQuery,
        limit: u16,
    ) -> Result<ChatHistoryPageRaw, ClientError> {
        let request_id = self.next_chat_req_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending_history.lock().await.insert(request_id, tx);

        if self
            .chat_tx
            .send(ChatFrame::FetchHistory {
                request_id,
                channel_id,
                query,
                limit,
            })
            .await
            .is_err()
        {
            self.pending_history.lock().await.remove(&request_id);
            return Err(ClientError::ChannelClosed);
        }

        match tokio::time::timeout(Duration::from_secs(10), rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(ClientError::ChannelClosed),
            Err(_) => {
                self.pending_history.lock().await.remove(&request_id);
                Err(ClientError::ChatError(
                    "timed out waiting for chat history page".into(),
                ))
            }
        }
    }
}
