//! One running copy of a game's server half, on a thread of its own.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use bytes::Bytes;
use mumina_arcade::abi::{PlayerId, Reply, ServerCall, ServerEvent, To};
use mumina_arcade::wire::{MAX_ACTIVITIES, PlayEvent};
use mumina_arcade::{MAX_MESSAGE_BYTES, encode};
use mumina_arcade_host::{Host, Limits, Sandbox, SandboxError};
use tokio::sync::OwnedSemaphorePermit;
use tracing::{info, warn};

use crate::folder::Loaded;
use crate::hub::Hub;
use crate::outbox::Outbox;

/// The shortest time between two ticks.
const MIN_TICK: Duration = Duration::from_millis(8);
/// A game nobody plays waits this long for somebody to come back.
const LINGER: Duration = Duration::from_secs(30);
/// Lines a game may log in [`LOG_WINDOW`].
const MAX_LOG_LINES: u32 = 50;
const LOG_WINDOW: Duration = Duration::from_secs(10);

pub(crate) enum Input {
    Join(mumina_arcade::abi::Player, Arc<Outbox>),
    Event(ServerEvent),
    /// From a player. The permit lets them send the next one.
    Message(PlayerId, Vec<u8>, OwnedSemaphorePermit),
    /// Tell everyone why, and stop.
    Stop(String),
}

/// Which copy it is.
#[derive(Clone)]
pub(crate) struct Place {
    pub(crate) game: String,
    pub(crate) room: u32,
    /// `None` in a world.
    pub(crate) name: Option<String>,
    /// Runs even when nobody plays.
    pub(crate) always_on: bool,
}

/// What the game asked for that the thread around it carries out.
#[derive(Default)]
struct Desk {
    players: BTreeMap<PlayerId, Arc<Outbox>>,
    tick: Option<Duration>,
    close: Option<String>,
}

struct ServerHost {
    hub: Arc<Hub>,
    place: Place,
    desk: Arc<Mutex<Desk>>,
    log_window: Instant,
    log_lines: u32,
}

fn lock(desk: &Mutex<Desk>) -> MutexGuard<'_, Desk> {
    desk.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A message to players as it goes over the wire.
pub(crate) fn frame(event: &PlayEvent) -> Option<Bytes> {
    mumina_protocol::encode_cbor_frame(event)
        .ok()
        .map(Bytes::from)
}

fn too_long() -> Reply {
    let kib = MAX_MESSAGE_BYTES / 1024;
    Reply::Error(format!("messages may have at most {kib} KiB"))
}

impl ServerHost {
    fn send(&self, to: To, data: serde_bytes::ByteBuf, latest: bool) -> Reply {
        if data.len() > MAX_MESSAGE_BYTES {
            return too_long();
        }
        let Some(frame) = frame(&PlayEvent::Message(data)) else {
            return too_long();
        };
        for (id, outbox) in &lock(&self.desk).players {
            let hears = match to {
                To::Everyone => true,
                To::One(one) => *id == one,
                To::EveryoneBut(one) => *id != one,
            };
            if hears {
                outbox.push(frame.clone(), latest);
            }
        }
        Reply::Done
    }

    fn saved(&self, call: ServerCall) -> Reply {
        let (store, game) = (self.hub.store(), &self.place.game);
        let reply = match call {
            ServerCall::Get { key } => store
                .get(game, &key)
                .map(|value| Reply::Value(value.map(Into::into))),
            ServerCall::Put { key, value } => store.put(game, &key, &value).map(|()| Reply::Done),
            ServerCall::Delete { key } => store.delete(game, &key).map(|()| Reply::Done),
            ServerCall::Keys { prefix, after } => {
                store.keys(game, &prefix, after.as_deref()).map(Reply::Keys)
            }
            _ => return Reply::Error("this Mumina doesn't know that call".into()),
        };
        reply.unwrap_or_else(|e| Reply::Error(e.to_string()))
    }
}

impl Host for ServerHost {
    fn call(&mut self, call: &[u8]) -> Reply {
        let Some(call) = mumina_arcade::decode::<ServerCall>(call) else {
            return Reply::Error("this Mumina doesn't know that call".into());
        };
        match call {
            ServerCall::Send { to, data, latest } => return self.send(to, data, latest),
            ServerCall::Kick { player, reason } => {
                if let Some(outbox) = lock(&self.desk).players.get(&player) {
                    outbox.end(reason);
                }
            }
            ServerCall::Tick { every_ms } => {
                let every = every_ms.map(|ms| Duration::from_millis(ms.into()).max(MIN_TICK));
                lock(&self.desk).tick = every;
            }
            ServerCall::Activities(mut activities) => {
                activities.truncate(MAX_ACTIVITIES);
                self.hub.set_activities(&self.place, activities);
            }
            ServerCall::Nudge { account, text } => {
                self.hub.nudge(&self.place.game, account, text);
            }
            ServerCall::Publish { topic, data } => {
                if data.len() > MAX_MESSAGE_BYTES {
                    return too_long();
                }
                self.hub.publish(&self.place.game, &topic, &data);
            }
            ServerCall::Close { reason } => {
                lock(&self.desk).close.get_or_insert(reason);
            }
            call => return self.saved(call),
        }
        Reply::Done
    }

