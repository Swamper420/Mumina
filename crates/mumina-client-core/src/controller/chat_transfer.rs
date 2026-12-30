use super::ClientController;
use crate::{ClientError, hidden_data, session::ClientSession};
use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::{AttachmentMetaDto, ChannelId};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicU64},
};

/// Every attachment in a post goes to the same authenticated session, even
/// when the user disconnects or changes servers between files.
pub struct ChatUploadBatch {
    pub(super) session: Arc<ClientSession>,
    upload_limit_bps: Arc<AtomicU64>,
    remove_hidden: bool,
}

impl ClientController {
    pub(super) async fn removes_hidden_data(&self) -> bool {
        self.state.read().await.engine.settings().remove_hidden_data
    }

    pub async fn chat_upload_batch(
        &self,
        server: [u8; 32],
        identity: &str,
    ) -> Result<ChatUploadBatch, ClientError> {
        let session = self.active_session_and_pubkey().await?.0;
        let account = session.account();
        let ours = [account.account_id, account.device_pubkey]
            .iter()
            .any(|key| format_pubkey_fingerprint(key) == identity);
        if session.server_cert_fingerprint() != server || !ours {
            return Err(ClientError::InvalidInput(
                "The active server or identity changed".into(),
            ));
        }

        Ok(ChatUploadBatch {
            session,
            upload_limit_bps: Arc::clone(&self.upload_limit_bps),
            remove_hidden: self.removes_hidden_data().await,
        })
    }
}
impl ChatUploadBatch {
    pub async fn upload_media_bytes(
        &self,
        channel_id: ChannelId,
        filename: String,
        mime_type: String,
        bytes: Vec<u8>,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let bytes = hidden_data::clean_bytes(bytes, self.remove_hidden).await?;
        self.session
            .upload_media_bytes(channel_id, filename, mime_type, bytes)
            .await
    }

    pub async fn upload_media_file_with_progress(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
        observer: &crate::TransferObserver,
    ) -> Result<crate::UploadOutcome, ClientError> {
        let obs = observer.with_default_limit(Arc::clone(&self.upload_limit_bps));
        let clean = hidden_data::clean_file(path, self.remove_hidden).await?;
        self.session
            .upload_media_file_with_progress(channel_id, clean.path(), mime_type, &obs)
            .await
    }
}

/// Move a finished download to a free name in `dir`. Blocking: call it off the async threads.
pub(super) fn publish(
    mut staging: tempfile::TempPath,
    dir: &Path,
    filename: &str,
) -> io::Result<PathBuf> {
    for path in crate::chat::destination_candidates(dir, filename) {
        let published = match staging.persist_noclobber(&path) {
            Err(err) if err.error.kind() != io::ErrorKind::AlreadyExists => {
                reserve_and_replace(err.path, &path)
            }
            other => other,
        };
        match published {
            Ok(()) => return Ok(path),
            Err(err) if err.error.kind() == io::ErrorKind::AlreadyExists => staging = err.path,
            Err(err) => return Err(err.error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "No free download filename",
    ))
}

/// Shared storage on Android supports neither a no-replace rename nor hard links. Claim the name
/// with an empty file, then rename over that placeholder.
fn reserve_and_replace(
    staging: tempfile::TempPath,
    path: &Path,
) -> Result<(), tempfile::PathPersistError> {
    let reserved = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map(drop);
    if let Err(error) = reserved {
        return Err(tempfile::PathPersistError {
            error,
            path: staging,
        });
    }
    staging.persist(path).inspect_err(|_| {
        let _ = std::fs::remove_file(path);
    })
}

#[cfg(test)]
mod tests {
    fn staged(dir: &std::path::Path, content: &[u8]) -> tempfile::TempPath {
        let tmp = tempfile::NamedTempFile::new_in(dir)
            .unwrap()
            .into_temp_path();
        std::fs::write(&tmp, content).unwrap();
        tmp
    }

    #[test]
    fn reserved_names_never_replace_files_and_leave_no_placeholder() {
        let dir = tempfile::tempdir().unwrap();
        let taken = dir.path().join("photo.png");
        std::fs::write(&taken, b"mine").unwrap();
        let err = super::reserve_and_replace(staged(dir.path(), b"new"), &taken).unwrap_err();
        assert_eq!(err.error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&taken).unwrap(), b"mine");

        let free = dir.path().join("photo (1).png");
        super::reserve_and_replace(err.path, &free).unwrap();
        assert_eq!(std::fs::read(&free).unwrap(), b"new");

        // The staged file vanished: both ways to publish fail and nothing is left behind.
        let gone = staged(dir.path(), b"gone");
        std::fs::remove_file(&gone).unwrap();
        assert!(super::publish(gone, dir.path(), "other.png").is_err());
        assert_eq!(dir.path().read_dir().unwrap().count(), 2);
    }

    #[test]
    fn concurrent_publication_preserves_every_copy() {
        let dir = tempfile::tempdir().unwrap();
        let barrier = std::sync::Barrier::new(8);
        std::thread::scope(|s| {
            for n in 0..8 {
                let (dir, barrier) = (dir.path(), &barrier);
                s.spawn(move || {
                    let tmp = staged(dir, &[n]);
                    barrier.wait();
                    let p = super::publish(tmp, dir, "photo.png").unwrap();
                    assert_eq!(std::fs::read(p).unwrap(), [n]);
                });
            }
        });
        assert_eq!(dir.path().read_dir().unwrap().count(), 8);
    }
}
