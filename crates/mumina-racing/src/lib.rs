//! Fixed-step arcade simulation. Offline practice and the server apply the same rules.
mod collision;
mod track;
use mumina_protocol::{SessionId, racing::*};
use std::sync::Arc;
pub use track::*;

#[derive(Default, Clone, Copy)]
struct Motion {
    vx: f32,
    vy: f32,
    keys: u8,
    serviced: Option<Point>,
    lap_start: u32,
}

pub struct Race {
    track: Arc<Track>,
    state: Standings,
    motion: Vec<Motion>,
}

impl Default for Race {
    fn default() -> Self {
        Self {
            track: Arc::new(pine_bay()),
            state: Standings {
                phase: Phase::Lobby,
                cars: Vec::new(),
                ticks: 0,
            },
            motion: Vec::new(),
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
            Request::Input(keys) => self.motion[i].keys = keys & 15,
            Request::Lobby | Request::Start if i != 0 => {
                return Err("Only the host can start or reset");
            }
            Request::Lobby => self.reset(),
            _ if self.state.phase != Phase::Lobby => return Err("Wait for the lobby"),
            Request::Start => self.state.phase = Phase::Countdown(3 * HZ as u16),
            Request::Garage(paint) => self.state.cars[i].paint = paint,
            Request::Circuit(t) => {
                validate(&t)?;
                self.track = Arc::new(t);
                self.reset();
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
        let cars = &mut self.state.cars;
        let mut occupied = [None; MAX_DRIVERS];
        for (i, c) in cars.iter().enumerate() {
            if c.service > 0 {
                occupied[i] = self.motion[i].serviced;
            }
        }
        let mut previous = [(0., 0.); MAX_DRIVERS];
        for (i, c) in cars.iter_mut().enumerate() {
            previous[i] = (c.x, c.y);
            if c.finished.is_none() {
                drive(&self.track, c, &mut self.motion[i], &occupied);
                if c.service > 0 {
                    occupied[i] = self.motion[i].serviced;
                }
            }
        }
        collision::resolve(&self.track, cars, &mut self.motion);
        for (i, c) in cars.iter_mut().enumerate() {
            if c.finished.is_none() {
                c.speed = self.motion[i].vx.hypot(self.motion[i].vy);
                progress(
                    &self.track,
                    c,
                    &mut self.motion[i],
                    self.state.ticks,
                    previous[i],
                );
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
        fuel: 100.,
        tires: 100.,
        service: 0,
        laps: 0,
        gates: 0,
        finished: None,
        best_lap: None,
    }
}

// Speed multiplier and lateral grip. Loose ground trades speed for longer slides.
fn handling(s: Surface) -> (f32, f32) {
    use Surface::*;
    match s {
        Asphalt => (1., 13.),
        Concrete => (0.96, 12.),
        Grass => (0.52, 6.),
        Dirt => (0.83, 8.),
        Sand => (0.42, 7.),
        Gravel => (0.73, 6.),
        Snow => (0.69, 3.),
        Mud => (0.34, 4.),
        Oil => (0.92, 0.65),
        Water => (0.24, 2.4),
    }
}

fn drive(t: &Track, c: &mut Car, m: &mut Motion, occupied: &[Option<Point>]) {
    const DT: f32 = 1. / HZ as f32;
    if c.service > 0 {
        c.service -= 1;
        if c.service == 0 {
            c.fuel = 100.;
            c.tires = 100.;
        }
        return;
    }
    // Suppress repeat stops only while still inside the bay that just served us.
    // Neighbouring pit circles can overlap without becoming a single service zone.
    m.serviced = m.serviced.filter(|p| distance(*p, c.x, c.y) <= PIT_RADIUS);
    if m.serviced.is_none()
        && c.speed < 8.
        && let Some((bay, _)) = t
            .objects
            .iter()
            .filter(|(p, k)| {
                *k == Prop::Pit
                    && distance(*p, c.x, c.y) <= PIT_RADIUS
                    && !occupied.contains(&Some(*p))
            })
            .min_by(|(a, _), (b, _)| distance(*a, c.x, c.y).total_cmp(&distance(*b, c.x, c.y)))
    {
        c.service = 2 * HZ as u16;
        m.serviced = Some(*bay);
        m.vx = 0.;
        m.vy = 0.;
        c.speed = 0.;
        return;
    }

    let (factor, grip) = handling(surface(t, c.x, c.y));
    let (top, accel, turn) = match c.paint.model {
        Model::Korolla => (45., 26., 2.55),
        Model::Nauris => (39., 32., 3.12),
    };
    let (s, co) = c.heading.sin_cos();
    let forward = m.vx * co + m.vy * s;
    let key = |bit: u8| if m.keys & bit != 0 { 1. } else { 0. };
    let steer = key(RIGHT) - key(LEFT);
    let throttle = key(GAS) - key(BRAKE);
    let tire_grip = 0.45 + 0.0055 * c.tires;
    c.heading += steer * turn * (c.speed / 6.).min(1.) * if forward < -0.5 { -DT } else { DT };
    let (s, co) = c.heading.sin_cos();
    let skid = m.vy * co - m.vx * s;
    let friction = skid * grip * tire_grip;
    let braking = throttle * forward < 0.;
    let power = if braking {
        48.
    } else if c.fuel <= 0. {
        6.
    } else {
        accel
    };
    let limit = top * factor * if forward < 0. { 0.45 } else { 1. };
    let drag = 0.48 + ((c.speed - limit) * 0.7).max(0.) + if throttle == 0. { 0.65 } else { 0. };
    let slope =
        |x, y| (elevation(t, c.x + x, c.y + y) - elevation(t, c.x - x, c.y - y)).clamp(-1., 1.);
    m.vx += (co * throttle * power + s * friction - m.vx * drag - slope(1., 0.) * 6.) * DT;
    m.vy += (s * throttle * power - co * friction - m.vy * drag - slope(0., 1.) * 6.) * DT;
    c.x += m.vx * DT;
    c.y += m.vy * DT;
    c.speed = m.vx.hypot(m.vy);
    c.fuel = (c.fuel - DT * (0.012 * c.speed + 0.96 * throttle.abs())).max(0.);
    c.tires = (c.tires - DT * (0.019 * c.speed + 0.14 * skid.abs())).max(0.);
}

fn progress(t: &Track, c: &mut Car, m: &mut Motion, tick: u32, (old_x, old_y): (f32, f32)) {
    if let Some(p) = t.gates.get(c.gates as usize) {
        if distance(*p, c.x, c.y) <= GATE_RADIUS {
            c.gates += 1;
        }
    } else {
        let (s, co) = (t.direction as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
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
