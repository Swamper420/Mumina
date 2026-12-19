use super::{ChickenSfx as S, element_sfx, sequence, sounds_for};
use crate::controller::coop::view::CoopView;
use mumina_chicken::{ELEMENTS, move_info};
use mumina_protocol::coop::{
    BattleEvent, BattlePhase, BattleView, Challenge, Chicken, CoopEvent, CoopPlayer, Fighter,
    HATCH_SECS, LEVEL_SECS, MoveId, Obituary, RoamChicken, RoamEmote, RoamPose, RoamSnapshot, Stat,
    Status,
};

/// Move 0 (Peck, Flying) and move 1 (Growl, Normal status move).
const PECK: MoveId = 0;
const GROWL: MoveId = 1;

fn chicken(key: u8, online_secs: u64) -> Chicken {
    Chicken {
        pubkey: [key; 32],
        name: format!("hen{key}"),
        online_secs,
        ..Chicken::default()
    }
}

fn fighter(session_id: u16) -> Fighter {
    Fighter {
        session_id,
        nickname: format!("player{session_id}"),
        chicken: chicken(session_id as u8, HATCH_SECS),
        level: 5,
        hp: 100,
        max_hp: 100,
        status: Status::None,
        stages: [0; 7],
        pp: vec![35, 40],
    }
}

fn battle_view(battle_id: u32, phase: BattlePhase, log: Vec<BattleEvent>) -> BattleView {
    BattleView {
        battle_id,
        you: 0,
        turn: 1,
        fighters: [fighter(1), fighter(2)],
        phase,
        log,
    }
}

const CHOOSE: BattlePhase = BattlePhase::Choose {
    deadline_ms: 45_000,
    chosen: [false; 2],
};

fn in_battle(battle_id: u32) -> CoopView {
    CoopView {
        battle: Some(battle_view(battle_id, CHOOSE, Vec::new())),
        ..CoopView::default()
    }
}

fn battle_sounds(old: &CoopView, view: BattleView) -> Vec<S> {
    sounds_for(old, &CoopEvent::Battle(Box::new(view))).sounds
}

fn damage(side: u8, amount: u16, effectiveness: u8, critical: bool) -> BattleEvent {
    BattleEvent::Damage {
        side,
        amount,
        effectiveness,
        critical,
    }
}

#[test]
fn a_turn_plays_each_moves_type_then_its_most_notable_outcome() {
    assert_eq!(move_info(PECK).element, mumina_chicken::Element::Flying);
    let log = vec![
        BattleEvent::Used { side: 0, mv: PECK },
        damage(1, 10, 4, true),
        BattleEvent::StatChange {
            side: 1,
            stat: Stat::Attack,
            delta: -1,
        },
        BattleEvent::Used { side: 1, mv: GROWL },
        BattleEvent::StatChange {
            side: 0,
            stat: Stat::Attack,
            delta: -1,
        },
    ];
    let sounds = battle_sounds(&in_battle(7), battle_view(7, CHOOSE, log));
    assert_eq!(
        sounds,
        vec![S::TypeFlying, S::CriticalHit, S::TypeNormal, S::StatDown]
    );
}

#[test]
fn damage_sounds_follow_effectiveness_and_size() {
    let cases = [
        (damage(1, 10, 8, false), S::SuperEffective),
        (damage(1, 10, 2, false), S::NotVeryEffective),
        (damage(1, 50, 4, false), S::BigHit),
        (damage(1, 5, 4, false), S::Peck),
        (BattleEvent::Missed { side: 0 }, S::Miss),
        (BattleEvent::Protected { side: 1 }, S::Protect),
        (BattleEvent::Healed { side: 0, amount: 9 }, S::Heal),
    ];
    for (event, want) in cases {
        let log = vec![BattleEvent::Used { side: 0, mv: PECK }, event];
        let sounds = battle_sounds(&in_battle(1), battle_view(1, CHOOSE, log));
        assert_eq!(sounds, vec![S::TypeFlying, want], "{event:?}");
    }
}

#[test]
fn battles_open_with_a_crow_and_end_with_the_result() {
    let fresh = battle_sounds(&CoopView::default(), battle_view(3, CHOOSE, Vec::new()));
    assert_eq!(fresh, vec![S::Crow]);

    let ko = vec![
        BattleEvent::Used { side: 0, mv: PECK },
        damage(1, 100, 4, false),
        BattleEvent::Fainted { side: 1 },
    ];
    let won = battle_view(3, BattlePhase::Over { winner: Some(0) }, ko.clone());
    assert_eq!(
        battle_sounds(&in_battle(3), won.clone()),
        vec![S::TypeFlying, S::BigHit, S::Faint, S::Victory]
    );
    // The result plays once: a repeated `Over` view of the same battle stays quiet.
    let over = CoopView {
        battle: Some(battle_view(
            3,
            BattlePhase::Over { winner: Some(0) },
            Vec::new(),
        )),
        ..CoopView::default()
    };
    assert_eq!(
        battle_sounds(
            &over,
            battle_view(3, BattlePhase::Over { winner: Some(0) }, Vec::new())
        ),
        Vec::<S>::new()
    );
    let lost = battle_view(3, BattlePhase::Over { winner: Some(1) }, Vec::new());
    assert_eq!(battle_sounds(&in_battle(3), lost), vec![S::Defeat]);
}

