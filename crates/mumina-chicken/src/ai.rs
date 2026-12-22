//! Move choice for server-played chickens. Sees only what a player would: both fighters'
//! public state, never the opponent's choice for this turn.
//!
//! Every usable move is played one turn ahead on a simple model ([`Model`]) and scored by how
//! the damage race looks afterwards, so healing, boosts and ailments compete with attacks on
//! equal terms and useless repeats lose out. Skill adds misjudgement and blunders.

mod model;
#[cfg(test)]
mod tests;

use crate::battle::Battle;
use crate::moves::{Category, move_info};
use crate::rng::Rng;
use crate::types::effectiveness;
use model::Model;
use mumina_protocol::coop::BattleAction;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Skill {
    /// Often picks at random and misjudges the rest.
    #[default]
    Novice,
    /// Usually finds a good move.
    Steady,
    /// Picks the strongest option nearly every time.
    Sharp,
}

impl Skill {
    /// Percent of turns spent on a careless move, and the misjudgement of each option (percent
    /// of win chance).
    const fn flaws(self) -> (u64, u64) {
        match self {
            Self::Novice => (45, 40),
            Self::Steady => (15, 18),
            Self::Sharp => (0, 2),
        }
    }
}

/// The action `side` takes this turn (always valid for `Battle::choose`).
#[must_use]
pub fn pick(battle: &Battle, side: u8, skill: Skill, rng: &mut Rng) -> BattleAction {
    let side = side.min(1);
    let (me, foe) = (battle.combatant(side), battle.combatant(1 - side));
    let (.., pp) = battle.state(side);
    let usable: Vec<u8> = (0..pp.len() as u8)
        .filter(|&i| pp[usize::from(i)] > 0)
        .collect();
    if usable.is_empty() {
        return BattleAction::Move(0);
    }
    let info = |slot: u8| move_info(me.moves[usize::from(slot)]);
    let (careless, blur) = skill.flaws();
    if rng.chance(careless) {
        // Anything goes for a novice; others at least attack with something that lands.
        let lands = |&slot: &u8| {
            let mv = info(slot);
            mv.category != Category::Status && effectiveness(mv.element, foe.element) > 0
        };
        let attacks: Vec<u8> = usable.iter().copied().filter(lands).collect();
        let from = if skill == Skill::Novice || attacks.is_empty() {
            &usable
        } else {
            &attacks
        };
        return BattleAction::Move(from[rng.below(from.len() as u64) as usize]);
    }
    let models = [side, 1 - side].map(|s| Model::of(battle, s));
    let best = usable
        .iter()
        .map(|&slot| {
            let noise = rng.below(blur * 10 + 1) as f32 / 1000.0;
            let value = model::value(&models[0], &models[1], info(slot), battle.turn());
            (slot, value + noise)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1));
    BattleAction::Move(best.map_or(usable[0], |(slot, _)| slot))
}
