//! The look-ahead behind [`super::pick`]: expected damage from public state, one turn played
//! out, and the win chance the resulting damage race suggests.

use crate::battle::{Battle, Combatant, immune, staged};
use crate::moves::{Category, Effect, Move, STRUGGLE, move_info};
use crate::types::{ELEMENTS, effectiveness};
use mumina_protocol::coop::{Stat, Status};

/// Average hits of a multi-hit move.
const MULTI_HITS: f32 = 3.1;
/// Turns a sleeping or frozen chicken is expected to lose.
const SLEEP_TURNS: f32 = 2.0;
const FREEZE_TURNS: f32 = 3.0;
/// A draw is a little worse than an even fight.
const DRAW: f32 = 0.4;

/// One fighter as the AI imagines it.
#[derive(Clone)]
pub(super) struct Model<'a> {
    c: &'a Combatant,
    pp: Vec<u8>,
    hp: f32,
    status: Status,
    /// Turns it is expected to lose to sleep or freeze.
    idle: f32,
    stages: [i8; 7],
    charging: Option<&'static Move>,
    protect_chain: u8,
}

/// Expected damage of a move that connects, and the chance that it is enough to knock out.
struct Blow {
    mean: f32,
    ko: f32,
}

impl<'a> Model<'a> {
    pub(super) fn of(battle: &'a Battle, side: u8) -> Self {
        let (hp, _, status, stages, pp) = battle.state(side);
        let (charging, protect_chain) = battle.telegraphed(side);
        Self {
            c: battle.combatant(side),
            pp,
            hp: f32::from(hp),
            status,
            // Half over on average: the count itself is hidden.
            idle: match status {
                Status::Sleep => SLEEP_TURNS / 2.0,
                Status::Freeze => FREEZE_TURNS,
                _ => 0.0,
            },
            stages,
            charging: charging.map(move_info),
            protect_chain,
        }
    }

    fn max(&self) -> f32 {
        f32::from(self.c.stats[0])
    }

    fn speed(&self) -> u32 {
        let speed = staged(self.c.stats[5], self.stages[Stat::Speed as usize], 2);
        if self.status == Status::Paralysis {
            speed / 2
        } else {
            speed
        }
    }

    /// Chance to get a move off this turn.
    fn acts(&self) -> f32 {
        match self.status {
            Status::Sleep => 0.0,
            Status::Freeze => 0.2,
            Status::Paralysis => 0.75,
            _ => 1.0,
        }
    }

    /// HP lost to a status every turn.
    fn residual(&self) -> f32 {
        match self.status {
            Status::Burn => (self.max() / 16.0).max(1.0),
            Status::Poison => (self.max() / 8.0).max(1.0),
            _ => 0.0,
        }
    }

    fn shift(&mut self, changes: &[(Stat, i8)]) {
        for &(stat, delta) in changes {
            let stage = &mut self.stages[stat as usize];
            *stage = (*stage + delta).clamp(-6, 6);
        }
    }

    fn afflict(&mut self, status: Status) -> bool {
        if self.status != Status::None || immune(self.c.element, status) {
            return false;
        }
        self.status = status;
        self.idle = match status {
            Status::Sleep => SLEEP_TURNS,
            Status::Freeze => FREEZE_TURNS,
            _ => 0.0,
        };
        true
    }

    fn heal(&mut self, amount: f32) {
        self.hp = (self.hp + amount).min(self.max());
    }

    /// The moves it can still use (Struggle when none is left).
    fn options(&self) -> impl Iterator<Item = &'static Move> {
        let usable = self.c.moves.iter().zip(&self.pp);
        let left = usable.filter(|(_, pp)| **pp > 0).map(|(&id, _)| id);
        let struggle = self.pp.iter().all(|&p| p == 0).then_some(STRUGGLE);
        left.chain(struggle).map(move_info)
    }
}

/// Chance that `mv` connects.
fn hit_chance(att: &Model, def: &Model, mv: &Move) -> f32 {
    if mv.effect == Effect::Ohko {
        let gap = att.c.level.checked_sub(def.c.level);
        return gap.map_or(0.0, |gap| f32::from(mv.accuracy) + f32::from(gap)) / 100.0;
    }
    if mv.accuracy == 0 {
        return 1.0;
    }
    let stage = att.stages[Stat::Accuracy as usize] - def.stages[Stat::Evasion as usize];
    (staged(u16::from(mv.accuracy), stage, 3) as f32 / 100.0).min(1.0)
}

