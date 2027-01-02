//! Shared Files library client (`StreamKind::Files`): keeps the server's list of shared files
//! and folders current and sends requests to change them.
//!
//! One reader task applies listing pages and change events in stream order, so the list it
//! keeps is always consistent; callers read a snapshot with `SharedFiles::files` and watch
//! `SharedFiles::revision` for changes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mumina_net::{quinn, read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{
    FilesFrame, FilesPlace, FolderDto, FolderId, MAX_FILES_PER_MOVE, SharedFileDto, StreamKind,
};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::ClientError;

/// How long a request waits for the server's answer.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// State of the library connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "detail", rename_all = "snake_case")]
pub enum SharedFilesStatus {
    /// The first listing has not arrived yet.
    Loading,
    Ready,
    /// Listing failed or the stream closed.
    Failed(String),
}

/// A finished request answers with the folder it made, if it made one.
type Answer = Result<Option<FolderDto>, ClientError>;
type Pending = HashMap<u64, oneshot::Sender<Answer>>;

/// A `List` request in progress and what has arrived for it.
#[derive(Default)]
struct Pages {
    request_id: u64,
    folders: Vec<FolderDto>,
    files: Vec<SharedFileDto>,
}

struct Inner {
    files: HashMap<String, SharedFileDto>,
    folders: HashMap<FolderId, FolderDto>,
    status: SharedFilesStatus,
    listing: Option<Pages>,
    /// Change events that arrived during a listing (applied after it, in order).
    buffered: Vec<FilesFrame>,
}

impl Inner {
    fn apply(&mut self, frame: FilesFrame) {
        match frame {
            FilesFrame::Upsert(file) => {
                self.files.insert(file.meta.media_id.clone(), file);
            }
            FilesFrame::Removed { media_id } => {
                self.files.remove(&media_id);
            }
            FilesFrame::FolderUpsert(folder) => {
                self.folders.insert(folder.folder_id, folder);
            }
            _ => {}
        }
    }
}

/// An open Shared Files stream.
pub struct SharedFiles {
    tx: mpsc::Sender<FilesFrame>,
    inner: Arc<Mutex<Inner>>,
    pending: Arc<Mutex<Pending>>,
    next_id: Arc<AtomicU64>,
    revision: watch::Receiver<u64>,
    tasks: Vec<JoinHandle<()>>,
}

impl SharedFiles {
    /// Open the Files stream on `conn` and request the first listing.
    pub async fn open(conn: &quinn::Connection) -> Result<Self, ClientError> {
        let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
        let _ = send.set_priority(mumina_net::STREAM_PRIORITY_BULK);
        write_stream_kind(&mut send, StreamKind::Files).await?;

        let (tx, mut rx) = mpsc::channel::<FilesFrame>(32);
        let inner = Arc::new(Mutex::new(Inner {
            files: HashMap::new(),
            folders: HashMap::new(),
            status: SharedFilesStatus::Loading,
            listing: None,
            buffered: Vec::new(),
        }));
        let pending: Arc<Mutex<Pending>> = Arc::new(Mutex::new(HashMap::new()));
        let next_id = Arc::new(AtomicU64::new(1));
        let (rev_tx, revision) = watch::channel(0u64);

        let writer = tokio::spawn(async move {
            while let Some(frame) = rx.recv().await {
                if write_cbor_frame(&mut send, &frame).await.is_err() {
                    break;
                }
            }
            let _ = send.finish();
        });

        let reader = {
            let inner = Arc::clone(&inner);
            let pending = Arc::clone(&pending);
            let next_id = Arc::clone(&next_id);
            let tx = tx.clone();
            tokio::spawn(async move {
                let end = loop {
                    match read_cbor_frame::<FilesFrame>(&mut recv).await {
                        Ok(Some(frame)) => {
                            let relist = on_frame(&inner, &pending, &rev_tx, frame);
                            if relist {
                                start_listing(&inner, &next_id, &tx);
                            }
                        }
                        Ok(None) => break "the server closed the Files stream".to_string(),
                        Err(err) => break err.to_string(),
                    }
                };
                {
                    let mut st = lock(&inner);
                    st.listing = None;
                    st.status = SharedFilesStatus::Failed(end);
                }
                for (_, waiter) in lock(&pending).drain() {
                    let _ = waiter.send(Err(ClientError::ChannelClosed));
                }
                rev_tx.send_modify(|r| *r += 1);
            })
        };

        let files = Self {
            tx,
            inner,
            pending,
            next_id,
            revision,
            tasks: vec![writer, reader],
        };
        start_listing(&files.inner, &files.next_id, &files.tx);
        Ok(files)
    }

