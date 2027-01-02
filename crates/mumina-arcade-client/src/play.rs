//! One game being played: from the download to the end.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mumina_arcade::abi::{ClientEvent, Screen};
use mumina_arcade::package::MAX_PACKED_BYTES;
use mumina_arcade::wire::{DownloadReply, Game, Open, PlayEvent, PlayRequest};
use mumina_client_core::{ClientController, ClientSession};
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use serde_bytes::ByteBuf;
use tokio::sync::mpsc::unbounded_channel;
use tokio::task::AbortHandle;

use crate::files::{Files, Ready};
use crate::runner::{self, Input, Picture, Setup, Shell, Slot, fit};
use crate::sound::{Sound, Volume};
use crate::{Choice, Threads};

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    /// How far the download is, from 0 to 1.
    Downloading(f32),
    /// It is being made ready or waits for the server.
    Starting,
    Running,
    /// The end. The reason is missing when the player or the game itself closed it.
    Over(Option<String>),
}

struct Shared {
    status: Mutex<Status>,
    shell: Arc<dyn Shell>,
    slot: Arc<Slot>,
    volume: Arc<Volume>,
}

impl Shared {
    fn status(&self) -> MutexGuard<'_, Status> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, status: Status) {
        {
            let mut old = self.status();
            if matches!(*old, Status::Over(_)) || *old == status {
                return;
            }
            *old = status;
        }
        self.shell.changed();
    }
}

/// A game somebody plays. Dropping it leaves the game.
pub struct Play {
    shared: Arc<Shared>,
    inputs: Sender<Input>,
    task: AbortHandle,
}

impl Drop for Play {
    fn drop(&mut self) {
        // The thread notices that there are no more inputs, saves and ends.
        self.task.abort();
    }
}

impl Play {
    #[must_use]
    pub fn status(&self) -> Status {
        self.shared.status().clone()
    }

    /// The newest picture, if it wasn't taken yet. The game draws the next one after this.
    #[must_use]
    pub fn take_picture(&self) -> Option<Picture> {
        let picture = self.shared.slot.take()?;
        let _ = self.inputs.send(Input::Taken);
        Some(picture)
    }

    /// Tell the game about controls, its window and answers to its requests.
    pub fn event(&self, event: ClientEvent) {
        let event = match event {
            ClientEvent::Screen(screen) => ClientEvent::Screen(fit(screen)),
            event => event,
        };
        let _ = self.inputs.send(Input::Event(event));
    }

    /// Loudness of the game: 1 is normal.
    pub fn set_volume(&self, volume: f32) {
        self.shared.volume.set(volume);
    }
}

/// Play `at`, or say why that's impossible.
pub(crate) fn start(at: Result<At, &'static str>, shell: Arc<dyn Shell>) -> Play {
    let shared = Arc::new(Shared {
        status: Mutex::new(Status::Starting),
        shell,
        slot: Arc::default(),
        volume: Arc::new(Volume::new(1.)),
    });
    let (inputs, received) = channel();
    let task = {
        let (shared, inputs) = (Arc::clone(&shared), inputs.clone());
        tokio::spawn(async move {
            let played = match at {
                Ok(at) => {
                    let threads = at.threads.clone();
                    let result = play(at, &shared, inputs, received).await;
                    threads.trim_if_idle();
                    result
                }
                Err(reason) => Err(reason.into()),
            };
            if let Err(reason) = played {
                shared.set(Status::Over(Some(reason)));
            }
        })
    };
    Play {
        shared,
        inputs,
        task: task.abort_handle(),
    }
}

pub(crate) struct At {
    pub(crate) controller: Arc<ClientController>,
    pub(crate) threads: Threads,
    pub(crate) files: Files,
    pub(crate) session: Arc<ClientSession>,
    pub(crate) game: Game,
    pub(crate) choice: Choice,
    pub(crate) screen: Screen,
}

async fn blocking<T: Send + 'static>(
    action: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let done = tokio::task::spawn_blocking(action).await;
    done.map_err(|e| e.to_string())?
}

