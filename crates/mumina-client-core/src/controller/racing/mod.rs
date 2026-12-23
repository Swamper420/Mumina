//! A non-blocking client for the shared grid or local practice.
mod coach;
mod sound;
use coach::Coach;
pub use coach::{SPLIT_TICKS, Split};
pub use sound::RaceSound;
mod editor;
#[cfg(test)]
mod fixture;
mod garage;
mod library;
pub(super) mod rooms;
mod smooth;
mod spectate;
mod timing;
use super::ClientController;
use crate::ClientError;
pub use editor::*;
use mumina_net::{read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{SessionId, StreamKind, racing::*};
use mumina_racing::Race;
pub use mumina_racing::{
    CAR_LENGTH, CAR_WIDTH, CIRCUITS, HALF_SPAN, HALF_WIDTH, PIT_RADIUS, SPECTATOR_RADIUS, Stats,
    angle, bridge_axes, bridge_lift, cell, coast_run, deck, distance, elevation, gate_distance,
    grid, harbor_loop, hill, pine_bay, radius, stats, surface, validate,
};
pub use smooth::Pose;
use smooth::Timeline;
pub use spectate::Spectator;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
pub use timing::{Gap, Timing};
use tokio::sync::{mpsc, watch};

#[derive(Clone)]
pub struct View {
    pub track: Arc<Track>,
    pub state: Standings,
}

enum Mode {
    Local {
        race: Race,
        last: Instant,
        paused: bool,
    },
    Online {
        requests: mpsc::Sender<Request>,
        updates: watch::Receiver<Option<View>>,
        errors: mpsc::Receiver<String>,
    },
}

pub struct Driver {
    pub id: SessionId,
    mode: Mode,
    timeline: Timeline,
    coach: Coach,
    timing: Timing,
}

impl ClientController {
    async fn open_race_stream(&self, first: Request) -> Result<Driver, ClientError> {
        let session = self.active_session_and_pubkey().await?.0;
        let (mut send, mut recv) = session
            .racing_connection()
            .open_bi()
            .await
            .map_err(mumina_net::NetError::from)?;
        write_stream_kind(&mut send, StreamKind::Racing).await?;
        write_cbor_frame(&mut send, &first).await?;
        let (requests, mut queue) = mpsc::channel(16);
        let (tx, updates) = watch::channel(None);
        let (err, errors) = mpsc::channel(4);
        tokio::spawn(async move {
            let writer = async {
                while let Some(req) = queue.recv().await {
                    if write_cbor_frame(&mut send, &req).await.is_err() {
                        break;
                    }
                }
            };
            let reader = async {
                let mut track = None;
                while let Ok(Some(event)) = read_cbor_frame::<Event>(&mut recv).await {
                    match event {
                        Event::Circuit(t) if validate(&t).is_ok() => track = Some(Arc::new(t)),
                        Event::Update(state) if (1..=MAX_DRIVERS).contains(&state.cars.len()) => {
                            let Some(track) = track.clone() else {
                                break;
                            };
                            tx.send_replace(Some(View { track, state }));
                        }
                        Event::Error(e) => {
                            let _ = err.try_send(e);
                        }
                        _ => break,
                    }
                }
            };
            tokio::select! { _=reader=>{}, _=writer=>{} }
        });
        Ok(Driver {
            id: session.session_id(),
            mode: Mode::Online {
                requests,
                updates,
                errors,
            },
            timeline: Timeline::online(),
            coach: Coach::default(),
            timing: Timing::default(),
        })
    }

    pub async fn join_race(&self, paint: Paint) -> Result<Driver, ClientError> {
        self.open_race_stream(Request::Garage(paint.normalized()))
            .await
    }

    pub async fn create_race_lobby(
        &self,
        name: String,
        paint: Paint,
    ) -> Result<Driver, ClientError> {
        self.open_race_stream(Request::CreateLobby {
            name,
            paint: paint.normalized(),
        })
        .await
    }

    pub async fn join_race_lobby(
        &self,
        lobby_id: u32,
        paint: Paint,
    ) -> Result<Driver, ClientError> {
        self.open_race_stream(Request::JoinLobby {
            lobby_id,
            paint: paint.normalized(),
        })
        .await
    }

    pub async fn list_race_lobbies(&self) -> Result<Vec<LobbySummary>, String> {
        let session = self
            .active_session_and_pubkey()
            .await
            .map_err(|e| e.to_string())?
            .0;
        let (mut send, mut recv) = session
            .racing_connection()
            .open_bi()
            .await
            .map_err(|e| e.to_string())?;
        write_stream_kind(&mut send, StreamKind::Racing)
            .await
            .map_err(|e| e.to_string())?;
        write_cbor_frame(&mut send, &Request::ListLobbies)
            .await
            .map_err(|e| e.to_string())?;
        let _ = send.finish();
        match tokio::time::timeout(Duration::from_secs(10), read_cbor_frame::<Event>(&mut recv))
            .await
        {
            Ok(Ok(Some(Event::Lobbies(list)))) => Ok(list),
            Ok(Ok(Some(Event::Error(e)))) => Err(e),
            _ => Err("Could not list race lobbies".into()),
        }
    }
}

impl Driver {
    pub fn practice(paint: Paint) -> Self {
        let mut race = Race::default();
        race.join(1, "You".into(), paint).expect("empty grid");
        Self {
            id: 1,
            mode: Mode::Local {
                race,
                last: Instant::now(),
                paused: false,
            },
            timeline: Timeline::default(),
            coach: Coach::default(),
            timing: Timing::default(),
        }
    }

    pub fn online(&self) -> bool {
        matches!(self.mode, Mode::Online { .. })
    }

    /// Freeze offline practice. Online races keep running on the server.
    pub fn pause(&mut self, on: bool) {
        if let Mode::Local { last, paused, .. } = &mut self.mode {
            if *paused && !on {
                *last = Instant::now();
                self.timeline.clear();
            }
            *paused = on;
        }
    }

    pub fn paused(&self) -> bool {
        matches!(self.mode, Mode::Local { paused: true, .. })
    }

    /// Car poses to draw at `now`, between the two authoritative states around it.
    pub fn poses(&self, now: Instant) -> Option<Vec<Pose>> {
        if self.paused() {
            return None;
        }
        self.timeline.sample(now)
    }

    /// Your latest checkpoint or lap split against your best lap, while it is on screen.
    pub fn split(&self) -> Option<Split> {
        self.coach.split(self.coach.now())
    }

    /// Lap times and gaps of every car in this race.
    pub fn timing(&self) -> &Timing {
        &self.timing
    }

    /// Your best lap on this circuit, replayed in step with the lap you are driving.
    pub fn ghost(&self, now: Instant) -> Option<Pose> {
        let tick = if self.paused() {
            None
        } else {
            self.timeline.tick(now)
        };
        self.coach
            .ghost(tick.unwrap_or_else(|| f64::from(self.coach.now())))
    }

    pub fn send(&mut self, req: Request) -> Result<(), String> {
        match &mut self.mode {
            Mode::Local { race, last, .. } => {
                if matches!(req, Request::Start) {
                    *last = Instant::now();
                }
                if !matches!(req, Request::Input(_)) {
                    self.timeline.clear();
                }
                race.apply(self.id, req).map_err(String::from)
            }
            Mode::Online { requests, .. } => {
                if let Request::Circuit(t) = &req {
                    t.check_size()?;
                }
                requests.try_send(req).map_err(|e| e.to_string())
            }
        }
    }

    pub fn closed(&self) -> bool {
        matches!(&self.mode,Mode::Online{requests,..} if requests.is_closed())
    }

    /// Online snapshots are coalesced. Cap offline catch-up after a suspended window.
    pub fn poll(&mut self) -> Result<Option<View>, String> {
        match &mut self.mode {
            Mode::Local { race, last, paused } => {
                let step = Duration::from_secs_f64(1. / HZ as f64);
                let now = Instant::now();
                if *paused {
                    *last = now;
                }
                if now.saturating_duration_since(*last) > Duration::from_millis(200) {
                    *last = now.checked_sub(Duration::from_millis(200)).unwrap_or(now);
                    self.timeline.clear();
                }
                while *last + step <= now {
                    *last += step;
                    race.step();
                    self.coach.observe(self.id, race.track(), race.state());
                    self.timing.observe(race.track(), race.state());
                    if race.state().phase == Phase::Racing {
                        self.timeline
                            .step(race.state().ticks, *last, smooth::poses(race.state()));
                    }
                }
                if race.state().phase != Phase::Racing {
                    self.timeline.clear();
                }
                Ok(Some(View {
                    track: race.track().clone(),
                    state: race.state().clone(),
                }))
            }
            Mode::Online {
                updates, errors, ..
            } => {
                if let Ok(e) = errors.try_recv() {
                    return Err(e);
                }
                if updates
                    .has_changed()
                    .map_err(|_| "Race closed. Check that your server supports large circuits.")?
                {
                    let view = updates.borrow_and_update().clone();
                    if let Some(v) = &view {
                        self.timeline.arrive(Instant::now(), &v.state);
                        self.coach.observe(self.id, &v.track, &v.state);
                        self.timing.observe(&v.track, &v.state);
                    }
                    Ok(view)
                } else {
                    Ok(None)
                }
            }
        }
    }
}

/// Sort finishers by elapsed time, then live cars by progress and distance to next gate.
pub fn order(view: &View) -> Vec<&Car> {
    let mut cars: Vec<_> = view.state.cars.iter().collect();
    let remaining = |c: &Car| {
        view.track.gates.get(c.gates as usize).map_or_else(
            || distance(view.track.start, c.x, c.y),
            |g| gate_distance(*g, c.x, c.y),
        )
    };
    cars.sort_by(|a, b| {
        a.finished
            .unwrap_or(u32::MAX)
            .cmp(&b.finished.unwrap_or(u32::MAX))
            .then_with(|| (b.laps, b.gates).cmp(&(a.laps, a.gates)))
            .then_with(|| remaining(a).total_cmp(&remaining(b)))
    });
    cars
}

impl ClientController {
    /// Retrieve only the requested track. Listing even a full library is a small frame.
    pub async fn server_tracks(&self, req: TrackRequest) -> Result<TrackResponse, String> {
        let session = self
            .active_session_and_pubkey()
            .await
            .map_err(|e| e.to_string())?
            .0;
        if let TrackRequest::Save(t) = &req {
            t.check_size()?;
        }
        let exchange = async {
            let (mut send, mut recv) = session
                .racing_connection()
                .open_bi()
                .await
                .map_err(mumina_net::NetError::from)?;
            write_stream_kind(&mut send, StreamKind::TrackLibrary).await?;
            write_cbor_frame(&mut send, &req).await?;
            let _ = send.finish();
            read_cbor_frame::<TrackResponse>(&mut recv).await
        };
        match tokio::time::timeout(Duration::from_secs(15), exchange).await {
            Ok(Ok(Some(TrackResponse::Error(e)))) => Err(e),
            Ok(Ok(Some(resp))) => {
                if let TrackResponse::Loaded(t) = &resp {
                    validate(t)?;
                }
                Ok(resp)
            }
            _ => Err(
                "Server circuit library unavailable. Check your connection and server version."
                    .into(),
            ),
        }
    }
}
