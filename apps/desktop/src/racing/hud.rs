//! The race HUD: everything in `RaceState` that follows the state rather than the pose.
//! While you spectate, the instruments show the car you follow and `result` shows yours.
use super::{Game, color, dents, frame::line, pit::Pit, time};
use mumina_games_client::racing::{Gap, Split, Timing, View, order, surface};
use mumina_games_ui::{RaceRow, RaceState};
use mumina_protocol::SessionId;
use mumina_racing::wire::*;
use slint::ComponentHandle;

pub(super) fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// What the HUD needs to know besides the state itself.
pub(super) struct Hud<'a> {
    pub view: &'a View,
    pub me: SessionId,
    /// The car you follow after finishing.
    pub watch: Option<SessionId>,
    pub timing: &'a Timing,
    pub split: Option<Split>,
}

impl Game {
    pub(super) fn present(&self, view: &View) {
        let s = self.state();
        let st = &view.state;
        let id = self.driver.borrow().id;
        if !st.cars.iter().any(|c| c.id == id) {
            return;
        }
        let lobby = st.phase == Phase::Lobby;
        let active = matches!(st.phase, Phase::Countdown(_) | Phase::Racing);
        let results = st.phase == Phase::Results;
        if active != s.get_racing() || lobby != s.get_lobby() || results != s.get_results() {
            let message = if !lobby {
                ""
            } else if s.get_online() {
                "Anyone can choose the circuit. The host starts the race."
            } else {
                "Practice offline, or join the race on your Mumina server."
            };
            s.set_message(message.into());
            self.camera.set(None);
            if !active {
                self.release();
                s.set_menu(false);
                if s.get_paused() {
                    self.pause(false);
                }
            }
        }
        let watch = self.watch(view, id);
        let driver = self.driver.borrow();
        let hud = Hud {
            view,
            me: id,
            watch,
            timing: driver.timing(),
            split: driver.split(),
        };
        *self.row_ids.borrow_mut() = show(&s, &hud, &mut self.pit.borrow_mut(), &self.rows);
    }

    /// Whom to follow, and the switch between driving and spectating.
    fn watch(&self, view: &View, id: SessionId) -> Option<SessionId> {
        let mut spectator = self.spectator.get();
        let watch = spectator.update(id, view.state.phase, &order(view));
        self.spectator.set(spectator);
        let s = self.state();
        if watch.is_some() != s.get_spectating() {
            // Let go of every button before the keys start to mean something else.
            self.release();
            if watch.is_some() {
                self.chased.set(s.get_chase());
                s.set_chase(true);
            } else {
                s.set_chase(self.chased.get());
            }
        }
        watch
    }

    /// Switch to the car `by` places further down.
    pub(super) fn spectate(&self, by: i32) {
        self.look(|spectator, id, ranked| spectator.step(id, ranked, by));
    }

    /// Follow the driver on this line of the standings.
    pub(super) fn follow(&self, row: i32) {
        let target = usize::try_from(row)
            .ok()
            .and_then(|i| self.row_ids.borrow().get(i).copied());
        if let Some(target) = target {
            self.look(|spectator, id, ranked| {
                spectator.follow(id, ranked, target);
            });
        }
    }

    fn look(
        &self,
        change: impl FnOnce(&mut mumina_games_client::racing::Spectator, SessionId, &[&Car]),
    ) {
        let view = self.view.borrow().clone();
        if let Some(view) = view {
            let mut spectator = self.spectator.get();
            change(&mut spectator, self.driver.borrow().id, &order(&view));
            self.spectator.set(spectator);
            self.present(&view);
            self.window.window().request_redraw();
        }
    }
}

