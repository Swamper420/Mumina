//! The pit stop card: ten letters to type, the wait after a wrong one, then repairs.
use mumina_games_ui::RaceState;
use mumina_racing::wire::*;
use slint::{ModelRc, SharedString, VecModel};

/// What the card needs to remember between states. The simulation only counts down, so the
/// longest wait seen is what a bar is full at.
#[derive(Default)]
pub(super) struct Pit {
    keys: Option<[u8; PIT_KEYS]>,
    fumble: u8,
    longest_fumble: u8,
    repair: u16,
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

fn seconds(ticks: u16) -> String {
    format!("{:.1} s", f32::from(ticks) / HZ as f32)
}

impl Pit {
    pub(super) fn show(&mut self, s: &RaceState<'_>, stop: Option<PitStop>, service: u16) {
        let Some(stop) = stop else {
            *self = Self::default();
            s.set_pit(false);
            return;
        };
        if self.keys != Some(stop.keys) {
            *self = Self {
                keys: Some(stop.keys),
                ..Self::default()
            };
            s.set_pit_keys(ModelRc::new(VecModel::from_iter(
                stop.keys.iter().map(|&k| SharedString::from(letter(k))),
            )));
        }
        if stop.fumble > self.fumble {
            self.longest_fumble = stop.fumble;
        }
        self.fumble = stop.fumble;
        self.repair = self.repair.max(stop.repair);
        let share = |left: u16, all: u16| f32::from(left) / f32::from(all.max(1));
        s.set_pit_done(stop.done.into());
        s.set_pit_time(seconds(service).into());
        s.set_pit_locked(stop.fumble > 0);
        s.set_pit_wait(share(stop.fumble.into(), self.longest_fumble.into()));
        s.set_pit_wait_text(seconds(stop.fumble.into()).into());
        s.set_pit_repairing(usize::from(stop.done) >= PIT_KEYS);
        s.set_pit_repair(1. - share(stop.repair, self.repair));
        s.set_pit_repair_text(if stop.repair > 0 {
            seconds(stop.repair).into()
        } else {
            Default::default()
        });
        s.set_pit(true);
    }
}
