//! Chunked, resumable media upload and ranged download stream handlers.

use std::sync::Arc;
use std::time::Duration;

use mumina_protocol::{
    ChunkUploadAck, ChunkUploadHeader, ChunkedDownloadRequest, ChunkedDownloadResponse,
    ChunkedUploadInit, ChunkedUploadInitResponse, PublicKeyBytes,
};
use tokio::sync::RwLock;
use tracing::warn;

use crate::state::ServerState;
use crate::store::{OpenedMediaBlob, ServerStore};
use crate::transport::{PeerRecv, PeerSend, StreamReadError};

pub(crate) async fn handle_media_upload_chunked_stream(
    mut send: PeerSend,
    mut recv: PeerRecv,
    pubkey: PublicKeyBytes,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
) {
    let req = match recv.read_cbor_frame::<ChunkedUploadInit>().await {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(err) => {
            let _ = send
                .write_cbor_frame(&ChunkedUploadInitResponse::Err {
                    reason: format!("invalid chunked upload init: {err}"),
                })
                .await;
            send.finish().await;
            return;
        }
    };

    if !state.read().await.has_channel(req.channel_id) {
        let _ = send
            .write_cbor_frame(&ChunkedUploadInitResponse::Err {
                reason: format!("unknown channel_id {}", req.channel_id),
            })
            .await;
        send.finish().await;
        send.wait_stopped(Duration::from_secs(2)).await;
        return;
    }

    let init_resp = match store.init_chunked_upload(pubkey, req).await {
        Ok(resp) => resp,
        Err(err) => ChunkedUploadInitResponse::Err {
            reason: err.to_string(),
        },
    };

    if send.write_cbor_frame(&init_resp).await.is_err() {
        if let ChunkedUploadInitResponse::Ready { upload_id, .. } = init_resp {
            store.release_chunked_upload(upload_id, false).await;
        }
        return;
    }

    let (upload_id, chunk_size) = match init_resp {
        ChunkedUploadInitResponse::Ready {
            upload_id,
            chunk_size,
            ..
        } => (upload_id, chunk_size),
        ChunkedUploadInitResponse::Deduplicated(_) | ChunkedUploadInitResponse::Err { .. } => {
            send.finish().await;
            send.wait_stopped(Duration::from_secs(2)).await;
            return;
        }
    };

    let mut finished = false;
    let mut discard_on_exit = false;

    loop {
        let header = match recv.read_cbor_frame::<ChunkUploadHeader>().await {
            Ok(Some(h)) => h,
            Err(StreamReadError::UploadCancelled) => {
                discard_on_exit = true;
                break;
            }
            Ok(None) | Err(_) => break,
        };
        if header.len == 0 || header.len > chunk_size {
            let _ = send
                .write_cbor_frame(&ChunkUploadAck::Err {
                    reason: format!("invalid chunk length {} (max {chunk_size})", header.len),
                })
                .await;
            discard_on_exit = true;
            break;
        }
        let payload = match recv.read_exact_chunk(header.len as usize).await {
            Ok(Some(buf)) => buf,
            Err(StreamReadError::UploadCancelled) => {
                discard_on_exit = true;
                break;
            }
            Ok(None) | Err(_) => break,
        };
        let ack = match store
            .append_upload_chunk(
                upload_id.clone(),
                header.offset,
                header.chunk_sha256,
                payload,
            )
            .await
        {
            Ok(ack) => ack,
            Err(err) => ChunkUploadAck::Err {
                reason: err.to_string(),
            },
        };
        let done = matches!(
            ack,
            ChunkUploadAck::Complete(_) | ChunkUploadAck::Err { .. }
        );
        if matches!(ack, ChunkUploadAck::Complete(_)) {
            finished = true;
        } else if matches!(ack, ChunkUploadAck::Err { .. }) {
            discard_on_exit = true;
        }
        if send.write_cbor_frame(&ack).await.is_err() || done {
            break;
        }
    }

    if !finished {
        store
            .release_chunked_upload(upload_id, discard_on_exit)
            .await;
    }
    send.finish().await;
    send.wait_stopped(Duration::from_secs(2)).await;
}

pub(crate) async fn handle_media_download_chunked_stream(
    mut send: PeerSend,
    mut recv: PeerRecv,
    store: ServerStore,
) {
    let mut cached: Option<(String, OpenedMediaBlob)> = None;

    while let Ok(Some(req)) = recv.read_cbor_frame::<ChunkedDownloadRequest>().await {
        let blob_ref = match &cached {
            Some((id, blob)) if id == &req.media_id => Ok(blob),
            _ => match store.open_media_blob(req.media_id.clone()).await {
                Ok(opened) => {
                    cached = Some((req.media_id.clone(), opened));
                    Ok(&cached.as_ref().expect("just inserted").1)
                }
                Err(err) => Err(err),
            },
        };

        let blob = match blob_ref {
            Ok(b) => b,
            Err(err) => {
                if send
                    .write_cbor_frame(&ChunkedDownloadResponse::Err {
                        reason: err.to_string(),
                    })
                    .await
                    .is_err()
                {
                    return;
                }
                continue;
            }
        };

        let (length, chunk_size, mut rx) =
            match blob.stream_range(req.offset, req.max_len, req.chunk_size) {
                Ok(v) => v,
                Err(err) => {
                    if send
                        .write_cbor_frame(&ChunkedDownloadResponse::Err {
                            reason: err.to_string(),
                        })
                        .await
                        .is_err()
                    {
                        return;
                    }
                    continue;
                }
            };

        if send
            .write_cbor_frame(&ChunkedDownloadResponse::Ok {
                meta: blob.meta.clone(),
                content_sha256: blob.content_sha256,
                offset: req.offset,
                length,
                chunk_size,
            })
            .await
            .is_err()
        {
            return;
        }

        while let Some(chunk_res) = rx.recv().await {
            match chunk_res {
                Ok((header, bytes)) => {
                    if send.write_cbor_frame(&header).await.is_err()
                        || send.write_all(&bytes).await.is_err()
                    {
                        return;
                    }
                }
                Err(err) => {
                    warn!(error = %err, "aborting chunked download stream due to decrypt/read error");
                    send.reset(1);
                    return;
                }
            }
        }
    }

    send.finish().await;
    send.wait_stopped(Duration::from_secs(2)).await;
}