/// Fill the HUD. Returns the drivers in the order of the standings.
pub(super) fn show(
    s: &RaceState<'_>,
    hud: &Hud<'_>,
    pit: &mut Pit,
    rows: &slint::VecModel<RaceRow>,
) -> Vec<SessionId> {
    let (st, t) = (&hud.view.state, &hud.view.track);
    let lobby = st.phase == Phase::Lobby;
    let active = matches!(st.phase, Phase::Countdown(_) | Phase::Racing);
    let cars: Vec<&Car> = if lobby {
        st.cars.iter().collect()
    } else {
        order(hud.view)
    };
    let find = |id| cars.iter().position(|c| c.id == id);
    let Some(mine) = find(hud.me) else {
        return vec![];
    };
    let place = hud.watch.and_then(find).unwrap_or(mine);
    let (me, car) = (cars[mine], cars[place]);

    let is_host = st.cars[0].id == hud.me;
    s.set_host(is_host);
    s.set_lobby(lobby);
    s.set_lobby_laps(t.laps.into());
    s.set_self_ready(me.ready);
    s.set_ready_summary(if lobby && st.cars.len() > 1 {
        let ready = st.cars.iter().skip(1).filter(|c| c.ready).count() + 1;
        format!("{ready}/{} ready", st.cars.len()).into()
    } else {
        Default::default()
    });
    s.set_racing(active);
    s.set_results(st.phase == Phase::Results);

    s.set_spectating(hud.watch.is_some());
    if hud.watch.is_some() {
        s.set_watched(car.name.clone().into());
        s.set_watched_color(color(car.paint.rgb));
        let own = me.finished.map(time).unwrap_or_default();
        s.set_result(format!("You finished {}, {own}", ordinal(mine + 1)).into());
        s.set_watched_note(
            match car.pit {
                Some(p) if p.repair > 0 && usize::from(p.done) >= PIT_KEYS => {
                    "In the pits, repairs"
                }
                Some(_) => "In the pits",
                None if car.sinking > 0 => "In the water",
                None => "",
            }
            .into(),
        );
    }

    s.set_place(place as i32 + 1);
    s.set_field(cars.len() as i32);
    s.set_lap((car.laps + 1).min(t.laps).into());
    s.set_lap_count(t.laps.into());
    lap_times(s, car, hud);
    instruments(s, car, t);
    if active {
        let (warning, urgent) = warning(car);
        s.set_warning(warning.into());
        s.set_warning_urgent(urgent);
    }
    pit.show(s, car.pit.filter(|_| hud.watch.is_none()), car.service);
    s.set_banner(banner(st, me).into());

    let gates = t.gates.len();
    let ahead = usize::from(car.gates) < gates && car.finished.is_none();
    s.set_next(if ahead { car.gates.into() } else { -1 });
    s.set_target_line(if ahead && active {
        line(t, t.gates[usize::from(car.gates)]).into()
    } else {
        Default::default()
    });
    s.set_next_label(
        if car.finished.is_some() {
            format!("Finished {}", ordinal(place + 1))
        } else if ahead {
            format!("Checkpoint {} of {gates}", car.gates + 1)
        } else if car.laps + 1 >= t.laps {
            "Last lap, to the finish line".into()
        } else {
            "To the start line".into()
        }
        .into(),
    );

    let split = hud.split.filter(|_| hud.watch.is_none());
    s.set_split_ahead(split.is_some_and(|p| p.delta <= 0));
    s.set_split(
        split
            .map(|p| {
                let at = if p.gate == 0 {
                    "Lap".to_string()
                } else {
                    format!("Checkpoint {}", p.gate)
                };
                format!("{at}  {}", delta(p.delta))
            })
            .unwrap_or_default()
            .into(),
    );

    let gaps = hud.timing.gaps(&cars);
    let lines = cars
        .iter()
        .zip(gaps)
        .enumerate()
        .map(|(i, (c, gap))| RaceRow {
            position: i as i32 + 1,
            name: c.name.clone().into(),
            result: if lobby {
                if i == 0 {
                    "Host".into()
                } else if c.ready {
                    "Ready".into()
                } else {
                    format!("{:?}", c.paint.model).into()
                }
            } else if let Some(finish) = c.finished {
                time(finish).into()
            } else if c.service > 0 {
                "PIT".into()
            } else {
                gap_text(gap, c, t.laps).into()
            },
            detail: c.best_lap.map(time).unwrap_or_else(|| "–".into()).into(),
            color: color(c.paint.rgb),
            mine: c.id == hud.me,
            ready: c.ready,
            can_kick: lobby && is_host && c.id != hud.me,
            watched: Some(c.id) == hud.watch,
            can_follow: hud.watch.is_some() && c.id != hud.me && c.finished.is_none(),
            hurt: dents::stage(c.damage.worst()).into(),
        })
        .collect();
    crate::ui_util::sync_model(rows, lines);
    cars.iter().map(|c| c.id).collect()
}

fn lap_times(s: &RaceState<'_>, car: &Car, hud: &Hud<'_>) {
    const NONE: &str = "–:––.––";
    let clock = |ticks: Option<u32>| ticks.map_or_else(|| NONE.into(), time);
    let last = hud.timing.last_lap(car);
    s.set_clock(time(car.finished.unwrap_or(hud.view.state.ticks)).into());
    s.set_lap_clock(
        if car.finished.is_some() {
            clock(last)
        } else {
            time(hud.timing.current_lap(car))
        }
        .into(),
    );
    s.set_last_lap(clock(last).into());
    s.set_best(clock(car.best_lap).into());
    // The board can be a tick off the server's own lap time.
    let off = last
        .zip(car.best_lap)
        .map(|(last, best)| i64::from(last) - i64::from(best));
    s.set_last_is_best(off.is_some_and(|d| d.abs() <= 1));
    s.set_last_delta(match off {
        Some(d) if d.abs() > 1 => delta(d).into(),
        _ => Default::default(),
    });
}

