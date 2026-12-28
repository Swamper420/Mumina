//! How battles end: the record, XP and rewards of each player, then the winner's hat claim
//! (between players only; a solo battle never costs anyone a hat).
use std::time::Instant;

use mumina_chicken::battle::Outcome;
use mumina_chicken::career::{BattleResult, Verdict, settle};
use mumina_chicken::rng::Rng;
use mumina_chicken::wire::{
    BattleEvent, CLAIM_SECS, Chicken, CoopEvent, HatId, MAX_HATS, Opponent,
};
use mumina_crypto::random_bytes;
use mumina_protocol::PublicKeyBytes;

use super::battles::{Phase, secs};
use super::{Hub, Reply};

const DAY_SECS: u64 = 24 * 3600;

impl Hub {
    /// Battle `i` is decided: settle every player's side, then let the winner claim a hat or
    /// close it. `log` is the deciding turn; the view that carries it has the rewards too.
    pub(super) async fn finish(
        &mut self,
        i: usize,
        log: Vec<BattleEvent>,
        outcome: Outcome,
        now: Instant,
    ) {
        let winner = match outcome {
            Outcome::Winner(side) => Some(side.min(1)),
            Outcome::Draw => None,
        };
        let forfeit = log
            .iter()
            .any(|e| matches!(e, BattleEvent::Forfeited { .. }));
        self.settle_sides(i, winner, forfeit).await;
        let fight = &self.battles[i];
        if let Some(winner) = winner
            && fight.opponent == Opponent::Player
        {
            let hats = |side: u8| {
                let pubkey = fight.sides[usize::from(side)].pubkey;
                self.chickens
                    .get(&pubkey)
                    .map_or(0, |c: &Chicken| c.hats.len())
            };
            if hats(1 - winner) > 0 && hats(winner) < MAX_HATS {
                let fight = &mut self.battles[i];
                fight.phase = Phase::Claim { winner };
                fight.deadline = now + secs(CLAIM_SECS);
                self.send_views(&self.battles[i], &log, now);
                return;
            }
        }
        self.close(i, log, winner, now);
    }

    /// Credit each player with the result and keep their rewards for the views.
    async fn settle_sides(&mut self, i: usize, winner: Option<u8>, forfeit: bool) {
        let today = u32::try_from(self.wall_now() / DAY_SECS).unwrap_or(u32::MAX);
        for side in [0u8, 1] {
            let fight = &self.battles[i];
            let (me, foe) = (
                &fight.sides[usize::from(side)],
                &fight.sides[usize::from(1 - side)],
            );
            if me.npc.is_some() {
                continue;
            }
            let Some(mut chicken) = self.chickens.get(&me.pubkey).cloned() else {
                continue;
            };
            let result = BattleResult {
                verdict: match winner {
                    Some(w) if w == side => Verdict::Won,
                    Some(_) => Verdict::Lost,
                    None => Verdict::Drew,
                },
                opponent: fight.opponent,
                foe_level: foe.level,
                forfeit,
                turns: fight.engine.turn(),
                today,
            };
            let reward = settle(
                &mut chicken,
                &result,
                &mut Rng::new(u64::from_ne_bytes(random_bytes())),
            );
            self.battles[i].sides[usize::from(side)].reward = Some(reward);
            self.commit(chicken).await;
        }
    }

    pub(super) async fn claim(
        &mut self,
        pubkey: PublicKeyBytes,
        hat: HatId,
        now: Instant,
    ) -> Reply {
        let (i, side) = self.battle_of(&pubkey).ok_or("You are not in a battle")?;
        let Phase::Claim { winner } = self.battles[i].phase else {
            return Err("There is no hat to claim");
        };
        if side != winner {
            return Err("Only the winner picks a hat");
        }
        let loser = self.battles[i].sides[usize::from(1 - winner)].pubkey;
        if !self.chicken(loser)?.hats.contains(&hat) {
            return Err("They don't have that hat");
        }
        self.award(i, Some(hat), now).await;
        Ok(())
    }

    /// Move one copy of `hat` (random when `None`) from the loser to the winner, then close.
    pub(super) async fn award(&mut self, i: usize, hat: Option<HatId>, now: Instant) {
        let fight = &self.battles[i];
        let Phase::Claim { winner } = fight.phase else {
            return;
        };
        let (won, lost) = (
            fight.sides[usize::from(winner)].pubkey,
            fight.sides[usize::from(1 - winner)].pubkey,
        );
        let mut log = Vec::new();
        if let (Some(mut w), Some(mut l)) = (
            self.chickens.get(&won).cloned(),
            self.chickens.get(&lost).cloned(),
        ) {
            let pos = match hat {
                Some(hat) => l.hats.iter().position(|&h| h == hat),
                None if l.hats.is_empty() => None,
                None => usize::try_from(
                    Rng::new(u64::from_ne_bytes(random_bytes())).below(l.hats.len() as u64),
                )
                .ok(),
            };
            if let Some(pos) = pos
                && w.hats.len() < MAX_HATS
            {
                let hat = l.hats.remove(pos);
                if l.hat == Some(hat) && !l.hats.contains(&hat) {
                    l.hat = None;
                }
                w.hats.push(hat);
                self.commit(l).await;
                self.commit(w).await;
                log.push(BattleEvent::HatClaimed { side: winner, hat });
            }
        }
        self.close(i, log, Some(winner), now);
    }

    fn close(&mut self, i: usize, log: Vec<BattleEvent>, winner: Option<u8>, now: Instant) {
        let mut fight = self.battles.remove(i);
        fight.phase = Phase::Over { winner };
        self.send_views(&fight, &log, now);
        for side in fight.sides.iter().filter(|s| s.npc.is_none()) {
            let closed = CoopEvent::BattleClosed {
                battle_id: fight.id,
            };
            self.to_pubkey(side.pubkey, &closed);
        }
        self.broadcast_players();
    }
}
