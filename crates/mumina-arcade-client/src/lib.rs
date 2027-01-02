//! The arcade without its windows, on top of `mumina-client-core`.
//!
//! [`Arcade`] knows which games the server has and what there is to join ([`Lobby`]), and starts
//! games. A running game is a [`Play`]: it takes controls and has pictures. What it wants from
//! the device goes through a [`Shell`], which the app implements.

mod files;
mod legacy;
mod lobby;
mod play;
mod runner;
mod sound;

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use mumina_arcade::wire::{Open, Place};
use mumina_client_core::{ClientController, ClientSession, SessionSignal};
use mumina_net::{quinn, write_cbor_frame};
use mumina_protocol::StreamKind;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::watch;
use tokio::task::AbortHandle;

pub use lobby::Lobby;
pub use mumina_arcade;
pub use play::{Play, Status};
pub use runner::{MAX_PICTURE_PIXELS, Picture, Request, Shell};

use files::Files;

/// What to play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub game: String,
    pub place: Place,
    /// Something in a world game that was picked from the list or in chat.
    pub activity: Option<u32>,
}

/// The arcade of whichever server the controller is connected to. Clones are the same arcade.
#[derive(Clone)]
pub struct Arcade {
    inner: Arc<Inner>,
}

struct Inner {
    controller: Arc<ClientController>,
    lobby: watch::Sender<Arc<Lobby>>,
    files: Files,
    session: Mutex<Option<Arc<ClientSession>>>,
    follower: Mutex<Option<AbortHandle>>,
    threads: Threads,
}

impl Drop for Inner {
    fn drop(&mut self) {
        let follower = self
            .follower
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(follower) = follower.take() {
            follower.abort();
        }
    }
}

impl Arcade {
    /// Follow `controller`'s sessions from now on, and keep games and what they save in `dir`.
    /// Call it inside a tokio runtime.
    #[must_use]
    pub fn new(controller: Arc<ClientController>, dir: PathBuf) -> Self {
        let signals = controller.session_signals();
        let files = Files::new(dir);
        let threads = Threads::new(files.clone());
        let inner = Arc::new(Inner {
            controller,
            lobby: watch::Sender::default(),
            files,
            session: Mutex::default(),
            follower: Mutex::default(),
            threads,
        });
        // It only holds a weak reference, so it ends with the last clone.
        let follower = tokio::spawn(follow_sessions(Arc::downgrade(&inner), signals));
        *inner
            .follower
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(follower.abort_handle());
        Self { inner }
    }

    /// What there is to play, now and whenever it changes. Empty while disconnected.
    #[must_use]
    pub fn lobby(&self) -> watch::Receiver<Arc<Lobby>> {
        self.inner.lobby.subscribe()
    }

    /// Download a game if needed, and play it. Never blocks: the [`Play`] says how it goes.
    #[must_use]
    pub fn play(
        &self,
        choice: Choice,
        screen: mumina_arcade::abi::Screen,
        shell: Arc<dyn Shell>,
    ) -> Play {
        let game = self
            .lobby()
            .borrow()
            .game(&choice.game)
            .filter(|g| g.manifest.check().is_ok())
            .cloned();
        let at = match (self.inner.session(), game) {
            (Some(session), Some(game)) => Ok(play::At {
                controller: Arc::clone(&self.inner.controller),
                threads: self.inner.threads.clone(),
                files: self.inner.files.clone(),
                session,
                game,
                choice,
                screen,
            }),
            (None, _) => Err("Connect to a server first."),
            (_, None) => Err("This server doesn't have that game any more."),
        };
        play::start(at, shell)
    }

    /// Give the games that were just left a moment to save, before the app ends.
    pub fn wait_for_games(&self) {
        self.inner.threads.wait(Duration::from_secs(3));
    }
}

/// The games whose threads still run.
#[derive(Clone)]
struct Threads {
    count: Arc<(Mutex<usize>, Condvar)>,
    files: Files,
}

/// Counts one thread until it is dropped.
struct Counted(Threads);

impl Threads {
    fn new(files: Files) -> Self {
        Self {
            count: Arc::default(),
            files,
        }
    }

    fn count(&self) -> MutexGuard<'_, usize> {
        self.count.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn enter(&self) -> Counted {
        *self.count() += 1;
        Counted(self.clone())
    }

    fn trim_if_idle(&self) {
        if *self.count() == 0 {
            self.files.clear_compiled();
        }
    }

    fn wait(&self, longest: Duration) {
        let done = &self.count.1;
        let _ = done.wait_timeout_while(self.count(), longest, |running| *running > 0);
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        let remaining = {
            let mut count = self.0.count();
            *count -= 1;
            *count
        };
        if remaining == 0 {
            self.0.files.clear_compiled();
        }
        self.0.count.1.notify_all();
    }
}

impl Inner {
    fn session(&self) -> Option<Arc<ClientSession>> {
        let session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        session.clone()
    }

    fn set_session(&self, session: Option<Arc<ClientSession>>) {
        *self.session.lock().unwrap_or_else(PoisonError::into_inner) = session;
        self.lobby.send_replace(Arc::default());
    }
}

/// Open an arcade stream.
async fn open(
    session: &ClientSession,
    open: &Open,
) -> Result<(quinn::SendStream, quinn::RecvStream), String> {
    let stream = session.open_stream(StreamKind::Arcade).await;
    let (mut send, recv) = stream.map_err(|e| e.to_string())?;
    let sent = write_cbor_frame(&mut send, open).await;
    sent.map_err(|e| e.to_string())?;
    Ok((send, recv))
}

/// Aborts its task when dropped.
struct Task(AbortHandle);

impl Drop for Task {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn follow_sessions(arcade: Weak<Inner>, mut signals: UnboundedReceiver<SessionSignal>) {
    // The controller may be connected already.
    let running = match arcade.upgrade() {
        Some(inner) => inner.controller.active_session().await,
        None => return,
    };
    let mut next = running.map(|session| SessionSignal::Connected {
        session,
        reconnected: false,
    });
    let mut _watching: Option<Task> = None;
    loop {
        let signal = match next.take() {
            Some(signal) => signal,
            None => match signals.recv().await {
                Some(signal) => signal,
                None => return,
            },
        };
        let Some(inner) = arcade.upgrade() else {
            return;
        };
        match signal {
            SessionSignal::Connected { session, .. } => {
                // The session that already ran may still have its own signal waiting.
                if inner
                    .session()
                    .is_some_and(|old| Arc::ptr_eq(&old, &session))
                {
                    continue;
                }
                inner.set_session(Some(Arc::clone(&session)));
                let watch = watch_lobby(Arc::downgrade(&inner), session);
                _watching = Some(Task(tokio::spawn(watch).abort_handle()));
            }
            SessionSignal::Ended => {
                _watching = None;
                inner.set_session(None);
            }
        }
    }
}

/// Keep the lobby up to date while the session runs.
async fn watch_lobby(arcade: Weak<Inner>, session: Arc<ClientSession>) {
    /// A server without an arcade may get one.
    const RETRY: Duration = Duration::from_secs(5);
    loop {
        if session.capabilities().arcade {
            let update = |lobby: &Lobby| {
                let inner = arcade.upgrade()?;
                inner.lobby.send_replace(Arc::new(lobby.clone()));
                Some(())
            };
            if let Err(e) = lobby::watch(&session, update).await {
                tracing::debug!("the arcade's list stopped: {e}");
            }
        }
        if arcade.strong_count() == 0 {
            return;
        }
        tokio::time::sleep(RETRY).await;
    }
}
