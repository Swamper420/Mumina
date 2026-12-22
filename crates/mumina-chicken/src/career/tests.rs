use super::*;
use mumina_protocol::coop::{EGG_SECS, level_for_xp};

const TODAY: u32 = 20_000;

fn chicken(level: u8) -> Chicken {
    Chicken {
        online_secs: EGG_SECS,
        career: Some(Career {
            xp: xp_at_level(level),
            bonus_day: TODAY,
            ..Career::default()
        }),
        ..Chicken::default()
    }
}

fn result(verdict: Verdict, opponent: Opponent, foe_level: u8) -> BattleResult {
    BattleResult {
        verdict,
        opponent,
        foe_level,
        forfeit: false,
        turns: 6,
        today: TODAY,
    }
}

fn apply(c: &mut Chicken, r: &BattleResult) -> BattleReward {
    let before = c.career.unwrap().xp;
    let reward = settle(c, r, &mut Rng::new(1));
    assert_eq!(reward.xp_before, before);
    assert_eq!(c.career.unwrap().xp, before + reward.xp);
    assert!(reward.daily_xp + reward.streak_xp <= reward.xp);
    reward
}

#[test]
fn old_chickens_keep_their_level_and_progress() {
    for level in 1..=MAX_LEVEL {
        for into in [0, 1, LEVEL_SECS / 2, LEVEL_SECS - 1] {
            let mut c = Chicken {
                online_secs: HATCH_SECS + u64::from(level - 1) * LEVEL_SECS + into,
                wins: 4,
                ..Chicken::default()
            };
            assert_eq!(c.level(), Some(level));
            assert!(ensure_career(&mut c));
            assert_eq!(c.level(), Some(level));
            let career = c.career.unwrap();
            if level < MAX_LEVEL && into == LEVEL_SECS / 2 {
                assert_eq!(career.xp - xp_at_level(level), xp_to_next(level) / 2);
            }
            assert_eq!((career.badges, career.streak, c.wins), (0, 0, 4));
            assert!(!ensure_career(&mut c), "only once");
            assert_eq!(c.career, Some(career));
        }
    }
    let mut ancient = Chicken {
        online_secs: u64::MAX,
        ..Chicken::default()
    };
    ensure_career(&mut ancient);
    assert_eq!(ancient.level(), Some(MAX_LEVEL));
    // Eggs start at zero; one that waited long enough under the new rules hatches at once.
    for (online_secs, level) in [(0, None), (EGG_SECS, Some(1)), (HATCH_SECS - 1, Some(1))] {
        let mut egg = Chicken {
            online_secs,
            ..Chicken::default()
        };
        ensure_career(&mut egg);
        assert_eq!((egg.level(), egg.career.unwrap().xp), (level, 0));
    }
}

#[test]
fn online_time_trickles_xp_after_hatching() {
    let mut c = chicken(1);
    c.online_secs = 0;
    credit_online(&mut c, EGG_SECS);
    assert_eq!((c.level(), c.career.unwrap().xp), (Some(1), 0));
    // Small credits add up to exactly the same as one large one.
    for _ in 0..3600 / 7 + 1 {
        credit_online(&mut c, 7);
    }
    assert_eq!(c.career.unwrap().xp, 20);
    credit_online(&mut c, u64::MAX);
    assert_eq!(c.online_secs, u64::MAX);
    assert_eq!(c.career.unwrap().xp, xp_at_level(MAX_LEVEL));
    let mut old = Chicken::default();
    credit_online(&mut old, 100);
    assert_eq!((old.online_secs, old.career), (100, None));
}

#[test]
fn stronger_foes_pay_more_and_weaker_ones_less() {
    let wild = |me, foe| xp_preview(me, foe, Opponent::Wild, false);
    for me in 1..=MAX_LEVEL {
        for foe in 1..MAX_LEVEL {
            assert!(wild(me, foe) <= wild(me, foe + 1), "{me} vs {foe}");
        }
        let need = xp_to_next(me);
        let (even, weak) = (wild(me, me), wild(me, 1));
        assert!((2 * need / 7..=need / 2).contains(&even), "{me}: {even}");
        assert!(me < 20 || weak < need / 40, "{me}: farming pays {weak}");
        assert!(wild(me, MAX_LEVEL) <= need * 3, "{me}: no giant leaps");
    }
    let league = Opponent::League { trainer: 0 };
    assert!(xp_preview(4, 4, league, true) > 2 * xp_preview(4, 4, league, false));
    assert!(xp_preview(9, 9, Opponent::Player, false) > wild(9, 9));
    assert_eq!(xp_preview(0, 0, Opponent::Wild, false), 16);
    assert!(xp_preview(255, 1, Opponent::Wild, false) >= 1);
}

#[test]
fn first_win_of_the_day_and_streaks() {
    let mut c = chicken(10);
    let mut won = result(Verdict::Won, Opponent::Wild, 10);
    won.today += 1;
    let full = xp_preview(10, 10, Opponent::Wild, false);
    let mut lost = result(Verdict::Lost, Opponent::Wild, 10);
    lost.today = won.today;
    let r = apply(&mut c, &lost);
    assert_eq!((r.xp, r.daily_xp, r.streak), (full / 4, 0, 0));
    let r = apply(&mut c, &won);
    assert_eq!(
        (r.xp, r.daily_xp, r.streak),
        (2 * full, full, 1),
        "a loss leaves the bonus"
    );
    c.career.as_mut().unwrap().xp = xp_at_level(10);
    let r = apply(&mut c, &won);
    assert_eq!((r.daily_xp, r.streak_xp), (0, full * STREAK_PERCENT / 100));
    let mut drew = result(Verdict::Drew, Opponent::Wild, 10);
    drew.today = won.today + 1;
    c.career.as_mut().unwrap().xp = xp_at_level(10);
    let r = apply(&mut c, &drew);
    assert_eq!((r.xp, r.daily_xp, r.streak_xp), (full / 2, 0, 0));
    assert_eq!(r.streak, 2, "a draw keeps the streak");
    for _ in 0..10 {
        c.career.as_mut().unwrap().xp = xp_at_level(10);
        let r = apply(&mut c, &won);
        assert!(r.streak_xp <= full * STREAK_CAP_PERCENT / 100);
    }
    assert_eq!(c.career.unwrap().streak, 12);
    let r = apply(&mut c, &lost);
    let career = c.career.unwrap();
    assert_eq!((r.streak, career.streak, career.best_streak), (0, 0, 12));
    assert_eq!((career.solo_wins, career.solo_losses), (12, 2));
    assert_eq!((career.solo_battles, c.wins, c.losses), (15, 0, 0));
}

