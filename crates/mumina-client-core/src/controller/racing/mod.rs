//! A non-blocking client for the shared grid or local practice.
mod editor;
use super::ClientController;
use crate::ClientError;
pub use editor::*;
use mumina_net::{read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{SessionId, StreamKind, racing::*};
use mumina_racing::Race;
pub use mumina_racing::{
    CAR_RADIUS, HALF_SPAN, HALF_WIDTH, bridge_lift, cell, deck, distance, elevation, gate_distance,
    grid, north_pass, pine_bay, surface, validate,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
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
}

impl ClientController {
    pub async fn join_race(&self, paint: Paint) -> Result<Driver, ClientError> {
        let session = self.active_session_and_pubkey().await?.0;
        let (mut send, mut recv) = session
            .racing_connection()
            .open_bi()
            .await
            .map_err(mumina_net::NetError::from)?;
        write_stream_kind(&mut send, StreamKind::Racing).await?;
        write_cbor_frame(&mut send, &Request::Garage(paint)).await?;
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
        })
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
            },
        }
    }

    pub fn send(&mut self, req: Request) -> Result<(), String> {
        match &mut self.mode {
            Mode::Local { race, last } => {
                if matches!(req, Request::Start) {
                    *last = Instant::now();
                }
                race.apply(self.id, req).map_err(String::from)
            }
            Mode::Online { requests, .. } => requests.try_send(req).map_err(|e| e.to_string()),
        }
    }

    pub fn closed(&self) -> bool {
        matches!(&self.mode,Mode::Online{requests,..} if requests.is_closed())
    }

    /// Online snapshots are coalesced. Cap offline catch-up after a suspended window.
    pub fn poll(&mut self) -> Result<Option<View>, String> {
        match &mut self.mode {
            Mode::Local { race, last } => {
                let step = Duration::from_secs_f64(1. / HZ as f64);
                let now = Instant::now();
                *last = (*last).max(now - Duration::from_millis(200));
                while *last + step <= now {
                    *last += step;
                    race.step();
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
                    .map_err(|_| "Race closed. Use a v7.3 or newer racing server.")?
                {
                    Ok(updates.borrow_and_update().clone())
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
