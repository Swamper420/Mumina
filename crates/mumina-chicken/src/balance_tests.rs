//! Plays many solo battles with a sensible player and checks that difficulty and pace stay
//! where they were tuned. `cargo test --release -p mumina-chicken balance_table -- --ignored
//! --nocapture` prints the full table.

use crate::ai::{Skill, pick};
use crate::battle::{Battle, Combatant, Outcome};
use crate::career::{BattleResult, Verdict, settle};
use crate::foes::{COLORS, Foe, TRAINERS, league_foe, wild_foes, worth};
use crate::learn::{hatch, learn, offer};
use crate::moves::{Category, Effect, MOVES};
use crate::rng::Rng;
use crate::types::{ELEMENTS, Element, effectiveness, element_of};
use mumina_protocol::coop::{
    Career, Chicken, EGG_SECS, MAX_LEVEL, MAX_MOVES, MoveId, Opponent, xp_at_level, xp_to_next,
};

/// How a sensible owner values a move set: the best hit on every type, and one trick.
fn set_worth(moves: &[MoveId], own: Element) -> u32 {
    let info = |id: &MoveId| &MOVES[usize::from(*id)];
    let hit = |id, foe| {
        let mv = info(id);
        worth(mv, own) / 400 * u32::from(effectiveness(mv.element, foe))
    };
    let best = |foe| moves.iter().map(|id| hit(id, foe)).max().unwrap_or(0);
    let cover: u32 = ELEMENTS.into_iter().map(best).sum();
    let trick = |id| match (info(id).category, info(id).effect) {
        (_, Effect::Heal) => 25,
        (Category::Status, Effect::User(_) | Effect::Ailment(..)) => 20,
        (Category::Status, Effect::Foe(..)) => 10,
        _ => 0,
    };
    cover + cover / 100 * moves.iter().map(trick).max().unwrap_or(0)
}

/// A random chicken raised to `level`, always taking the move that helps its set most.
fn raise(level: u8, rng: &mut Rng) -> Chicken {
    let mut c = Chicken {
        pubkey: std::array::from_fn(|_| rng.below(256) as u8),
        online_secs: EGG_SECS,
        color: COLORS[rng.below(COLORS.len() as u64) as usize],
        career: Some(Career {
            xp: xp_at_level(level),
            solo_battles: rng.below(1 << 30) as u32,
            ..Career::default()
        }),
        ..Chicken::default()
    };
    hatch(&mut c);
    let own = element_of(c.color);
    while let Some(o) = offer(&c) {
        let full = c.moves.len() == MAX_MOVES;
        let mut best = (set_worth(&c.moves, own), None, None);
        for (i, &mv) in o.moves.iter().enumerate() {
            for slot in 0..if full { MAX_MOVES } else { 1 } {
                let mut set = c.moves.clone();
                if full {
                    set[slot] = mv;
                } else {
                    set.push(mv);
                }
                let worth = set_worth(&set, own);
                if worth > best.0 || (!full && best.1.is_none()) {
                    best = (worth, Some(i as u8), full.then_some(slot as u8));
                }
            }
        }
        learn(&mut c, o.level, best.1, best.2).unwrap();
    }
    c
}

/// `me` as `skill` against `foe`: the verdict and the turns it took.
fn fight(me: &Chicken, skill: Skill, foe: &Foe, rng: &mut Rng) -> (Verdict, u16) {
    let side = |c: &Chicken| Combatant::from_chicken(c).unwrap();
    let mut b = Battle::new(rng.next_u64(), side(me), side(&foe.chicken));
    while b.outcome().is_none() {
        for (s, skill) in [(0, skill), (1, foe.skill)] {
            if b.outcome().is_none() && !b.chosen()[usize::from(s)] {
                let action = pick(&b, s, skill, rng);
                b.choose(s, action).expect("picks are valid");
            }
        }
    }
    let verdict = match b.outcome() {
        Some(Outcome::Winner(0)) => Verdict::Won,
        Some(Outcome::Winner(_)) => Verdict::Lost,
        _ => Verdict::Drew,
    };
    (verdict, b.turn())
}

/// What `n` fresh players of one level get out of one kind of fight.
struct Stats {
    win_percent: f64,
    turns: f64,
    /// Battles and wins per level at the average XP earned, bonuses excluded.
    battles_per_level: f64,
    wins_per_level: f64,
}

fn measure(
    level: u8,
    skill: Skill,
    opponent: Opponent,
    n: u32,
    foe_of: impl Fn(&Chicken) -> Foe,
) -> Stats {
    let mut rng = Rng::new(0xBA1A_4CE0 ^ u64::from(level));
    let (mut wins, mut turns, mut xp) = (0u32, 0u32, 0u32);
    for _ in 0..n {
        let mut me = raise(level, &mut rng);
        let foe = foe_of(&me);
        let (verdict, t) = fight(&me, skill, &foe, &mut rng);
        turns += u32::from(t);
        wins += u32::from(verdict == Verdict::Won);
        let career = me.career.as_mut().unwrap();
        career.xp = xp_at_level(level.min(MAX_LEVEL - 1));
        (career.badges, career.bonus_day) = (u32::MAX, 1);
        let result = BattleResult {
            verdict,
            opponent,
            foe_level: foe.level,
            forfeit: false,
            turns: t,
            today: 1,
        };
        xp += settle(&mut me, &result, &mut rng).xp;
    }
    let n = f64::from(n);
    let battles = f64::from(xp_to_next(level.min(MAX_LEVEL - 1))) * n / f64::from(xp);
    Stats {
        win_percent: f64::from(wins) * 100.0 / n,
        turns: f64::from(turns) / n,
        battles_per_level: battles,
        wins_per_level: battles * f64::from(wins) / n,
    }
}

