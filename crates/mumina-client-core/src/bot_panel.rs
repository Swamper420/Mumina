//! Bot panel client (`StreamKind::BotPanel`): mirrors every bot's published panel, sends typed
//! requests to bots and waits for their answers. Bots use the same stream to publish their own
//! panel and to receive and answer requests.
//!
//! One reader task applies frames in stream order; callers read snapshots with
//! [`BotPanels::panels`] and watch [`BotPanels::revision`] for changes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mumina_net::{quinn, read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{
    BotPanel, BotPanelEntry, BotPanelFrame, BotPanelRequest, BotPanelResponse, SessionId,
    StreamKind,
};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::ClientError;

/// Default wait for a bot's answer (bots answer quick requests at once).
pub const PANEL_REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
/// Wait for requests that may download or search first (adding a link, a search ...).
pub const PANEL_SLOW_REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// State of the panel stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "detail", rename_all = "snake_case")]
pub enum BotPanelsStatus {
    /// The server's first snapshot has not arrived yet.
    Loading,
    Ready,
    /// The server predates bot panels.
    Unsupported,
    /// The stream closed.
    Failed(String),
}

/// One bot's panel, with the moment its time-based fields were true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LivePanel {
    pub bot_session_id: SessionId,
    pub panel: BotPanel,
    /// When the bot produced this panel, on our monotonic clock.
    pub produced_at: Instant,
}

impl LivePanel {
    /// Time since the bot produced this panel.
    #[must_use]
    pub fn age(&self) -> Duration {
        self.produced_at.elapsed()
    }
}

/// A request someone sent to this bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomingPanelRequest {
    pub from_session_id: SessionId,
    pub from_nickname: String,
    pub request_id: u64,
    pub request: BotPanelRequest,
}

type Pending = HashMap<u64, oneshot::Sender<BotPanelResponse>>;

struct Inner {
    panels: HashMap<SessionId, LivePanel>,
    status: BotPanelsStatus,
}

/// An open bot panel stream.
pub struct BotPanels {
    tx: mpsc::Sender<BotPanelFrame>,
    inner: Arc<Mutex<Inner>>,
    pending: Arc<Mutex<Pending>>,
    next_id: AtomicU64,
    revision: watch::Receiver<u64>,
    incoming: tokio::sync::Mutex<mpsc::Receiver<IncomingPanelRequest>>,
    tasks: Vec<JoinHandle<()>>,
}

impl BotPanels {
    /// Open the stream on `conn`; the server answers with every published panel.
    pub async fn open(conn: &quinn::Connection) -> Result<Self, ClientError> {
        let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
        write_stream_kind(&mut send, StreamKind::BotPanel).await?;

        let (tx, mut rx) = mpsc::channel::<BotPanelFrame>(32);
        let (incoming_tx, incoming_rx) = mpsc::channel::<IncomingPanelRequest>(64);
        let inner = Arc::new(Mutex::new(Inner {
            panels: HashMap::new(),
            status: BotPanelsStatus::Loading,
        }));
        let pending: Arc<Mutex<Pending>> = Arc::new(Mutex::new(HashMap::new()));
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
            tokio::spawn(async move {
                let end = loop {
                    match read_cbor_frame::<BotPanelFrame>(&mut recv).await {
                        Ok(Some(frame)) => {
                            if let Some(req) = on_frame(&inner, &pending, &rev_tx, frame) {
                                // Back-pressure: a bot that stops reading stalls only itself.
                                let _ = incoming_tx.send(req).await;
                            }
                        }
                        Ok(None) => break "the server closed the bot panel stream".to_string(),
                        Err(err) => break err.to_string(),
                    }
                };
                {
                    let mut st = lock(&inner);
                    st.panels.clear();
                    st.status = if st.status == BotPanelsStatus::Loading {
                        // An older server drops a stream kind it does not know.
                        BotPanelsStatus::Unsupported
                    } else {
                        BotPanelsStatus::Failed(end)
                    };
                }
                lock(&pending).clear();
                rev_tx.send_modify(|r| *r += 1);
            })
        };