/// One hit's damage before the random roll, by the engine's formula.
fn base_damage(att: &Model, def: &Model, mv: &Move, critical: bool) -> u32 {
    let (a, d) = match mv.category {
        Category::Physical => (Stat::Attack, Stat::Defense),
        _ => (Stat::SpAttack, Stat::SpDefense),
    };
    let (mut a_stage, mut d_stage) = (att.stages[a as usize], def.stages[d as usize]);
    if critical {
        (a_stage, d_stage) = (a_stage.max(0), d_stage.min(0));
    }
    let attack = staged(att.c.stats[a as usize + 1], a_stage, 2).max(1);
    let defense = staged(def.c.stats[d as usize + 1], d_stage, 2).max(1);
    let share = (att.hp / att.max()).clamp(0.0, 1.0);
    let power = match mv.effect {
        Effect::HpPower => f32::from(mv.power) * share,
        Effect::Comeback => f32::from(mv.power) * (3.0 - 2.0 * share),
        _ => f32::from(mv.power),
    };
    let dmg = (2 * u32::from(att.c.level) / 5 + 2) * power.max(1.0) as u32 * attack / defense;
    let dmg = dmg / 50 + 2;
    if critical { dmg * 3 / 2 } else { dmg }
}

/// `base` after a roll of `roll` percent, same-type bonus, effectiveness and burn.
fn rolled(att: &Model, mv: &Move, base: u32, roll: u32, eff: u8) -> u32 {
    let mut dmg = base * roll / 100;
    if mv.element == att.c.element {
        dmg = dmg * 3 / 2;
    }
    dmg = dmg * u32::from(eff) / 4;
    if att.status == Status::Burn && mv.category == Category::Physical {
        dmg /= 2;
    }
    dmg.max(1)
}

fn blow(att: &Model, def: &Model, mv: &Move) -> Blow {
    const NONE: Blow = Blow { mean: 0.0, ko: 0.0 };
    if mv.category == Category::Status {
        return NONE;
    }
    if mv.effect == Effect::RandomElement {
        // Its type is anyone's guess: average over all of them.
        let n = ELEMENTS.len() as f32;
        return ELEMENTS.iter().fold(NONE, |sum, &element| {
            let effect = Effect::None;
            let b = blow(
                att,
                def,
                &Move {
                    element,
                    effect,
                    ..*mv
                },
            );
            Blow {
                mean: sum.mean + b.mean / n,
                ko: sum.ko + b.ko / n,
            }
        });
    }
    let struggle = std::ptr::eq(mv, move_info(STRUGGLE));
    let eff = if struggle {
        4
    } else {
        effectiveness(mv.element, def.c.element)
    };
    if eff == 0 {
        return NONE;
    }
    let fixed = match mv.effect {
        Effect::Ohko => Some(def.hp),
        Effect::LevelDamage => Some(f32::from(att.c.level)),
        _ => None,
    };
    if let Some(amount) = fixed {
        return Blow {
            mean: amount.min(def.hp),
            ko: f32::from(amount >= def.hp),
        };
    }
    let hits = if mv.effect == Effect::MultiHit {
        MULTI_HITS
    } else {
        1.0
    };
    // Mean and knock-out share over the sixteen damage rolls.
    let over_rolls = |critical| {
        let base = base_damage(att, def, mv, critical);
        let (mut sum, mut kos) = (0.0, 0.0);
        for roll in 85..=100 {
            let dmg = rolled(att, mv, base, roll, eff) as f32 * hits;
            sum += dmg.min(def.hp);
            kos += f32::from(dmg >= def.hp);
        }
        (sum / 16.0, kos / 16.0)
    };
    let crit = match mv.effect {
        Effect::SureCrit => 1.0,
        _ if mv.high_crit => 1.0 / 8.0,
        _ => 1.0 / 24.0,
    };
    let (plain, lucky) = (over_rolls(false), over_rolls(true));
    Blow {
        mean: plain.0 + (lucky.0 - plain.0) * crit,
        ko: plain.1 + (lucky.1 - plain.1) * crit,
    }
}

/// `att`'s best attack for a long fight: expected damage per turn, misses included.
fn best_attack(att: &Model, def: &Model) -> (Option<&'static Move>, f32) {
    let mut best = (None, 0.0);
    for mv in att.options() {
        let pace = match mv.effect {
            Effect::Sacrifice => continue,
            Effect::Charge => 0.5,
            _ => 1.0,
        };
        let per_turn = blow(att, def, mv).mean * hit_chance(att, def, mv) * pace;
        if per_turn > best.1 {
            best = (Some(mv), per_turn);
        }
    }
    best
}

