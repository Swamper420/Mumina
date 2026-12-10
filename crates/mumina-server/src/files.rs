//! `StreamKind::Files`: the Shared Files library. Answers list / add / rename / remove requests
//! and forwards the store's change feed to the client for as long as the stream stays open.

use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{FilesFrame, PublicKeyBytes};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;
use tracing::debug;

use crate::store::ServerStore;

pub async fn handle_files_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    pubkey: PublicKeyBytes,
    is_admin: bool,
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
            if write_cbor_frame(&mut send, &frame).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    });

    while let Ok(Some(frame)) = read_cbor_frame::<FilesFrame>(&mut recv).await {
        let replies = answer(frame, pubkey, is_admin, &store).await;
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
    pubkey: PublicKeyBytes,
    is_admin: bool,
    store: &ServerStore,
) -> Vec<FilesFrame> {
    let error = |request_id: u64, err: crate::config::ServerError| FilesFrame::Error {
        request_id: Some(request_id),
        message: err.to_string(),
    };
    match frame {
        FilesFrame::List { request_id } => match store.list_shared_files().await {
            Ok(pages) => {
                let last = pages.len().saturating_sub(1);
                pages
                    .into_iter()
                    .enumerate()
                    .map(|(i, files)| FilesFrame::Listing {
                        request_id,
                        files,
                        done: i == last,
                    })
                    .collect()
            }
            Err(err) => vec![error(request_id, err)],
        },
        FilesFrame::AddToLibrary {
            request_id,
            media_id,
        } => match store.add_to_library(media_id, pubkey, is_admin).await {
            Ok(_) => vec![FilesFrame::Done { request_id }],
            Err(err) => vec![error(request_id, err)],
        },
        FilesFrame::Rename {
            request_id,
            media_id,
            filename,
        } => match store
            .rename_shared_file(media_id, pubkey, is_admin, filename)
            .await
        {
            Ok(_) => vec![FilesFrame::Done { request_id }],
            Err(err) => vec![error(request_id, err)],
        },
        FilesFrame::Remove {
            request_id,
            media_id,
        } => match store.remove_from_library(media_id, pubkey, is_admin).await {
            Ok(_) => vec![FilesFrame::Done { request_id }],
            Err(err) => vec![error(request_id, err)],
        },
        other => {
            debug!(?other, "ignoring a server-only Files frame from a client");
            Vec::new()
        }
    }
}