fn wild(level: u8, skill: Skill, slot: usize, n: u32) -> Stats {
    measure(level, skill, Opponent::Wild, n, |me| {
        wild_foes(me).swap_remove(slot)
    })
}

fn league(id: u8, level: u8, skill: Skill, n: u32) -> Stats {
    let opponent = Opponent::League { trainer: id };
    measure(level, skill, opponent, n, |_| league_foe(id).unwrap())
}

/// How often `a` beats `b` when both play copies of the same chicken.
fn duel(level: u8, a: Skill, b: Skill, n: u32) -> f64 {
    measure(level, a, Opponent::Player, n, |me| Foe {
        owner: "Mirror",
        chicken: me.clone(),
        level,
        skill: b,
    })
    .win_percent
}

#[test]
#[ignore = "prints the balance table; run it in release"]
fn balance_table() {
    let n = 3000;
    let row = |s: &Stats| {
        format!(
            "{:5.1}% {:4.1}t {:4.1}b {:4.1}w",
            s.win_percent, s.turns, s.battles_per_level, s.wins_per_level
        )
    };
    for level in [5, 20, 50, 100] {
        let duel = |a, b| duel(level, a, b, n);
        println!(
            "L{level} mirror: Sharp beats Steady {:.1}%, Steady beats Novice {:.1}%",
            duel(Skill::Sharp, Skill::Steady),
            duel(Skill::Steady, Skill::Novice)
        );
    }
    for skill in [Skill::Sharp, Skill::Steady] {
        println!("{skill:?} player: win rate, turns, battles and wins per level");
        for level in [1, 2, 3, 5, 7, 10, 15, 25, 35, 50, 75, 90, 100] {
            let cells: Vec<_> = (0..3).map(|s| row(&wild(level, skill, s, n))).collect();
            println!("  L{level:<3} {}", cells.join(" | "));
        }
        for (id, t) in (0u8..).zip(TRAINERS) {
            let even = league(id, t.level, skill, n);
            let later = (t.level + 1 + t.level / 10).min(MAX_LEVEL);
            let up = league(id, later, skill, n).win_percent;
            println!(
                "  {:22} L{:<3} {} | at L{later} {up:5.1}%",
                t.name,
                t.level,
                row(&even)
            );
        }
    }
}

/// A sensible player: the average of careful and quick play.
fn typical(play: impl Fn(Skill) -> Stats) -> Stats {
    let (a, b) = (play(Skill::Sharp), play(Skill::Steady));
    Stats {
        win_percent: (a.win_percent + b.win_percent) / 2.0,
        turns: (a.turns + b.turns) / 2.0,
        battles_per_level: (a.battles_per_level + b.battles_per_level) / 2.0,
        wins_per_level: (a.wins_per_level + b.wins_per_level) / 2.0,
    }
}

fn check_tier(slot: usize, wins: std::ops::RangeInclusive<f64>, pace: f64) {
    for level in [1, 5, 10, 25, 50, 100] {
        let s = typical(|skill| wild(level, skill, slot, 80));
        let what = format!("slot {slot} at level {level}");
        assert!(
            wins.contains(&s.win_percent),
            "{what}: {}% won",
            s.win_percent
        );
        assert!((3.0..13.0).contains(&s.turns), "{what}: {} turns", s.turns);
        let n = s.battles_per_level;
        assert!((2.0..pace).contains(&n), "{what}: {n} battles per level");
    }
}

#[test]
fn easy_foes_are_mostly_beaten() {
    check_tier(0, 78.0..=99.5, 4.5);
}

#[test]
fn even_foes_are_a_fair_fight() {
    check_tier(1, 46.0..=74.0, 5.5);
}

#[test]
fn hard_foes_are_beatable_but_hard() {
    check_tier(2, 25.0..=62.0, 6.5);
}

#[test]
fn trainers_are_a_fair_fight_at_their_level() {
    for (id, t) in (0u8..).zip(TRAINERS) {
        let s = typical(|skill| league(id, t.level, skill, 80));
        let won = s.win_percent;
        assert!((35.0..=66.0).contains(&won), "{}: {won}%", t.name);
        assert!((3.0..13.0).contains(&s.turns), "{}: {}", t.name, s.turns);
    }
}

#[test]
fn skill_shows() {
    for level in [5, 50] {
        assert!(duel(level, Skill::Sharp, Skill::Steady, 300) > 52.0);
        assert!(duel(level, Skill::Steady, Skill::Novice, 300) > 60.0);
    }
}
