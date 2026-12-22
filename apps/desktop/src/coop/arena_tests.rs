use super::*;
use mumina_client_core::chicken::{EGG_SECS, MOVES, xp_at_level};

const FIRE: u32 = 0xD8352A;
const WATER: u32 = 0x3A6FD8;
const GRASS: u32 = 0x4FA83D;
const NORMAL: u32 = 0xF4F1EA;

fn hatched(level: u8, color: u32) -> Chicken {
    Chicken {
        pubkey: [7; 32],
        name: "Nugget".into(),
        online_secs: EGG_SECS,
        color,
        moves: vec![0, 1],
        learned_level: level,
        career: Some(Career {
            xp: xp_at_level(level),
            ..Career::default()
        }),
        ..Chicken::default()
    }
}

/// The first damaging move of a type.
fn attack(element: Element) -> MoveId {
    MOVES
        .iter()
        .position(|m| m.element == element && m.category != Category::Status && m.power > 0)
        .unwrap() as MoveId
}

fn player(session_id: u16, nickname: &str, chicken: Chicken) -> CoopPlayer {
    CoopPlayer {
        session_id,
        nickname: nickname.into(),
        chicken,
        busy: false,
    }
}

#[test]
fn wild_cards_are_easy_even_hard() {
    let mut art = Art::default();
    let me = hatched(20, FIRE);
    let rows = wild_rows(&mut art, &me);
    let tiers: Vec<_> = rows.iter().map(|r| (r.slot, r.tier.as_str())).collect();
    assert_eq!(tiers, [(0, "Easy"), (1, "Even"), (2, "Hard")]);
    for (row, foe) in rows.iter().zip(wild_foes(&me)) {
        assert_eq!(row.level, format!("Lv {}", foe.level).as_str());
        let xp = xp_preview(20, foe.level, Opponent::Wild, false);
        assert_eq!(row.xp, format!("+{xp} XP").as_str());
        assert!(!row.matchup.is_empty());
    }
    let egg = Chicken {
        online_secs: 0,
        ..me
    };
    assert!(wild_rows(&mut art, &egg).is_empty());
}

#[test]
fn the_ladder_has_one_next_trainer() {
    let mut art = Art::default();
    let mut me = hatched(5, FIRE);
    let rows = league_rows(&mut art, &me);
    assert_eq!(rows.len(), TRAINERS.len());
    assert!(rows[0].next && rows[0].unlocked && !rows[0].beaten);
    assert_eq!(rows.iter().filter(|r| r.next).count(), 1);
    assert!(rows[1..].iter().all(|r| !r.unlocked));
    let first = rows[0].xp.clone();

    me.career.as_mut().unwrap().badges = 1;
    let rows = league_rows(&mut art, &me);
    assert!(rows[0].beaten && !rows[0].next);
    assert_ne!(rows[0].xp, first, "a rematch pays less than the badge");
    assert!(rows.get(1).is_none_or(|r| r.next));

    me.career.as_mut().unwrap().badges = u32::MAX;
    let rows = league_rows(&mut art, &me);
    assert!(rows.iter().all(|r| r.beaten && !r.next));
}

#[test]
fn matchups_follow_known_moves_and_types() {
    let foe = |color| hatched(5, color);
    // A Fire chicken that knows no Fire move has none to hit hard with.
    let mut me = hatched(5, FIRE);
    assert_ne!(matchup(&me, &foe(GRASS)).0, "Your Fire moves hit hard");
    me.moves = vec![1, attack(Element::Fire)];
    assert_eq!(
        matchup(&me, &foe(GRASS)),
        ("Your Fire moves hit hard".into(), 1)
    );
    assert_eq!(
        matchup(&me, &foe(WATER)),
        ("Weak to its Water moves".into(), -1)
    );
    me.moves = vec![attack(Element::Normal)];
    assert_eq!(matchup(&me, &foe(NORMAL)), ("Even matchup".into(), 0));
}

#[test]
fn fight_hints_give_the_reason() {
    let mut me = hatched(5, FIRE);
    assert_eq!(fight_hint(&me, EGG_SECS, false), "");
    assert_eq!(fight_hint(&me, EGG_SECS, true), "You are in a battle");
    me.online_secs = 60;
    assert_eq!(fight_hint(&me, 120, false), "Your egg hatches in 8 min");
    assert_eq!(
        fight_hint(&me, EGG_SECS + 5, false),
        "Your egg is about to hatch"
    );
    me.career = None;
    assert!(fight_hint(&me, 120, false).contains("needs an update"));
}

#[test]
fn fights_are_only_sent_to_servers_that_know_them() {
    let mut me = hatched(5, FIRE);
    let wild = Encounter::Wild { slot: 2 };
    let first = Encounter::League { trainer: 0 };
    let send = |me: &Chicken, e| fight_request(Some(me), None, e);
    assert_eq!(send(&me, wild), Some(CoopRequest::Fight(wild)));
    assert_eq!(send(&me, first), Some(CoopRequest::Fight(first)));
    assert_eq!(send(&me, Encounter::Wild { slot: 3 }), None);
    assert_eq!(send(&me, Encounter::League { trainer: 1 }), None);
    assert_eq!(fight_request(None, None, wild), None);
    me.career = None;
    me.online_secs = u64::MAX / 2;
    assert!(me.level().is_some());
    assert_eq!(send(&me, wild), None);
}

#[test]
fn the_daily_bonus_is_per_utc_day() {
    let career = Career {
        bonus_day: 20_000,
        ..Career::default()
    };
    assert!(!daily_ready(&career, 20_000));
    assert!(daily_ready(&career, 20_001));
    assert!(today() > 20_000);
}

#[test]
fn players_are_sorted_and_show_badges_and_pay() {
    let mut strong = hatched(30, WATER);
    strong.career.as_mut().unwrap().badges = 0b101;
    let egg = Chicken {
        career: Some(Career::default()),
        ..Chicken::default()
    };
    let players = [
        player(2, "egbert", egg),
        player(3, "zoe", hatched(12, GRASS)),
        player(4, "Alice", hatched(12, FIRE)),
        player(5, "Bob", strong),
    ];
    let order: Vec<_> = by_level(&players).iter().map(|p| p.session_id).collect();
    assert_eq!(order, [5, 4, 3, 2]);

    let mut art = Art::default();
    let me = hatched(20, FIRE);
    let challenge = |from, to| Challenge {
        from,
        to,
        expires_in_ms: 1000,
    };
    let open = [challenge(1, 4), challenge(5, 1), challenge(3, 5)];
    let mut row = |p, me| player_row(&mut art, p, Some(me), &open, Some(1));
    let bob = row(&players[3], &me);
    assert_eq!(bob.badges, 2);
    let xp = xp_preview(20, 30, Opponent::Player, false);
    assert_eq!(bob.xp, format!("+{xp} XP").as_str());
    assert!(bob.challenging_me && !bob.challenged);
    let alice = row(&players[2], &me);
    assert!(alice.challenged && !alice.challenging_me);
    let zoe = row(&players[1], &me);
    assert!(!zoe.challenged && !zoe.challenging_me);
    assert_eq!(row(&players[0], &me).xp, "");
    let old = Chicken {
        career: None,
        ..me.clone()
    };
    assert_eq!(row(&players[3], &old).xp, "", "no XP on older servers");
}
