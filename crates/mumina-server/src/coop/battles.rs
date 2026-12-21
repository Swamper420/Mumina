//! Challenges and 1v1 battles. Side 0 is the challenger. Battles belong to sessions; a side
//! whose stream closes forfeits, and a winner who leaves while picking gets a random hat.
use std::time::{Duration, Instant};

use mumina_chicken::battle::{Battle, Combatant, Outcome};
use mumina_chicken::rng::Rng;
use mumina_crypto::random_bytes;
use mumina_protocol::coop::{
    BattleAction, BattleEvent, BattlePhase, BattleView, CHALLENGE_SECS, CLAIM_SECS, Challenge,
    Chicken, CoopEvent, Fighter, HatId, MAX_HATS, TURN_SECS,
};
use mumina_protocol::{PublicKeyBytes, SessionId};

use super::{Hub, Reply, UNAVAILABLE};

fn secs(s: u32) -> Duration {
    Duration::from_secs(u64::from(s))
}

pub(super) struct Pending {
    pub(super) from: SessionId,
    pub(super) to: SessionId,
    expires: Instant,
}

struct Side {
    session: SessionId,
    pubkey: PublicKeyBytes,
    nickname: String,
    /// Snapshot taken at the start.
    chicken: Chicken,
    level: u8,
}

#[derive(Clone, Copy)]
enum Phase {
    Choose,
    Claim { winner: u8 },
    Over { winner: Option<u8> },
}

pub(super) struct Fight {
    id: u32,
    sides: [Side; 2],
    engine: Battle,
    phase: Phase,
    deadline: Instant,
}

impl Fight {
    fn view(&self, you: u8, log: &[BattleEvent], now: Instant) -> BattleView {
        let fighter = |side: u8| {
            let (hp, max_hp, status, stages, pp) = self.engine.state(side);
            let s = &self.sides[usize::from(side)];
            Fighter {
                session_id: s.session,
                nickname: s.nickname.clone(),
                chicken: s.chicken.clone(),
                level: s.level,
                hp,
                max_hp,
                status,
                stages,
                pp,
            }
        };
        let deadline_ms = u32::try_from(self.deadline.saturating_duration_since(now).as_millis())
            .unwrap_or(u32::MAX);
        let phase = match self.phase {
            Phase::Choose => BattlePhase::Choose {
                deadline_ms,
                chosen: self.engine.chosen(),
            },
            Phase::Claim { winner } => BattlePhase::Claim {
                winner,
                deadline_ms,
            },
            Phase::Over { winner } => BattlePhase::Over { winner },
        };
        BattleView {
            battle_id: self.id,
            you,
            turn: self.engine.turn(),
            fighters: [fighter(0), fighter(1)],
            phase,
            log: log.to_vec(),
        }
    }
}

impl Hub {
    pub(super) fn busy(&self, pubkey: &PublicKeyBytes) -> bool {
        self.battles
            .iter()
            .any(|b| b.sides.iter().any(|s| s.pubkey == *pubkey))
    }

    /// Index and side of the battle of session `id`.
    pub(super) fn battle_of(&self, id: SessionId) -> Option<(usize, u8)> {
        self.battles.iter().enumerate().find_map(|(i, b)| {
            let side = b.sides.iter().position(|s| s.session == id)?;
            Some((i, u8::from(side == 1)))
        })
    }

    pub(super) fn send_views(&self, fight: &Fight, log: &[BattleEvent], now: Instant) {
        for (you, side) in (0..).zip(&fight.sides) {
            let view = fight.view(you, log, now);
            self.to_session(side.session, CoopEvent::Battle(Box::new(view)));
        }
    }

