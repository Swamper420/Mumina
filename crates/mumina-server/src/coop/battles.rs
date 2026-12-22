//! Challenges and running battles. Side 0 is the challenger (or the player of a solo battle,
//! see `solo`). Battles belong to sessions; a side whose stream closes forfeits, and a winner
//! who leaves while picking gets a random hat. How battles end is in `results`.
use std::time::{Duration, Instant};

use mumina_chicken::battle::{Battle, Combatant, Outcome};
use mumina_protocol::coop::{
    BattleAction, BattleEvent, BattlePhase, BattleReward, BattleView, CHALLENGE_SECS, Challenge,
    Chicken, CoopEvent, Fighter, Opponent, TURN_SECS,
};
use mumina_protocol::{PublicKeyBytes, SessionId};
use rand::RngCore;
use rand::rngs::OsRng;

use super::solo::Npc;
use super::{Hub, Reply, UNAVAILABLE};

pub(super) fn secs(s: u32) -> Duration {
    Duration::from_secs(u64::from(s))
}

pub(super) struct Pending {
    pub(super) from: SessionId,
    pub(super) to: SessionId,
    expires: Instant,
}

pub(super) struct Side {
    /// 0 for a server-played side; no real session has that id.
    pub(super) session: SessionId,
    pub(super) pubkey: PublicKeyBytes,
    pub(super) nickname: String,
    /// Snapshot taken at the start.
    pub(super) chicken: Chicken,
    pub(super) level: u8,
    /// Set when the server plays this side: it is nobody's identity and gets no events.
    pub(super) npc: Option<Npc>,
    /// What the battle earned this side, once decided.
    pub(super) reward: Option<BattleReward>,
}

impl Side {
    fn is_player(&self, pubkey: &PublicKeyBytes) -> bool {
        self.npc.is_none() && self.pubkey == *pubkey
    }
}

#[derive(Clone, Copy)]
pub(super) enum Phase {
    Choose,
    Claim { winner: u8 },
    Over { winner: Option<u8> },
}

pub(super) struct Fight {
    pub(super) id: u32,
    pub(super) opponent: Opponent,
    pub(super) sides: [Side; 2],
    pub(super) engine: Battle,
    pub(super) phase: Phase,
    pub(super) deadline: Instant,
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
            opponent: self.opponent,
            reward: self.sides[usize::from(you.min(1))].reward,
        }
    }
}

impl Hub {
    pub(super) fn busy(&self, pubkey: &PublicKeyBytes) -> bool {
        self.battles
            .iter()
            .any(|b| b.sides.iter().any(|s| s.is_player(pubkey)))
    }

    /// Index and side of the battle of session `id`.
    pub(super) fn battle_of(&self, id: SessionId) -> Option<(usize, u8)> {
        self.battles.iter().enumerate().find_map(|(i, b)| {
            let mine = |s: &Side| s.npc.is_none() && s.session == id;
            let side = b.sides.iter().position(mine)?;
            Some((i, u8::from(side == 1)))
        })
    }

    pub(super) fn send_views(&self, fight: &Fight, log: &[BattleEvent], now: Instant) {
        for (you, side) in (0..).zip(&fight.sides).filter(|(_, s)| s.npc.is_none()) {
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

    pub(super) fn ready(&self, pubkey: PublicKeyBytes, mine: bool) -> Reply {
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
        self.start(
            Opponent::Player,
            [self.player_side(from, theirs), self.player_side(id, pubkey)],
            [a, b],
            now,
        );
        Ok(())
    }

    pub(super) fn player_side(&self, session: SessionId, pubkey: PublicKeyBytes) -> Side {
        let chicken = self.chickens.get(&pubkey).cloned().unwrap_or_default();
        Side {
            session,
            pubkey,
            nickname: self.nick(session),
            level: chicken.level().unwrap_or(1),
            chicken,
            npc: None,
            reward: None,
        }
    }

    /// Begin a battle between checked sides. Its players' open challenges are dropped.
    pub(super) fn start(
        &mut self,
        opponent: Opponent,
        sides: [Side; 2],
        [a, b]: [Combatant; 2],
        now: Instant,
    ) {
        let streams = &self.streams;
        let in_fight = |s: &SessionId| {
            streams
                .get(s)
                .is_none_or(|s| sides.iter().any(|side| side.is_player(&s.pubkey)))
        };
        let mut notify = Vec::new();
        self.challenges.retain(|c| {
            let drop = in_fight(&c.from) || in_fight(&c.to);
            if drop {
                notify.extend([c.from, c.to]);
            }
            !drop
        });
        let id = loop {
            let candidate = OsRng.next_u32();
            if candidate != 0 && !self.battles.iter().any(|b| b.id == candidate) {
                break candidate;
            }
        };
        let fight = Fight {
            id,
            opponent,
            sides,
            engine: Battle::new(OsRng.next_u64(), a, b),
            phase: Phase::Choose,
            deadline: now + secs(TURN_SECS),
        };
        self.send_challenges(notify, now);
        self.send_views(&fight, &[], now);
        self.battles.push(fight);
        self.broadcast_players();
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
        let fight = &mut self.battles[i];
        let mut log = fight.engine.choose(side, action)?;
        if let Some(events) = fight.npc_turn() {
            log.get_or_insert_default().extend(events);
        }
        match log {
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

    /// Pick moves for the players that have not chosen by the deadline.
    async fn time_out(&mut self, i: usize, now: Instant) {
        let fight = &mut self.battles[i];
        let chosen = fight.engine.chosen();
        let mut log = Vec::new();
        for side in [0u8, 1] {
            if !chosen[usize::from(side)]
                && fight.sides[usize::from(side)].npc.is_none()
                && fight.engine.outcome().is_none()
                && let Some(events) = fight.engine.time_out(side)
            {
                log.extend(events);
            }
        }
        log.extend(fight.npc_turn().unwrap_or_default());
        self.resolved(i, log, now).await;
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