    /// Current status and every listed file, newest first.
    #[must_use]
    pub fn files(&self) -> (SharedFilesStatus, Vec<SharedFileDto>) {
        let st = lock(&self.inner);
        let mut files: Vec<SharedFileDto> = st.files.values().cloned().collect();
        files.sort_by(|a, b| {
            b.created_at_unix_ms
                .cmp(&a.created_at_unix_ms)
                .then_with(|| a.meta.media_id.cmp(&b.meta.media_id))
        });
        (st.status.clone(), files)
    }

    /// Every folder, in no particular order.
    #[must_use]
    pub fn folders(&self) -> Vec<FolderDto> {
        lock(&self.inner).folders.values().cloned().collect()
    }

    /// One listed file.
    #[must_use]
    pub fn file(&self, media_id: &str) -> Option<SharedFileDto> {
        lock(&self.inner).files.get(media_id).cloned()
    }

    /// Bumped on every change to the list or the status.
    #[must_use]
    pub fn revision(&self) -> watch::Receiver<u64> {
        self.revision.clone()
    }

    /// False once the stream has failed.
    #[must_use]
    pub fn is_open(&self) -> bool {
        matches!(
            lock(&self.inner).status,
            SharedFilesStatus::Loading | SharedFilesStatus::Ready
        )
    }

    /// List everything again.
    pub fn refresh(&self) {
        start_listing(&self.inner, &self.next_id, &self.tx);
    }

    /// Publish an uploaded file of ours (or any, as an admin) to the library.
    pub async fn add_to_library(&self, media_id: String) -> Result<(), ClientError> {
        self.request(|request_id| FilesFrame::AddToLibrary {
            request_id,
            media_id,
        })
        .await
    }

    pub async fn rename(&self, media_id: String, filename: String) -> Result<(), ClientError> {
        self.request(|request_id| FilesFrame::Rename {
            request_id,
            media_id,
            filename,
        })
        .await
    }

    /// Take a file out of the library. The server deletes it unless a chat message carries it;
    /// with `from_chat` it is deleted from chat too.
    pub async fn remove(&self, media_id: String, from_chat: bool) -> Result<(), ClientError> {
        self.request(|request_id| FilesFrame::Remove {
            request_id,
            media_id,
            from_chat,
        })
        .await
    }

    pub async fn create_folder(
        &self,
        place: FilesPlace,
        name: String,
    ) -> Result<FolderDto, ClientError> {
        self.ask(|request_id| FilesFrame::CreateFolder {
            request_id,
            place,
            name,
        })
        .await?
        .ok_or_else(|| ClientError::Files("the server did not name the new folder".into()))
    }

    pub async fn rename_folder(
        &self,
        folder_id: FolderId,
        name: String,
    ) -> Result<(), ClientError> {
        self.request(|request_id| FilesFrame::RenameFolder {
            request_id,
            folder_id,
            name,
        })
        .await
    }

    pub async fn move_folder(
        &self,
        folder_id: FolderId,
        to: FilesPlace,
    ) -> Result<(), ClientError> {
        self.request(|request_id| FilesFrame::MoveFolder {
            request_id,
            folder_id,
            to,
        })
        .await
    }

