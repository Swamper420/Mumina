//! Turn playback: a resolved turn's events become timed steps, and [`Playback`] decides for
//! each new battle view whether to play its turn, keep playing or show it as it is.
//! Pure (no UI, no clock), so every ordering can be tested.

use std::collections::VecDeque;

use mumina_client_core::chicken::{BattleEvent, BattleView, Fighter, Stat, Status};

/// A whole turn plays within this many milliseconds, however long its log.
const TURN_MS: u32 = 4000;
/// Steps of a long turn are not squeezed below this.
const MIN_MS: u32 = 110;

/// What a turn changes on one fighter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    pub hp: u16,
    pub max_hp: u16,
    pub status: Status,
    pub stages: [i8; 7],
}

impl Standing {
    pub fn of(f: &Fighter) -> Self {
        Self {
            hp: f.hp,
            max_hp: f.max_hp,
            status: f.status,
            stages: f.stages,
        }
    }
}

/// Colour and size of the floating text over a fighter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// Misses, blocks and other notes.
    #[default]
    Note,
    Hit,
    /// Not very effective.
    Weak,
    Super,
    Crit,
    Heal,
    /// Poison, burns, recoil and dropped stats.
    Bad,
    /// Raised stats and cures.
    Good,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Float {
    pub side: usize,
    pub text: String,
    pub tone: Tone,
}

/// One event on screen: shown at once, then held for `ms`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// What happened (its sound plays with the step).
    pub event: Option<BattleEvent>,
    /// This side lunges at the other.
    pub lunge: Option<usize>,
    /// This side flashes and shakes.
    pub hit: Option<usize>,
    pub float: Option<Float>,
    /// Both sides once the event has happened.
    pub sides: [Standing; 2],
    /// Sides that have fainted by now.
    pub down: [bool; 2],
    pub ms: u32,
}

fn index(side: u8) -> usize {
    usize::from(side.min(1))
}

/// Short label of a stat change ("Atk +2").
fn stage_text(stat: Stat, delta: i8) -> String {
    let name = super::text::STAGE_NAMES[stat as usize];
    match delta {
        0 => format!("{name} —"),
        1.. => format!("{name} +{delta}"),
        _ => format!("{name} −{}", delta.unsigned_abs()),
    }
}

