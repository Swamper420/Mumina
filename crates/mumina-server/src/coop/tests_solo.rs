//! Solo battles and what every battle pays. The engine is swapped for a lopsided or endless
//! one, so results never depend on luck.
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mumina_chicken::battle::{Battle, Combatant, Outcome};
use mumina_chicken::foes::{TRAINERS, foe_for};
use mumina_chicken::learn::offer;
use mumina_chicken::moves::{Effect, MOVES};
use mumina_chicken::types::Element;
use mumina_protocol::SessionId;
use mumina_protocol::coop::{
    BattleReward, Career, Challenge, Encounter, MAX_LEVEL, Opponent, xp_at_level,
};
use tokio::sync::mpsc;

use super::*;

const DAY: u64 = 24 * 3600;
const WILD: CoopRequest = CoopRequest::Fight(Encounter::Wild { slot: 1 });

const fn league(trainer: u8) -> CoopRequest {
    CoopRequest::Fight(Encounter::League { trainer })
}

fn pro(pubkey: PublicKeyBytes, level: u8, hats: Vec<HatId>) -> Chicken {
    Chicken {
        career: Some(Career {
            xp: xp_at_level(level),
            ..Career::default()
        }),
        ..hatched(pubkey, level, hats)
    }
}

fn fighter(stats: [u16; 6], mv: u8) -> Combatant {
    Combatant {
        name: "Test".into(),
        level: 50,
        element: Element::Normal,
        stats,
        moves: vec![mv],
    }
}

/// Swap the engine of the only battle for one that `winner` wins with its first hit.
async fn decide(rig: &Rig, winner: u8) {
    let side = |s| fighter(if s == winner { [999; 6] } else { [1; 6] }, 0);
    rig.hub().await.battles[0].engine = Battle::new(1, side(0), side(1));
}

/// Swap it for one where nobody falls for many turns; the player's only move is `mv`.
async fn stall(rig: &Rig, mv: u8) {
    let tank = [60_000, 1, 999, 1, 999, 10];
    rig.hub().await.battles[0].engine = Battle::new(1, fighter(tank, mv), fighter(tank, 0));
}

fn act() -> CoopRequest {
    CoopRequest::Act(BattleAction::Move(0))
}

/// Session `id` acts until its battle is over; returns the events of the last turn.
async fn finish(
    rig: &Rig,
    id: SessionId,
    token: u64,
    rx: &mut mpsc::Receiver<CoopEvent>,
) -> Vec<CoopEvent> {
    drain(rx);
    for _ in 0..50 {
        rig.send(id, token, act(), rig.t0).await;
        let got = drain(rx);
        assert_eq!(errors(&got), 0, "{got:?}");
        if closed(&got) {
            return got;
        }
    }
    panic!("the battle never ended");
}

fn last_reward(events: &[CoopEvent]) -> BattleReward {
    views(events).last().unwrap().reward.unwrap()
}

async fn clock(rig: &Rig) -> Arc<AtomicU64> {
    let clock = Arc::new(AtomicU64::new(rig.hub().await.wall_now()));
    let read = Arc::clone(&clock);
    rig.hub().await.clock = Box::new(move || read.load(Ordering::Relaxed));
    clock
}

/// Every chicken listed in the `Players` events, with its busy flag.
fn listed(events: &[CoopEvent]) -> Vec<(SessionId, PublicKeyBytes, bool)> {
    events
        .iter()
        .filter_map(|e| match e {
            CoopEvent::Players(p) => Some(p),
            _ => None,
        })
        .flatten()
        .map(|p| (p.session_id, p.chicken.pubkey, p.busy))
        .collect()
}

