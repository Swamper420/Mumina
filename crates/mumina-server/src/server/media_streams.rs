//! Chunked, resumable media upload and ranged download stream handlers.

use std::sync::Arc;
use std::time::Duration;

use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{
    ChunkUploadAck, ChunkUploadHeader, ChunkedDownloadRequest, ChunkedDownloadResponse,
    ChunkedUploadInit, ChunkedUploadInitResponse, PublicKeyBytes,
};
use tokio::sync::RwLock;
use tracing::warn;

use crate::state::ServerState;
use crate::store::{OpenedMediaBlob, ServerStore};

pub(super) async fn handle_media_upload_chunked_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    pubkey: PublicKeyBytes,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
) {
    let req = match read_cbor_frame::<ChunkedUploadInit>(&mut recv).await {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(err) => {
            let _ = write_cbor_frame(
                &mut send,
                &ChunkedUploadInitResponse::Err {
                    reason: format!("invalid chunked upload init: {err}"),
                },
            )
            .await;
            let _ = send.finish();
            return;
        }
    };

    if !state.read().await.has_channel(req.channel_id) {
        let _ = write_cbor_frame(
            &mut send,
            &ChunkedUploadInitResponse::Err {
                reason: format!("unknown channel_id {}", req.channel_id),
            },
        )
        .await;
        let _ = send.finish();
        let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
        return;
    }

    let init_resp = match store.init_chunked_upload(pubkey, req).await {
        Ok(resp) => resp,
        Err(err) => ChunkedUploadInitResponse::Err {
            reason: err.to_string(),
        },
    };

    if write_cbor_frame(&mut send, &init_resp).await.is_err() {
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
            let _ = send.finish();
            let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
            return;
        }
    };

    let mut finished = false;
    let mut discard_on_exit = false;

    loop {
        let header = match read_cbor_frame::<ChunkUploadHeader>(&mut recv).await {
            Ok(Some(h)) => h,
            Err(mumina_net::NetError::ReadExact(quinn::ReadExactError::ReadError(
                quinn::ReadError::Reset(code),
            ))) if code == mumina_protocol::UPLOAD_CANCELLED.into() => {
                discard_on_exit = true;
                break;
            }
            Ok(None) | Err(_) => break,
        };
        if header.len == 0 || header.len > chunk_size {
            let _ = write_cbor_frame(
                &mut send,
                &ChunkUploadAck::Err {
                    reason: format!("invalid chunk length {} (max {chunk_size})", header.len),
                },
            )
            .await;
            discard_on_exit = true;
            break;
        }
        let payload = match read_exact_chunk(&mut recv, header.len as usize).await {
            Ok(Some(buf)) => buf,
            Err(quinn::ReadError::Reset(code))
                if code == mumina_protocol::UPLOAD_CANCELLED.into() =>
            {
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
        if write_cbor_frame(&mut send, &ack).await.is_err() || done {
            break;
        }
    }

    if !finished {
        store
            .release_chunked_upload(upload_id, discard_on_exit)
            .await;
    }
    let _ = send.finish();
    let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
}

pub(super) async fn handle_media_download_chunked_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    store: ServerStore,
) {
    let mut cached: Option<(String, OpenedMediaBlob)> = None;

    while let Ok(Some(req)) = read_cbor_frame::<ChunkedDownloadRequest>(&mut recv).await {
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
                if write_cbor_frame(
                    &mut send,
                    &ChunkedDownloadResponse::Err {
                        reason: err.to_string(),
                    },
                )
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
                    if write_cbor_frame(
                        &mut send,
                        &ChunkedDownloadResponse::Err {
                            reason: err.to_string(),
                        },
                    )
                    .await
                    .is_err()
                    {
                        return;
                    }
                    continue;
                }
            };

        if write_cbor_frame(
            &mut send,
            &ChunkedDownloadResponse::Ok {
                meta: blob.meta.clone(),
                content_sha256: blob.content_sha256,
                offset: req.offset,
                length,
                chunk_size,
            },
        )
        .await
        .is_err()
        {
            return;
        }

        while let Some(chunk_res) = rx.recv().await {
            match chunk_res {
                Ok((header, bytes)) => {
                    if write_cbor_frame(&mut send, &header).await.is_err()
                        || send.write_all(&bytes).await.is_err()
                    {
                        return;
                    }
                }
                Err(err) => {
                    warn!(error = %err, "aborting chunked download stream due to decrypt/read error");
                    let _ = send.reset(1u32.into());
                    return;
                }
            }
        }
    }

    let _ = send.finish();
    let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
}

async fn read_exact_chunk(
    recv: &mut quinn::RecvStream,
    target_len: usize,
) -> Result<Option<Vec<u8>>, quinn::ReadError> {
    let mut buf = vec![0u8; target_len];
    let mut filled = 0;
    while filled < target_len {
        match recv.read(&mut buf[filled..]).await? {
            Some(n) => filled += n,
            None => return Ok(None),
        }
    }
    Ok(Some(buf))
}
