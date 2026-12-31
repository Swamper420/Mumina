//! The server's side of the arcade.
//!
//! [`Arcade`] offers the games in a folder: it runs their server halves in the sandbox, gives
//! apps the halves for players, and keeps what games save. `mumina-server` links this crate behind
//! its `arcade` feature and never the other way round.
//!
//! Every room of a game, and every game that runs all the time, has a thread of its own
//! (`instance`). A slow game holds up nobody else.

pub mod folder;
mod hub;
mod instance;
mod legacy;
mod outbox;
mod store;
mod streams;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use mumina_arcade::abi::Person;
use mumina_net::quinn;
use mumina_protocol::{AccountId, ArcadeGame, ChannelId, SessionId};

use folder::Folder;
use hub::Hub;
pub use store::{ArcadeStore, StoreError};

/// How often to look for new files.
const SCAN_EVERY: Duration = Duration::from_secs(2);
/// How long games may take to save everything when the server stops.
const STOP_PATIENCE: Duration = Duration::from_secs(3);

/// The session behind a stream.
pub struct StreamPeer {
    pub session_id: SessionId,
    pub account_id: AccountId,
    pub display_name: String,
    pub is_admin: bool,
}

/// All games of one server. Clones are the same arcade.
#[derive(Clone)]
pub struct Arcade {
    hub: Arc<Hub>,
    folder: Arc<Mutex<Folder>>,
    on: Arc<AtomicBool>,
}

impl Arcade {
    /// An arcade with the games in `dir`, which [`Self::run`] starts to load.
    #[must_use]
    pub fn new(dir: PathBuf, store: ArcadeStore, on: bool) -> Self {
        Self {
            hub: Hub::new(dir, store),
            folder: Arc::default(),
            on: Arc::new(on.into()),
        }
    }

    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.hub.dir
    }

    #[must_use]
    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    /// Offer games or not, from the next look at the folder.
    pub fn switch(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
    }

    fn folder(&self) -> MutexGuard<'_, Folder> {
        self.folder.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Look at the folder now. Blocking.
    fn look(&self, patient: bool, was_on: &mut Option<bool>) {
        let on = self.is_on();
        let mut folder = self.folder();
        if !on {
            // Forget everything, so that switching it on again loads it again.
            if *was_on != Some(false) {
                *folder = Folder::default();
                self.hub.offer(folder.games());
            }
        } else if folder.scan(&self.hub.dir, patient) || *was_on == Some(false) {
            self.hub.offer(folder.games());
        }
        *was_on = Some(on);
        drop(folder);
        self.hub.keep_running();
    }

    /// Keep up with the folder until aborted.
    pub async fn run(self) {
        let mut was_on = None;
        let mut patient = false;
        loop {
            let arcade = self.clone();
            let look = tokio::task::spawn_blocking(move || {
                arcade.look(patient, &mut was_on);
                was_on
            });
            was_on = look.await.unwrap_or(was_on);
            patient = true;
            tokio::time::sleep(SCAN_EVERY).await;
        }
    }

    /// Put a game into the folder and offer it at once. Blocking.
    ///
    /// # Errors
    /// What is wrong with the file.
    pub fn install(&self, bytes: &[u8]) -> Result<String, String> {
        let manifest = folder::install(self.dir(), bytes)?;
        self.look_now();
        Ok(format!("{} {}", manifest.name, manifest.version))
    }

    /// Take a game off the server. What it saved stays. Blocking.
    ///
    /// # Errors
    /// Its file can't be deleted.
    pub fn remove(&self, id: &str) -> std::io::Result<bool> {
        let was_there = folder::remove(self.dir(), id)?;
        self.look_now();
        Ok(was_there)
    }

    /// Switch one game on or off. Blocking.
    ///
    /// # Errors
    /// Its file can't be renamed.
    pub fn switch_game(&self, id: &str, on: bool) -> std::io::Result<bool> {
        let was_there = folder::switch(self.dir(), id, on)?;
        self.look_now();
        Ok(was_there)
    }

    fn look_now(&self) {
        if self.is_on() {
            self.look(false, &mut Some(true));
        }
    }

    /// Everything in the folder, for whoever runs the server. Blocking.
    #[must_use]
    pub fn list(&self) -> Vec<ArcadeGame> {
        let files = folder::list(self.dir()).into_iter();
        let folder = self.folder();
        files
            .map(|(path, on, game)| {
                let loading = folder.files.get(&path).and_then(|f| f.problem.clone());
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                let (manifest, problem) = match game {
                    Ok(manifest) => (Some(manifest), loading),
                    Err(problem) => (None, Some(problem)),
                };
                let id = manifest.as_ref().map(|m| m.id.clone()).unwrap_or_default();
                ArcadeGame {
                    file: file.into_owned(),
                    on,
                    players: u32::try_from(self.hub.playing(&id)).unwrap_or(u32::MAX),
                    saved_bytes: self.hub.store().used(&id).unwrap_or(0),
                    problem,
                    name: manifest
                        .as_ref()
                        .map(|m| m.name.clone())
                        .unwrap_or_default(),
                    version: manifest
                        .as_ref()
                        .map(|m| m.version.clone())
                        .unwrap_or_default(),
                    author: manifest.map(|m| m.author).unwrap_or_default(),
                    id,
                }
            })
            .collect()
    }

    /// Let every game save what it has to. Blocking.
    pub fn stop(&self) {
        self.hub
            .stop_all("The server is restarting.", STOP_PATIENCE);
    }

    /// Serve one stream until it closes.
    pub async fn serve(&self, send: quinn::SendStream, recv: quinn::RecvStream, peer: StreamPeer) {
        streams::serve(&self.hub, send, recv, peer).await;
    }

    /// A session authenticated. [`Self::disconnected`] must follow for each.
    pub fn connected(
        &self,
        session: SessionId,
        account: AccountId,
        name: String,
        channel: Option<ChannelId>,
        bot: bool,
    ) {
        let person = Person {
            session: session.into(),
            account,
            name,
            channel: channel.map(Into::into),
            bot,
        };
        self.hub.person(|people| {
            people.insert(session, person.clone());
            Some(person)
        });
    }

    pub fn disconnected(&self, session: SessionId) {
        self.hub.person_left(session);
    }

    fn change(&self, session: SessionId, change: impl FnOnce(&mut Person)) {
        self.hub.person(|people| {
            let person = people.get_mut(&session)?;
            change(person);
            Some(person.clone())
        });
    }

    /// A session moved to another channel, or out of all of them.
    pub fn moved(&self, session: SessionId, channel: Option<ChannelId>) {
        self.change(session, |person| person.channel = channel.map(Into::into));
    }

    /// A session shows another name. Call it for every session of a renamed account.
    pub fn renamed(&self, session: SessionId, name: &str) {
        self.change(session, |person| name.clone_into(&mut person.name));
    }
}

#[cfg(test)]
mod tests;
