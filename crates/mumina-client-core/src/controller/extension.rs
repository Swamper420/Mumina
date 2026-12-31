//! Hooks for features that live outside this crate (the arcade): the running session and what
//! happens to it. Nothing in here knows what they are used for, and
//! nothing runs for them unless somebody asks.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::mpsc;

use super::ClientController;
use crate::session::ClientSession;

/// What happens to the server session, in order.
#[derive(Clone)]
pub enum SessionSignal {
    /// A session has started; its other signals follow this one.
    Connected {
        session: Arc<ClientSession>,
        /// The client came back on its own after losing the server.
        reconnected: bool,
    },
    /// The session is over: we disconnected, or the server went away.
    Ended,
}

/// Everybody who asked for [`ClientController::session_signals`].
#[derive(Default)]
pub(super) struct SessionSignals(Mutex<Vec<mpsc::UnboundedSender<SessionSignal>>>);

impl SessionSignals {
    fn subscribe(&self) -> mpsc::UnboundedReceiver<SessionSignal> {
        let (tx, rx) = mpsc::unbounded_channel();
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(tx);
        rx
    }

    pub(super) fn send(&self, signal: &SessionSignal) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|tx| tx.send(signal.clone()).is_ok());
    }
}

impl ClientController {
    /// Hear about every session from now on (see [`Self::active_session`] for one that already
    /// runs). Signals wait in memory until they are read, so keep reading or drop the receiver.
    pub fn session_signals(&self) -> mpsc::UnboundedReceiver<SessionSignal> {
        self.signals.subscribe()
    }

    /// The running session, if there is one ([`Self::active_session_and_pubkey`] explains a
    /// missing one). [`ClientSession::open_stream`] opens a stream on it.
    pub async fn active_session(&self) -> Option<Arc<ClientSession>> {
        self.state.read().await.session.clone()
    }

    /// Where the client keeps its settings and other local files.
    pub async fn config_dir(&self) -> PathBuf {
        self.state.read().await.engine.config_dir().to_path_buf()
    }

    /// [`Self::config_dir`] for the UI thread. Panics inside an async context.
    #[must_use]
    pub fn config_dir_blocking(&self) -> PathBuf {
        let state = self.state.blocking_read();
        state.engine.config_dir().to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signals_reach_everybody_still_listening() {
        let signals = SessionSignals::default();
        signals.send(&SessionSignal::Ended);
        let mut kept = signals.subscribe();
        drop(signals.subscribe());
        signals.send(&SessionSignal::Ended);
        assert!(matches!(kept.try_recv(), Ok(SessionSignal::Ended)));
        assert!(kept.try_recv().is_err(), "nothing from before subscribing");
        assert_eq!(
            signals.0.lock().unwrap().len(),
            1,
            "the dropped one is gone"
        );
    }
}