    fn log(&mut self, line: &str) {
        if self.log_window.elapsed() > LOG_WINDOW {
            self.log_window = Instant::now();
            self.log_lines = 0;
        }
        self.log_lines += 1;
        if self.log_lines <= MAX_LOG_LINES {
            info!(game = self.place.game, room = self.place.room, "{line}");
        }
    }
}

/// Why an instance ended.
enum End {
    /// For players to read.
    Over(String),
    Crashed(SandboxError),
}

struct Running {
    sandbox: Sandbox,
    desk: Arc<Mutex<Desk>>,
    began: Instant,
    next_tick: Option<Instant>,
}

impl Running {
    fn event(&mut self, event: &ServerEvent) -> Result<(), End> {
        self.sandbox.event(&encode(event)).map_err(End::Crashed)?;
        let mut desk = lock(&self.desk);
        if let Some(reason) = desk.close.take() {
            return Err(End::Over(reason));
        }
        self.next_tick = match (desk.tick, self.next_tick) {
            (Some(_), Some(next)) => Some(next),
            (Some(every), None) => Some(Instant::now() + every),
            (None, _) => None,
        };
        Ok(())
    }

    fn input(&mut self, input: Input) -> Result<(), End> {
        match input {
            Input::Join(player, outbox) => {
                lock(&self.desk).players.insert(player.id, outbox);
                self.event(&ServerEvent::Join(player))
            }
            Input::Event(event) => {
                if let ServerEvent::Leave(id) = event {
                    lock(&self.desk).players.remove(&id);
                }
                self.event(&event)
            }
            Input::Message(from, data, _permit) => {
                if !lock(&self.desk).players.contains_key(&from) {
                    return Ok(());
                }
                self.event(&ServerEvent::Message {
                    from,
                    data: data.into(),
                })
            }
            Input::Stop(reason) => Err(End::Over(reason)),
        }
    }

    fn tick(&mut self) -> Result<(), End> {
        let now = Instant::now();
        let Some(next) = self.next_tick.filter(|next| *next <= now) else {
            return Ok(());
        };
        if let Some(every) = lock(&self.desk).tick {
            // Keep the rhythm, but don't try to catch up after a break.
            let next = next + every;
            self.next_tick = Some(if next < now { now + every } else { next });
        }
        let now_ms = u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.event(&ServerEvent::Tick { now_ms })
    }

    fn run(&mut self, inputs: &Receiver<Input>, hub: &Hub, place: &Place) -> End {
        let mut idle_since = Instant::now();
        loop {
            if !lock(&self.desk).players.is_empty() {
                idle_since = Instant::now();
            }
            let mut wait = self
                .next_tick
                .map(|next| next.saturating_duration_since(Instant::now()));
            if !place.always_on {
                let left = LINGER.saturating_sub(idle_since.elapsed());
                if left.is_zero() && hub.retire(place) {
                    return End::Over(String::new());
                }
                let left = left.max(Duration::from_millis(100));
                wait = Some(wait.map_or(left, |wait| wait.min(left)));
            }
            let input = match wait {
                Some(wait) => inputs.recv_timeout(wait),
                None => inputs.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let handled = match input {
                Ok(input) => self.input(input),
                Err(RecvTimeoutError::Timeout) => Ok(()),
                Err(RecvTimeoutError::Disconnected) => return End::Over(String::new()),
            };
            if let Err(end) = handled.and_then(|()| self.tick()) {
                return end;
            }
        }
    }
}

/// Run the game until it is over. Everything it still has to do is done when this returns.
pub(crate) fn run(hub: &Arc<Hub>, game: &Loaded, place: &Place, inputs: &Receiver<Input>) {
    let desk = Arc::new(Mutex::new(Desk::default()));
    let host = ServerHost {
        hub: Arc::clone(hub),
        place: place.clone(),
        desk: Arc::clone(&desk),
        log_window: Instant::now(),
        log_lines: 0,
    };
    let end = match Sandbox::new(&game.server, Limits::SERVER, host) {
        Err(e) => End::Crashed(e),
        Ok(sandbox) => {
            let mut running = Running {
                sandbox,
                desk: Arc::clone(&desk),
                began: Instant::now(),
                next_tick: None,
            };
            let start = ServerEvent::Start {
                room: place.name.clone(),
            };
            let end = match running.event(&start) {
                Ok(()) => running.run(inputs, hub, place),
                Err(end) => end,
            };
            match end {
                End::Over(reason) => {
                    // Its own wish to close is already being granted.
                    match running.event(&ServerEvent::Stop) {
                        Err(End::Crashed(e)) => End::Crashed(e),
                        _ => End::Over(reason),
                    }
                }
                crashed @ End::Crashed(_) => crashed,
            }
        }
    };
    let crashed = matches!(end, End::Crashed(_));
    let reason = match end {
        End::Over(reason) => reason,
        End::Crashed(e) => {
            warn!(
                game = place.game,
                room = place.room,
                "the game stopped: {e}"
            );
            format!("The game stopped working: {e}.")
        }
    };
    // First off the list, so that whoever still joins has their place in `inputs`.
    hub.ended(place, crashed);
    let outboxes = std::mem::take(&mut lock(&desk).players).into_values();
    let late = inputs.try_iter().filter_map(|input| match input {
        Input::Join(_, outbox) => Some(outbox),
        _ => None,
    });
    for outbox in outboxes.chain(late) {
        outbox.end(reason.clone());
    }
}
