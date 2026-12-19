//! Fixed-step arcade simulation. Offline practice and the server apply the same rules.
mod circuits;
pub use circuits::*;
mod collision;
mod crowd;
pub use crowd::SPECTATOR_RADIUS;
mod driving;
#[cfg(test)]
use driving::handling;
use driving::{drive, road};
mod geometry;
pub use geometry::*;
mod track;
use mumina_protocol::{SessionId, racing::*};
use std::sync::Arc;
pub use track::*;

#[derive(Default, Clone, Copy)]
struct Motion {
    vx: f32,
    vy: f32,
    vz: f32,
    yaw: f32,
    keys: u8,
    serviced: Option<Point>,
    lap_start: u32,
    safe: Option<(f32, f32, f32)>,
    impact: f32,
}

pub struct Race {
    track: Arc<Track>,
    state: Standings,
    motion: Vec<Motion>,
    /// Scenery lookup for the track it was built from. Rebuilt whenever `track` changes.
    index: Option<(Arc<Track>, crowd::Index)>,
}

impl Default for Race {
    fn default() -> Self {
        Self {
            track: Arc::new(harbor_loop()),
            state: Standings {
                phase: Phase::Lobby,
                cars: Vec::new(),
                ticks: 0,
                downed: Vec::new(),
            },
            motion: Vec::new(),
            index: None,
        }
    }
}

impl Race {
    pub fn track(&self) -> &Arc<Track> {
        &self.track
    }
    pub fn state(&self) -> &Standings {
        &self.state
    }

    pub fn has_driver(&self, id: SessionId) -> bool {
        self.state.cars.iter().any(|c| c.id == id)
    }

    pub fn join(&mut self, id: SessionId, name: String, paint: Paint) -> Result<(), &'static str> {
        if self.state.phase != Phase::Lobby {
            return Err("Race underway. Join when the host reopens the lobby");
        }
        if self.state.cars.len() >= MAX_DRIVERS {
            return Err("All 16 grid slots are taken");
        }
        if self.state.cars.iter().any(|c| c.id == id) {
            return Err("Already on the grid");
        }
        let paint = paint.normalized();
        self.state
            .cars
            .push(new_car(&self.track, self.motion.len(), id, name, paint));
        self.motion.push(Motion::default());
        Ok(())
    }

    pub fn leave(&mut self, id: SessionId) {
        if let Some(i) = self.state.cars.iter().position(|c| c.id == id) {
            self.state.cars.remove(i);
            self.motion.remove(i);
            if self.state.cars.is_empty() || self.state.phase == Phase::Lobby {
                self.reset();
            }
        }
    }

    fn reset(&mut self) {
        self.state.phase = Phase::Lobby;
        self.state.ticks = 0;
        self.state.downed.clear();
        self.motion.fill(Motion::default());
        for (i, c) in self.state.cars.iter_mut().enumerate() {
            *c = new_car(&self.track, i, c.id, std::mem::take(&mut c.name), c.paint);
        }
    }

    pub fn apply(&mut self, id: SessionId, request: Request) -> Result<(), &'static str> {
        let i = self
            .state
            .cars
            .iter()
            .position(|c| c.id == id)
            .ok_or("Join the race first")?;
        match request {
            Request::Input(keys) => self.motion[i].keys = keys & 31,
            Request::Lobby | Request::Start | Request::Laps(_) | Request::Kick(_) if i != 0 => {
                return Err("Only the host can start, configure, kick, or reset");
            }
            Request::Lobby => self.reset(),
            _ if self.state.phase != Phase::Lobby => return Err("Wait for the lobby"),
            Request::Start => self.state.phase = Phase::Countdown(3 * HZ as u16),
            Request::Garage(paint) => self.state.cars[i].paint = paint.normalized(),
            Request::Ready(on) => self.state.cars[i].ready = on,
            Request::Laps(laps) => {
                if !(1..=12).contains(&laps) {
                    return Err("Choose 1–12 laps");
                }
                Arc::make_mut(&mut self.track).laps = laps;
                for c in &mut self.state.cars {
                    c.ready = false;
                }
            }
            Request::Kick(target) => {
                if target == id {
                    return Err("Host cannot kick self");
                }
                self.leave(target);
            }
            Request::Circuit(t) => {
                validate(&t)?;
                self.track = Arc::new(t);
                self.reset();
            }
            Request::ListLobbies | Request::CreateLobby { .. } | Request::JoinLobby { .. } => {
                return Err("Lobby management requests are handled by the server");
            }
        }
        Ok(())
    }

    pub fn step(&mut self) {
        match self.state.phase {
            Phase::Countdown(n) => {
                self.state.phase = if n <= 1 {
                    Phase::Racing
                } else {
                    Phase::Countdown(n - 1)
                };
                return;
            }
            Phase::Racing => {}
            _ => return,
        }
        self.state.ticks += 1;
        if !self
            .index
            .as_ref()
            .is_some_and(|(t, _)| Arc::ptr_eq(t, &self.track))
        {
            self.index = Some((self.track.clone(), crowd::Index::new(&self.track)));
        }
        let index = &self.index.as_ref().expect("built above").1;
        let Standings {
            cars,
            downed,
            ticks,
            ..
        } = &mut self.state;
        let ticks = *ticks;
        let mut occupied = [None; MAX_DRIVERS];
        for (i, c) in cars.iter().enumerate() {
            if c.service > 0 {
                occupied[i] = self.motion[i].serviced;
            }
        }
        let mut previous = [(0., 0.); MAX_DRIVERS];
        for (i, c) in cars.iter_mut().enumerate() {
            previous[i] = (c.x, c.y);
            c.stained = c.stained.saturating_sub(1);
            if c.finished.is_none() {
                let m = &mut self.motion[i];
                m.impact = 0.;
                if c.sinking > 0 {
                    c.sinking -= 1;
                    if c.sinking > 0 {
                        driving::submerge(&self.track, c, m);
                    } else {
                        m.vx = 0.;
                        m.vy = 0.;
                        (c.x, c.y, c.heading) = m.safe.unwrap_or_else(|| grid(&self.track, i));
                        c.on_bridge = deck(&self.track, c.x, c.y).is_some();
                        c.z = road(&self.track, c.x, c.y, c.on_bridge);
                        previous[i] = (c.x, c.y);
                    }
                    continue;
                }
                drive(&self.track, c, m, &occupied);
                if c.service > 0 {
                    occupied[i] = self.motion[i].serviced;
                }
            }
        }
        collision::resolve(&self.track, index, cars, &mut self.motion);
        for (i, c) in cars.iter_mut().enumerate() {
            if c.finished.is_none() {
                let m = &mut self.motion[i];
                crowd::trample(&self.track, index, c, m, downed);
                c.speed = m.vx.hypot(m.vy);
                if m.impact > 2.
                    && (c.impact_tick == 0
                        || ticks - c.impact_tick > 6
                        || m.impact > c.impact_speed)
                {
                    c.impact_tick = ticks;
                    c.impact_speed = m.impact;
                }
                if c.sinking > 0 {
                    continue;
                }
                if !c.airborne && !c.on_bridge {
                    if surface(&self.track, c.x, c.y) == Surface::Water {
                        c.sinking = SINK_TICKS;
                        c.speed = 0.;
                        c.skidding = false;
                        c.service = 0;
                        *m = Motion {
                            vx: m.vx * 0.65,
                            vy: m.vy * 0.65,
                            keys: m.keys,
                            safe: m.safe,
                            lap_start: m.lap_start,
                            ..Motion::default()
                        };
                        continue;
                    }
                    // Keep a dry margin so recovery doesn't put the nose straight back in the lake.
                    let (sin, cos) = c.heading.sin_cos();
                    if surface(&self.track, c.x + 12. * cos, c.y + 12. * sin) != Surface::Water
                        && [-4., 0., 4.].into_iter().all(|dx| {
                            [-4., 0., 4.].into_iter().all(|dy| {
                                surface(&self.track, c.x + dx, c.y + dy) != Surface::Water
                            })
                        })
                    {
                        m.safe = Some((c.x, c.y, c.heading));
                    }
                }
                progress(&self.track, c, &mut self.motion[i], ticks, previous[i]);
            }
        }
        if cars.iter().all(|c| c.finished.is_some()) {
            self.state.phase = Phase::Results;
        }
    }
}

