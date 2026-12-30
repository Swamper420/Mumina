//! `StreamKind::Files`: the Shared Files library. Answers list / add / rename / move / remove
//! requests for files and folders, and forwards the store's change feed to the client for as long as the stream stays open.

use std::sync::Arc;

use mumina_protocol::{AccountId, FilesFrame, SessionId};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{RwLock, mpsc};
use tracing::debug;

use crate::config::ServerError;
use crate::server::chat::broadcast_chat;
use crate::state::ServerState;
use crate::store::ServerStore;
use crate::transport::{PeerRecv, PeerSend};

pub async fn handle_files_stream(
    mut send: PeerSend,
    mut recv: PeerRecv,
    session_id: SessionId,
    account: AccountId,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
) {
    // Subscribe before answering anything, so no change between a listing and the events after
    // it is lost (replaying an older event is harmless: newer ones follow it).
    let mut events = store.subscribe_library();
    let (reply_tx, mut reply_rx) = mpsc::channel::<FilesFrame>(16);

    let writer = tokio::spawn(async move {
        loop {
            let frame = tokio::select! {
                biased;
                reply = reply_rx.recv() => match reply {
                    Some(frame) => frame,
                    None => break,
                },
                event = events.recv() => match event {
                    Ok(frame) => frame,
                    Err(RecvError::Lagged(_)) => FilesFrame::Resync,
                    Err(RecvError::Closed) => break,
                },
            };
            if send.write_cbor_frame(&frame).await.is_err() {
                break;
            }
        }
        send.finish().await;
    });

    while let Ok(Some(frame)) = recv.read_cbor_frame::<FilesFrame>().await {
        // Looked up each time: the role can change, and a kicked session has no say.
        let is_admin = match state.read().await.sessions.get(&session_id) {
            Some(session) => session.peer.is_admin,
            None => break,
        };
        let replies = answer(frame, account, is_admin, &store, &state).await;
        for reply in replies {
            if reply_tx.send(reply).await.is_err() {
                break;
            }
        }
    }

    drop(reply_tx);
    writer.abort();
}

async fn answer(
    frame: FilesFrame,
    account: AccountId,
    is_admin: bool,
    store: &ServerStore,
    state: &RwLock<ServerState>,
) -> Vec<FilesFrame> {
    let done = |request_id: u64, result: Result<(), ServerError>| match result {
        Ok(()) => vec![FilesFrame::Done { request_id }],
        Err(err) => vec![FilesFrame::Error {
            request_id: Some(request_id),
            message: match err {
                ServerError::Store(reason) => reason,
                err => err.to_string(),
            },
        }],
    };
    match frame {
        FilesFrame::List { request_id } => match list(request_id, store).await {
            Ok(pages) => pages,
            Err(err) => done(request_id, Err(err)),
        },
        FilesFrame::AddToLibrary {
            request_id,
            media_id,
        } => {
            let result = store.add_to_library(media_id, account, is_admin).await;
            done(request_id, result.map(drop))
        }
        FilesFrame::Rename {
            request_id,
            media_id,
            filename,
        } => {
            let result = store
                .rename_shared_file(media_id, account, is_admin, filename)
                .await;
            done(request_id, result.map(drop))
        }
        FilesFrame::Remove {
            request_id,
            media_id,
            from_chat: false,
        } => {
            let result = store.remove_from_library(media_id, account, is_admin).await;
            done(request_id, result.map(drop))
        }
        FilesFrame::Remove {
            request_id,
            media_id,
            from_chat: true,
        } => match store.delete_shared_file(media_id, account, is_admin).await {
            Ok(changes) => {
                let targets = state.read().await.all_chat_txs();
                for change in changes {
                    broadcast_chat(&targets, change).await;
                }
                done(request_id, Ok(()))
            }
            Err(err) => done(request_id, Err(err)),
        },
        FilesFrame::CreateFolder {
            request_id,
            place,
            name,
        } => match store.create_folder(place, name, account).await {
            Ok(folder) => vec![FilesFrame::FolderCreated { request_id, folder }],
            Err(err) => done(request_id, Err(err)),
        },
        FilesFrame::RenameFolder {
            request_id,
            folder_id,
            name,
        } => {
            let result = store.rename_folder(folder_id, name, account, is_admin);
            done(request_id, result.await)
        }
        FilesFrame::MoveFolder {
            request_id,
            folder_id,
            to,
        } => {
            let result = store.move_folder(folder_id, to, account, is_admin);
            done(request_id, result.await)
        }
        FilesFrame::RemoveFolder {
            request_id,
            folder_id,
            delete_files,
        } => {
            let result = store.remove_folder(folder_id, delete_files, account, is_admin);
            done(request_id, result.await)
        }
        FilesFrame::MoveFiles {
            request_id,
            media_ids,
            to,
        } => {
            let result = store.move_files(media_ids, to, account, is_admin);
            done(request_id, result.await)
        }
        other => {
            debug!(?other, "ignoring a server-only Files frame from a client");
            Vec::new()
        }
    }
}

/// The folders, then the files.
async fn list(request_id: u64, store: &ServerStore) -> Result<Vec<FilesFrame>, ServerError> {
    let folders = store.list_folders().await?;
    let pages = store.list_shared_files().await?;
    let last = pages.len().saturating_sub(1);
    let folders = folders.into_iter().map(|folders| FilesFrame::Folders {
        request_id,
        folders,
    });
    let files = pages
        .into_iter()
        .enumerate()
        .map(|(i, files)| FilesFrame::Listing {
            request_id,
            files,
            done: i == last,
        });
    Ok(folders.chain(files).collect())
}