#[test]
fn long_turns_are_capped() {
    let mut log = Vec::new();
    for _ in 0..6 {
        log.push(BattleEvent::Used { side: 0, mv: PECK });
        log.push(damage(1, 1, 4, false));
    }
    let sounds = battle_sounds(&in_battle(2), battle_view(2, CHOOSE, log));
    assert_eq!(sounds.len(), super::MAX_TURN_SOUNDS);
}

#[test]
fn my_chicken_hatching_and_levelling_up_are_heard() {
    let egg = CoopView {
        me: Some(chicken(1, HATCH_SECS - 1)),
        ..CoopView::default()
    };
    let hatched = CoopEvent::Me(chicken(1, HATCH_SECS));
    assert_eq!(sounds_for(&egg, &hatched).sounds, vec![S::Hatch]);

    let level1 = CoopView {
        me: Some(chicken(1, HATCH_SECS)),
        ..CoopView::default()
    };
    let level2 = CoopEvent::Me(chicken(1, HATCH_SECS + LEVEL_SECS));
    assert_eq!(sounds_for(&level1, &level2).sounds, vec![S::LevelUp]);

    // The first `Me` and plain refreshes are silent.
    assert!(sounds_for(&CoopView::default(), &level2).sounds.is_empty());
    assert!(
        sounds_for(&level1, &CoopEvent::Me(chicken(1, HATCH_SECS + 5)))
            .sounds
            .is_empty()
    );
}

#[test]
fn incoming_challenges_hats_and_obituaries_have_sounds() {
    let view = CoopView {
        players: vec![CoopPlayer {
            session_id: 9,
            nickname: "rival".into(),
            chicken: chicken(9, HATCH_SECS),
            busy: false,
        }],
        ..CoopView::default()
    };
    let incoming = CoopEvent::Challenges(vec![Challenge {
        from: 9,
        to: 1,
        expires_in_ms: 30_000,
    }]);
    assert_eq!(sounds_for(&view, &incoming).sounds, vec![S::Challenge]);
    // My own outgoing challenge is silent.
    let outgoing = CoopEvent::Challenges(vec![Challenge {
        from: 1,
        to: 9,
        expires_in_ms: 30_000,
    }]);
    assert!(sounds_for(&view, &outgoing).sounds.is_empty());

    assert_eq!(
        sounds_for(&view, &CoopEvent::HatFound { hat: 3 }).sounds,
        vec![S::HatFound]
    );
    let obituary = CoopEvent::Obituary(Obituary {
        name: "Nugget".into(),
        level: Some(4),
        wins: 2,
        losses: 1,
        days_away: 15,
    });
    assert_eq!(sounds_for(&view, &obituary).sounds, vec![S::Dirge]);
}

fn roaming(emote: RoamEmote) -> RoamSnapshot {
    RoamSnapshot {
        tick: 1,
        chickens: vec![RoamChicken {
            session_id: 4,
            x: 10,
            y: 10,
            facing_left: false,
            pose: RoamPose::Idle,
            emote,
        }],
        items: Vec::new(),
    }
}

#[test]
fn roaming_emote_changes_are_ambient_chatter() {
    let old = CoopView {
        roam: roaming(RoamEmote::None),
        ..CoopView::default()
    };
    let petted = sounds_for(&old, &CoopEvent::Roam(roaming(RoamEmote::Heart)));
    assert!(petted.ambient);
    assert_eq!(petted.sounds, vec![S::Purr]);
    // No change, no sound.
    let same = CoopView {
        roam: roaming(RoamEmote::Heart),
        ..CoopView::default()
    };
    assert!(
        sounds_for(&same, &CoopEvent::Roam(roaming(RoamEmote::Heart)))
            .sounds
            .is_empty()
    );
}

#[test]
fn every_element_has_its_own_sound() {
    let mut sounds: Vec<S> = ELEMENTS.iter().map(|&e| element_sfx(e)).collect();
    sounds.sort();
    sounds.dedup();
    assert_eq!(sounds.len(), ELEMENTS.len());
}

#[test]
fn sequences_stagger_sounds_and_never_clip() {
    let one = sequence(&[S::Peck]);
    let three = sequence(&[S::Peck, S::Peck, S::Peck]);
    assert!(
        three.len() > one.len() * 2,
        "sounds should not all start together"
    );
    assert!(three.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    assert!(sequence(&[]).is_empty());
}