/// Turns `att` needs to bring `def` down.
fn turns_to_beat(att: &Model, def: &Model) -> f32 {
    // Judge the pace on a full-size target, so a nearly beaten one doesn't look tough.
    let mut whole = def.clone();
    whole.hp = def.max();
    let awake = match att.status {
        Status::Paralysis => 0.75,
        _ => 1.0,
    };
    let pace = best_attack(att, &whole).1 * awake + def.residual();
    att.idle + def.hp / pace.max(0.05)
}

/// The chance that `me` wins from here, judged by who wins the damage race.
fn outlook(me: &Model, foe: &Model) -> f32 {
    match (me.hp > 0.0, foe.hp > 0.0) {
        (true, false) => return 1.0,
        (false, true) => return 0.0,
        (false, false) => return DRAW,
        _ => {}
    }
    let (mine, theirs) = (turns_to_beat(me, foe), turns_to_beat(foe, me));
    let head_start = match me.speed().cmp(&foe.speed()) {
        std::cmp::Ordering::Greater => 0.5,
        std::cmp::Ordering::Equal => 0.0,
        std::cmp::Ordering::Less => -0.5,
    };
    let lead = theirs - mine + head_start;
    let spread = (1.0 + mine.min(theirs)).sqrt();
    let odds = 1.0 / (1.0 + (-1.8 * lead / spread).exp());
    // A linear part keeps lopsided fights from looking the same whatever it does.
    0.8 * odds + 0.2 * theirs / (mine + theirs)
}

/// The foe's expected answer: the chance that I survive it, with my HP lowered to match.
fn answer(me: &mut Model, foe: &Model) -> f32 {
    let mv = match foe.charging {
        Some(mv) => Some(mv),
        None => best_attack(foe, me).0,
    };
    let Some(mv) = mv.filter(|mv| foe.charging.is_some() || mv.effect != Effect::Charge) else {
        return 1.0;
    };
    let (b, chance) = (blow(foe, me, mv), hit_chance(foe, me, mv) * foe.acts());
    let ko = b.ko * chance;
    if ko < 1.0 {
        me.hp = (me.hp - b.mean * chance).max(1.0);
    }
    1.0 - ko
}

/// How good it is for `me` to use `mv` now: roughly the chance to win afterwards.
pub(super) fn value(me: &Model, foe: &Model, mv: &'static Move, turn: u16) -> f32 {
    let mut me = me.clone();
    if mv.effect == Effect::Protect {
        return protect(&me, foe) * patience(turn);
    }
    let theirs = foe
        .charging
        .or_else(|| best_attack(foe, &me).0)
        .map_or(0, |mv| mv.priority);
    let first = mv.priority > theirs || (mv.priority == theirs && me.speed() >= foe.speed());
    let survival = if first { 1.0 } else { answer(&mut me, foe) };
    let after = if mv.effect == Effect::Charge {
        // This turn only loads: take the answer now and strike on the next one.
        let survives = answer(&mut me, foe);
        let strike = Move {
            effect: Effect::None,
            ..*mv
        };
        survives * play(&me, foe, &strike, first)
    } else {
        play(&me, foe, mv, first)
    };
    let patience = if mv.category == Category::Status {
        patience(turn)
    } else {
        1.0
    };
    survival * after * patience
}

/// Moves that don't hurt the foe get less attractive as the fight drags on.
fn patience(turn: u16) -> f32 {
    0.97 - 0.006 * f32::from(turn.min(40))
}

/// Blocking buys time only against a charged strike or while a status wears the foe down.
fn protect(me: &Model, foe: &Model) -> f32 {
    let works = 1.0 / 3f32.powi(i32::from(me.protect_chain.min(6)));
    let (mut open, mut safe) = (me.clone(), foe.clone());
    let survival = answer(&mut open, foe);
    if foe.charging.is_none() && foe.residual() <= me.residual() {
        return survival * outlook(&open, foe);
    }
    safe.charging = None;
    works * end_turn(me.clone(), safe) + (1.0 - works) * survival * end_turn(open, foe.clone())
}

fn end_turn(mut me: Model, mut foe: Model) -> f32 {
    (me.hp, foe.hp) = (me.hp - me.residual(), foe.hp - foe.residual());
    outlook(&me, &foe)
}