    /// Delete a folder (see `FilesFrame::RemoveFolder` for what happens to its content).
    pub async fn remove_folder(
        &self,
        folder_id: FolderId,
        delete_files: bool,
    ) -> Result<(), ClientError> {
        self.request(|request_id| FilesFrame::RemoveFolder {
            request_id,
            folder_id,
            delete_files,
        })
        .await
    }

    /// Move files, however many. Files that were only posted in chat join the library.
    pub async fn move_files(
        &self,
        media_ids: Vec<String>,
        to: FilesPlace,
    ) -> Result<(), ClientError> {
        for ids in media_ids.chunks(MAX_FILES_PER_MOVE) {
            self.request(|request_id| FilesFrame::MoveFiles {
                request_id,
                media_ids: ids.to_vec(),
                to,
            })
            .await?;
        }
        Ok(())
    }

    async fn request(&self, make: impl FnOnce(u64) -> FilesFrame) -> Result<(), ClientError> {
        self.ask(make).await.map(drop)
    }

    async fn ask(&self, make: impl FnOnce(u64) -> FilesFrame) -> Answer {
        match lock(&self.inner).status {
            SharedFilesStatus::Failed(ref reason) => {
                return Err(ClientError::Files(reason.clone()));
            }
            SharedFilesStatus::Loading | SharedFilesStatus::Ready => {}
        }
        let request_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        lock(&self.pending).insert(request_id, tx);
        if self.tx.send(make(request_id)).await.is_err() {
            lock(&self.pending).remove(&request_id);
            return Err(ClientError::ChannelClosed);
        }
        match tokio::time::timeout(REQUEST_TIMEOUT, rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(ClientError::ChannelClosed),
            Err(_) => {
                lock(&self.pending).remove(&request_id);
                Err(ClientError::Files(
                    "timed out waiting for the server".into(),
                ))
            }
        }
    }
}

