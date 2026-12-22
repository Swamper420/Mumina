use super::clucks::Clucks;
use super::view::{CoopView, NO_COOP};
use mumina_chicken::describe::describe;
use mumina_protocol::coop::{
    BattleEvent, BattlePhase, BattleView, Challenge, Chicken, CoopEvent, CoopPlayer, Fighter,
    Opponent, Status,
};

fn chicken(key: u8, name: &str, has_cluck: bool) -> Chicken {
    Chicken {
        pubkey: [key; 32],
        name: name.into(),
        has_cluck,
        ..Chicken::default()
    }
}

fn fighter(session_id: u16, chicken: Chicken) -> Fighter {
    Fighter {
        session_id,
        nickname: format!("player{session_id}"),
        chicken,
        level: 5,
        hp: 20,
        max_hp: 20,
        status: Status::None,
        stages: [0; 7],
        pp: vec![35, 40],
    }
}

fn battle(battle_id: u32, phase: BattlePhase, log: Vec<BattleEvent>) -> CoopEvent {
    CoopEvent::Battle(Box::new(BattleView {
        battle_id,
        you: 0,
        turn: 1,
        fighters: [
            fighter(1, chicken(1, "Nugget", false)),
            fighter(2, chicken(2, "Pip", false)),
        ],
        phase,
        log,
        opponent: Opponent::Player,
        reward: None,
    }))
}

const CHOOSE: BattlePhase = BattlePhase::Choose {
    deadline_ms: 45_000,
    chosen: [false; 2],
};

fn lines(log: &[BattleEvent]) -> Vec<String> {
    log.iter().map(|e| describe(e, ["Nugget", "Pip"])).collect()
}

#[test]
fn events_fold_into_the_view_and_bump_the_revision() {
    let mut view = CoopView::default();
    view.apply(CoopEvent::Me(chicken(1, "Nugget", false)));
    view.apply(CoopEvent::Players(vec![CoopPlayer {
        session_id: 2,
        nickname: "Bo".into(),
        chicken: chicken(2, "Pip", true),
        busy: false,
    }]));
    let challenge = Challenge {
        from: 2,
        to: 1,
        expires_in_ms: 60_000,
    };
    view.apply(CoopEvent::Challenges(vec![challenge]));
    view.apply(CoopEvent::HatFound { hat: 6 });
    view.apply(CoopEvent::HatFound { hat: 1 });
    view.apply(CoopEvent::Cluck {
        pubkey: [2; 32],
        data: vec![],
    });
    view.apply(CoopEvent::Error("Not now".into()));
    assert_eq!(view.me.as_ref().unwrap().name, "Nugget");
    assert_eq!(view.players[0].nickname, "Bo");
    assert_eq!(view.challenges, vec![challenge]);
    assert_eq!(view.found_hats, vec![6, 1]);
    assert_eq!(view.error.as_deref(), Some("Not now"));
    assert_eq!(view.revision, 7);
    assert_eq!(view.has_cluck(&[1; 32]), Some(false));
    assert_eq!(view.has_cluck(&[2; 32]), Some(true));
    assert_eq!(view.has_cluck(&[3; 32]), None);
    assert!(!view.closed);
}

#[test]
fn battle_log_appends_per_turn_and_resets_for_a_new_battle() {
    let turn1 = vec![
        BattleEvent::Used { side: 0, mv: 0 },
        BattleEvent::Damage {
            side: 1,
            amount: 7,
            effectiveness: 8,
            critical: true,
        },
    ];
    let turn2 = vec![BattleEvent::Used { side: 1, mv: 1 }];
    let mut view = CoopView::default();
    view.apply(battle(7, CHOOSE, vec![]));
    assert!(view.battle_log.is_empty());
    view.apply(battle(7, CHOOSE, turn1.clone()));
    view.apply(battle(7, CHOOSE, turn2.clone()));
    let mut expected = lines(&turn1);
    expected.extend(lines(&turn2));
    assert!(expected.iter().all(|line| !line.is_empty()));
    assert_eq!(view.battle_log, expected);
    assert!(
        view.battle_log[0].contains("Nugget"),
        "{:?}",
        view.battle_log
    );

    // A running battle cannot be dismissed; a new battle id starts a fresh log.
    let mut copy = view.clone();
    assert!(!copy.dismiss_battle());
    view.apply(battle(8, CHOOSE, turn2.clone()));
    assert_eq!(view.battle_log, lines(&turn2));

    // A battle closed before it was over just disappears.
    view.apply(CoopEvent::BattleClosed { battle_id: 99 });
    assert!(view.battle.is_some());
    view.apply(CoopEvent::BattleClosed { battle_id: 8 });
    assert!(view.battle.is_none() && view.battle_log.is_empty());
    copy.apply(CoopEvent::BattleClosed { battle_id: 7 });
    assert!(copy.battle.is_none());
}