/// The rest of the turn once `me` gets to move: `mv`, the foe's answer if it is still to come,
/// then burn and poison.
fn play(me: &Model, foe: &Model, mv: &Move, first: bool) -> f32 {
    let finish = |mut me: Model, foe: Model| {
        if me.hp <= 0.0 || foe.hp <= 0.0 {
            return outlook(&me, &foe);
        }
        let survival = if first { answer(&mut me, &foe) } else { 1.0 };
        survival * end_turn(me, foe)
    };
    let hit = if mv.targets_foe() {
        hit_chance(me, foe, mv)
    } else {
        1.0
    };
    let miss = |me: &Model| {
        let mut me = me.clone();
        if mv.effect == Effect::Sacrifice {
            me.hp = 0.0;
        }
        finish(me, foe.clone())
    };
    if mv.category == Category::Status {
        let (mut m, mut f) = (me.clone(), foe.clone());
        status_move(&mut m, &mut f, mv);
        let landed = finish(m, f);
        return if hit < 1.0 {
            hit * landed + (1.0 - hit) * miss(me)
        } else {
            landed
        };
    }
    let (mut m, mut f) = (me.clone(), foe.clone());
    if mv.effect == Effect::StealBoosts {
        steal(&mut m, &mut f);
    }
    let b = blow(&m, &f, mv);
    let cost = |m: &mut Model, dealt: f32| match mv.effect {
        Effect::Drain => m.heal(dealt / 2.0),
        Effect::Recoil => m.hp -= (dealt / 3.0).max(1.0),
        Effect::Sacrifice => m.hp = 0.0,
        Effect::User(changes) => m.shift(changes),
        _ => {}
    };
    let mut total = 0.0;
    if hit < 1.0 {
        total += (1.0 - hit) * miss(me);
    }
    if b.ko > 0.0 {
        let (mut winner, mut down) = (m.clone(), f.clone());
        cost(&mut winner, f.hp);
        down.hp = 0.0;
        total += hit * b.ko * outlook(&winner, &down);
    }
    if b.ko < 1.0 {
        cost(&mut m, b.mean);
        f.hp = (f.hp - b.mean).max(1.0);
        let extra = match mv.effect {
            _ if b.mean == 0.0 => 0,
            Effect::Ailment(_, pct) | Effect::Foe(_, pct) => pct,
            Effect::Flinch(pct) if first => pct,
            _ => 0,
        };
        let extra = f32::from(extra) / 100.0;
        let mut value = 0.0;
        if extra > 0.0 {
            let (me, mut foe) = (m.clone(), f.clone());
            value += extra
                * match mv.effect {
                    Effect::Flinch(_) => end_turn(me, foe),
                    Effect::Foe(changes, _) => {
                        foe.shift(changes);
                        finish(me, foe)
                    }
                    Effect::Ailment(status, _) => {
                        foe.afflict(status);
                        finish(me, foe)
                    }
                    _ => finish(me, foe),
                };
        }
        if extra < 1.0 {
            value += (1.0 - extra) * finish(m, f);
        }
        total += hit * (1.0 - b.ko) * value;
    }
    total
}

/// The effect of a status move that lands; a useless one changes nothing.
fn status_move(me: &mut Model, foe: &mut Model, mv: &Move) {
    match mv.effect {
        Effect::Ailment(status, _) => {
            foe.afflict(status);
        }
        Effect::Foe(changes, _) => foe.shift(changes),
        Effect::User(changes) => me.shift(changes),
        Effect::Heal => me.heal(me.max() / 2.0),
        Effect::PowerNap if me.hp < me.max() => {
            me.hp = me.max();
            (me.status, me.idle) = (Status::Sleep, SLEEP_TURNS);
        }
        Effect::StealBoosts => steal(me, foe),
        Effect::Cure => (me.status, me.idle) = (Status::None, 0.0),
        _ => {}
    }
}

fn steal(me: &mut Model, foe: &mut Model) {
    for (mine, theirs) in me.stages.iter_mut().zip(&mut foe.stages) {
        if *theirs > 0 {
            *mine = (*mine + *theirs).min(6);
            *theirs = 0;
        }
    }
}

#[cfg(test)]
pub(super) fn expected_damage(battle: &Battle, side: u8, mv: &Move) -> f32 {
    let (me, foe) = (Model::of(battle, side), Model::of(battle, 1 - side));
    blow(&me, &foe, mv).mean
}