    /// Each session gets the open challenges involving it.
    pub(super) fn send_challenges(&self, mut ids: Vec<SessionId>, now: Instant) {
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            let list = self
                .challenges
                .iter()
                .filter(|c| c.from == id || c.to == id)
                .map(|c| Challenge {
                    from: c.from,
                    to: c.to,
                    expires_in_ms: u32::try_from(
                        c.expires.saturating_duration_since(now).as_millis(),
                    )
                    .unwrap_or(u32::MAX),
                })
                .collect();
            self.to_session(id, CoopEvent::Challenges(list));
        }
    }

    fn ready(&self, pubkey: PublicKeyBytes, mine: bool) -> Reply {
        let chicken = self.chicken(pubkey)?;
        if chicken.level().is_none() || chicken.moves.is_empty() {
            return Err(if mine {
                "Your chicken has to hatch first"
            } else {
                "Their chicken can't battle yet"
            });
        }
        if self.busy(&pubkey) {
            return Err(if mine {
                "You are already in a battle"
            } else {
                "They are busy with another battle"
            });
        }
        Ok(())
    }

    pub(super) fn challenge(
        &mut self,
        id: SessionId,
        pubkey: PublicKeyBytes,
        to: SessionId,
        now: Instant,
    ) -> Reply {
        let target = self
            .streams
            .get(&to)
            .map(|s| s.pubkey)
            .ok_or("That player isn't in the coop")?;
        if target == pubkey {
            return Err("You can't battle yourself");
        }
        self.ready(pubkey, true)?;
        self.ready(target, false)?;
        let mut notify = vec![id, to];
        if let Some(i) = self.challenges.iter().position(|c| c.from == id) {
            notify.push(self.challenges.remove(i).to);
        }
        self.challenges.push(Pending {
            from: id,
            to,
            expires: now + secs(CHALLENGE_SECS),
        });
        self.send_challenges(notify, now);
        Ok(())
    }

    pub(super) fn withdraw(&mut self, id: SessionId, now: Instant) {
        let mut notify = vec![id];
        if let Some(i) = self.challenges.iter().position(|c| c.from == id) {
            notify.push(self.challenges.remove(i).to);
        }
        self.send_challenges(notify, now);
    }

    pub(super) fn expire_challenges(&mut self, now: Instant) {
        let mut notify = Vec::new();
        self.challenges.retain(|c| {
            let open = c.expires > now;
            if !open {
                notify.extend([c.from, c.to]);
            }
            open
        });
        if !notify.is_empty() {
            self.send_challenges(notify, now);
        }
    }

    pub(super) fn answer(
        &mut self,
        id: SessionId,
        pubkey: PublicKeyBytes,
        from: SessionId,
        accept: bool,
        now: Instant,
    ) -> Reply {
        let i = self
            .challenges
            .iter()
            .position(|c| c.from == from && c.to == id && c.expires > now)
            .ok_or("That challenge is no longer open")?;
        if !accept {
            self.challenges.remove(i);
            self.send_challenges(vec![from, id], now);
            return Ok(());
        }
        let checked = self
            .streams
            .get(&from)
            .map(|s| s.pubkey)
            .ok_or("They left the coop")
            .and_then(|theirs| {
                self.ready(pubkey, true)?;
                self.ready(theirs, false)?;
                let combatant = |pk| {
                    self.chickens
                        .get(&pk)
                        .and_then(Combatant::from_chicken)
                        .ok_or(UNAVAILABLE)
                };
                Ok((theirs, combatant(theirs)?, combatant(pubkey)?))
            });
        let (theirs, a, b) = match checked {
            Ok(ok) => ok,
            Err(text) => {
                self.challenges.remove(i);
                self.send_challenges(vec![from, id], now);
                return Err(text);
            }
        };
        // Neither identity has open challenges once it fights.
        let pubkeys = [theirs, pubkey];
        let streams = &self.streams;
        let in_fight = |s: &SessionId| streams.get(s).is_none_or(|s| pubkeys.contains(&s.pubkey));
        let mut notify = Vec::new();
        self.challenges.retain(|c| {
            let drop = in_fight(&c.from) || in_fight(&c.to);
            if drop {
                notify.extend([c.from, c.to]);
            }
            !drop
        });
        let battle_id = loop {
            let candidate = u32::from_ne_bytes(random_bytes());
            if candidate != 0 && !self.battles.iter().any(|b| b.id == candidate) {
                break candidate;
            }
        };
        let side = |session, pk| {
            let chicken = self.chickens.get(&pk).cloned().unwrap_or_default();
            Side {
                session,
                pubkey: pk,
                nickname: self.nick(session),
                level: chicken.level().unwrap_or(1),
                chicken,
            }
        };
        let fight = Fight {
            id: battle_id,
            sides: [side(from, theirs), side(id, pubkey)],
            engine: Battle::new(u64::from_ne_bytes(random_bytes()), a, b),
            phase: Phase::Choose,
            deadline: now + secs(TURN_SECS),
        };
        self.send_challenges(notify, now);
        self.send_views(&fight, &[], now);
        self.battles.push(fight);
        self.broadcast_players();
        Ok(())
    }

    pub(super) async fn act(&mut self, id: SessionId, action: BattleAction, now: Instant) -> Reply {
        let (i, side) = self.battle_of(id).ok_or("You are not in a battle")?;
        if !matches!(self.battles[i].phase, Phase::Choose) {
            return Err("This battle is already decided");
        }
        if action == BattleAction::Forfeit {
            self.forfeit(i, side, now).await;
            return Ok(());
        }
        match self.battles[i].engine.choose(side, action)? {
            None => self.send_views(&self.battles[i], &[], now),
            Some(log) => self.resolved(i, log, now).await,
        }
        Ok(())
    }

    async fn forfeit(&mut self, i: usize, side: u8, now: Instant) {
        let log = vec![BattleEvent::Forfeited { side }];
        self.finish(i, log, Outcome::Winner(1 - side), now).await;
    }

    async fn resolved(&mut self, i: usize, log: Vec<BattleEvent>, now: Instant) {
        if let Some(outcome) = self.battles[i].engine.outcome() {
            self.finish(i, log, outcome, now).await;
        } else {
            self.battles[i].deadline = now + secs(TURN_SECS);
            self.send_views(&self.battles[i], &log, now);
        }
    }

    /// Pick moves for the sides that have not chosen by the deadline.
    async fn time_out(&mut self, i: usize, now: Instant) {
        let fight = &mut self.battles[i];
        let chosen = fight.engine.chosen();
        let mut log = Vec::new();
        for side in [0u8, 1] {
            if !chosen[usize::from(side)]
                && fight.engine.outcome().is_none()
                && let Some(events) = fight.engine.time_out(side)
            {
                log.extend(events);
            }
        }
        self.resolved(i, log, now).await;
    }

    async fn finish(&mut self, i: usize, log: Vec<BattleEvent>, outcome: Outcome, now: Instant) {
        let Outcome::Winner(winner) = outcome else {
            self.close(i, log, None, now);
            return;
        };
        let winner = winner.min(1);
        let fight = &self.battles[i];
        let (won, lost) = (
            fight.sides[usize::from(winner)].pubkey,
            fight.sides[usize::from(1 - winner)].pubkey,
        );
        for (pubkey, victory) in [(won, true), (lost, false)] {
            if let Some(mut chicken) = self.chickens.get(&pubkey).cloned() {
                if victory {
                    chicken.wins = chicken.wins.saturating_add(1);
                } else {
                    chicken.losses = chicken.losses.saturating_add(1);
                }
                self.commit(chicken).await;
            }
        }
        let hats = |pk| self.chickens.get(&pk).map_or(0, |c: &Chicken| c.hats.len());
        if hats(lost) > 0 && hats(won) < MAX_HATS {
            let fight = &mut self.battles[i];
            fight.phase = Phase::Claim { winner };
            fight.deadline = now + secs(CLAIM_SECS);
            self.send_views(&self.battles[i], &log, now);
        } else {
            self.close(i, log, Some(winner), now);
        }
    }

    pub(super) async fn claim(&mut self, id: SessionId, hat: HatId, now: Instant) -> Reply {
        let (i, side) = self.battle_of(id).ok_or("You are not in a battle")?;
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
    async fn award(&mut self, i: usize, hat: Option<HatId>, now: Instant) {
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
        for side in &fight.sides {
            let closed = CoopEvent::BattleClosed {
                battle_id: fight.id,
            };
            self.to_session(side.session, closed);
        }
        self.broadcast_players();
    }

    pub(super) async fn battle_deadlines(&mut self, now: Instant) {
        let due: Vec<u32> = self
            .battles
            .iter()
            .filter(|b| b.deadline <= now)
            .map(|b| b.id)
            .collect();
        for id in due {
            let Some(i) = self.battles.iter().position(|b| b.id == id) else {
                continue;
            };
            match self.battles[i].phase {
                Phase::Choose => self.time_out(i, now).await,
                Phase::Claim { .. } => self.award(i, None, now).await,
                Phase::Over { .. } => {}
            }
        }
    }

    /// Session `id` left the coop: drop its challenges, forfeit or finish its claim.
    pub(super) async fn depart(&mut self, id: SessionId, now: Instant) {
        let mut notify = Vec::new();
        self.challenges.retain(|c| {
            let gone = c.from == id || c.to == id;
            if gone {
                notify.extend([c.from, c.to]);
            }
            !gone
        });
        notify.retain(|&s| s != id);
        if !notify.is_empty() {
            self.send_challenges(notify, now);
        }
        let Some((i, side)) = self.battle_of(id) else {
            return;
        };
        match self.battles[i].phase {
            Phase::Choose => self.forfeit(i, side, now).await,
            Phase::Claim { winner } if winner == side => self.award(i, None, now).await,
            Phase::Claim { .. } | Phase::Over { .. } => {}
        }
    }
}
