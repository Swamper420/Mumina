//! One side's action: pre-move status checks, accuracy, damage and move effects.

use super::{Battle, immune, staged};
use crate::moves::{Category, Effect, Move, STRUGGLE, move_info};
use crate::types::{Element, effectiveness};
use mumina_protocol::coop::{BattleEvent, Effectiveness, MoveId, Stat, Status};

impl Battle {
    pub(super) fn act(
        &mut self,
        user: usize,
        (slot, id): (Option<usize>, MoveId),
        first: bool,
        ev: &mut Vec<BattleEvent>,
    ) {
        let u = user as u8;
        // A charge that can't be released this turn (asleep, flinched...) is lost.
        let charged = self.sides[user].charging.take().is_some();
        if self.sides[user].hp == 0 || !self.can_move(user, ev) {
            return;
        }
        if let Some(pp) = slot.and_then(|slot| self.sides[user].pp.get_mut(slot)) {
            *pp = pp.saturating_sub(1);
        }
        ev.push(BattleEvent::Used { side: u, mv: id });
        let mv = move_info(id);
        if mv.effect == Effect::Charge && !charged {
            self.sides[user].charging = Some(id);
            return ev.push(BattleEvent::Charging { side: u });
        }
        self.execute(user, mv, id == STRUGGLE, first, ev);
        let hp = self.sides[user].hp;
        if mv.effect == Effect::Sacrifice && hp > 0 {
            self.recoil(user, hp, ev);
        }
    }

    /// Protect, Protect/accuracy checks, then the move itself.
    fn execute(
        &mut self,
        user: usize,
        mv: &Move,
        struggle: bool,
        first: bool,
        ev: &mut Vec<BattleEvent>,
    ) {
        let (u, foe) = (user as u8, 1 - user);
        if mv.effect == Effect::Protect {
            return self.protect(user, ev);
        }
        if mv.targets_foe() {
            if self.sides[foe].protected && mv.effect != Effect::PierceProtect {
                return ev.push(BattleEvent::Protected { side: foe as u8 });
            }
            if mv.effect == Effect::Ohko {
                return self.ohko(user, mv, ev);
            }
            if mv.accuracy > 0 && !self.hits(user, mv.accuracy) {
                return ev.push(BattleEvent::Missed { side: u });
            }
        }
        if mv.category == Category::Status {
            self.status_move(user, mv, ev);
        } else {
            self.attack(user, mv, struggle, first, ev);
        }
    }

    /// Sleep, freeze, paralysis and flinch checks before a move.
    fn can_move(&mut self, user: usize, ev: &mut Vec<BattleEvent>) -> bool {
        let Self { rng, sides, .. } = self;
        let (side, u) = (&mut sides[user], user as u8);
        let cant = |status| BattleEvent::CantMove { side: u, status };
        match side.status {
            Status::Sleep if side.sleep > 0 => {
                side.sleep -= 1;
                ev.push(cant(Status::Sleep));
                return false;
            }
            Status::Sleep => {
                side.status = Status::None;
                ev.push(BattleEvent::Woke { side: u });
            }
            Status::Freeze if rng.chance(20) => {
                side.status = Status::None;
                ev.push(BattleEvent::Thawed { side: u });
            }
            Status::Freeze => {
                ev.push(cant(Status::Freeze));
                return false;
            }
            Status::Paralysis if rng.chance(25) => {
                ev.push(cant(Status::Paralysis));
                return false;
            }
            _ => {}
        }
        if side.flinch {
            ev.push(BattleEvent::Flinched { side: u });
            return false;
        }
        true
    }

    fn hits(&mut self, user: usize, accuracy: u8) -> bool {
        let stage = self.sides[user].stages[Stat::Accuracy as usize]
            - self.sides[1 - user].stages[Stat::Evasion as usize];
        let chance = staged(u16::from(accuracy), stage, 3);
        self.rng.below(100) < u64::from(chance)
    }

    fn protect(&mut self, user: usize, ev: &mut Vec<BattleEvent>) {
        let Self { rng, sides, .. } = self;
        let side = &mut sides[user];
        side.used_protect = true;
        if rng.below(3u64.pow(u32::from(side.protect_chain.min(6)))) == 0 {
            side.protected = true;
            side.protect_chain = side.protect_chain.saturating_add(1);
            ev.push(BattleEvent::Protected { side: user as u8 });
        } else {
            side.protect_chain = 0;
            ev.push(BattleEvent::Failed { side: user as u8 });
        }
    }

