//! Dedicated bidirectional `StreamKind::Chat` reader/writer tasks.

use std::collections::HashMap;
use std::sync::Arc;

use mumina_net::{read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{ChatFrame, StreamKind};
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio::task::JoinHandle;

use super::super::types::{
    ChatHistoryPageRaw, PendingEditHistoryMap, PendingHistoryMap, PendingPosts, SessionEvent,
};
use crate::ClientError;

pub(super) struct ChatStreamHandles {
    pub(super) chat_tx: mpsc::Sender<ChatFrame>,
    pub(super) pending_posts: Arc<Mutex<PendingPosts>>,
    pub(super) pending_history: Arc<Mutex<PendingHistoryMap>>,
    pub(super) pending_edit_history: Arc<Mutex<PendingEditHistoryMap>>,
    pub(super) ready_rx: oneshot::Receiver<()>,
    pub(super) writer_task: JoinHandle<()>,
    pub(super) reader_task: JoinHandle<()>,
}

pub(super) async fn open_chat_stream(
    conn: &mumina_net::quinn::Connection,
    event_tx: &mpsc::Sender<SessionEvent>,
) -> Result<ChatStreamHandles, ClientError> {
    let (mut chat_send, mut chat_recv) =
        conn.open_bi().await.map_err(mumina_net::NetError::from)?;
    write_stream_kind(&mut chat_send, StreamKind::Chat).await?;

    let (chat_tx, mut chat_rx) = mpsc::channel::<ChatFrame>(128);
    let pending_history: Arc<Mutex<PendingHistoryMap>> = Arc::new(Mutex::new(HashMap::new()));
    let pending_edit_history: Arc<Mutex<PendingEditHistoryMap>> =
        Arc::new(Mutex::new(HashMap::new()));

    let writer_conn = conn.clone();
    let writer_task = tokio::spawn(async move {
        while let Some(frame) = chat_rx.recv().await {
            if write_cbor_frame(&mut chat_send, &frame).await.is_err() {
                writer_conn.close(0u32.into(), b"chat write failed");
                break;
            }
        }
        let _ = chat_send.finish();
    });

    let pending_posts = Arc::new(Mutex::new(PendingPosts::new()));
    let receipts = pending_posts.clone();
    let chat_events = event_tx.clone();
    let chat_pending = Arc::clone(&pending_history);
    let edit_history_pending = Arc::clone(&pending_edit_history);
    // The server attaches the chat stream before sending its initial burst
    // (avatars, emoji catalog, read state). Waiting for the first frame guarantees
    // the peer will receive live chat broadcasts as soon as `connect()` returns.
    let (chat_ready_tx, ready_rx) = oneshot::channel::<()>();
    let mut chat_ready_tx = Some(chat_ready_tx);
    let reader_conn = conn.clone();
    let reader_task = tokio::spawn(async move {
        while let Ok(Some(frame)) = read_cbor_frame::<ChatFrame>(&mut chat_recv).await {
            if let Some(tx) = chat_ready_tx.take() {
                let _ = tx.send(());
            }
            match frame {
                ChatFrame::Social(event) => {
                    let _ = chat_events.send(SessionEvent::Social(event)).await;
                }
                ChatFrame::Committed {
                    request_id,
                    message_id,
                } => {
                    if let Some(tx) = receipts.lock().await.remove(&request_id) {
                        let _ = tx.send(Ok(message_id));
                    }
                }
                ChatFrame::PinChanged {
                    channel_id,
                    message_id,
                    pinned,
                } => {
                    let _ = chat_events
                        .send(SessionEvent::PinChanged {
                            channel_id,
                            message_id,
                            pinned,
                        })
                        .await;
                }
                ChatFrame::AvatarChanged { pubkey, rgba } => {
                    let _ = chat_events
                        .send(SessionEvent::AvatarChanged {
                            fingerprint: mumina_crypto::format_pubkey_fingerprint(&pubkey),
                            rgba,
                        })
                        .await;
                }
                ChatFrame::MessageBroadcast(msg) => {
                    let _ = chat_events.send(SessionEvent::ChatMessage(msg)).await;
                }
                ChatFrame::MessageUpdated(msg) => {
                    let _ = chat_events
                        .send(SessionEvent::ChatMessageUpdated(msg))
                        .await;
                }
                ChatFrame::MessageDeleted {
                    channel_id,
                    message_id,
                    deleted_at_unix_ms,
                } => {
                    let _ = chat_events
                        .send(SessionEvent::ChatMessageDeleted {
                            channel_id,
                            message_id,
                            deleted_at_unix_ms,
                        })
                        .await;
                }
                ChatFrame::HistoryPage {
                    request_id,
                    channel_id,
                    messages,
                    has_more,
                } => {
                    if let Some(waiter) = chat_pending.lock().await.remove(&request_id) {
                        let _ = waiter.send(Ok(ChatHistoryPageRaw {
                            channel_id,
                            messages,
                            has_more,
                        }));
                    }
                }
                ChatFrame::EditHistory {
                    request_id, edits, ..
                } => {
                    if let Some(waiter) = edit_history_pending.lock().await.remove(&request_id) {
                        let _ = waiter.send(Ok(edits));
                    }
                }
                ChatFrame::Error {
                    request_id: Some(req_id),
                    message,
                } => {
                    if let Some(tx) = receipts.lock().await.remove(&req_id) {
                        let _ = tx.send(Err(ClientError::ChatError(message)));
                    } else if let Some(waiter) = chat_pending.lock().await.remove(&req_id) {
                        let _ = waiter.send(Err(ClientError::ChatError(message)));
                    } else if let Some(waiter) = edit_history_pending.lock().await.remove(&req_id) {
                        let _ = waiter.send(Err(ClientError::ChatError(message)));
                    }
                }
                ChatFrame::Error {
                    request_id: None,
                    message,
                } => {
                    let _ = chat_events.send(SessionEvent::ChatError { message }).await;
                }
                _ => {}
            }
        }

        // Chat has no independent resume handshake. Trigger the normal
        // disconnect path instead of leaving a half-connected client.
        reader_conn.close(0u32.into(), b"chat stream ended");
        receipts.lock().await.clear();
        let mut pending = chat_pending.lock().await;
        for (_, waiter) in pending.drain() {
            let _ = waiter.send(Err(ClientError::ChannelClosed));
        }
        let mut edit_pending = edit_history_pending.lock().await;
        for (_, waiter) in edit_pending.drain() {
            let _ = waiter.send(Err(ClientError::ChannelClosed));
        }
    });

    Ok(ChatStreamHandles {
        chat_tx,
        pending_posts,
        pending_history,
        pending_edit_history,
        ready_rx,
        writer_task,
        reader_task,
    })
}