#[test]
fn finished_battles_stay_up_until_dismissed() {
    let end = vec![BattleEvent::Fainted { side: 1 }];
    let mut view = CoopView::default();
    view.apply(battle(3, CHOOSE, vec![]));
    view.apply(battle(
        3,
        BattlePhase::Claim {
            winner: 0,
            deadline_ms: 60_000,
        },
        end.clone(),
    ));
    let claimed = vec![BattleEvent::HatClaimed { side: 0, hat: 6 }];
    view.apply(battle(
        3,
        BattlePhase::Over { winner: Some(0) },
        claimed.clone(),
    ));
    view.apply(CoopEvent::BattleClosed { battle_id: 3 });
    let mut expected = lines(&end);
    expected.extend(lines(&claimed));
    assert_eq!(view.battle_log, expected);
    assert!(matches!(
        view.battle.as_ref().unwrap().phase,
        BattlePhase::Over { winner: Some(0) }
    ));
    let revision = view.revision;
    assert!(view.dismiss_battle());
    assert!(view.battle.is_none() && view.battle_log.is_empty());
    assert_eq!(view.revision, revision + 1);
    assert!(!view.dismiss_battle());
    // The next battle (even one reusing nothing) starts clean.
    view.apply(battle(3, CHOOSE, vec![]));
    assert!(view.battle_log.is_empty());
}

#[test]
fn closing_explains_a_server_without_chickens() {
    let mut old = CoopView::default();
    old.close(false);
    assert!(old.closed);
    assert_eq!(old.error.as_deref(), Some(NO_COOP));

    let mut bot = CoopView::default();
    bot.apply(CoopEvent::Error("Bots don't keep chickens".into()));
    bot.close(true);
    assert!(bot.closed);
    assert_eq!(bot.error.as_deref(), Some("Bots don't keep chickens"));
}

#[test]
fn cluck_cache_asks_once_and_follows_has_cluck() {
    let key = [2; 32];
    let mut clucks = Clucks::default();
    // Known to have none: never asks.
    assert_eq!(clucks.lookup(&key, Some(false)), (None, false));
    // Unknown or flagged: ask once.
    assert_eq!(clucks.lookup(&key, Some(true)), (None, true));
    clucks.requested(key);
    assert_eq!(clucks.lookup(&key, Some(true)), (None, false));
    // An empty reply is cached too, so the UI polling `cluck()` does not loop.
    clucks.store(key, &[]);
    assert_eq!(clucks.lookup(&key, Some(true)), (None, false));
    assert_eq!(clucks.lookup(&key, None), (None, false));
    // has_cluck now disagrees with the cache: drop it and ask again.
    clucks.reconcile(&chicken(2, "Pip", true));
    assert_eq!(clucks.lookup(&key, Some(true)), (None, true));
    clucks.store(key, &[0, 1, 9]);
    let (data, ask) = clucks.lookup(&key, Some(true));
    assert_eq!((data.as_deref(), ask), (Some(&[0, 1, 9][..]), false));
    // A matching flag keeps it; removing the cluck invalidates it.
    clucks.reconcile(&chicken(2, "Pip", true));
    assert!(clucks.lookup(&key, Some(true)).0.is_some());
    clucks.reconcile(&chicken(2, "Pip", false));
    assert_eq!(clucks.lookup(&key, None), (None, true));
}

#[test]
fn obituaries_stay_up_until_dismissed() {
    let obituary = mumina_protocol::coop::Obituary {
        name: "Nugget".into(),
        level: Some(4),
        wins: 3,
        losses: 1,
        days_away: 15,
    };
    let mut view = CoopView::default();
    assert!(!view.dismiss_obituary());
    view.apply(CoopEvent::Me(chicken(1, "Chick", false)));
    view.apply(CoopEvent::Obituary(obituary.clone()));
    assert_eq!(view.obituary, Some(obituary));
    let revision = view.revision;
    assert!(view.dismiss_obituary());
    assert_eq!(
        (view.obituary.as_ref(), view.revision),
        (None, revision + 1)
    );
    assert!(!view.dismiss_obituary());
    assert_eq!(view.revision, revision + 1);
    assert_eq!(view.me.as_ref().unwrap().name, "Chick");
}
