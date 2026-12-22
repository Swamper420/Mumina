//! The 1v1 battle engine: both sides choose, then the turn resolves with Gen V-like rules.
//! All integer math, deterministic for a seed, and `choose` never panics on any input.

use crate::moves::{MOVES, STRUGGLE, move_info};
use crate::rng::Rng;
use crate::types::{Element, element_of};
use mumina_protocol::coop::{
    BattleAction, BattleEvent, Chicken, MAX_MOVES, MAX_TURNS, MoveId, Stat, Status,
};
use std::cmp::Ordering;

/// A chicken as it enters a battle. Stats are `[HP, Atk, Def, SpA, SpD, Spe]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combatant {
    pub name: String,
    pub level: u8,
    pub element: Element,
    pub stats: [u16; 6],
    pub moves: Vec<MoveId>,
}

impl Combatant {
    /// `None` for eggs and chickens without a valid move.
    #[must_use]
    pub fn from_chicken(chicken: &Chicken) -> Option<Self> {
        let moves = valid_moves(&chicken.moves);
        if moves.is_empty() {
            return None;
        }
        Some(Self {
            name: chicken.name.clone(),
            level: chicken.level()?,
            element: element_of(chicken.color),
            stats: crate::stats::stats(chicken)?,
            moves,
        })
    }
}

fn valid_moves(moves: &[MoveId]) -> Vec<MoveId> {
    let known = moves
        .iter()
        .copied()
        .filter(|&m| usize::from(m) < MOVES.len());
    known.take(MAX_MOVES).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Winner(u8),
    Draw,
}

#[derive(Clone, Debug)]
struct Side {
    c: Combatant,
    hp: u16,
    status: Status,
    /// Turns left unable to move while asleep.
    sleep: u8,
    stages: [i8; 7],
    pp: Vec<u8>,
    choice: Option<u8>,
    protected: bool,
    /// Consecutive successful protects.
    protect_chain: u8,
    used_protect: bool,
    flinch: bool,
    /// The two-turn move being charged; it strikes on the next turn without a new choice.
    charging: Option<MoveId>,
}

impl Side {
    fn new(mut c: Combatant) -> Self {
        c.moves = valid_moves(&c.moves);
        c.stats = c.stats.map(|s| s.max(1));
        Self {
            hp: c.stats[0],
            pp: c.moves.iter().map(|&m| move_info(m).pp).collect(),
            c,
            status: Status::None,
            sleep: 0,
            stages: [0; 7],
            choice: None,
            protected: false,
            protect_chain: 0,
            used_protect: false,
            flinch: false,
            charging: None,
        }
    }

    fn max_hp(&self) -> u16 {
        self.c.stats[0]
    }

    fn has_pp(&self) -> bool {
        self.pp.iter().any(|&p| p > 0)
    }

    fn speed(&self) -> u32 {
        let speed = staged(self.c.stats[5], self.stages[Stat::Speed as usize], 2);
        if self.status == Status::Paralysis {
            speed / 2
        } else {
            speed
        }
    }
}

/// `value` scaled by stage `s`: `max(base, base+s) / max(base, base-s)` (base 2 for stats,
/// 3 for accuracy).
pub(crate) fn staged(value: u16, stage: i8, base: u32) -> u32 {
    let s = i32::from(stage.clamp(-6, 6));
    u32::from(value) * (base + s.max(0).unsigned_abs()) / (base + s.min(0).unsigned_abs())
}

pub(crate) fn immune(element: Element, status: Status) -> bool {
    use Element as E;
    matches!(
        (status, element),
        (Status::None, _)
            | (Status::Burn, E::Fire)
            | (Status::Paralysis, E::Electric)
            | (Status::Freeze, E::Ice)
            | (Status::Poison, E::Poison | E::Steel)
    )
}

#[derive(Clone, Debug)]
pub struct Battle {
    rng: Rng,
    sides: [Side; 2],
    turn: u16,
    outcome: Option<Outcome>,
}

impl Battle {
    /// Invalid move ids are dropped and at most `MAX_MOVES` kept; a side left with no moves
    /// can only Struggle.
    #[must_use]
    pub fn new(seed: u64, a: Combatant, b: Combatant) -> Self {
        Self {
            rng: Rng::new(seed),
            sides: [Side::new(a), Side::new(b)],
            turn: 0,
            outcome: None,
        }
    }

