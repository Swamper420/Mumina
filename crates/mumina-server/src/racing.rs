//! Multi-room racing lobbies. A slow race stream skips intermediate snapshots and never
//! holds the simulation lock while writing. Tracks are sent once per change.
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{SessionId, racing::*};
use mumina_racing::Race;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Mutex, Notify, mpsc, watch};

type Snapshot = (Arc<Track>, Standings);

pub struct Lobby {
    id: u32,
    name: String,
    race: Mutex<Race>,
    changed: watch::Sender<Snapshot>,
    start: Notify,
    closed: AtomicBool,
}

impl Lobby {
    pub fn new(id: u32, name: String) -> Self {
        let race = Race::default();
        Self {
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
    }

    fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.start.notify_waiters();
    }

    async fn summary(&self) -> LobbySummary {
        let race = self.race.lock().await;
        let state = race.state();
        LobbySummary {
            id: self.id,
            name: self.name.clone(),
            host: state
                .cars
                .first()
                .map(|c| c.name.clone())
                .unwrap_or_default(),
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
        let lobby = Arc::new(Lobby::new(lobby_id, name));
        {
            let mut race = lobby.race.lock().await;
            race.join(id, nick, paint)?;
            lobby.publish(&race);
        }
        tokio::spawn(lobby.clone().run());
        lobbies.push(lobby.clone());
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
                let list = {
                    let lobbies = self.lobbies.lock().await;
                    lobbies.clone()
                };
                let mut summaries = Vec::with_capacity(list.len());
                for l in list {
                    summaries.push(l.summary().await);
                }
                let _ = write_cbor_frame(&mut send, &Event::Lobbies(summaries)).await;
                let _ = send.finish();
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
