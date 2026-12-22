//! Pet chickens (`StreamKind::Coop`): a cheap, cloneable handle whose methods never block, fed
//! by one reader/writer task per stream.
mod cluck;
mod clucks;
mod sfx;
#[cfg(test)]
mod tests;
mod view;

pub use cluck::{CLUCK_MAX, CluckRecording};
pub use sfx::{ChickenSfx, battle_event_sfx, battle_result_sfx, element_sfx};
pub use view::{CoopView, NO_COOP};

use std::sync::{Arc, Mutex, PoisonError};

use clucks::Clucks;
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::coop::{CoopEvent, CoopRequest};
use mumina_protocol::{PublicKeyBytes, StreamKind};
use tokio::sync::{mpsc, watch};

use super::ClientController;
use crate::ClientError;

/// Queued requests; a UI that outruns this many is refused (`Coop::send` returns false).
const REQUEST_QUEUE: usize = 32;

/// An open coop stream. Clones share it; it closes when the last clone is dropped.
#[derive(Clone)]
pub struct Coop {
    pubkey: PublicKeyBytes,
    requests: mpsc::Sender<CoopRequest>,
    updates: watch::Receiver<Arc<CoopView>>,
    view: Arc<watch::Sender<Arc<CoopView>>>,
    clucks: Arc<Mutex<Clucks>>,
}

impl ClientController {
    /// Open `StreamKind::Coop` on the active session and say `Hello`.
    ///
    /// A server without chickens is not an error here: the view closes with [`NO_COOP`].
    pub async fn open_coop(&self) -> Result<Coop, ClientError> {
        let (session, pubkey) = self.active_session_and_pubkey().await?;
        let (mut send, recv) = session
            .racing_connection()
            .open_bi()
            .await
            .map_err(mumina_net::NetError::from)?;
        write_stream_kind(&mut send, StreamKind::Coop).await?;
        write_cbor_frame(&mut send, &CoopRequest::Hello).await?;
        Ok(Coop::spawn(pubkey, send, recv, sfx::CoopSfx::new(self)))
    }
}

impl Coop {
    fn spawn(
        pubkey: PublicKeyBytes,
        send: quinn::SendStream,
        recv: quinn::RecvStream,
        sfx: sfx::CoopSfx,
    ) -> Self {
        let (requests, queue) = mpsc::channel(REQUEST_QUEUE);
        let (view, updates) = watch::channel(Arc::new(CoopView::default()));
        let coop = Self {
            pubkey,
            requests,
            updates,
            view: Arc::new(view),
            clucks: Arc::default(),
        };
        tokio::spawn(run(
            send,
            recv,
            queue,
            Arc::clone(&coop.view),
            Arc::clone(&coop.clucks),
            sfx,
        ));
        coop
    }

    /// My identity's public key (the key of `view().me`).
    #[must_use]
    pub fn pubkey(&self) -> PublicKeyBytes {
        self.pubkey
    }

    /// The latest view (cheap: an `Arc` clone).
    #[must_use]
    pub fn view(&self) -> Arc<CoopView> {
        Arc::clone(&self.updates.borrow())
    }

    /// Wait for the next change. False once the stream has closed: read [`Self::view`] one last
    /// time for the closed view (and its error).
    pub async fn changed(&mut self) -> bool {
        if self.updates.borrow().closed {
            return false;
        }
        self.updates.changed().await.is_ok() && !self.updates.borrow().closed
    }

    /// Queue a request without waiting. False when the stream closed or the queue is full.
    pub fn send(&self, request: CoopRequest) -> bool {
        let own_cluck = match &request {
            CoopRequest::SetCluck { data } => Some(data.clone()),
            _ => None,
        };
        let sent = self.requests.try_send(request).is_ok();
        if sent && let Some(data) = own_cluck {
            self.lock_clucks().store(self.pubkey, &data);
        }
        sent
    }

    /// `pubkey`'s cluck (`encode_cluck` bytes) when cached; otherwise asks the server for it and
    /// returns `None` (the view's revision bumps when it arrives). Chickens without a cluck
    /// return `None` without asking.
    #[must_use]
    pub fn cluck(&self, pubkey: PublicKeyBytes) -> Option<Arc<[u8]>> {
        let has_cluck = self.updates.borrow().has_cluck(&pubkey);
        let mut clucks = self.lock_clucks();
        let (cached, ask) = clucks.lookup(&pubkey, has_cluck);
        if ask
            && self
                .requests
                .try_send(CoopRequest::GetCluck { pubkey })
                .is_ok()
        {
            clucks.requested(pubkey);
        }
        cached
    }

    /// Close the result screen of a finished battle. False while a battle is running.
    pub fn dismiss_battle(&self) -> bool {
        self.view
            .send_if_modified(|view| Arc::make_mut(view).dismiss_battle())
    }

    /// Close the obituary of a chicken that died of neglect. False when there is none.
    pub fn dismiss_obituary(&self) -> bool {
        self.view
            .send_if_modified(|view| Arc::make_mut(view).dismiss_obituary())
    }

    fn lock_clucks(&self) -> std::sync::MutexGuard<'_, Clucks> {
        self.clucks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Drive one coop stream until the server closes it or every handle is dropped.
async fn run(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    mut queue: mpsc::Receiver<CoopRequest>,
    view: Arc<watch::Sender<Arc<CoopView>>>,
    clucks: Arc<Mutex<Clucks>>,
    sfx: sfx::CoopSfx,
) {
    // Ok(()) = every handle is gone; Err(()) = the stream broke.
    let writer = async {
        while let Some(request) = queue.recv().await {
            if write_cbor_frame(&mut send, &request).await.is_err() {
                return Err(());
            }
        }
        let _ = send.finish();
        Ok(())
    };
    // Returns whether the server ever sent a frame.
    let reader = async {
        let mut heard = false;
        while let Ok(Some(event)) = read_cbor_frame::<CoopEvent>(&mut recv).await {
            heard = true;
            {
                let mut clucks = clucks.lock().unwrap_or_else(PoisonError::into_inner);
                match &event {
                    CoopEvent::Me(chicken) => clucks.reconcile(chicken),
                    CoopEvent::Players(players) => {
                        for player in players {
                            clucks.reconcile(&player.chicken);
                        }
                    }
                    CoopEvent::Cluck { pubkey, data } => clucks.store(*pubkey, data),
                    _ => {}
                }
            }
            sfx.play(sfx::sounds_for(&view.borrow(), &event));
            view.send_modify(|v| Arc::make_mut(v).apply(event));
        }
        heard
    };
    tokio::pin!(reader);
    let heard = tokio::select! {
        heard = &mut reader => heard,
        written = writer => match written {
            Ok(()) => return,
            // A refused write (e.g. an old server resetting the stream) still lets the reader
            // see the reset, so the view can say why.
            Err(()) => reader.await,
        },
    };
    view.send_modify(|v| Arc::make_mut(v).close(heard));
}