/// The steps of a turn: one per event, starting from `before` and ending exactly at `after`.
pub fn plan(events: &[BattleEvent], before: [Standing; 2], after: [Standing; 2]) -> Vec<Step> {
    use BattleEvent as E;
    let mut now = before;
    let mut down = [false; 2];
    let mut steps: Vec<Step> = Vec::with_capacity(events.len());
    for (i, event) in events.iter().enumerate() {
        let mut step = Step {
            event: Some(*event),
            ms: 420,
            ..Step::default()
        };
        let float = |side: u8, text: String, tone: Tone| {
            Some(Float {
                side: index(side),
                text,
                tone,
            })
        };
        let lose = |now: &mut [Standing; 2], side: u8, amount: u16| {
            let s = &mut now[index(side)];
            s.hp = s.hp.saturating_sub(amount);
        };
        match *event {
            E::Used { side, .. } => {
                step.lunge = Some(index(side));
                step.ms = 450;
            }
            E::Damage {
                side,
                effectiveness: 0,
                ..
            } => step.float = float(side, "No effect".into(), Tone::Note),
            E::Damage {
                side,
                amount,
                effectiveness,
                critical,
            } => {
                lose(&mut now, side, amount);
                step.hit = Some(index(side));
                let tone = match (critical, effectiveness) {
                    (true, _) => Tone::Crit,
                    (_, 8..) => Tone::Super,
                    (_, ..4) => Tone::Weak,
                    _ => Tone::Hit,
                };
                step.float = float(side, format!("−{amount}"), tone);
                // The hits of a multi-hit move come in a quick flurry.
                let more = matches!(events.get(i + 1), Some(E::Damage { .. }));
                step.ms = if more { 260 } else { 600 };
            }
            E::Recoil { side, amount } | E::Hurt { side, amount, .. } => {
                lose(&mut now, side, amount);
                step.hit = Some(index(side));
                step.float = float(side, format!("−{amount}"), Tone::Bad);
                step.ms = 480;
            }
            E::Healed { side, amount } => {
                let s = &mut now[index(side)];
                s.hp = s.hp.saturating_add(amount).min(s.max_hp);
                step.float = float(side, format!("+{amount}"), Tone::Heal);
                step.ms = 500;
            }
            E::StatChange { side, stat, delta } => {
                let stage = &mut now[index(side)].stages[stat as usize];
                *stage = stage.saturating_add(delta).clamp(-6, 6);
                let tone = match delta {
                    0 => Tone::Note,
                    1.. => Tone::Good,
                    _ => Tone::Bad,
                };
                step.float = float(side, stage_text(stat, delta), tone);
            }
            E::Afflicted { side, status } => {
                now[index(side)].status = status;
                let (label, _) = super::text::status(status);
                step.float = float(side, label.into(), Tone::Bad);
                step.ms = 480;
            }
            E::Woke { side } | E::Thawed { side } | E::Cured { side, .. } => {
                now[index(side)].status = Status::None;
                let text = match event {
                    E::Woke { .. } => "Awake",
                    E::Thawed { .. } => "Thawed",
                    _ => "Cured",
                };
                step.float = float(side, text.into(), Tone::Good);
            }
            // The attacker missed, so the note belongs over the target.
            E::Missed { side } => step.float = float(1 - side.min(1), "Miss".into(), Tone::Note),
            E::Protected { side } => step.float = float(side, "Blocked".into(), Tone::Note),
            E::Failed { side } => step.float = float(side, "Failed".into(), Tone::Note),
            E::CantMove { side, status } => {
                let (label, _) = super::text::status(status);
                step.float = float(side, label.into(), Tone::Bad);
            }
            E::Flinched { side } => step.float = float(side, "Flinched".into(), Tone::Bad),
            E::Charging { side } => step.float = float(side, "Charging".into(), Tone::Good),
            E::Fainted { side } | E::Forfeited { side } => {
                down[index(side)] = true;
                step.ms = 900;
            }
            E::OneHitKo { side } => {
                step.float = float(side, "K.O.!".into(), Tone::Crit);
            }
            E::Hits { .. } => step.ms = 350,
            E::TimedOut { .. } | E::HatClaimed { .. } | E::ElementRolled { .. } => {}
        }
        step.sides = now;
        step.down = down;
        steps.push(step);
    }
    let total: u32 = steps.iter().map(|s| s.ms).sum();
    if total > TURN_MS {
        for s in &mut steps {
            s.ms = (s.ms * TURN_MS / total).max(MIN_MS);
        }
    }
    // The server's view is the truth, whatever the events added up to.
    if let Some(last) = steps.last_mut() {
        last.sides = after;
    }
    steps
}

/// What to do with a battle view that just arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Take {
    /// Show the view as it is, with its whole log.
    Settle,
    /// Step through the last `events` log lines; everything before them is shown at once.
    Play { events: usize },
    /// Nothing new happened: the running playback ends at the newest view anyway.
    Keep,
}

/// Follows the views of one battle and holds the steps still to be shown.
#[derive(Debug, Default)]
pub struct Playback {
    battle: Option<u32>,
    /// Log lines of this battle seen so far.
    lines: usize,
    /// Both sides in the newest view.
    latest: [Standing; 2],
    steps: VecDeque<Step>,
    playing: bool,
}

impl Playback {
    pub fn playing(&self) -> bool {
        self.playing
    }

    pub fn battle(&self) -> Option<u32> {
        self.battle
    }

    /// Take in `view`, whose battle has `lines` log lines by now. Without `animate` (the page
    /// is closed) it always settles.
    pub fn take(&mut self, view: &BattleView, lines: usize, animate: bool) -> Take {
        let after = view.fighters.each_ref().map(Standing::of);
        let same = self.battle == Some(view.battle_id) && lines >= self.lines;
        let fresh = if same { lines - self.lines } else { 0 };
        let before = std::mem::replace(&mut self.latest, after);
        self.battle = Some(view.battle_id);
        self.lines = lines;
        if same && fresh == 0 && self.playing && animate {
            return Take::Keep;
        }
        self.stop();
        let events = fresh.min(view.log.len());
        if !animate || events == 0 {
            return Take::Settle;
        }
        self.steps = plan(&view.log[view.log.len() - events..], before, after).into();
        self.playing = true;
        Take::Play { events }
    }

    /// The next step to show; `None` once the turn is over (settle then).
    pub fn next(&mut self) -> Option<Step> {
        let step = self.steps.pop_front();
        self.playing = step.is_some();
        step
    }

    /// Drop the steps not shown yet.
    pub fn stop(&mut self) {
        self.steps.clear();
        self.playing = false;
    }
}

#[cfg(test)]
#[path = "battle_playback_tests.rs"]
mod tests;