        Ok(Self {
            tx,
            inner,
            pending,
            next_id: AtomicU64::new(1),
            revision,
            incoming: tokio::sync::Mutex::new(incoming_rx),
            tasks: vec![writer, reader],
        })
    }

    #[must_use]
    pub fn status(&self) -> BotPanelsStatus {
        lock(&self.inner).status.clone()
    }

    /// False once the stream failed or the server turned out not to support it.
    #[must_use]
    pub fn is_open(&self) -> bool {
        matches!(
            lock(&self.inner).status,
            BotPanelsStatus::Loading | BotPanelsStatus::Ready
        )
    }

    /// Every published panel, ordered by bot session id.
    #[must_use]
    pub fn panels(&self) -> Vec<LivePanel> {
        let mut out: Vec<LivePanel> = lock(&self.inner).panels.values().cloned().collect();
        out.sort_by_key(|p| p.bot_session_id);
        out
    }

    #[must_use]
    pub fn panel(&self, bot_session_id: SessionId) -> Option<LivePanel> {
        lock(&self.inner).panels.get(&bot_session_id).cloned()
    }

    /// Bumped on every change to the panels or the status.
    #[must_use]
    pub fn revision(&self) -> watch::Receiver<u64> {
        self.revision.clone()
    }

    /// Send `request` to bot `bot_session_id` and wait up to `timeout` for its answer.
    /// A `BotPanelResponse::Failed` answer becomes `ClientError::BotPanel`.
    pub async fn request(
        &self,
        bot_session_id: SessionId,
        request: BotPanelRequest,
        timeout: Duration,
    ) -> Result<BotPanelResponse, ClientError> {
        self.ensure_usable()?;
        let request_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        lock(&self.pending).insert(request_id, tx);
        let frame = BotPanelFrame::Request {
            bot_session_id,
            request_id,
            request,
        };
        if self.tx.send(frame).await.is_err() {
            lock(&self.pending).remove(&request_id);
            return Err(ClientError::ChannelClosed);
        }
        let answer = match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(answer)) => answer,
            Ok(Err(_)) => return Err(ClientError::ChannelClosed),
            Err(_) => {
                lock(&self.pending).remove(&request_id);
                return Err(ClientError::BotPanel(
                    "the bot did not answer in time".into(),
                ));
            }
        };
        match answer {
            BotPanelResponse::Failed { message } => Err(ClientError::BotPanel(message)),
            other => Ok(other),
        }
    }

    // ---- bot side -------------------------------------------------------------------------

    /// Publish (or replace) this bot's panel. The server refuses panels from non-bots.
    pub async fn publish(&self, panel: BotPanel) -> Result<(), ClientError> {
        self.ensure_usable()?;
        self.send(BotPanelFrame::Publish(panel)).await
    }

    /// Take this bot's panel down.
    pub async fn retract(&self) -> Result<(), ClientError> {
        self.send(BotPanelFrame::Retract).await
    }

    /// Answer request `request_id` of session `to_session_id`.
    pub async fn respond(
        &self,
        to_session_id: SessionId,
        request_id: u64,
        response: BotPanelResponse,
    ) -> Result<(), ClientError> {
        self.send(BotPanelFrame::Respond {
            to_session_id,
            request_id,
            response,
        })
        .await
    }

    /// Wait for the next request sent to this bot (`None` once the stream is gone).
    pub async fn next_incoming(&self) -> Option<IncomingPanelRequest> {
        self.incoming.lock().await.recv().await
    }

    async fn send(&self, frame: BotPanelFrame) -> Result<(), ClientError> {
        self.tx
            .send(frame)
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    fn ensure_usable(&self) -> Result<(), ClientError> {
        match lock(&self.inner).status {
            BotPanelsStatus::Unsupported => Err(unsupported()),
            BotPanelsStatus::Failed(ref reason) => Err(ClientError::BotPanel(reason.clone())),
            BotPanelsStatus::Loading | BotPanelsStatus::Ready => Ok(()),
        }
    }
}

impl Drop for BotPanels {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

/// The error for a server without bot panels.
#[must_use]
pub fn unsupported() -> ClientError {
    ClientError::BotPanel("this server does not support bot panels yet (update the server)".into())
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn live(entry: BotPanelEntry) -> LivePanel {
    let age = Duration::from_millis(u64::from(entry.age_ms));
    let now = Instant::now();
    LivePanel {
        bot_session_id: entry.bot_session_id,
        panel: entry.panel,
        produced_at: now.checked_sub(age).unwrap_or(now),
    }
}

/// Apply one server frame. Returns a request addressed to this bot, if it was one.
fn on_frame(
    inner: &Mutex<Inner>,
    pending: &Mutex<Pending>,
    rev_tx: &watch::Sender<u64>,
    frame: BotPanelFrame,
) -> Option<IncomingPanelRequest> {
    let mut changed = true;
    {
        let mut st = lock(inner);
        match frame {
            BotPanelFrame::Snapshot { panels } => {
                st.status = BotPanelsStatus::Ready;
                st.panels = panels
                    .into_iter()
                    .map(|e| (e.bot_session_id, live(e)))
                    .collect();
            }
            BotPanelFrame::Updated(entry) => {
                st.panels.insert(entry.bot_session_id, live(entry));
            }
            BotPanelFrame::Removed { bot_session_id } => {
                changed = st.panels.remove(&bot_session_id).is_some();
            }
            BotPanelFrame::Reply {
                request_id,
                response,
                ..
            } => {
                changed = false;
                if let Some(waiter) = lock(pending).remove(&request_id) {
                    let _ = waiter.send(response);
                }
            }
            BotPanelFrame::Error {
                request_id,
                message,
            } => {
                changed = false;
                match request_id.and_then(|id| lock(pending).remove(&id)) {
                    Some(waiter) => {
                        let _ = waiter.send(BotPanelResponse::Failed { message });
                    }
                    None => tracing::debug!(%message, "bot panel stream error"),
                }
            }
            BotPanelFrame::Incoming {
                from_session_id,
                from_nickname,
                request_id,
                request,
            } => {
                return Some(IncomingPanelRequest {
                    from_session_id,
                    from_nickname,
                    request_id,
                    request,
                });
            }
            BotPanelFrame::Publish(_)
            | BotPanelFrame::Retract
            | BotPanelFrame::Respond { .. }
            | BotPanelFrame::Request { .. } => changed = false,
        }
    }
    if changed {
        rev_tx.send_modify(|r| *r += 1);
    }
    None
}