#[tokio::test]
async fn a_solo_win_pays_xp_and_stays_out_of_the_player_list() {
    let rig = Rig::new("solo-win", &[pro(A, 10, vec![3])]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (_, mut rb) = rig.join(2, B).await;
    drain(&mut ra);
    drain(&mut rb);
    let before = rig.stored(A).await;
    let foe = foe_for(&before, Encounter::Wild { slot: 1 }).unwrap();

    rig.send(1, a, WILD, rig.t0).await;
    let got = drain(&mut ra);
    let start = views(&got)[0].clone();
    assert_eq!((start.you, start.opponent), (0, Opponent::Wild));
    assert_eq!((start.reward, start.turn), (None, 0));
    let [mine, theirs] = &start.fighters;
    assert_eq!((mine.session_id, mine.nickname.as_str()), (1, "P1"));
    assert_eq!(
        (theirs.session_id, theirs.nickname.as_str()),
        (0, foe.owner)
    );
    assert_eq!((&theirs.chicken, theirs.level), (&foe.chicken, foe.level));
    let seen = drain(&mut rb);
    assert_eq!(listed(&seen), vec![(1, A, true)]);
    assert!(views(&seen).is_empty());
    assert!(!rig.hub().await.busy(&foe.chicken.pubkey));
    assert!(rig.hub().await.battle_of(0).is_none());

    // The foe answers at once: one request, one resolved turn.
    stall(&rig, 0).await;
    rig.send(1, a, act(), rig.at(20.0)).await;
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!((v.len(), v[0].turn, v[0].reward), (1, 1, None));
    for side in [0, 1] {
        let used = |e: &BattleEvent| matches!(e, BattleEvent::Used { side: s, .. } if *s == side);
        assert!(v[0].log.iter().any(used), "{:?}", v[0].log);
    }
    assert!(matches!(
        v[0].phase,
        BattlePhase::Choose {
            deadline_ms: 45_000,
            chosen: [false, false],
        }
    ));

    decide(&rig, 0).await;
    let got = finish(&rig, 1, a, &mut ra).await;
    let v = views(&got);
    assert_eq!(v.len(), 1, "no hat claim after a solo battle");
    assert_eq!(v[0].phase, BattlePhase::Over { winner: Some(0) });
    assert!(v[0].log.contains(&BattleEvent::Fainted { side: 1 }));
    let reward = last_reward(&got);
    assert!(reward.xp > 0 && reward.daily_xp > 0);
    assert_eq!((reward.xp_before, reward.streak), (xp_at_level(10), 1));
    let after = me(&got).unwrap();
    let career = after.career.unwrap();
    assert_eq!(career.xp, reward.xp_before + reward.xp);
    assert_eq!((career.solo_wins, career.solo_battles), (1, 1));
    assert_eq!((after.wins, after.losses), (0, 0));
    assert_eq!(after.hats.len(), 1 + usize::from(reward.hat.is_some()));
    assert_eq!(rig.stored(A).await, *after);
    let seen = listed(&drain(&mut rb));
    assert_eq!(seen.last(), Some(&(1, A, false)));
    assert!(seen.iter().all(|p| p.1 == A));
    assert!(rig.hub().await.battles.is_empty());

    // Straight into the next one.
    rig.send(1, a, WILD, rig.t0).await;
    assert_eq!(views(&drain(&mut ra)).len(), 1);
    rig.done().await;
}

#[tokio::test]
async fn a_solo_loss_costs_the_streak_but_never_a_hat() {
    let mut seed = pro(A, 10, vec![3, 5]);
    seed.hat = Some(5);
    seed.career.as_mut().unwrap().streak = 4;
    let rig = Rig::new("solo-loss", &[seed]).await;
    let (a, mut ra) = rig.join(1, A).await;
    rig.send(1, a, WILD, rig.t0).await;
    decide(&rig, 1).await;
    let got = finish(&rig, 1, a, &mut ra).await;
    let v = views(&got);
    assert_eq!(
        v.last().unwrap().phase,
        BattlePhase::Over { winner: Some(1) }
    );
    let reward = last_reward(&got);
    assert!(reward.xp > 0, "a fought loss teaches something");
    assert_eq!((reward.daily_xp, reward.streak, reward.hat), (0, 0, None));
    let after = rig.stored(A).await;
    let career = after.career.unwrap();
    assert_eq!((after.hats, after.hat), (vec![3, 5], Some(5)));
    assert_eq!((career.solo_losses, career.solo_wins), (1, 0));
    assert_eq!((after.losses, career.streak), (0, 0));
    rig.done().await;
}

#[tokio::test]
async fn forfeits_and_disconnects_lose_without_xp() {
    let rig = Rig::new("solo-quit", &[pro(A, 10, vec![3])]).await;
    let (a, mut ra) = rig.join(1, A).await;
    rig.send(1, a, WILD, rig.t0).await;
    stall(&rig, 0).await;
    rig.send(1, a, act(), rig.t0).await;
    drain(&mut ra);
    rig.send(1, a, CoopRequest::Act(BattleAction::Forfeit), rig.t0)
        .await;
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!(v[0].log, vec![BattleEvent::Forfeited { side: 0 }]);
    assert_eq!(v[0].phase, BattlePhase::Over { winner: Some(1) });
    assert_eq!(last_reward(&got).xp, 0);
    assert!(closed(&got));
    assert_eq!(rig.stored(A).await.career.unwrap().solo_losses, 1);

    rig.send(1, a, WILD, rig.t0).await;
    stall(&rig, 0).await;
    rig.send(1, a, act(), rig.t0).await;
    rig.hub().await.disconnect(1, A, rig.t0).await;
    assert!(rig.hub().await.battles.is_empty());
    let after = rig.stored(A).await;
    let career = after.career.unwrap();
    assert_eq!((career.solo_losses, career.solo_battles), (2, 2));
    assert_eq!(career.xp, xp_at_level(10));
    assert_eq!(after.hats, vec![3]);
    // Back again: no battle left over.
    let (a, mut ra) = rig.join(3, A).await;
    assert!(views(&drain(&mut ra)).is_empty());
    rig.send(3, a, WILD, rig.t0).await;
    assert_eq!(views(&drain(&mut ra)).len(), 1);
    rig.done().await;
}

#[tokio::test]
async fn time_outs_play_on_and_a_reopened_stream_gets_the_battle_back() {
    let rig = Rig::new("solo-timeout", &[pro(A, 10, vec![])]).await;
    let (a, mut ra) = rig.join(1, A).await;
    rig.send(1, a, league(0), rig.t0).await;
    stall(&rig, 0).await;
    drain(&mut ra);
    rig.hub().await.tick(rig.at(44.0)).await;
    assert!(views(&drain(&mut ra)).is_empty());
    rig.hub().await.tick(rig.at(45.0)).await;
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!((v.len(), v[0].turn), (1, 1));
    assert!(v[0].log.contains(&BattleEvent::TimedOut { side: 0 }));
    assert!(!v[0].log.contains(&BattleEvent::TimedOut { side: 1 }));

    // The session's stream is replaced mid-battle.
    let (stream, mut ra) = link();
    let new = rig.hub().await.open(1, A, stream, rig.at(50.0)).await;
    rig.hub().await.close_stream(1, Some(a), rig.at(50.0)).await;
    let a = new.unwrap();
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!((v.len(), v[0].turn, v[0].you), (1, 1, 0));
    assert_eq!(v[0].opponent, Opponent::League { trainer: 0 });
    assert!(matches!(
        v[0].phase,
        BattlePhase::Choose {
            deadline_ms: 40_000,
            ..
        }
    ));

    // An absent player's battle still comes to an end.
    decide(&rig, 1).await;
    for turn in 2..20 {
        rig.hub().await.tick(rig.at(45.0 * f64::from(turn))).await;
    }
    assert!(closed(&drain(&mut ra)));
    rig.send(1, a, act(), rig.t0).await;
    assert_eq!(errors(&drain(&mut ra)), 1);
    rig.done().await;
}

#[tokio::test]
async fn a_locked_charge_move_never_leaves_the_player_waiting() {
    let charge = MOVES
        .iter()
        .position(|m| m.effect == Effect::Charge)
        .unwrap();
    let rig = Rig::new("solo-charge", &[pro(A, 10, vec![])]).await;
    let (a, mut ra) = rig.join(1, A).await;
    rig.send(1, a, WILD, rig.t0).await;
    stall(&rig, charge as u8).await;
    drain(&mut ra);
    rig.send(1, a, act(), rig.t0).await;
    let got = drain(&mut ra);
    let v = views(&got);
    // The strike turn follows without another request.
    assert_eq!((v.len(), v[0].turn), (1, 2));
    assert!(v[0].log.contains(&BattleEvent::Charging { side: 0 }));
    assert!(matches!(
        v[0].phase,
        BattlePhase::Choose {
            chosen: [false, false],
            ..
        }
    ));
    rig.done().await;
}

#[tokio::test]
async fn the_league_unlocks_trainer_by_trainer() {
    let rig = Rig::new("league", &[pro(A, 10, vec![])]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    drain(&mut ra);
    // An egg, a locked trainer, and foes that don't exist.
    rig.send(2, b, WILD, rig.t0).await;
    assert_eq!(errors(&drain(&mut rb)), 1);
    let nowhere = CoopRequest::Fight(Encounter::Wild { slot: 200 });
    for bad in [league(1), league(255), nowhere] {
        rig.send(1, a, bad, rig.t0).await;
        let got = drain(&mut ra);
        assert_eq!((errors(&got), got.len()), (1, 1));
    }
    assert!(rig.hub().await.battles.is_empty());

    rig.send(1, a, league(0), rig.t0).await;
    let got = drain(&mut ra);
    let v = views(&got);
    assert_eq!(v[0].opponent, Opponent::League { trainer: 0 });
    assert_eq!(v[0].fighters[1].nickname, TRAINERS[0].name);
    drain(&mut rb);
    decide(&rig, 0).await;
    let got = finish(&rig, 1, a, &mut ra).await;
    let first = last_reward(&got);
    assert_eq!(first.badge, Some(0));
    let mine = me(&got).unwrap();
    assert_eq!(mine.career.unwrap().badges, 1);
    assert_eq!(mine.hats, vec![first.hat.unwrap()]);
    let badges = |events: &[CoopEvent]| {
        events.iter().rev().find_map(|e| match e {
            CoopEvent::Players(p) => p[0].chicken.career.map(|c| c.badges),
            _ => None,
        })
    };
    assert_eq!(badges(&drain(&mut rb)), Some(1), "others see the badge");

    // The badge is won once; the next trainer opens (when the catalog has one).
    rig.send(1, a, league(0), rig.t0).await;
    decide(&rig, 0).await;
    let again = last_reward(&finish(&rig, 1, a, &mut ra).await);
    assert_eq!(again.badge, None);
    rig.send(1, a, league(1), rig.t0).await;
    assert_eq!(
        views(&drain(&mut ra)).len(),
        usize::from(TRAINERS.len() > 1)
    );
    rig.done().await;
}

#[tokio::test]
async fn the_first_win_bonus_is_paid_once_a_day() {
    let rig = Rig::new("daily", &[pro(A, 10, vec![])]).await;
    let clock = clock(&rig).await;
    let midnight = clock.load(Ordering::Relaxed) / DAY * DAY;
    clock.store(midnight + 60, Ordering::Relaxed);
    let (a, mut ra) = rig.join(1, A).await;
    for (time, winner, bonus) in [
        (midnight + 60, 1, false),
        (midnight + 120, 0, true),
        (midnight + DAY - 1, 0, false),
        (midnight + DAY, 0, true),
        (midnight + DAY + 1, 0, false),
    ] {
        clock.store(time, Ordering::Relaxed);
        rig.send(1, a, WILD, rig.t0).await;
        decide(&rig, winner).await;
        let reward = last_reward(&finish(&rig, 1, a, &mut ra).await);
        assert_eq!(reward.daily_xp > 0, bonus, "{time} {reward:?}");
    }
    assert_eq!(
        u64::from(rig.stored(A).await.career.unwrap().bonus_day),
        midnight / DAY + 1
    );
    rig.done().await;
}

#[tokio::test]
async fn one_win_can_gain_levels_and_their_offers() {
    let rig = Rig::new("solo-levels", &[pro(A, 1, vec![])]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (_, mut rb) = rig.join(2, B).await;
    rig.send(1, a, WILD, rig.t0).await;
    decide(&rig, 0).await;
    rig.hub().await.battles[0].sides[1].level = MAX_LEVEL;
    drain(&mut rb);
    let got = finish(&rig, 1, a, &mut ra).await;
    let reward = last_reward(&got);
    let mine = me(&got).unwrap();
    let level = mine.level().unwrap();
    assert!(level > 2, "{reward:?}");
    assert_eq!(
        mine.career.unwrap().xp,
        reward.xp_before + reward.xp,
        "{reward:?}"
    );
    assert_eq!((mine.learned_level, offer(mine).unwrap().level), (1, 2));
    // The fighters keep the level they started with.
    assert_eq!(views(&got).last().unwrap().fighters[0].level, 1);
    assert!(
        drain(&mut rb)
            .iter()
            .any(|e| matches!(e, CoopEvent::Players(p) if p[0].chicken.level() == Some(level)))
    );
    let learn = CoopRequest::Learn {
        level: 2,
        pick: Some(0),
        replace: None,
    };
    rig.send(1, a, learn, rig.t0).await;
    assert_eq!(offer(me(&drain(&mut ra)).unwrap()).unwrap().level, 3);
    rig.done().await;
}

#[tokio::test]
async fn solo_fighters_are_busy_and_drop_their_challenges() {
    let seeds = [pro(A, 10, vec![]), pro(B, 10, vec![]), pro(C, 10, vec![])];
    let rig = Rig::new("solo-busy", &seeds).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    let (c, mut rc) = rig.join(3, C).await;
    let challenge = |session_id| CoopRequest::Challenge { session_id };
    rig.send(1, a, challenge(2), rig.t0).await;
    rig.send(3, c, challenge(1), rig.t0).await;
    // B and C keep theirs.
    rig.send(2, b, challenge(3), rig.t0).await;
    drain(&mut ra);
    drain(&mut rb);
    drain(&mut rc);
    rig.send(1, a, WILD, rig.t0).await;
    let kept = CoopEvent::Challenges(vec![Challenge {
        from: 2,
        to: 3,
        expires_in_ms: 60_000,
    }]);
    assert!(drain(&mut ra).contains(&CoopEvent::Challenges(vec![])));
    assert!(drain(&mut rb).contains(&kept));
    assert!(drain(&mut rc).contains(&kept));

    let restyle = CoopRequest::Customize {
        name: "X".into(),
        color: 0,
        pattern: vec![],
        hat: None,
        breed: 0,
        egg_style: 0,
    };
    let claim = CoopRequest::Claim { hat: 0 };
    for refused in [WILD, league(0), challenge(2), restyle, claim] {
        rig.send(1, a, refused, rig.t0).await;
        assert_eq!(errors(&drain(&mut ra)), 1);
    }
    rig.send(2, b, challenge(1), rig.t0).await;
    assert_eq!(errors(&drain(&mut rb)), 1);
    // Nor can another session of the same player start one.
    let (a2, mut ra2) = rig.join(4, A).await;
    drain(&mut ra2);
    rig.send(4, a2, WILD, rig.t0).await;
    assert_eq!(errors(&drain(&mut ra2)), 1);
    assert_eq!(rig.hub().await.battles.len(), 1);

    // B and C can still fight each other beside it.
    let accept = CoopRequest::Answer {
        from: 2,
        accept: true,
    };
    rig.send(3, c, accept, rig.t0).await;
    assert_eq!(rig.hub().await.battles.len(), 2);
    rig.done().await;
}

#[tokio::test]
async fn player_battles_reward_both_sides() {
    let rig = Rig::new("pvp-xp", &[pro(A, 10, vec![]), pro(B, 12, vec![6])]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    start_battle(&rig, a, b, &mut ra, &mut rb).await;
    decide(&rig, 0).await;
    let (mut won, mut lost) = (Vec::new(), Vec::new());
    for _ in 0..50 {
        rig.send(1, a, act(), rig.t0).await;
        rig.send(2, b, act(), rig.t0).await;
        (won, lost) = (drain(&mut ra), drain(&mut rb));
        if rig.hub().await.battles[0].sides[0].reward.is_some() {
            break;
        }
    }
    let mut rewards = Vec::new();
    for (got, solo) in [(&won, 10), (&lost, 12)] {
        let v = *views(got).last().unwrap();
        assert_eq!(v.opponent, Opponent::Player);
        assert!(matches!(v.phase, BattlePhase::Claim { winner: 0, .. }));
        assert!(v.log.contains(&BattleEvent::Fainted { side: 1 }));
        let reward = v.reward.unwrap();
        assert_eq!(reward.xp_before, xp_at_level(solo));
        assert_eq!(
            me(got).unwrap().career.unwrap().xp,
            reward.xp_before + reward.xp
        );
        rewards.push(reward);
    }
    assert!(rewards[0].xp > rewards[1].xp && rewards[1].xp > 0);
    assert_eq!((rewards[0].streak, rewards[1].streak), (1, 0));

    // The closing view repeats each side's own reward.
    rig.send(1, a, CoopRequest::Claim { hat: 6 }, rig.t0).await;
    for (rx, reward) in [(&mut ra, rewards[0]), (&mut rb, rewards[1])] {
        let got = drain(rx);
        assert_eq!(views(&got)[0].phase, BattlePhase::Over { winner: Some(0) });
        assert_eq!(last_reward(&got), reward);
    }
    let (w, l) = (rig.stored(A).await, rig.stored(B).await);
    assert_eq!((w.wins, w.losses, w.hats), (1, 0, vec![6]));
    assert_eq!((l.wins, l.losses, l.hats), (0, 1, vec![]));
    for c in [w.career.unwrap(), l.career.unwrap()] {
        assert_eq!((c.solo_wins, c.solo_losses, c.solo_battles), (0, 0, 0));
    }
    rig.done().await;
}

#[tokio::test]
async fn draws_settle_without_a_record_or_a_claim() {
    let rig = Rig::new("draws", &[pro(A, 10, vec![2]), pro(B, 10, vec![6])]).await;
    let (a, mut ra) = rig.join(1, A).await;
    let (b, mut rb) = rig.join(2, B).await;
    start_battle(&rig, a, b, &mut ra, &mut rb).await;
    stall(&rig, 0).await;
    rig.send(1, a, act(), rig.t0).await;
    rig.send(2, b, act(), rig.t0).await;
    drain(&mut ra);
    drain(&mut rb);
    rig.hub()
        .await
        .finish(0, vec![], Outcome::Draw, rig.t0)
        .await;
    for rx in [&mut ra, &mut rb] {
        let got = drain(rx);
        assert_eq!(views(&got)[0].phase, BattlePhase::Over { winner: None });
        assert!(last_reward(&got).xp > 0);
        let mine = me(&got).unwrap();
        assert_eq!((mine.wins, mine.losses, mine.hats.len()), (0, 0, 1));
    }

    rig.send(1, a, WILD, rig.t0).await;
    stall(&rig, 0).await;
    rig.send(1, a, act(), rig.t0).await;
    drain(&mut ra);
    rig.hub()
        .await
        .finish(0, vec![], Outcome::Draw, rig.t0)
        .await;
    let got = drain(&mut ra);
    assert_eq!(views(&got)[0].phase, BattlePhase::Over { winner: None });
    let career = me(&got).unwrap().career.unwrap();
    assert_eq!(
        (career.solo_wins, career.solo_losses, career.solo_battles),
        (0, 0, 1)
    );
    rig.done().await;
}
