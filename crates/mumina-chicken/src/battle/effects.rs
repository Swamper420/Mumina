//! Move effects with their own rules: one-hit KOs, stolen boosts, self-cures, random types and
//! HP-scaled power.

use super::Battle;
use crate::moves::{Effect, Move};
use crate::types::{ELEMENTS, effectiveness};
use mumina_protocol::coop::{BattleEvent, Stat, Status};

const ALL_STATS: [Stat; 7] = [
    Stat::Attack,
    Stat::Defense,
    Stat::SpAttack,
    Stat::SpDefense,
    Stat::Speed,
    Stat::Accuracy,
    Stat::Evasion,
];

impl Battle {
    /// Immunity, then failure against a higher level, then `accuracy + level gap` percent.
    pub(super) fn ohko(&mut self, user: usize, mv: &Move, ev: &mut Vec<BattleEvent>) {
        let foe = 1 - user;
        let (att, def) = (&self.sides[user], &self.sides[foe]);
        if effectiveness(mv.element, def.c.element) == 0 {
            return ev.push(BattleEvent::Damage {
                side: foe as u8,
                amount: 0,
                effectiveness: 0,
                critical: false,
            });
        }
        let (Some(gap), amount) = (att.c.level.checked_sub(def.c.level), def.hp) else {
            return ev.push(BattleEvent::Failed { side: user as u8 });
        };
        if !self.rng.chance(u64::from(mv.accuracy) + u64::from(gap)) {
            return ev.push(BattleEvent::Missed { side: user as u8 });
        }
        self.sides[foe].hp = 0;
        ev.push(BattleEvent::Damage {
            side: foe as u8,
            amount,
            effectiveness: 4,
            critical: false,
        });
        ev.push(BattleEvent::OneHitKo { side: foe as u8 });
    }

    /// Move the foe's positive stages to the user. False when there was nothing to take.
    pub(super) fn steal_boosts(&mut self, user: usize, ev: &mut Vec<BattleEvent>) -> bool {
        let foe = 1 - user;
        let mut stole = false;
        for stat in ALL_STATS {
            let boost = self.sides[foe].stages[stat as usize];
            if boost > 0 {
                self.change_stages(foe, &[(stat, -boost)], ev);
                self.change_stages(user, &[(stat, boost)], ev);
                stole = true;
            }
        }
        stole
    }

    /// Clear the user's status. False when it had none.
    pub(super) fn cure(&mut self, user: usize, ev: &mut Vec<BattleEvent>) -> bool {
        let side = &mut self.sides[user];
        let status = side.status;
        if status == Status::None {
            return false;
        }
        (side.status, side.sleep) = (Status::None, 0);
        ev.push(BattleEvent::Cured {
            side: user as u8,
            status,
        });
        true
    }

    /// `mv` with a random element, announced with `ElementRolled`.
    pub(super) fn roll_element(
        &mut self,
        user: usize,
        mv: &Move,
        ev: &mut Vec<BattleEvent>,
    ) -> Move {
        let element = ELEMENTS[self.rng.below(ELEMENTS.len() as u64) as usize];
        ev.push(BattleEvent::ElementRolled {
            side: user as u8,
            element: element as u8,
        });
        Move { element, ..*mv }
    }

    /// The move's power after HP scaling.
    pub(super) fn power(&self, user: usize, mv: &Move) -> u64 {
        let side = &self.sides[user];
        let (power, hp, max) = (
            u64::from(mv.power),
            u64::from(side.hp),
            u64::from(side.max_hp()),
        );
        match mv.effect {
            Effect::HpPower => (power * hp / max).max(1),
            Effect::Comeback => power * (3 * max - 2 * hp.min(max)) / max,
            _ => power,
        }
    }
}
