//! Local stereo race mix. Synthesis and stream lifetime stay on one OS thread.
//! The existing MediaAudioOutput ring is the only path into the device callback.
//! Moments worth a sound of their own (the start, a lap, a warning) are cues, which the user can
//! replace, so those go through the app's cue player instead.
mod cues;
use super::{View, surface};
use crate::GamesClient;
use cues::RaceCues;
use mumina_audio::MediaAudioOutput;
use mumina_client_core::{ClientSettings, Cues, DeviceChoice};
use mumina_protocol::SessionId;
use mumina_racing::wire::*;
use std::{
    f32::consts::TAU,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct RaceSound {
    output: Option<Output>,
    failed: bool,
    /// The device was lost or refused: open it again then.
    retry_at: Option<Instant>,
    player: Option<Cues>,
    cues: RaceCues,
}

impl GamesClient {
    /// The sound of a race, with its cues (the start, laps, warnings) as the user set them.
    /// `RaceSound::default()` has no cues.
    pub fn race_sound(&self) -> RaceSound {
        RaceSound {
            player: Some(self.inner.cues.clone()),
            ..RaceSound::default()
        }
    }
}

struct Output {
    device: Option<DeviceChoice>,
    buffer: u16,
    tx: mpsc::SyncSender<(View, SessionId, f32)>,
    opened: Arc<AtomicBool>,
}

impl RaceSound {
    /// Returns false when playback failed. Muting or leaving the race resets the device.
    pub fn update(
        &mut self,
        view: &View,
        listener: SessionId,
        settings: &ClientSettings,
        level: f32,
    ) -> bool {
        // Followed even while silent, so that turning the sound up brings no old news.
        let heard = self.cues.update(view, listener);
        if let Some(player) = &self.player {
            for cue in heard {
                player.play_scaled(cue, level.clamp(0., 1.));
            }
        }
        if view.state.phase == Phase::Lobby || level <= 0. || settings.output_volume_pct == 0 {
            self.output = None;
            self.retry_at = None;
            self.failed = false;
            return true;
        }
        let buffer = settings.audio_buffer_ms;
        if self
            .output
            .as_ref()
            .is_none_or(|o| o.device != settings.output_device || o.buffer != buffer)
            && self.retry_at.is_none_or(|at| Instant::now() >= at)
        {
            self.retry_at = None;
            let opened = Arc::new(AtomicBool::new(false));
            let is_open = Arc::clone(&opened);
            let device = settings.output_device.clone();
            let id = device.clone();
            let (tx, rx) = mpsc::sync_channel(4);
            let spawned = thread::Builder::new()
                .name("race-stereo".into())
                .spawn(move || {
                    let Ok(mut out) = MediaAudioOutput::open(id.as_ref(), buffer) else {
                        return;
                    };
                    is_open.store(true, Ordering::Release);
                    let shared = out.shared();
                    let rate = out.sample_rate();
                    let mut mix = Mixer::new(rate);
                    let mut block = vec![0.; (rate / 200) as usize * 2];
                    let mut last = Instant::now();
                    while !shared.has_failed() && last.elapsed() < Duration::from_secs(2) {
                        loop {
                            match rx.try_recv() {
                                Ok((view, listener, volume)) => {
                                    mix.update(&view, listener);
                                    shared.set_volume(volume);
                                    last = Instant::now();
                                }
                                Err(mpsc::TryRecvError::Disconnected) => return,
                                Err(mpsc::TryRecvError::Empty) => break,
                            }
                        }
                        if out.queued_frames() < (rate / 25) as usize {
                            mix.render(&mut block);
                            out.push(&block);
                            shared.set_paused(false);
                        } else {
                            thread::sleep(Duration::from_millis(3));
                        }
                    }
                })
                .is_ok();
            self.failed |= !spawned;
            self.output = Some(Output {
                tx,
                device,
                buffer,
                opened,
            });
        }
        if let Some(o) = &self.output {
            let gain = level.clamp(0., 1.) * settings.output_volume_pct as f32 / 100.;
            if let Err(mpsc::TrySendError::Disconnected(_)) =
                o.tx.try_send((view.clone(), listener, gain))
            {
                self.failed = true;
                self.output = None;
                self.retry_at = Some(Instant::now() + Duration::from_secs(1));
            } else if o.opened.load(Ordering::Acquire) {
                self.failed = false;
            }
        }
        !self.failed
    }
}

struct Mixer {
    rate: f32,
    voices: Vec<Voice>,
    ticks: u32,
    notes: Vec<f32>,
    note_time: f32,
    echo: Vec<[f32; 2]>,
    cursor: usize,
}

impl Mixer {
    fn new(rate: u32) -> Self {
        Self {
            rate: rate as f32,
            voices: Vec::new(),
            ticks: 0,
            notes: vec![],
            note_time: 0.,
            echo: vec![[0.; 2]; rate as usize * 73 / 1000],
            cursor: 0,
        }
    }
    fn update(&mut self, v: &View, id: SessionId) {
        let s = &v.state;
        let Some(me) = s.cars.iter().find(|c| c.id == id) else {
            return;
        };
        let mut cue: &[f32] = &[];
        self.voices
            .retain(|voice| s.cars.iter().any(|c| c.id == voice.car.id));
        for c in &s.cars {
            let mine = c.id == id;
            let (dx, dy) = (c.x - me.x, c.y - me.y);
            let d = dx.hypot(dy);
            let voice = if let Some(voice) = self.voices.iter_mut().find(|o| o.car.id == c.id) {
                voice
            } else {
                self.voices.push(Voice::new(c, d));
                self.voices.last_mut().unwrap()
            };
            let old = &voice.car;
            // Each right pit button answers with a step up the scale.
            if mine
                && let (Some(now), Some(was)) = (c.pit, old.pit)
                && now.done > was.done
            {
                const SCALE: [f32; PIT_KEYS] = [
                    523., 587., 659., 698., 784., 880., 988., 1046., 1175., 1318.,
                ];
                let step = usize::from(now.done).min(PIT_KEYS);
                cue = &SCALE[step - 1..step];
            }
            if c.impact_tick != old.impact_tick {
                voice.crash = (c.impact_speed / 35.).clamp(0.12, 1.);
            }
            if !c.airborne && old.airborne {
                voice.thump = 0.72;
            }
            if c.sinking > 0 && old.sinking == 0 {
                voice.splash = 1.;
            }
            if gear(c) != gear(old) && c.speed > old.speed {
                voice.shift = 1.;
            }
            let dt = s.ticks.saturating_sub(self.ticks).max(1) as f32 / HZ as f32;
            let radial = ((d - voice.distance) / dt).clamp(-150., 150.);
            let pan = if mine {
                0.
            } else {
                (dx / (d + 3.)).clamp(-0.96, 0.96)
            };
            let gain = if mine {
                1.
            } else {
                0.52 / (1. + (d / 19.).powi(2))
            };
            voice.target = [gain * (1. - pan).sqrt(), gain * (1. + pan).sqrt()];
            if s.ticks != self.ticks {
                voice.load = ((c.speed - old.speed) / dt / 26.).clamp(0., 1.);
                voice.doppler = 343. / (343. + radial);
                voice.turn = ((c.heading - old.heading) / dt / 3.).clamp(-1., 1.);
            }
            voice.distance = d;
            voice.ground = if c.on_bridge {
                Surface::Concrete
            } else {
                surface(&v.track, c.x, c.y)
            };
            voice.car.clone_from(c);
        }
        if !cue.is_empty() {
            self.notes = cue.to_vec();
            self.note_time = 0.;
        }
        self.ticks = s.ticks;
    }
    fn render(&mut self, block: &mut [f32]) {
        let dt = 1. / self.rate;
        block.fill(0.);
        for voice in &mut self.voices {
            if voice.distance < 150. && voice.car.finished.is_none() {
                voice.render(block, dt);
            }
        }
        for frame in block.as_chunks_mut::<2>().0 {
            let t = self.note_time;
            if let Some(hz) = self.notes.get((t / 0.115) as usize) {
                let age = t % 0.115;
                let amp = (age * 400.).min(1.) * (1. - age / 0.115).powi(2);
                let note = 0.1 * amp * (TAU * age * hz).sin();
                frame[0] += note;
                frame[1] += note;
                self.note_time += dt;
            }
            // Short cross-channel reflections and a soft ceiling for crowded grids.
            let [l, r] = self.echo[self.cursor];
            self.echo[self.cursor] = [frame[0] + r * 0.23, frame[1] + l * 0.23];
            self.cursor = (self.cursor + 1) % self.echo.len();
            frame[0] = (frame[0] + r * 0.15).tanh();
            frame[1] = (frame[1] + l * 0.18).tanh();
        }
    }
}

/// Around the top speed of a quick car, in m/s.
const FLAT_OUT: f32 = 138.;
/// Seven gears, each good for this much speed.
const GEAR: f32 = 19.5;

fn gear(c: &Car) -> u8 {
    (c.speed / GEAR).min(6.) as u8
}

struct Voice {
    car: Car,
    distance: f32,
    ground: Surface,
    target: [f32; 2],
    gain: [f32; 2],
    doppler: f32,
    load: f32,
    turn: f32,
    wind: f32,
    rpm: f32,
    crank: f32,
    wheel: f32,
    squeal: f32,
    seed: u32,
    low: f32,
    mid: f32,
    grit: f32,
    skid: f32,
    crash: f32,
    thump: f32,
    splash: f32,
    shift: f32,
}
impl Voice {
    fn new(c: &Car, distance: f32) -> Self {
        Self {
            car: c.clone(),
            distance,
            ground: Surface::Asphalt,
            target: [0.; 2],
            gain: [0.; 2],
            doppler: 1.,
            load: 0.,
            turn: 0.,
            wind: 0.,
            rpm: 30.,
            crank: c.id as f32 % TAU,
            wheel: 0.,
            squeal: 0.,
            seed: u32::from(c.id) + 1,
            low: 0.,
            mid: 0.,
            grit: 0.,
            skid: 0.,
            crash: 0.,
            thump: 0.,
            splash: 0.,
            shift: 0.,
        }
    }
    fn render(&mut self, out: &mut [f32], dt: f32) {
        let c = &self.car;
        let pace = (c.speed / FLAT_OUT).clamp(0., 1.);
        let (pitch, high) = match c.paint.model {
            Model::Brawler => (0.82, false),
            Model::Korolla => (1.00, false),
            Model::Nauris => (1.18, true),
            Model::Vipera => (1.32, true),
        };
        let gear = gear(c) as f32;
        let hz = (31. + (c.speed - gear * GEAR) * 3.9 + gear * 12. + self.load * 12.)
            * self.doppler
            * pitch;
        let roll = if c.airborne { 0. } else { pace.sqrt() };
        let skid = if c.skidding { roll } else { 0. };
        let submerged = c.sinking > 0;
        for frame in out.as_chunks_mut::<2>().0 {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = self.seed as i32 as f32 / 2147483648.;
            self.low += (n - self.low) * (dt * 1950.).min(1.);
            self.mid += (n - self.mid) * (dt * 10500.).min(1.);
            let hiss = n - self.mid;
            let band = self.mid - self.low;
            self.grit *= 1. - dt * 370.;
            if n > 0.996 {
                self.grit = 1.;
            }
            self.rpm += (hz - self.rpm) * dt * 27.;
            self.crank = (self.crank + TAU * self.rpm * dt) % TAU;
            self.wheel = (self.wheel + TAU * (3. + pace * 50.) * dt) % TAU;
            let x = self.crank;
            let rumble = (x + 0.38 * (2. * x).sin()).sin()
                + 0.48 * (2. * x).sin()
                + if high {
                    0.32 * (5. * x).sin()
                } else {
                    0.42 * (3. * x).sin()
                };
            let motor = rumble * (0.052 + pace * 0.05 + self.load * 0.03) * (1. - self.shift * 0.8);
            let tread = self.wheel.sin();
            use Surface::*;
            let road = match self.ground {
                Asphalt => 0.047 * band + 0.009 * hiss,
                Concrete => 0.075 * band + 0.14 * self.low * tread.max(0.).powi(8),
                Dirt => 0.28 * self.low + 0.11 * band * (1. + tread),
                Grass => 0.19 * band * (0.75 + 0.5 * tread) + 0.04 * hiss,
                Sand => 0.092 * hiss + 0.13 * self.mid,
                Gravel => 0.35 * self.grit * n + 0.15 * band,
                Snow => 0.18 * self.mid + 0.25 * self.grit * band,
                Mud => 0.50 * self.low + 0.12 * tread * self.grit,
                Oil => 0.08 * band + 0.037 * (x * 6.).sin(),
                Water => 0.48 * self.low + 0.24 * self.grit * band,
            };
            self.skid += (skid - self.skid) * dt * 39.;
            self.squeal =
                (self.squeal + TAU * (470. + pace * 570. + tread * 31. + n * 78.) * dt) % TAU;
            let squeak = match self.ground {
                Asphalt | Concrete | Oil => 0.105,
                Snow => 0.055,
                _ => 0.018,
            };
            let slide = self.skid
                * (0.29 * band + squeak * (self.squeal.sin() + 0.38 * (2. * self.squeal).sin()));
            let noise = self.crash * (0.43 * n + 0.25 * (x * 9.).sin() + 0.34 * tread)
                + self.thump * (0.33 * tread + 0.50 * self.low)
                + self.shift * (0.11 * band - 0.085 * tread);
            let sample = if submerged {
                self.splash * (0.5 * self.mid + 0.55 * self.low + 0.22 * tread)
                    + 0.13 * self.grit * (x * 8.).sin() * c.sinking as f32 / SINK_TICKS as f32
            } else if c.service > 0 {
                let ratchet = (x * 12.).sin() * 0.10 + band * 0.24;
                ratchet * if c.service % 30 < 12 { 1. } else { 0.08 }
            } else {
                motor + road * roll + slide + pace * pace * self.low * 0.17 + noise
            };
            // Decorrelate the side wind from the mid signal. Cornering loads the
            // outside tires, moving just the tread and squeal across the stereo field.
            let side_noise = (self.seed as u16 as f32 - 32768.) / 32768.;
            self.wind += (side_noise - self.wind) * (dt * 4700.).min(1.);
            let side = self.wind * pace * pace * if c.airborne { 0.26 } else { 0.085 }
                + self.turn * (road * roll + slide) * 0.38;
            for (i, s) in frame.iter_mut().enumerate() {
                self.gain[i] += (self.target[i] - self.gain[i]) * dt * 85.;
                *s += (sample + if i == 0 { side } else { -side }) * self.gain[i];
            }
            self.crash *= 1. - dt * 11.;
            self.thump *= 1. - dt * 19.;
            self.splash *= 1. - dt * 4.;
            self.shift *= 1. - dt * 21.;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::racing::Driver;
    use std::sync::Arc;

    fn scene() -> View {
        let mut d = Driver::practice(Paint::basic(Model::Korolla, 0));
        let mut v = d.poll().unwrap().unwrap();
        v.state.phase = Phase::Racing;
        v.state.cars[0].speed = 42.;
        v
    }

    #[test]
    fn surfaces_are_distinct_stereo_and_bounded() {
        let mut v = scene();
        let mut previous = Vec::new();
        for ground in SURFACES {
            Arc::make_mut(&mut v.track).terrain.fill(ground as u8);
            let mut mixer = Mixer::new(48000);
            mixer.update(&v, 1);
            let mut block = vec![0.; 9600];
            mixer.render(&mut block);
            assert!(block.iter().all(|s| s.is_finite() && s.abs() <= 1.));
            assert!(block.iter().any(|s| s.abs() > 0.05));
            assert!(!previous.contains(&block));
            assert!(
                block
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .any(|s| (s[0] - s[1]).abs() > 0.001)
            );
            previous.push(block);
        }
    }

    #[test]
    fn impacts_scale_with_speed_and_do_not_retrigger_on_repeat_updates() {
        let v = scene();
        let render = |speed: f32, skid: bool, water: bool| {
            let mut mixer = Mixer::new(44100);
            let mut v = v.clone();
            mixer.update(&v, 1);
            let mut samples = [0.; 4096];
            mixer.render(&mut samples);
            v.state.ticks = 10;
            let c = &mut v.state.cars[0];
            c.skidding = skid;
            if speed > 0. {
                c.impact_tick = 9;
                c.impact_speed = speed;
            }
            if water {
                c.sinking = SINK_TICKS;
                c.speed = 0.;
            }
            mixer.update(&v, 1);
            mixer.render(&mut samples);
            let decayed = mixer.voices[0].crash;
            mixer.update(&v, 1);
            assert_eq!(mixer.voices[0].crash, decayed);
            samples
        };
        let base = render(0., false, false);
        let difference = |block: [f32; 4096]| {
            block
                .iter()
                .zip(&base)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f32>()
        };
        let tap = difference(render(5., false, false));
        let crash = difference(render(32., false, false));
        assert!(tap > 0.5 && crash > tap * 5.);
        assert!(difference(render(0., true, false)) > 1.);
        assert!(difference(render(0., false, true)) > 1.);
    }

    #[test]
    fn right_pit_buttons_climb_the_scale() {
        let mut v = scene();
        let mut mixer = Mixer::new(48000);
        let mut cue = |v: &mut View, pit: Option<PitStop>| {
            v.state.ticks += 2;
            v.state.cars[0].pit = pit;
            v.state.cars[0].service = u16::from(pit.is_some());
            mixer.notes.clear();
            mixer.update(v, 1);
            mixer.notes.clone()
        };
        let stop = |done, fumble| {
            Some(PitStop {
                keys: [GAS; PIT_KEYS],
                done,
                fumble,
                repair: 0,
            })
        };
        assert!(cue(&mut v, stop(0, 0)).is_empty());
        let first = cue(&mut v, stop(1, 0));
        let last = cue(&mut v, stop(PIT_KEYS as u8, 0));
        assert!(first.len() == 1 && last[0] > first[0]);
        // Wrong ones and the release are cues of their own.
        assert!(cue(&mut v, None).is_empty());
        cue(&mut v, stop(3, 0));
        assert!(cue(&mut v, stop(3, 20)).is_empty());
    }

    #[test]
    fn passing_car_pans_and_doppler_changes_sign() {
        let mut v = scene();
        let mut other = v.state.cars[0].clone();
        other.id = 2;
        other.x -= 15.;
        v.state.cars[0].finished = Some(1);
        v.state.cars.push(other);
        let mut mixer = Mixer::new(48000);
        mixer.update(&v, 1);
        for (x, left) in [(-8., true), (12., false)] {
            v.state.ticks += 10;
            v.state.cars[1].x = v.state.cars[0].x + x;
            mixer.update(&v, 1);
            let mut block = [0.; 9600];
            mixer.render(&mut block);
            let energy = |i: usize| block.iter().skip(i).step_by(2).map(|s| s * s).sum::<f32>();
            assert_eq!(energy(0) > energy(1), left);
            assert_eq!(mixer.voices[1].doppler > 1., left);
        }
    }
}