    fn status_move(&mut self, user: usize, mv: &Move, ev: &mut Vec<BattleEvent>) {
        let (u, foe) = (user as u8, 1 - user);
        let failed = match mv.effect {
            Effect::Ailment(status, _) => !self.afflict(foe, status, ev),
            Effect::Foe(changes, _) => {
                self.change_stages(foe, changes, ev);
                false
            }
            Effect::User(changes) => {
                self.change_stages(user, changes, ev);
                false
            }
            Effect::Heal => {
                let half = self.sides[user].max_hp().div_ceil(2);
                !self.heal(user, half, ev)
            }
            Effect::PowerNap => {
                let full = self.sides[user].hp >= self.sides[user].max_hp();
                if !full {
                    self.heal(user, u16::MAX, ev);
                    let side = &mut self.sides[user];
                    (side.status, side.sleep) = (Status::Sleep, 2);
                    ev.push(BattleEvent::Afflicted {
                        side: u,
                        status: Status::Sleep,
                    });
                }
                full
            }
            Effect::StealBoosts => !self.steal_boosts(user, ev),
            Effect::Cure => !self.cure(user, ev),
            _ => true,
        };
        if failed {
            ev.push(BattleEvent::Failed { side: u });
        }
    }

    fn attack(
        &mut self,
        user: usize,
        mv: &Move,
        struggle: bool,
        first: bool,
        ev: &mut Vec<BattleEvent>,
    ) {
        let foe = 1 - user;
        let rolled;
        let mv = if mv.effect == Effect::RandomElement {
            rolled = self.roll_element(user, mv, ev);
            &rolled
        } else {
            mv
        };
        let eff = if struggle {
            4
        } else {
            effectiveness(mv.element, self.sides[foe].c.element)
        };
        if eff == 0 {
            return ev.push(BattleEvent::Damage {
                side: foe as u8,
                amount: 0,
                effectiveness: 0,
                critical: false,
            });
        }
        let hits = match mv.effect {
            Effect::MultiHit => match self.rng.below(100) {
                0..35 => 2,
                35..70 => 3,
                70..85 => 4,
                _ => 5,
            },
            _ => 1,
        };
        if mv.effect == Effect::StealBoosts {
            self.steal_boosts(user, ev);
        }
        // Fixed damage ignores type matchups (beyond immunity), so it never reads as "super
        // effective".
        let shown = if mv.fixed_damage() { 4 } else { eff };
        let (mut total, mut count) = (0u16, 0u8);
        while count < hits && self.sides[foe].hp > 0 {
            let (amount, critical) = self.damage(user, mv, struggle, eff);
            self.sides[foe].hp -= amount;
            total = total.saturating_add(amount);
            count += 1;
            ev.push(BattleEvent::Damage {
                side: foe as u8,
                amount,
                effectiveness: shown,
                critical,
            });
        }
        if hits > 1 {
            ev.push(BattleEvent::Hits { count });
        }
        if self.sides[foe].hp > 0 {
            let target = &mut self.sides[foe];
            if !struggle && mv.element == Element::Fire && target.status == Status::Freeze {
                target.status = Status::None;
                ev.push(BattleEvent::Thawed { side: foe as u8 });
            }
            let (status_now, element) = (target.status, target.c.element);
            match mv.effect {
                Effect::Ailment(status, pct) => {
                    let open = status_now == Status::None && !immune(element, status);
                    if open && self.rng.chance(u64::from(pct)) {
                        self.afflict(foe, status, ev);
                    }
                }
                Effect::Foe(changes, pct) if self.rng.chance(u64::from(pct)) => {
                    self.change_stages(foe, changes, ev);
                }
                Effect::Flinch(pct) if first && self.rng.chance(u64::from(pct)) => {
                    self.sides[foe].flinch = true;
                }
                _ => {}
            }
        }
        match mv.effect {
            Effect::Drain => {
                self.heal(user, total.div_ceil(2), ev);
            }
            Effect::Recoil => self.recoil(user, (total / 3).max(1), ev),
            Effect::User(changes) => {
                self.change_stages(user, changes, ev);
            }
            _ => {}
        }
        if struggle {
            let quarter = (self.sides[user].max_hp() / 4).max(1);
            self.recoil(user, quarter, ev);
        }
    }

