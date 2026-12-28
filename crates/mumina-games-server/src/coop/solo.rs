//! Solo battles: the player is side 0, a server-played chicken side 1. The server's side
//! chooses right after the player, so every turn resolves at once.
use std::time::Instant;

use mumina_chicken::ai::{self, Skill};
use mumina_chicken::battle::Combatant;
use mumina_chicken::foes::{TRAINERS, foe_for};
use mumina_chicken::rng::Rng;
use mumina_chicken::wire::{BattleEvent, Encounter, Opponent};
use mumina_crypto::random_bytes;
use mumina_protocol::{PublicKeyBytes, SessionId};

use super::battles::{Fight, Side};
use super::{Hub, Reply, UNAVAILABLE};

/// The mind of a server-played side.
pub(super) struct Npc {
    skill: Skill,
    rng: Rng,
}

impl Fight {
    /// Let a server-played side choose while it is the only one yet to. Returns the events of
    /// the turns that resolves: more than one when the player is locked into a charged move.
    /// `None` without such a side or when the player still has to choose.
    pub(super) fn npc_turn(&mut self) -> Option<Vec<BattleEvent>> {
        let mut log = None;
        for (side, s) in (0u8..).zip(&mut self.sides) {
            let Some(npc) = &mut s.npc else { continue };
            let engine = &mut self.engine;
            loop {
                let chosen = engine.chosen();
                let waiting = chosen[usize::from(1 - side)] && !chosen[usize::from(side)];
                if engine.outcome().is_some() || !waiting {
                    break;
                }
                let action = ai::pick(engine, side, npc.skill, &mut npc.rng);
                let events = match engine.choose(side, action) {
                    Ok(events) => events,
                    // Never leave the player waiting on a pick the engine refused.
                    Err(_) => engine.time_out(side),
                };
                let Some(events) = events else { break };
                log.get_or_insert_with(Vec::new).extend(events);
            }
        }
        log
    }
}

impl Hub {
    /// Start a solo battle against `encounter`.
    pub(super) fn fight(
        &mut self,
        id: SessionId,
        pubkey: PublicKeyBytes,
        encounter: Encounter,
        now: Instant,
    ) -> Reply {
        self.ready(pubkey, true)?;
        let me = self.chicken(pubkey)?;
        let foe = foe_for(me, encounter).ok_or(match encounter {
            Encounter::Wild { .. } => "That wild chicken has wandered off",
            Encounter::League { trainer } if usize::from(trainer) < TRAINERS.len() => {
                "Beat the trainers before this one first"
            }
            Encounter::League { .. } => "That trainer doesn't exist",
        })?;
        let combatants = [
            Combatant::from_chicken(me).ok_or(UNAVAILABLE)?,
            Combatant::from_chicken(&foe.chicken).ok_or("That chicken can't battle right now")?,
        ];
        let opponent = match encounter {
            Encounter::Wild { .. } => Opponent::Wild,
            Encounter::League { trainer } => Opponent::League { trainer },
        };
        let npc = Side {
            session: 0,
            pubkey: foe.chicken.pubkey,
            nickname: foe.owner.into(),
            chicken: foe.chicken,
            level: foe.level,
            npc: Some(Npc {
                skill: foe.skill,
                rng: Rng::new(u64::from_ne_bytes(random_bytes())),
            }),
            reward: None,
        };
        let sides = [self.player_side(id, pubkey), npc];
        self.start(opponent, sides, combatants, now);
        Ok(())
    }
}
