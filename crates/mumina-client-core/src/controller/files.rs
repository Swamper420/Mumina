//! Shared Files library: open the session's Files stream on first use, mirror its list as
//! `SharedFileView`s, and tell the UI about changes with `ControllerEvent::SharedFilesChanged`.

use std::path::Path;
use std::sync::{Arc, Weak};

use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::{
    AccountId, ChannelId, FilesPlace, FolderId, SharedFileDto, can_manage_shared_file,
};
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;

use super::{ClientController, ControllerEvent, SharedFolderView};
use crate::files::{SharedFiles, SharedFilesStatus};
use crate::hidden_data;
use crate::session::ClientSession;
use crate::{ClientError, UploadDest};

/// The Files stream of one session, plus the task that reports its changes.
pub(super) struct SharedFilesHandle {
    session: Weak<ClientSession>,
    files: Arc<SharedFiles>,
    pump: JoinHandle<()>,
}

impl Drop for SharedFilesHandle {
    fn drop(&mut self) {
        self.pump.abort();
    }
}

/// One shared file as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFileView {
    pub details: mumina_protocol::MediaDetails,
    pub media_id: String,
    pub filename: String,
    pub mime_type: String,
    pub byte_len: u64,
    pub channel_id: ChannelId,
    /// The folder of that channel it is in (`None`: its top level, or only posted in chat).
    pub folder_id: Option<FolderId>,
    pub uploader_nickname: String,
    pub uploader_fingerprint: String,
    pub uploader_is_bot: bool,
    /// We uploaded it.
    pub own: bool,
    /// We may rename it, move it or delete it (uploader or admin).
    pub can_manage: bool,
    pub created_at_unix_ms: i64,
    pub in_library: bool,
    /// Newest live chat message carrying it.
    pub message_id: Option<i64>,
    /// The channel of that message.
    pub message_channel_id: Option<ChannelId>,
}

/// The whole library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFilesView {
    pub status: SharedFilesStatus,
    /// Newest first.
    pub files: Vec<SharedFileView>,
    /// In no particular order.
    pub folders: Vec<SharedFolderView>,
}

fn to_view(file: SharedFileDto, own_account: &AccountId, is_admin: bool) -> SharedFileView {
    SharedFileView {
        can_manage: can_manage_shared_file(&file, own_account, is_admin),
        own: &file.uploader_pubkey == own_account,
        uploader_fingerprint: format_pubkey_fingerprint(&file.uploader_pubkey),
        media_id: file.meta.media_id,
        filename: file.meta.filename,
        mime_type: file.meta.mime_type,
        byte_len: file.meta.byte_len,
        details: file.meta.details,
        channel_id: file.channel_id,
        folder_id: file.folder_id,
        uploader_nickname: file.uploader_nickname,
        uploader_is_bot: file.uploader_is_bot,
        created_at_unix_ms: file.created_at_unix_ms,
        in_library: file.in_library,
        message_id: file.message_id,
        message_channel_id: file.message_channel_id,
    }
}

impl ClientController {
    /// Every shared file on the server (opens the Files stream on first use).
    pub async fn shared_files(&self) -> Result<SharedFilesView, ClientError> {
        let (session, own_account) = self.active_session_and_pubkey().await?;
        let files = self.shared_files_handle(&session).await?;
        let (status, list) = files.files();
        let is_admin = session.is_admin();
        Ok(SharedFilesView {
            status,
            files: list
                .into_iter()
                .map(|f| to_view(f, &own_account, is_admin))
                .collect(),
            folders: files
                .folders()
                .into_iter()
                .map(|f| SharedFolderView::new(f, &own_account, is_admin))
                .collect(),
        })
    }

    /// Ask the server for the whole list again.
    pub async fn refresh_shared_files(&self) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        let files = self.shared_files_handle(&session).await?;
        files.refresh();
        Ok(())
    }

    /// Upload a local file to `place` in the library.
    pub async fn upload_to_library(
        &self,
        place: FilesPlace,
        path: &Path,
    ) -> Result<(), ClientError> {
        self.upload_to_library_with_progress(place, path, &crate::TransferObserver::default())
            .await
            .map(|_| ())
    }

    /// Upload a local file to `place` in the library with progress & cancellation, returning whether the file was deduplicated on the server.
    pub async fn upload_to_library_with_progress(
        &self,
        place: FilesPlace,
        path: &Path,
        observer: &crate::TransferObserver,
    ) -> Result<crate::UploadOutcome, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        let obs = observer.with_default_limit(Arc::clone(&self.upload_limit_bps));
        let clean = hidden_data::clean_file(path, self.removes_hidden_data().await).await?;
        session
            .upload_file_to(
                place.channel_id,
                clean.path(),
                None,
                &obs,
                UploadDest::Library(place.folder_id),
            )
            .await
    }

    /// Upload in-memory bytes (a pasted image) into the library.
    pub async fn upload_bytes_to_library(
        &self,
        place: FilesPlace,
        filename: String,
        mime_type: String,
        bytes: Vec<u8>,
    ) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        let bytes = hidden_data::clean_bytes(bytes, self.removes_hidden_data().await).await?;
        session
            .upload_bytes_to(
                place.channel_id,
                filename,
                mime_type,
                bytes,
                UploadDest::Library(place.folder_id),
            )
            .await
            .map(|_| ())
    }

    /// Publish a file we posted in chat to the library.
    pub async fn add_to_library(&self, media_id: String) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        self.shared_files_handle(&session)
            .await?
            .add_to_library(media_id)
            .await
    }

    pub async fn rename_shared_file(
        &self,
        media_id: String,
        filename: String,
    ) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        self.shared_files_handle(&session)
            .await?
            .rename(media_id, filename)
            .await
    }

    /// Take a file out of the library (deleted unless a chat message still carries it). With
    /// `from_chat` it is deleted everywhere, also when it is only posted in chat.
    pub async fn remove_shared_file(
        &self,
        media_id: String,
        from_chat: bool,
    ) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        self.shared_files_handle(&session)
            .await?
            .remove(media_id, from_chat)
            .await
    }

    /// Post a listed file in its channel's chat, with an optional message.
    pub async fn post_shared_file(
        &self,
        media_id: String,
        body: String,
    ) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        let file = self
            .shared_files_handle(&session)
            .await?
            .file(&media_id)
            .ok_or_else(|| ClientError::MediaError("the file is no longer shared".into()))?;
        session
            .send_chat_message(file.channel_id, body, Some(media_id))
            .await
    }

    /// Reopen a closed stream on the next request.
    pub(super) async fn shared_files_handle(
        &self,
        session: &Arc<ClientSession>,
    ) -> Result<Arc<SharedFiles>, ClientError> {
        let mut guard = self.state.write().await;
        if let Some(handle) = &guard.transfers.shared_files {
            let same_session = handle
                .session
                .upgrade()
                .is_some_and(|s| Arc::ptr_eq(&s, session));
            if same_session && handle.files.is_open() {
                return Ok(Arc::clone(&handle.files));
            }
        }
        let files = Arc::new(session.open_shared_files().await?);
        let mut revision = files.revision();
        let events_tx = self.events_tx.clone();
        let pump = tokio::spawn(async move {
            while revision.changed().await.is_ok() {
                let _ = events_tx.send(ControllerEvent::SharedFilesChanged);
            }
        });
        guard.transfers.shared_files = Some(SharedFilesHandle {
            session: Arc::downgrade(session),
            files: Arc::clone(&files),
            pump,
        });
        Ok(files)
    }
}
