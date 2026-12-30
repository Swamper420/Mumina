//! Channel, chat, social, moderation, and media transfer operations on `ClientController`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mumina_audio::SoundCue;
use mumina_protocol::{AccountId, AttachmentMetaDto, ChannelId, SessionId};

use super::{ClientController, ClientSnapshot, ControllerEvent};
use crate::ClientError;
use crate::chat::{
    ChatHistoryPageView, DownloadedMedia, LocalFileInspection, SavedMediaInfo,
    inspect_local_file as core_inspect_local_file, to_chat_message_view,
};
use crate::hidden_data;
use crate::session::ClientSession;

impl ClientController {
    pub async fn join_channel(
        &self,
        channel_id: Option<ChannelId>,
    ) -> Result<ClientSnapshot, ClientError> {
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };

        if let Some(cid) = channel_id
            && !session.channels().await.iter().any(|c| c.id == cid)
        {
            return Err(ClientError::InvalidInput(format!(
                "unknown channel id {cid}"
            )));
        }

        let snapshot = {
            let mut guard = self.state.write().await;
            if !guard
                .session
                .as_ref()
                .is_some_and(|s| Arc::ptr_eq(s, &session))
            {
                return Err(ClientError::NotConnected);
            }
            session.join_channel(channel_id).await?;
            let now = std::time::Instant::now();
            guard.voice.pending_joins.requested(channel_id, now);
            Self::transition_voice(&mut guard, &session, channel_id, true).await;
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    /// Handle a local join and an authoritative roster move identically, except
    /// that only an explicit join can start transmitting from outside voice.
    pub(super) async fn transition_voice(
        guard: &mut super::ControllerState,
        session: &Arc<ClientSession>,
        next: Option<ChannelId>,
        local: bool,
    ) {
        let prev = guard.voice.current_channel_id;
        if prev == next
            && !(local
                && next.is_some()
                && (guard.voice.loopback_task.is_some() || guard.voice.audio.is_none()))
        {
            return;
        }
        guard.voice.current_channel_id = next;
        if let Some(target) = &mut guard.reconnect_target {
            target.last_channel_id = next;
        }
        guard.stop_local_screen_share();
        guard.drop_party_player_outside(next);
        if next.is_some() {
            if !local && prev.is_none() {
                guard.voice.self_muted = true;
                let _ = session
                    .set_voice_state(true, guard.voice.self_deafened)
                    .await;
            }
            // Revokes the previous route, including frames still queued on its
            // sender, and starts a fresh mixer and generation.
            Self::follow_channel_locked(guard, Arc::clone(session));
            guard.play_cue(SoundCue::JoinChannel);
        } else {
            guard.stop_audio();
            guard.voice.audio_error = None;
            guard.play_cue(SoundCue::LeaveChannel);
        }
    }

    pub async fn create_channel(
        &self,
        name: String,
        description: String,
    ) -> Result<(), ClientError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(ClientError::InvalidInput(
                "channel name cannot be empty".into(),
            ));
        }
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };
        session.create_channel(trimmed, description).await
    }

    pub async fn update_channel(
        &self,
        channel_id: ChannelId,
        name: String,
        description: String,
    ) -> Result<(), ClientError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(ClientError::InvalidInput(
                "channel name cannot be empty".into(),
            ));
        }
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };
        session
            .update_channel(channel_id, trimmed, description)
            .await
    }

    pub async fn delete_channel(&self, channel_id: ChannelId) -> Result<(), ClientError> {
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };
        session.delete_channel(channel_id).await
    }

    pub async fn fetch_chat_history(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        limit: u16,
    ) -> Result<ChatHistoryPageView, ClientError> {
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
    ) -> Result<ChatHistoryPageView, ClientError> {
        let (session, own_account) = self.active_session_and_pubkey().await?;
        let page = session.query_chat_history(channel_id, query, limit).await?;
        let messages: Vec<_> = page
            .messages
            .into_iter()
            .map(|dto| to_chat_message_view(dto, &own_account))
            .collect();
        self.state.write().await.social.chat_cues.seen(&messages);
        Ok(ChatHistoryPageView {
            channel_id: page.channel_id,
            messages,
            has_more: page.has_more,
        })
    }

    pub async fn send_chat_message(
        &self,
        channel_id: ChannelId,
        body: String,
        attachment_id: Option<String>,
    ) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session
            .send_chat_message(channel_id, body, attachment_id)
            .await
    }

    pub async fn set_server_emoji(
        &self,
        name: String,
        frame_delay_ms: u16,
        frames: Vec<Vec<u8>>,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_server_emoji(name, frame_delay_ms, frames)
            .await
    }

    pub async fn create_video_emoji(
        &self,
        name: String,
        media_id: String,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .create_video_emoji(name, media_id)
            .await
    }

    pub async fn fetch_emojis(&self, names: Vec<String>) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .fetch_emojis(names)
            .await
    }

    pub async fn reorder_channels(&self, channel_ids: Vec<ChannelId>) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .reorder_channels(channel_ids)
            .await
    }

    pub async fn server_mute_peer(
        &self,
        session_id: SessionId,
        muted: bool,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .server_mute_peer(session_id, muted)
            .await
    }

    pub async fn move_peer(
        &self,
        session_id: SessionId,
        channel_id: Option<ChannelId>,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .move_peer(session_id, channel_id)
            .await
    }

    /// End the screen share of a peer (admins only).
    pub async fn stop_peer_screen_share(&self, session_id: SessionId) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .stop_peer_screen_share(session_id)
            .await
    }

    pub async fn kick_peer(
        &self,
        session_id: SessionId,
        reason: Option<String>,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .kick_peer(session_id, reason)
            .await
    }

    pub async fn set_typing(&self, channel_id: ChannelId, typing: bool) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_typing(channel_id, typing)
            .await
    }

    pub async fn mark_channel_read(
        &self,
        channel_id: ChannelId,
        last_read_message_id: i64,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .mark_channel_read(channel_id, last_read_message_id)
            .await
    }

    pub async fn fetch_edit_history(
        &self,
        message_id: i64,
    ) -> Result<Vec<mumina_protocol::MessageEdit>, ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .fetch_edit_history(message_id)
            .await
    }
    pub async fn set_reaction(
        &self,
        channel_id: ChannelId,
        message_id: i64,
        emoji: String,
        selected: bool,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_reaction(channel_id, message_id, emoji, selected)
            .await
    }
    /// Never replay a queued message under a different account or on a different server.
    /// `identity` is the fingerprint of the account, or of this device's key.
    pub async fn send_post_to(
        &self,
        server: [u8; 32],
        identity: &str,
        post: mumina_protocol::ChatPost,
    ) -> Result<i64, ClientError> {
        self.chat_upload_batch(server, identity)
            .await?
            .session
            .send_post(post)
            .await
    }
    pub async fn send_post(&self, post: mumina_protocol::ChatPost) -> Result<i64, ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .send_post(post)
            .await
    }
    pub async fn set_avatar(&self, rgba: Vec<u8>) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_avatar(rgba)
            .await
    }
    pub async fn set_chat_pin(
        &self,
        channel_id: ChannelId,
        message_id: i64,
        pinned: bool,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_chat_pin(channel_id, message_id, pinned)
            .await
    }
    pub async fn send_chat_reply(
        &self,
        channel_id: ChannelId,
        body: String,
        attachment_id: Option<String>,
        reply_to: Option<i64>,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .send_chat_reply(channel_id, body, attachment_id, reply_to)
            .await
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
        let (session, _) = self.active_session_and_pubkey().await?;
        session.edit_with_mentions(message_id, body, mentions).await
    }

    pub async fn delete_chat_message(&self, message_id: i64) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session.delete_chat_message(message_id).await
    }

    pub async fn upload_media_bytes(
        &self,
        channel_id: ChannelId,
        filename: String,
        mime_type: String,
        bytes: Vec<u8>,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        let bytes = hidden_data::clean_bytes(bytes, self.removes_hidden_data().await).await?;
        session
            .upload_media_bytes(channel_id, filename, mime_type, bytes)
            .await
    }

    pub async fn upload_media_file(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let outcome = self
            .upload_media_file_with_progress(
                channel_id,
                path,
                mime_type,
                &crate::TransferObserver::default(),
            )
            .await?;
        Ok(outcome.meta)
    }

    pub async fn upload_media_file_with_progress(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
        observer: &crate::TransferObserver,
    ) -> Result<crate::UploadOutcome, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        let obs = observer.with_default_limit(Arc::clone(&self.upload_limit_bps));
        let clean = hidden_data::clean_file(path, self.removes_hidden_data().await).await?;
        session
            .upload_media_file_with_progress(channel_id, clean.path(), mime_type, &obs)
            .await
    }

    /// Inspect a local file (drag-and-drop / clipboard path) against the active server's upload
    /// limit and Mumina's supported media formats.
    pub async fn inspect_local_file(
        &self,
        path: PathBuf,
    ) -> Result<LocalFileInspection, ClientError> {
        let max_upload_bytes = {
            let guard = self.state.read().await;
            guard.session.as_ref().map(|s| s.max_upload_bytes())
        };
        tokio::task::spawn_blocking(move || core_inspect_local_file(&path, max_upload_bytes))
            .await
            .map_err(|e| ClientError::MediaError(format!("file inspection task failed: {e}")))?
    }

    pub async fn download_media_bytes(
        &self,
        media_id: &str,
    ) -> Result<DownloadedMedia, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session.download_media_bytes(media_id).await
    }

    pub async fn save_media_to_downloads(
        &self,
        media_id: &str,
    ) -> Result<SavedMediaInfo, ClientError> {
        self.save_media_to_downloads_with_progress(media_id, &crate::TransferObserver::default())
            .await
    }

    pub async fn save_media_to_downloads_with_progress(
        &self,
        media_id: &str,
        observer: &crate::TransferObserver,
    ) -> Result<SavedMediaInfo, ClientError> {
        let dir = self.state.read().await.transfers.downloads_dir.clone();
        self.save_media_to(media_id, dir, observer).await
    }

    /// Download into `dir`, which exists.
    pub(super) async fn save_media_to(
        &self,
        media_id: &str,
        dir: std::path::PathBuf,
        observer: &crate::TransferObserver,
    ) -> Result<SavedMediaInfo, ClientError> {
        let session = self.active_session().await;
        let session = session.ok_or(ClientError::NotConnected)?;
        let obs = observer.with_default_limit(Arc::clone(&self.download_limit_bps));
        let (meta, staging) = session.download_media_staged(media_id, &dir, &obs).await?;
        let name = meta.filename.clone();
        let final_dest = tokio::task::spawn_blocking(move || {
            super::chat_transfer::publish(staging, &dir, &name)
        })
        .await
        .map_err(|e| ClientError::MediaError(e.to_string()))??;

        Ok(SavedMediaInfo {
            media_id: meta.media_id,
            filename: meta.filename,
            path: final_dest.display().to_string(),
            byte_len: meta.byte_len,
        })
    }

    /// The running session and our account id on it, or [`ClientError::NotConnected`].
    /// Everything social (message senders, reactions, file and chicken owners) is compared with
    /// this id, not with the key of the device.
    pub async fn active_session_and_pubkey(
        &self,
    ) -> Result<(Arc<ClientSession>, AccountId), ClientError> {
        let session = self.active_session().await;
        let session = session.ok_or(ClientError::NotConnected)?;
        let account = session.account_id();
        Ok((session, account))
    }
}