    /// Record a side's action. Resolves the turn when both sides have chosen and returns its
    /// events (`Some`), else `None`. A forfeit ends the battle at once.
    pub fn choose(
        &mut self,
        side: u8,
        action: BattleAction,
    ) -> Result<Option<Vec<BattleEvent>>, &'static str> {
        if self.outcome.is_some() {
            return Err("the battle is over");
        }
        let s = self.sides.get(usize::from(side)).ok_or("no such side")?;
        if s.choice.is_some() {
            return Err("an action was already chosen this turn");
        }
        let slot = match action {
            BattleAction::Forfeit => {
                self.outcome = Some(Outcome::Winner(1 - side));
                self.sides.iter_mut().for_each(|s| s.choice = None);
                return Ok(Some(vec![BattleEvent::Forfeited { side }]));
            }
            BattleAction::Move(slot) => slot,
        };
        if s.has_pp() {
            match s.pp.get(usize::from(slot)) {
                None => return Err("no such move"),
                Some(0) => return Err("that move has no PP left"),
                Some(_) => {}
            }
        }
        self.sides[usize::from(side)].choice = Some(slot);
        let both = self.sides.iter().all(|s| s.choice.is_some());
        Ok(both.then(|| self.resolve()))
    }

    /// Pick for a side that timed out: `TimedOut`, then a random usable move (or Struggle),
    /// plus the turn's events when that completed the turn. `None` when the side cannot choose.
    pub fn time_out(&mut self, side: u8) -> Option<Vec<BattleEvent>> {
        let s = self.sides.get(usize::from(side))?;
        if self.outcome.is_some() || s.choice.is_some() {
            return None;
        }
        let usable: Vec<u8> = (0..s.pp.len() as u8)
            .filter(|&i| s.pp[usize::from(i)] > 0)
            .collect();
        let slot = match usable.len() {
            0 => 0,
            n => usable[self.rng.below(n as u64) as usize],
        };
        let mut events = vec![BattleEvent::TimedOut { side }];
        if let Ok(Some(turn)) = self.choose(side, BattleAction::Move(slot)) {
            events.extend(turn);
        }
        Some(events)
    }

    #[must_use]
    pub fn chosen(&self) -> [bool; 2] {
        self.sides.each_ref().map(|s| s.choice.is_some())
    }

    #[must_use]
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Turns resolved so far.
    #[must_use]
    pub fn turn(&self) -> u16 {
        self.turn
    }

    /// The side as it fights (invalid moves dropped). Sides above 1 read side 1.
    #[must_use]
    pub fn combatant(&self, side: u8) -> &Combatant {
        &self.sides[usize::from(side.min(1))].c
    }

    /// hp, max_hp, status, stages, pp for the wire `Fighter`. Sides above 1 read side 1.
    #[must_use]
    pub fn state(&self, side: u8) -> (u16, u16, Status, [i8; 7], Vec<u8>) {
        let s = &self.sides[usize::from(side.min(1))];
        (s.hp, s.max_hp(), s.status, s.stages, s.pp.clone())
    }

    /// What both players have seen of `side` beyond [`Self::state`]: the move it is charging and
    /// its run of successful protects. Never the pending choice.
    pub(crate) fn telegraphed(&self, side: u8) -> (Option<MoveId>, u8) {
        let s = &self.sides[usize::from(side.min(1))];
        (s.charging, s.protect_chain)
    }

    /// Resolve the turn. A side locked into a charged move has already "chosen" the next
    /// turn, so when both are locked the next turn resolves at once too.
    fn resolve(&mut self) -> Vec<BattleEvent> {
        let mut ev = Vec::new();
        loop {
            self.resolve_turn(&mut ev);
            if self.outcome.is_some() || self.sides.iter().any(|s| s.choice.is_none()) {
                return ev;
            }
        }
    }

    fn resolve_turn(&mut self, ev: &mut Vec<BattleEvent>) {
        self.turn = self.turn.saturating_add(1);
        let moves = [0, 1].map(|s| self.pending_move(s));
        let [p0, p1] = moves.map(|(_, id)| move_info(id).priority);
        let first = match p0.cmp(&p1) {
            Ordering::Greater => 0,
            Ordering::Less => 1,
            Ordering::Equal => self.faster(),
        };
        for user in [first, 1 - first] {
            self.act(user, moves[user], user == first, ev);
            if self.faint_check([1 - user, user], ev) {
                break;
            }
        }
        if self.outcome.is_none() {
            let first = self.faster();
            for s in [first, 1 - first] {
                self.residual(s, ev);
                if self.faint_check([s, 1 - s], ev) {
                    break;
                }
            }
        }
        for s in &mut self.sides {
            if !s.used_protect {
                s.protect_chain = 0;
            }
            (s.choice, s.protected, s.used_protect, s.flinch) = (None, false, false, false);
        }
        if self.outcome.is_none() && self.turn >= MAX_TURNS {
            self.outcome = Some(Outcome::Draw);
        }
        if self.outcome.is_none() {
            for s in &mut self.sides {
                s.choice = s.charging.map(|_| 0);
            }
        }
    }

    /// The chosen slot and move, the charged move (no slot: its PP is already spent), or
    /// Struggle when no PP is left.
    fn pending_move(&self, s: usize) -> (Option<usize>, MoveId) {
        let side = &self.sides[s];
        if let Some(id) = side.charging {
            return (None, id);
        }
        match side.choice.map(usize::from) {
            Some(slot) if side.pp.get(slot).is_some_and(|&p| p > 0) => {
                (Some(slot), side.c.moves[slot])
            }
            _ => (None, STRUGGLE),
        }
    }

    /// The side that moves first on effective Speed (ties are random).
    fn faster(&mut self) -> usize {
        match self.sides[0].speed().cmp(&self.sides[1].speed()) {
            Ordering::Greater => 0,
            Ordering::Less => 1,
            Ordering::Equal => self.rng.below(2) as usize,
        }
    }

    /// Emit `Fainted` for sides at 0 HP in `order` and end the battle if any.
    fn faint_check(&mut self, order: [usize; 2], ev: &mut Vec<BattleEvent>) -> bool {
        let down = self.sides.each_ref().map(|s| s.hp == 0);
        for s in order.into_iter().filter(|&s| down[s]) {
            ev.push(BattleEvent::Fainted { side: s as u8 });
        }
        self.outcome = match down {
            [true, true] => Some(Outcome::Draw),
            [true, false] => Some(Outcome::Winner(1)),
            [false, true] => Some(Outcome::Winner(0)),
            [false, false] => return false,
        };
        true
    }

    fn residual(&mut self, s: usize, ev: &mut Vec<BattleEvent>) {
        let side = &mut self.sides[s];
        let divisor = match side.status {
            Status::Burn => 16,
            Status::Poison => 8,
            _ => return,
        };
        let amount = (side.max_hp() / divisor).max(1).min(side.hp);
        side.hp -= amount;
        let status = side.status;
        ev.push(BattleEvent::Hurt {
            side: s as u8,
            status,
            amount,
        });
    }
}

mod actions;
mod effects;
#[cfg(test)]
mod mechanics_tests;
#[cfg(test)]
mod tests;
