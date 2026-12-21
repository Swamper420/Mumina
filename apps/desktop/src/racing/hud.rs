//! The race HUD: everything in `RaceState` that follows the state rather than the pose.
use super::{Game, color, frame::line, time};
use crate::RaceRow;
use mumina_client_core::racing::{View, order, surface};
use mumina_protocol::racing::*;
use slint::{ModelRc, SharedString, VecModel};

fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// The keycap for a pit button.
fn letter(key: u8) -> &'static str {
    match key {
        GAS => "W",
        LEFT => "A",
        BRAKE => "S",
        _ => "D",
    }
}

impl Game {
    pub(super) fn present(&self, view: &View) {
        let s = self.state();
        let st = &view.state;
        let t = &view.track;
        let id = self.driver.borrow().id;
        let Some(me) = st.cars.iter().find(|c| c.id == id) else {
            return;
        };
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
        let is_host = st.cars[0].id == id;
        s.set_host(is_host);
        s.set_lobby(lobby);
        s.set_lobby_laps(t.laps as i32);
        s.set_self_ready(me.ready);
        if lobby && st.cars.len() > 1 {
            let ready_count = st
                .cars
                .iter()
                .enumerate()
                .filter(|(i, c)| *i == 0 || c.ready)
                .count();
            s.set_ready_summary(format!("{ready_count}/{} ready", st.cars.len()).into());
        } else {
            s.set_ready_summary(Default::default());
        }
        s.set_racing(active);
        s.set_results(results);

        let cars = if lobby {
            st.cars.iter().collect()
        } else {
            order(view)
        };
        let place = cars.iter().position(|c| c.id == id).unwrap_or_default() + 1;
        s.set_position(format!("{place}/{}", cars.len()).into());
        s.set_lap(format!("{}/{}", (me.laps + 1).min(t.laps), t.laps).into());
        s.set_clock(time(me.finished.unwrap_or(st.ticks)).into());
        s.set_best(
            me.best_lap
                .map(time)
                .unwrap_or_else(|| "–:––.––".into())
                .into(),
        );
        let gates = t.gates.len();
        let ahead = (me.gates as usize) < gates && me.finished.is_none();
        s.set_next(if ahead { me.gates as i32 } else { -1 });
        s.set_target_line(if ahead && active {
            line(t, t.gates[me.gates as usize]).into()
        } else {
            Default::default()
        });
        let next = if me.finished.is_some() {
            format!("Finished {}", ordinal(place))
        } else if ahead {
            format!("Checkpoint {} of {gates}", me.gates + 1)
        } else if me.laps + 1 >= t.laps {
            "Final lap · cross the finish line".into()
        } else {
            "Cross the start line".into()
        };
        s.set_next_label(next.into());
        let mut ground = if me.airborne {
            "Airborne".into()
        } else if me.on_bridge {
            "Bridge deck".into()
        } else {
            format!("{:?}", surface(t, me.x, me.y))
        };
        if me.skidding && !me.airborne {
            ground += "  ·  DRIFT";
        }
        if me.stained > 0 {
            ground += "  ·  red tires";
        }
        // A light tank is fast, so only warn when it is about to run dry.
        if me.fuel <= 0. {
            ground += "  ·  out of fuel, crawl to a pit crew";
        } else if me.fuel < 6. {
            ground += "  ·  nearly out of fuel";
        }
        if me.tires < 30. {
            ground += "  ·  worn tires";
        }
        s.set_surface(ground.into());
        s.set_speed(me.speed * 3.6);
        s.set_fuel(me.fuel);
        s.set_tires(me.tires);
        s.set_draft(me.draft);
        s.set_dirty_air(me.dirty_air);
        self.show_pit(me);
        let seconds = |ticks: u16| f32::from(ticks) / HZ as f32;
        let banner = match st.phase {
            Phase::Countdown(n) => format!("{}", u32::from(n).div_ceil(HZ)),
            Phase::Racing if me.finished.is_some() => String::new(),
            Phase::Racing if me.sinking > 0 => format!("Recovering  {:.1} s", seconds(me.sinking)),
            // The pit card has the middle of the screen.
            Phase::Racing if me.pit.is_some() => String::new(),
            // A knock-down sets the full stain; rolling over a fallen fan only half.
            Phase::Racing if me.stained + 40 > STAIN_TICKS => "Spectator down!".into(),
            Phase::Racing if st.ticks < HZ => "GO!".into(),
            _ => String::new(),
        };
        s.set_banner(banner.into());
        let split = self.driver.borrow().split();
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

        let ids: Vec<_> = cars.iter().map(|c| c.id).collect();
        *self.row_ids.borrow_mut() = ids;
        let rows = cars
            .iter()
            .enumerate()
            .map(|(i, c)| RaceRow {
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
                    format!("Lap {}", (c.laps + 1).min(t.laps)).into()
                },
                detail: c.best_lap.map(time).unwrap_or_else(|| "–".into()).into(),
                color: color(c.paint.rgb),
                mine: c.id == id,
                ready: c.ready,
                can_kick: lobby && is_host && c.id != id,
            })
            .collect();
        crate::ui_util::sync_model(&self.rows, rows);
    }

    /// The buttons that finish your pit stop.
    fn show_pit(&self, me: &Car) {
        let s = self.state();
        let Some(stop) = me.pit else {
            self.pit.set(None);
            s.set_pit(false);
            return;
        };
        if self.pit.replace(Some(stop.keys)) != Some(stop.keys) {
            s.set_pit_keys(ModelRc::new(VecModel::from_iter(
                stop.keys.iter().map(|&k| SharedString::from(letter(k))),
            )));
        }
        s.set_pit_done(stop.done.into());
        s.set_pit_fumble(stop.fumble > 0);
        s.set_pit_time(format!("{:.1} s", f32::from(me.service) / HZ as f32).into());
        s.set_pit(true);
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
