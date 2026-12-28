//! Clients that watch the list of open rooms (races, Draw & Guess).
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use mumina_net::{quinn, write_cbor_frame};
use mumina_protocol::SessionId;
use serde::Serialize;
use tokio::sync::watch;

/// How long changes to the room list are gathered before watchers hear of them.
const COALESCE: Duration = Duration::from_millis(250);
/// One stream is enough; the second covers a client replacing its own.
const MAX_PER_SESSION: u8 = 2;

pub(crate) struct RoomList {
    changed: watch::Sender<()>,
    watches: Mutex<HashMap<SessionId, u8>>,
}

/// Holds one of a session's places among the watchers.
struct Slot<'a> {
    list: &'a RoomList,
    id: SessionId,
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut watches = self
            .list
            .watches
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = watches.get_mut(&self.id) {
            *n -= 1;
            if *n == 0 {
                watches.remove(&self.id);
            }
        }
    }
}

impl RoomList {
    pub(crate) fn new() -> Self {
        Self {
            changed: watch::channel(()).0,
            watches: Mutex::default(),
        }
    }

    /// For a room to report that it looks different in the list.
    pub(crate) fn sender(&self) -> watch::Sender<()> {
        self.changed.clone()
    }

    pub(crate) fn changed(&self) {
        self.changed.send_replace(());
    }

    fn slot(&self, id: SessionId) -> Option<Slot<'_>> {
        let mut watches = self.watches.lock().unwrap_or_else(PoisonError::into_inner);
        let n = watches.entry(id).or_default();
        if *n >= MAX_PER_SESSION {
            return None;
        }
        *n += 1;
        Some(Slot { list: self, id })
    }

    /// Send what `list` returns now and after every change until the client closes the stream.
    /// A slow client skips lists in between.
    pub(crate) async fn serve<T, F>(
        &self,
        mut send: quinn::SendStream,
        id: SessionId,
        list: impl Fn() -> F,
    ) where
        T: Serialize,
        F: Future<Output = T>,
    {
        let Some(_slot) = self.slot(id) else {
            return;
        };
        let mut changes = self.changed.subscribe();
        loop {
            changes.borrow_and_update();
            let rooms = list().await;
            if write_cbor_frame(&mut send, &rooms).await.is_err() {
                return;
            }
            tokio::select! {
                _ = send.stopped() => return,
                changed = changes.changed() => if changed.is_err() { return },
            }
            tokio::time::sleep(COALESCE).await;
        }
    }
}