fn instruments(s: &RaceState<'_>, car: &Car, t: &Track) {
    let under = surface(t, car.x, car.y);
    let mut ground = if car.airborne {
        "Airborne".into()
    } else if car.on_bridge {
        "Bridge deck".into()
    } else {
        format!("{under:?}")
    };
    if car.skidding && !car.airborne {
        ground += "  ·  DRIFT";
    } else if car.stained > 0 {
        ground += "  ·  red tires";
    }
    s.set_surface(ground.into());
    let grip = if car.airborne { 0 } else { car.line_grip };
    s.set_ground_grip(grip.into());
    s.set_ground_note(grip_text(grip, under).into());
    s.set_speed(car.speed * 3.6);
    s.set_fuel(car.fuel);
    s.set_tires(car.tires);
    s.set_draft(car.draft);
    s.set_dirty_air(car.dirty_air);
    s.set_damage_front(car.damage.front.into());
    s.set_damage_rear(car.damage.rear.into());
    s.set_damage_left(car.damage.left.into());
    s.set_damage_right(car.damage.right.into());
}

/// How worn-in ground feels, for `Car.line_grip`.
fn grip_text(percent: i8, ground: Surface) -> String {
    use Surface::*;
    let paved = matches!(ground, Asphalt | Concrete | Oil);
    let what = match (percent.signum(), paved) {
        (0, _) => return "Normal grip".into(),
        (1, true) => "rubbered in",
        (1, false) => "packed down",
        (_, true) => "off the line",
        _ => "churned up",
    };
    let sign = if percent > 0 { '+' } else { '−' };
    format!("{sign}{}%  {what}", percent.unsigned_abs())
}

/// The most pressing reason to stop, and whether it can't wait.
fn warning(car: &Car) -> (String, bool) {
    if car.finished.is_some() || car.service > 0 {
        return Default::default();
    }
    let d = car.damage;
    let worst = d.worst();
    let side = if worst == d.front {
        "Front"
    } else if worst == d.rear {
        "Rear"
    } else if worst == d.left {
        "Left side"
    } else {
        "Right side"
    };
    // A light tank is fast, so only warn when it is about to run dry.
    if car.fuel <= 0. {
        ("Out of fuel, crawl to a pit crew".into(), true)
    } else if dents::stage(worst) == 3 {
        (format!("{side} wrecked, pit for repairs"), true)
    } else if car.fuel < 6. {
        ("Nearly out of fuel, pit now".into(), true)
    } else if car.tires < 30. {
        ("Worn tires, pit soon".into(), car.tires < 12.)
    } else if dents::stage(worst) == 2 {
        (format!("{side} damaged"), false)
    } else {
        Default::default()
    }
}

fn banner(st: &Standings, me: &Car) -> String {
    let seconds = |ticks: u16| f32::from(ticks) / HZ as f32;
    match st.phase {
        Phase::Countdown(n) => format!("{}", u32::from(n).div_ceil(HZ)),
        Phase::Racing if me.finished.is_some() => String::new(),
        Phase::Racing if me.sinking > 0 => format!("Recovering  {:.1} s", seconds(me.sinking)),
        // The pit card has the middle of the screen.
        Phase::Racing if me.pit.is_some() => String::new(),
        // A knock-down sets the full stain; rolling over a fallen fan only half.
        Phase::Racing if me.stained + 40 > STAIN_TICKS => "Spectator down!".into(),
        Phase::Racing if st.ticks < HZ => "GO!".into(),
        _ => String::new(),
    }
}

fn gap_text(gap: Gap, car: &Car, laps: u8) -> String {
    match gap {
        Gap::Leader => format!("Lap {}", (car.laps + 1).min(laps)),
        Gap::Laps(1) => "+1 lap".into(),
        Gap::Laps(n) => format!("+{n} laps"),
        Gap::Ticks(n) if n >= 60 * HZ => format!("+{}", time(n)),
        Gap::Ticks(n) => format!("+{:.2}", f64::from(n) / f64::from(HZ)),
        Gap::Unknown => "–".into(),
    }
}

/// A split as signed seconds, "+0.42" behind or "−0.42" ahead.
fn delta(ticks: i64) -> String {
    let sign = match ticks.signum() {
        -1 => '−',
        0 => '±',
        _ => '+',
    };
    let a = ticks.unsigned_abs();
    let hz = u64::from(HZ);
    format!("{sign}{}.{:02}", a / hz, (a % hz) * 100 / hz)
}