async fn download(
    session: &ClientSession,
    game: &Game,
    shared: &Shared,
) -> Result<Vec<u8>, String> {
    const LOST: &str = "The download was interrupted. Try again.";
    shared.set(Status::Downloading(0.));
    let wanted = Open::Download {
        game: game.manifest.id.clone(),
        digest: game.digest,
    };
    let (_send, mut recv) = crate::open(session, &wanted).await?;
    let reply = read_cbor_frame::<DownloadReply>(&mut recv).await;
    let bytes = match reply.ok().flatten().ok_or(LOST)? {
        DownloadReply::Sending { bytes } => bytes,
        DownloadReply::Refused(reason) => return Err(reason),
    };
    if bytes != game.download_bytes {
        return Err("The game size did not match what the server listed.".into());
    }
    let size = usize::try_from(bytes).unwrap_or(usize::MAX);
    if size > MAX_PACKED_BYTES {
        return Err("The game is too large.".into());
    }
    let mut file = Vec::with_capacity(size);
    while file.len() < size {
        let chunk = read_cbor_frame::<ByteBuf>(&mut recv).await;
        let chunk = chunk.ok().flatten().filter(|chunk| !chunk.is_empty());
        let chunk = chunk.ok_or(LOST)?;
        if chunk.len() > size.saturating_sub(file.len()) {
            return Err("The download sent more data than expected.".into());
        }
        file.extend_from_slice(&chunk);
        #[allow(clippy::cast_precision_loss)] // Only for a progress bar.
        shared.set(Status::Downloading(file.len() as f32 / size as f32));
    }
    Ok(file)
}

async fn get_ready(at: &At, shared: &Shared) -> Result<Ready, String> {
    let (files, digest) = (at.files.clone(), at.game.digest);
    if let Some(ready) = blocking(move || files.load(&digest)).await? {
        return Ok(ready);
    }
    let file = download(&at.session, &at.game, shared).await?;
    shared.set(Status::Starting);
    let files = at.files.clone();
    blocking(move || files.store(&digest, &file)).await
}

/// Pass on what the server says until it stops. Returns why.
async fn listen(mut recv: quinn::RecvStream, inputs: &Sender<Input>) -> String {
    loop {
        match read_cbor_frame::<PlayEvent>(&mut recv).await {
            Ok(Some(PlayEvent::Message(data))) => {
                let event = Input::Event(ClientEvent::Message(data));
                if inputs.send(event).is_err() {
                    return String::new();
                }
            }
            Ok(Some(PlayEvent::Ended(reason))) => return reason,
            Ok(Some(PlayEvent::Joined { .. } | PlayEvent::Refused(_))) => {}
            Ok(None) | Err(_) => return "The connection to the game was lost.".into(),
        }
    }
}

async fn play(
    at: At,
    shared: &Arc<Shared>,
    inputs: Sender<Input>,
    received: Receiver<Input>,
) -> Result<(), String> {
    let ready = get_ready(&at, shared).await?;
    if ready.manifest.id != at.game.manifest.id
        || ready.manifest.permissions != at.game.manifest.permissions
    {
        return Err("The downloaded game did not match what the server listed.".into());
    }
    let open = Open::Play {
        game: at.game.manifest.id.clone(),
        digest: at.game.digest,
        room: at.choice.place.clone(),
    };
    let (mut send, mut recv) = crate::open(&at.session, &open).await?;
    let answer = read_cbor_frame::<PlayEvent>(&mut recv).await;
    let (me, room) = match answer.map_err(|e| e.to_string())? {
        Some(PlayEvent::Joined { player, room }) => (player, room),
        Some(PlayEvent::Refused(reason) | PlayEvent::Ended(reason)) => return Err(reason),
        _ => return Err("The server didn't let you in.".into()),
    };
    let device = at.controller.snapshot().await.settings.output_device;
    let (outgoing, mut mail) = unbounded_channel::<PlayRequest>();
    let setup = {
        let files = at.files.clone();
        let server = at.session.server_cert_fingerprint();
        let id = ready.manifest.id.clone();
        let saves = blocking(move || Ok(files.saves(Some(server), &id))).await?;
        Setup {
            ready,
            me,
            room: room.map(|(_, name)| name),
            activity: at.choice.activity,
            screen: at.screen,
            saves,
            sound: Sound::new(device, Arc::clone(&shared.volume)),
            shell: Arc::clone(&shared.shell),
            slot: Arc::clone(&shared.slot),
            outgoing,
        }
    };
    // The game's own end closes `mail`, which ends this too.
    let game = Arc::clone(shared);
    let thread = std::thread::Builder::new().name("arcade-game".into());
    let running = at.threads.enter();
    let spawned = thread.spawn(move || {
        let _running = running;
        let end = runner::run(setup, &received);
        game.set(Status::Over(end));
    });
    spawned.map_err(|e| format!("The game could not start: {e}."))?;
    shared.set(Status::Running);
    let writer = async {
        while let Some(message) = mail.recv().await {
            if write_cbor_frame(&mut send, &message).await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    };
    tokio::select! {
        () = writer => {}
        reason = listen(recv, &inputs) => {
            let _ = inputs.send(Input::Over(reason));
        }
    }
    let _ = send.finish();
    Ok(())
}