impl Drop for SharedFiles {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn start_listing(inner: &Mutex<Inner>, next_id: &AtomicU64, tx: &mpsc::Sender<FilesFrame>) {
    let request_id = next_id.fetch_add(1, Ordering::Relaxed);
    lock(inner).listing = Some(Pages {
        request_id,
        ..Pages::default()
    });
    // A full queue only delays the answer; the reader is never blocked on the writer.
    let tx = tx.clone();
    tokio::spawn(async move {
        let _ = tx.send(FilesFrame::List { request_id }).await;
    });
}

/// Apply one frame from the server. Returns true when the list must be fetched again.
fn on_frame(
    inner: &Mutex<Inner>,
    pending: &Mutex<Pending>,
    rev_tx: &watch::Sender<u64>,
    frame: FilesFrame,
) -> bool {
    let mut changed = false;
    let mut relist = false;
    {
        let mut st = lock(inner);
        match frame {
            FilesFrame::Listing {
                request_id,
                files,
                done,
            } => {
                if let Some(pages) = st.listing.as_mut()
                    && pages.request_id == request_id
                {
                    pages.files.extend(files);
                    if done {
                        let pages = st.listing.take().unwrap_or_default();
                        st.files = pages
                            .files
                            .into_iter()
                            .map(|f| (f.meta.media_id.clone(), f))
                            .collect();
                        st.folders = pages
                            .folders
                            .into_iter()
                            .map(|f| (f.folder_id, f))
                            .collect();
                        for event in std::mem::take(&mut st.buffered) {
                            st.apply(event);
                        }
                        st.status = SharedFilesStatus::Ready;
                        changed = true;
                    }
                }
            }
            FilesFrame::Folders {
                request_id,
                folders,
            } => {
                if let Some(pages) = st.listing.as_mut()
                    && pages.request_id == request_id
                {
                    pages.folders.extend(folders);
                }
            }
            event @ (FilesFrame::Upsert(_)
            | FilesFrame::Removed { .. }
            | FilesFrame::FolderUpsert(_)) => {
                if st.listing.is_some() {
                    st.buffered.push(event);
                } else {
                    st.apply(event);
                    changed = true;
                }
            }
            FilesFrame::Resync => {
                st.buffered.clear();
                relist = true;
            }
            FilesFrame::Done { request_id } => {
                drop(st);
                if let Some(waiter) = lock(pending).remove(&request_id) {
                    let _ = waiter.send(Ok(None));
                }
                return false;
            }
            FilesFrame::FolderCreated { request_id, folder } => {
                drop(st);
                if let Some(waiter) = lock(pending).remove(&request_id) {
                    let _ = waiter.send(Ok(Some(folder)));
                }
                return false;
            }
            FilesFrame::Error {
                request_id: Some(request_id),
                message,
            } => {
                if st
                    .listing
                    .as_ref()
                    .is_some_and(|pages| pages.request_id == request_id)
                {
                    st.listing = None;
                    st.buffered.clear();
                    st.status = SharedFilesStatus::Failed(message);
                    changed = true;
                } else {
                    drop(st);
                    if let Some(waiter) = lock(pending).remove(&request_id) {
                        let _ = waiter.send(Err(ClientError::Files(message)));
                    }
                    return false;
                }
            }
            FilesFrame::Error {
                request_id: None,
                message,
            } => tracing::warn!("Files stream error: {message}"),
            FilesFrame::List { .. }
            | FilesFrame::AddToLibrary { .. }
            | FilesFrame::Rename { .. }
            | FilesFrame::Remove { .. }
            | FilesFrame::CreateFolder { .. }
            | FilesFrame::RenameFolder { .. }
            | FilesFrame::MoveFolder { .. }
            | FilesFrame::RemoveFolder { .. }
            | FilesFrame::MoveFiles { .. } => {}
        }
    }
    if changed {
        rev_tx.send_modify(|r| *r += 1);
    }
    relist
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use mumina_net::{
        PinnedFingerprintPolicy, bind_client_endpoint_for, bind_server_endpoint,
        build_server_config, build_tofu_client_config, generate_self_signed_cert,
    };

    use super::*;

    #[tokio::test]
    async fn closed_listing_reports_stream_failure() {
        let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
        let fingerprint = cert.fingerprint_sha256;
        let server_cfg =
            build_server_config(cert.cert_der.clone(), cert.key_pkcs8_der.clone()).expect("cfg");
        let server_ep =
            bind_server_endpoint(SocketAddr::from(([127, 0, 0, 1], 0)), server_cfg).expect("bind");
        let addr = server_ep.local_addr().expect("addr");
        let server = tokio::spawn(async move {
            let conn = server_ep
                .accept()
                .await
                .expect("incoming")
                .await
                .expect("handshake");
            let (send, mut recv) = conn.accept_bi().await.expect("accept_bi");
            let mut kind = [0u8; 1];
            recv.read_exact(&mut kind).await.expect("kind");
            assert_eq!(kind[0], StreamKind::Files.as_u8());
            drop((send, recv));
            conn.closed().await;
        });

        let client_cfg = build_tofu_client_config(Arc::new(PinnedFingerprintPolicy {
            expected_sha256: fingerprint,
        }))
        .expect("client cfg");
        let client_ep = bind_client_endpoint_for(addr, client_cfg).expect("client ep");
        let conn = client_ep
            .connect(addr, "localhost")
            .expect("connect")
            .await
            .expect("handshake");

        let files = SharedFiles::open(&conn).await.expect("open");
        let mut revision = files.revision();
        tokio::time::timeout(Duration::from_secs(5), async {
            while files.files().0 == SharedFilesStatus::Loading {
                revision.changed().await.expect("revision");
            }
        })
        .await
        .expect("status settles");
        let SharedFilesStatus::Failed(reason) = files.files().0 else {
            panic!("expected failure")
        };
        assert!(!files.is_open());
        let err = files
            .add_to_library("ab".repeat(16))
            .await
            .expect_err("closed stream");
        assert!(err.to_string().contains(&reason), "{err}");

        conn.close(0u32.into(), b"done");
        let _ = tokio::time::timeout(Duration::from_secs(2), server).await;
    }
}