#[test]
fn forfeits_cannot_be_traded() {
    let quit = |verdict, turns| BattleResult {
        forfeit: true,
        turns,
        today: TODAY + 1,
        ..result(verdict, Opponent::Player, 10)
    };
    let mut c = chicken(10);
    // An instant forfeit pays nothing: no XP, streak or daily bonus, only the record.
    let r = apply(&mut c, &quit(Verdict::Won, 0));
    assert_eq!((r.xp, r.streak, c.wins), (0, 0, 1));
    let r = apply(&mut c, &quit(Verdict::Won, MIN_FORFEIT_TURNS));
    let full = xp_preview(10, 10, Opponent::Player, false);
    assert_eq!((r.xp, r.daily_xp, r.streak), (full / 2, 0, 1));
    assert_eq!(
        c.career.unwrap().bonus_day,
        TODAY,
        "the bonus waits for a real win"
    );
    let r = apply(&mut c, &quit(Verdict::Lost, 30));
    assert_eq!((r.xp, r.streak, c.losses), (0, 0, 1));
    assert!(r.hat.is_none());
    // Losing on purpose to a giant pays no more than losing to an equal.
    let lost = |foe| result(Verdict::Lost, Opponent::Player, foe);
    let even = apply(&mut chicken(1), &lost(1)).xp;
    assert_eq!(apply(&mut chicken(1), &lost(100)).xp, even);
    let r = apply(
        &mut chicken(1),
        &result(Verdict::Won, Opponent::Player, 100),
    );
    assert!(level_for_xp(r.xp) <= 3, "boosting by a friend: {}", r.xp);
}

#[test]
fn badges_pay_once_and_bring_a_hat() {
    let mut c = chicken(4);
    let won = result(Verdict::Won, Opponent::League { trainer: 0 }, 4);
    let r = apply(
        &mut c,
        &result(Verdict::Lost, Opponent::League { trainer: 0 }, 4),
    );
    assert_eq!((r.badge, r.hat), (None, None));
    let r = apply(&mut c, &won);
    assert_eq!((r.badge, c.career.unwrap().badges), (Some(0), 1));
    assert_eq!(c.hats, vec![r.hat.unwrap()]);
    let first = r.xp;
    let r = apply(&mut c, &won);
    assert_eq!((r.badge, r.hat), (None, None));
    assert!(r.xp * 2 < first);
    // Unknown trainers never set a bit, and a full hat rack still gets the badge.
    let r = apply(
        &mut c,
        &result(Verdict::Won, Opponent::League { trainer: 200 }, 4),
    );
    assert_eq!((r.badge, c.career.unwrap().badges), (None, 1));
    c.hats = vec![0; MAX_HATS];
    let r = apply(
        &mut c,
        &result(Verdict::Won, Opponent::League { trainer: 1 }, 9),
    );
    assert_eq!((r.badge, r.hat, c.hats.len()), (Some(1), None, MAX_HATS));
}

#[test]
fn wild_wins_drop_hats_at_the_set_rate() {
    let mut rng = Rng::new(9);
    let won = result(Verdict::Won, Opponent::Wild, 5);
    let drops = (0..5000).filter(|_| settle(&mut chicken(5), &won, &mut rng).hat.is_some());
    let percent = drops.count() as f64 / 50.0;
    assert!((percent - WILD_HAT_PERCENT as f64).abs() < 2.0, "{percent}");
    for r in [
        result(Verdict::Lost, Opponent::Wild, 5),
        result(Verdict::Drew, Opponent::Wild, 5),
        result(Verdict::Won, Opponent::Player, 5),
    ] {
        assert!((0..500).all(|_| settle(&mut chicken(5), &r, &mut rng).hat.is_none()));
    }
}

#[test]
fn nothing_overflows_at_the_top() {
    let mut c = chicken(MAX_LEVEL);
    let career = c.career.as_mut().unwrap();
    (career.streak, career.best_streak) = (u16::MAX, u16::MAX);
    (career.solo_wins, career.solo_battles) = (u32::MAX, u32::MAX);
    career.bonus_day = 0;
    let r = apply(
        &mut c,
        &result(Verdict::Won, Opponent::League { trainer: 11 }, 255),
    );
    assert_eq!((r.xp, r.daily_xp, r.streak_xp), (0, 0, 0), "full");
    assert_eq!((r.badge, r.streak), (Some(11), u16::MAX));
    assert_eq!(
        (c.level(), c.career.unwrap().solo_wins),
        (Some(100), u32::MAX)
    );
    let mut c = chicken(MAX_LEVEL);
    c.career.as_mut().unwrap().xp -= 5;
    let r = apply(&mut c, &result(Verdict::Won, Opponent::Wild, MAX_LEVEL));
    assert_eq!((r.xp, c.level()), (5, Some(MAX_LEVEL)));
}
