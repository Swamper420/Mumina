//! Reliable broadcasts share each session's FIFO with its direct replies.
//! A writer that has exhausted its entire backlog must reconnect to resync.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mumina_protocol::{AccountId, ChannelId, ChatFrame, ControlMessage, SocialEvent};
use tokio::sync::{Notify, mpsc};

use super::ActiveSession;
use crate::transport::PeerConn;

#[derive(Clone)]
pub struct ControlTarget {
    conn: PeerConn,
    tx: mpsc::Sender<ControlMessage>,
}

impl ActiveSession {
    pub(crate) fn control_target(&self) -> ControlTarget {
        ControlTarget {
            conn: self.conn.clone(),
            tx: self.control_tx.clone(),
        }
    }
}

impl ControlTarget {
    pub(crate) fn send(&self, message: ControlMessage) {
        offer(&self.tx, message, || {
            self.conn.close(b"control queue full, reconnect to resync")
        });
    }
}

#[derive(Clone)]
pub struct ChatTarget {
    conn: PeerConn,
    tx: mpsc::Sender<ChatFrame>,
    pub(crate) typing: Arc<Typing>,
}

impl ChatTarget {
    pub(super) fn new(conn: PeerConn, tx: mpsc::Sender<ChatFrame>, typing: Arc<Typing>) -> Self {
        Self { conn, tx, typing }
    }

    pub(crate) fn send(&self, frame: ChatFrame) {
        if let ChatFrame::Social(SocialEvent::Typing {
            channel_id, pubkey, ..
        }) = &frame
        {
            self.typing.push((*channel_id, *pubkey), frame);
        } else {
            if let ChatFrame::MessageBroadcast(message) = &frame {
                // The writer sends messages first, so a waiting "is typing" would follow the
                // message it announced.
                self.typing
                    .forget((message.channel_id, message.sender_pubkey));
            }
            offer(&self.tx, frame, || {
                self.conn.close(b"chat queue full, reconnect to resync")
            });
        }
    }
}

fn offer<T>(tx: &mpsc::Sender<T>, value: T, on_full: impl FnOnce()) {
    // Closed means the stream is already gone. Never start a detached send
    // for a full queue, since that could overtake a later event.
    if matches!(tx.try_send(value), Err(mpsc::error::TrySendError::Full(_))) {
        on_full();
    }
}

/// Queue slots that replies of many frames leave free for broadcasts.
const BROADCAST_RESERVE: usize = 64;

/// Queue one frame of a long reply. A broadcast closes the connection when the queue is full, so
/// a client loading hundreds of emojis must not fill it. `false` once the writer is gone.
pub(crate) async fn send_bulk<T>(tx: &mpsc::Sender<T>, value: T) -> bool {
    while tx.capacity() < BROADCAST_RESERVE {
        if tx.is_closed() {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tx.send(value).await.is_ok()
}

/// Keep only the newest typing state per channel and account, separately
/// from the reliable queue. Clients expire stale indicators automatically.
#[derive(Default)]
pub(crate) struct Typing {
    pending: Mutex<HashMap<(ChannelId, AccountId), ChatFrame>>,
    ready: Notify,
}

impl Typing {
    fn push(&self, key: (ChannelId, AccountId), frame: ChatFrame) {
        let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        if pending.len() < 128 || pending.contains_key(&key) {
            pending.insert(key, frame);
            self.ready.notify_one();
        }
    }

    fn forget(&self, key: (ChannelId, AccountId)) {
        let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        pending.remove(&key);
    }

    pub(crate) async fn recv(&self) -> ChatFrame {
        loop {
            self.ready.notified().await;
            let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(key) = pending.keys().next().copied() {
                let frame = pending.remove(&key).expect("key in locked map");
                if !pending.is_empty() {
                    self.ready.notify_one();
                }
                return frame;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stalled_recipient_does_not_delay_or_reorder_healthy_queues() {
        let (slow, _stalled) = mpsc::channel(1);
        let (a, mut a_rx) = mpsc::channel(4);
        let (b, mut b_rx) = mpsc::channel(4);
        let mut resync = false;
        for id in 1..=4 {
            offer(&slow, id, || resync = true);
            offer(&a, id, || panic!("a stalled"));
            offer(&b, id, || panic!("b stalled"));
        }
        assert!(resync);
        for id in 1..=4 {
            assert_eq!(a_rx.try_recv(), Ok(id));
            assert_eq!(b_rx.try_recv(), Ok(id));
        }
    }

    #[tokio::test]
    async fn long_replies_leave_room_for_broadcasts_and_end_with_the_writer() {
        let (tx, mut rx) = mpsc::channel(128);
        let bulk = tx.clone();
        let reply = tokio::spawn(async move {
            for id in 0..300 {
                if !send_bulk(&bulk, id).await {
                    return id;
                }
            }
            300
        });
        // Nobody reads yet, so the reply stops at the reserve.
        tokio::time::timeout(Duration::from_secs(5), async {
            while tx.capacity() >= BROADCAST_RESERVE {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .expect("the reply fills its share");
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(tx.capacity(), BROADCAST_RESERVE - 1);
        for id in 1000..1000 + BROADCAST_RESERVE as i32 - 1 {
            offer(&tx, id, || panic!("a broadcast found the queue full"));
        }
        for id in 0..65 {
            assert_eq!(rx.recv().await, Some(id));
        }
        drop(rx);
        let sent = tokio::time::timeout(Duration::from_secs(5), reply).await;
        assert!(sent.expect("the reply ends").unwrap() < 300);
    }

    #[tokio::test]
    async fn coalesce_typing_by_channel_and_sender() {
        let inbox = Typing::default();
        for typing in [true, false] {
            for channel_id in [1, 2] {
                inbox.push(
                    (channel_id, [0; 32]),
                    ChatFrame::Social(SocialEvent::Typing {
                        channel_id,
                        pubkey: [0; 32],
                        nickname: "Alice".into(),
                        typing,
                    }),
                );
            }
        }
        for _ in 0..2 {
            assert!(matches!(
                inbox.recv().await,
                ChatFrame::Social(SocialEvent::Typing { typing: false, .. })
            ));
        }
        assert!(inbox.pending.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_message_takes_back_its_senders_typing_notice() {
        let inbox = Typing::default();
        for sender in [[1; 32], [2; 32]] {
            inbox.push(
                (1, sender),
                ChatFrame::Social(SocialEvent::Typing {
                    channel_id: 1,
                    pubkey: sender,
                    nickname: "Someone".into(),
                    typing: true,
                }),
            );
        }
        inbox.forget((1, [1; 32]));
        let ChatFrame::Social(SocialEvent::Typing { pubkey, .. }) = inbox.recv().await else {
            panic!("expected a typing notice");
        };
        assert_eq!(pubkey, [2; 32]);
        assert!(inbox.pending.lock().unwrap().is_empty());
    }
}
