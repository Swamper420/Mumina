//! Multi-room racing lobbies. A slow race stream skips intermediate snapshots and never
//! holds the simulation lock while writing. Tracks are sent once per change.
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{SessionId, racing::*};
use mumina_racing::Race;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex as StdMutex, PoisonError,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Mutex, Notify, mpsc, watch};

type Snapshot = (Arc<Track>, Standings);

/// How long changes to the room list are gathered before watchers hear of them.
const WATCH_COALESCE: Duration = Duration::from_millis(250);
/// One stream is enough; the second covers a client replacing its own.
const MAX_WATCHES_PER_SESSION: u8 = 2;

/// What of a lobby shows in the room list, cheap enough to compare every tick.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Listed {
    host: SessionId,
    drivers: usize,
    phase: std::mem::Discriminant<Phase>,
    track: usize,
}

impl Listed {
    fn of(race: &Race) -> Self {
        let state = race.state();
        Self {
            host: state.cars.first().map_or(0, |c| c.id),
            drivers: state.cars.len(),
            phase: std::mem::discriminant(&state.phase),
            track: Arc::as_ptr(race.track()).addr(),
        }
    }
}

pub struct Lobby {
    id: u32,
    name: String,
    race: Mutex<Race>,
    changed: watch::Sender<Snapshot>,
    start: Notify,
    closed: AtomicBool,
    listed: StdMutex<Listed>,
    /// Bumped whenever the room list looks different.
    list_changed: watch::Sender<()>,
}

impl Lobby {
    fn new(id: u32, name: String, list_changed: watch::Sender<()>) -> Self {
        let race = Race::default();
        Self {
            listed: StdMutex::new(Listed::of(&race)),
            list_changed,
            id,
            name,
            changed: watch::channel((race.track().clone(), race.state().clone())).0,
            race: Mutex::new(race),
            start: Notify::new(),
            closed: AtomicBool::new(false),
        }
    }

    fn publish(&self, race: &Race) {
        self.changed
            .send_replace((race.track().clone(), race.state().clone()));
        let now = Listed::of(race);
        let mut listed = self.listed.lock().unwrap_or_else(PoisonError::into_inner);
        if *listed != now {
            *listed = now;
            self.list_changed.send_replace(());
        }
    }

    fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.start.notify_waiters();
    }

    async fn summary(&self) -> LobbySummary {
        let race = self.race.lock().await;
        let state = race.state();
        let host = state.cars.first();
        LobbySummary {
            id: self.id,
            name: self.name.clone(),
            host: host.map(|c| c.name.clone()).unwrap_or_default(),
            host_id: host.map_or(0, |c| c.id),
            track: race.track().name.clone(),
            drivers: state.cars.len() as u8,
            phase: state.phase,
        }
    }

    pub async fn run(self: Arc<Self>) {
        loop {
            if self.closed.load(Ordering::Acquire) {
                break;
            }
            self.start.notified().await;
            if self.closed.load(Ordering::Acquire) {
                break;
            }
            let mut timer = tokio::time::interval(Duration::from_secs_f64(2. / HZ as f64));
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            timer.tick().await;
            loop {
                timer.tick().await;
                if self.closed.load(Ordering::Acquire) {
                    return;
                }
                let mut race = self.race.lock().await;
                if !matches!(race.state().phase, Phase::Countdown(_) | Phase::Racing) {
                    break;
                }
                race.step();
                race.step();
                self.publish(&race);
            }
        }
    }

    async fn drive_stream(
        &self,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
        id: SessionId,
    ) {
        let mut updates = self.changed.subscribe();
        let (errors, mut messages) = mpsc::channel(4);
        let reader = async {
            while let Ok(Some(req)) = read_cbor_frame::<Request>(&mut recv).await {
                let input = matches!(req, Request::Input(_));
                let start = matches!(req, Request::Start);
                let mut race = self.race.lock().await;
                match race.apply(id, req) {
                    Err(e) => {
                        if errors.try_send(e).is_err() {
                            break;
                        }
                    }
                    Ok(()) if !input => {
                        self.publish(&race);
                        if start {
                            self.start.notify_one();
                        }
                    }
                    Ok(()) => {}
                }
            }
        };
        let writer = async {
            let (track, state) = updates.borrow_and_update().clone();
            if write_cbor_frame(&mut send, &Event::Circuit((*track).clone()))
                .await
                .is_err()
            {
                return;
            }
            let mut last = Some(track);
            if write_cbor_frame(&mut send, &Event::Update(state))
                .await
                .is_err()
            {
                return;
            }
            loop {
                let event = tokio::select! {
                    Some(e)=messages.recv()=>Event::Error(e.into()),
                    Ok(())=updates.changed()=>{
                        let (track,state)=updates.borrow_and_update().clone();
                        if !state.cars.iter().any(|c| c.id == id) {
                            let _ = write_cbor_frame(&mut send, &Event::Error("Removed from lobby by host".into())).await;
                            break;
                        }
                        if last.as_ref().is_none_or(|t|!Arc::ptr_eq(t,&track)) {
                            if write_cbor_frame(&mut send,&Event::Circuit((*track).clone())).await.is_err(){break;}
                            last=Some(track);
                        }
                        Event::Update(state)
                    }
                };
                if write_cbor_frame(&mut send, &event).await.is_err() {
                    break;
                }
            }
        };
        // Cancel only on stream termination, never in the middle of a frame during a tick.
        tokio::select! { _=reader=>{}, _=writer=>{} }
    }
}