    /// One hit's damage (clamped to the target's HP) and whether it was critical.
    fn damage(
        &mut self,
        user: usize,
        mv: &Move,
        struggle: bool,
        eff: Effectiveness,
    ) -> (u16, bool) {
        if mv.effect == Effect::LevelDamage {
            let def_hp = self.sides[1 - user].hp;
            return (
                u16::from(self.sides[user].c.level).clamp(1, def_hp.max(1)),
                false,
            );
        }
        let critical =
            mv.effect == Effect::SureCrit || self.rng.below(if mv.high_crit { 8 } else { 24 }) == 0;
        let roll = 85 + self.rng.below(16);
        let power = self.power(user, mv);
        let (att, def) = (&self.sides[user], &self.sides[1 - user]);
        let (a, d) = match mv.category {
            Category::Physical => (Stat::Attack, Stat::Defense),
            _ => (Stat::SpAttack, Stat::SpDefense),
        };
        let (mut a_stage, mut d_stage) = (att.stages[a as usize], def.stages[d as usize]);
        if critical {
            (a_stage, d_stage) = (a_stage.max(0), d_stage.min(0));
        }
        let attack = u64::from(staged(att.c.stats[a as usize + 1], a_stage, 2).max(1));
        let defense = u64::from(staged(def.c.stats[d as usize + 1], d_stage, 2).max(1));
        let level = u64::from(att.c.level);
        let mut dmg = (2 * level / 5 + 2) * power * attack / defense / 50 + 2;
        if critical {
            dmg = dmg * 3 / 2;
        }
        dmg = dmg * roll / 100;
        if !struggle && mv.element == att.c.element {
            dmg = dmg * 3 / 2;
        }
        dmg = dmg * u64::from(eff) / 4;
        if att.status == Status::Burn && mv.category == Category::Physical {
            dmg /= 2;
        }
        (dmg.max(1).min(u64::from(def.hp)) as u16, critical)
    }

    /// Inflict `status` unless the side already has one or is immune.
    fn afflict(&mut self, s: usize, status: Status, ev: &mut Vec<BattleEvent>) -> bool {
        let Self { rng, sides, .. } = self;
        let side = &mut sides[s];
        if side.status != Status::None || immune(side.c.element, status) {
            return false;
        }
        side.status = status;
        if status == Status::Sleep {
            side.sleep = 1 + rng.below(3) as u8;
        }
        ev.push(BattleEvent::Afflicted {
            side: s as u8,
            status,
        });
        true
    }

    /// Apply stage changes clamped to ±6 (delta 0 when a stage can't move further).
    pub(super) fn change_stages(
        &mut self,
        s: usize,
        changes: &[(Stat, i8)],
        ev: &mut Vec<BattleEvent>,
    ) {
        for &(stat, delta) in changes {
            let stage = &mut self.sides[s].stages[stat as usize];
            let new = stage.saturating_add(delta).clamp(-6, 6);
            ev.push(BattleEvent::StatChange {
                side: s as u8,
                stat,
                delta: new - *stage,
            });
            *stage = new;
        }
    }

    /// Heal up to `amount`; false (no event) when already at full HP.
    fn heal(&mut self, s: usize, amount: u16, ev: &mut Vec<BattleEvent>) -> bool {
        let side = &mut self.sides[s];
        let amount = amount.min(side.max_hp().saturating_sub(side.hp));
        if amount == 0 {
            return false;
        }
        side.hp += amount;
        ev.push(BattleEvent::Healed {
            side: s as u8,
            amount,
        });
        true
    }

    fn recoil(&mut self, s: usize, amount: u16, ev: &mut Vec<BattleEvent>) {
        let side = &mut self.sides[s];
        let amount = amount.min(side.hp);
        side.hp -= amount;
        ev.push(BattleEvent::Recoil {
            side: s as u8,
            amount,
        });
    }
}