fn new_car(track: &Track, i: usize, id: SessionId, name: String, paint: Paint) -> Car {
    let (x, y, heading) = grid(track, i);
    Car {
        id,
        name,
        paint,
        x,
        y,
        heading,
        speed: 0.,
        z: road(track, x, y, deck(track, x, y).is_some()),
        airborne: false,
        skidding: false,
        on_bridge: deck(track, x, y).is_some(),
        sinking: 0,
        impact_tick: 0,
        impact_speed: 0.,
        stained: 0,
        fuel: 100.,
        tires: 100.,
        service: 0,
        laps: 0,
        gates: 0,
        finished: None,
        best_lap: None,
        ready: false,
    }
}

fn progress(t: &Track, c: &mut Car, m: &mut Motion, tick: u32, (old_x, old_y): (f32, f32)) {
    if let Some(p) = t.gates.get(c.gates as usize) {
        if crosses(*p, (old_x, old_y), (c.x, c.y)) {
            c.gates += 1;
        }
    } else {
        let (s, co) = angle(t.direction).sin_cos();
        let along = |x: f32, y: f32| (x - t.start.x as f32) * co + (y - t.start.y as f32) * s;
        if along(old_x, old_y) < 0. && along(c.x, c.y) >= 0. && distance(t.start, c.x, c.y) <= 10. {
            c.gates = 0;
            c.laps += 1;
            let lap = tick - m.lap_start;
            c.best_lap = Some(c.best_lap.map_or(lap, |b| b.min(lap)));
            m.lap_start = tick;
            if c.laps == t.laps {
                c.finished = Some(tick);
                c.speed = 0.;
            }
        }
    }
}

#[cfg(test)]
mod tests;