pub struct RacingHub {
    lobbies: Mutex<Vec<Arc<Lobby>>>,
    next_id: AtomicU32,
    list_changed: watch::Sender<()>,
    watches: StdMutex<HashMap<SessionId, u8>>,
}

/// Holds one of a session's places among the watchers of the room list.
struct WatchSlot<'a> {
    hub: &'a RacingHub,
    id: SessionId,
}

impl Drop for WatchSlot<'_> {
    fn drop(&mut self) {
        let mut watches = self
            .hub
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

impl Default for RacingHub {
    fn default() -> Self {
        Self::new()
    }
}

impl RacingHub {
    pub fn new() -> Self {
        Self {
            lobbies: Mutex::new(Vec::new()),
            next_id: AtomicU32::new(1),
            list_changed: watch::channel(()).0,
            watches: StdMutex::default(),
        }
    }

    async fn summaries(&self) -> Vec<LobbySummary> {
        let lobbies = self.lobbies.lock().await.clone();
        let mut summaries = Vec::with_capacity(lobbies.len());
        for lobby in lobbies {
            let summary = lobby.summary().await;
            // The last driver just left; the room is about to go.
            if summary.drivers > 0 {
                summaries.push(summary);
            }
        }
        summaries
    }

    fn watch_slot(&self, id: SessionId) -> Option<WatchSlot<'_>> {
        let mut watches = self.watches.lock().unwrap_or_else(PoisonError::into_inner);
        let n = watches.entry(id).or_default();
        if *n >= MAX_WATCHES_PER_SESSION {
            return None;
        }
        *n += 1;
        Some(WatchSlot { hub: self, id })
    }

    /// Send the room list now and after every change until the client closes the stream. A slow
    /// client skips lists in between.
    async fn watch_lobbies(&self, mut send: quinn::SendStream, id: SessionId) {
        let Some(_slot) = self.watch_slot(id) else {
            return;
        };
        let mut changes = self.list_changed.subscribe();
        loop {
            changes.borrow_and_update();
            let list = Event::Lobbies(self.summaries().await);
            if write_cbor_frame(&mut send, &list).await.is_err() {
                return;
            }
            tokio::select! {
                _ = send.stopped() => return,
                changed = changes.changed() => if changed.is_err() { return },
            }
            tokio::time::sleep(WATCH_COALESCE).await;
        }
    }

    fn clean_room_name(raw: &str) -> String {
        let cleaned: String = raw
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(32)
            .collect();
        if cleaned.is_empty() {
            "Race Room".into()
        } else {
            cleaned
        }
    }

    async fn create_and_join(
        &self,
        name: String,
        id: SessionId,
        nick: String,
        paint: Paint,
    ) -> Result<Arc<Lobby>, &'static str> {
        let mut lobbies = self.lobbies.lock().await;
        if lobbies.len() >= MAX_LOBBIES {
            return Err("All 8 race lobbies are currently in use");
        }
        let lobby_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let lobby = Arc::new(Lobby::new(lobby_id, name, self.list_changed.clone()));
        {
            let mut race = lobby.race.lock().await;
            race.join(id, nick, paint)?;
            lobby.publish(&race);
        }
        tokio::spawn(lobby.clone().run());
        lobbies.push(lobby.clone());
        self.list_changed.send_replace(());
        Ok(lobby)
    }

    async fn quick_join(
        &self,
        id: SessionId,
        nick: String,
        paint: Paint,
    ) -> Result<Arc<Lobby>, &'static str> {
        let existing = {
            let lobbies = self.lobbies.lock().await;
            lobbies.clone()
        };
        for lobby in existing {
            let joined = {
                let mut race = lobby.race.lock().await;
                if race.state().phase == Phase::Lobby && race.state().cars.len() < MAX_DRIVERS {
                    let res = race.join(id, nick.clone(), paint);
                    if res.is_ok() {
                        lobby.publish(&race);
                    }
                    Some(res)
                } else {
                    None
                }
            };
            if let Some(Ok(())) = joined {
                return Ok(lobby);
            }
        }
        self.create_and_join("Main Lobby".into(), id, nick, paint)
            .await
    }

    pub async fn serve(
        &self,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
        id: SessionId,
        name: String,
    ) {
        let Ok(Ok(Some(first))) = tokio::time::timeout(
            Duration::from_secs(5),
            read_cbor_frame::<Request>(&mut recv),
        )
        .await
        else {
            return;
        };
        let lobby = match first {
            Request::ListLobbies => {
                let _ = write_cbor_frame(&mut send, &Event::Lobbies(self.summaries().await)).await;
                let _ = send.finish();
                return;
            }
            Request::WatchLobbies => {
                self.watch_lobbies(send, id).await;
                return;
            }
            Request::CreateLobby {
                name: room_name,
                paint,
            } => {
                self.create_and_join(Self::clean_room_name(&room_name), id, name, paint)
                    .await
            }
            Request::JoinLobby { lobby_id, paint } => {
                let target = {
                    let lobbies = self.lobbies.lock().await;
                    lobbies.iter().find(|l| l.id == lobby_id).cloned()
                };
                match target {
                    Some(lobby) => {
                        let joined = {
                            let mut race = lobby.race.lock().await;
                            let res = race.join(id, name, paint);
                            if res.is_ok() {
                                lobby.publish(&race);
                            }
                            res
                        };
                        joined.map(|()| lobby)
                    }
                    None => Err("Lobby no longer exists"),
                }
            }
            Request::Garage(paint) => self.quick_join(id, name, paint).await,
            _ => Err("Join or create a lobby first"),
        };
        let lobby = match lobby {
            Ok(l) => l,
            Err(e) => {
                let _ = write_cbor_frame(&mut send, &Event::Error(e.into())).await;
                return;
            }
        };
        lobby.drive_stream(send, recv, id).await;
        let empty = {
            let mut race = lobby.race.lock().await;
            race.leave(id);
            lobby.publish(&race);
            race.state().cars.is_empty()
        };
        if empty {
            let mut lobbies = self.lobbies.lock().await;
            if let Some(pos) = lobbies.iter().position(|l| l.id == lobby.id) {
                let removed = lobbies.remove(pos);
                removed.close();
                self.list_changed.send_replace(());
            }
        }
    }
}

pub async fn library(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    store: crate::store::ServerStore,
    owner: mumina_protocol::PublicKeyBytes,
) {
    let Ok(Ok(Some(req))) =
        tokio::time::timeout(Duration::from_secs(15), read_cbor_frame(&mut recv)).await
    else {
        return;
    };
    let response = store.tracks(req, owner).await.unwrap_or_else(|e| {
        tracing::warn!(error=%e,"race library operation failed");
        TrackResponse::Error("Circuit library unavailable".into())
    });
    let _ = write_cbor_frame(&mut send, &response).await;
    let _ = send.finish();
}
