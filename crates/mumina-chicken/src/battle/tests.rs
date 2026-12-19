use super::*;
use crate::stats::{Nature, stats_at};
use BattleAction::Move as Mv;
use BattleEvent as E;
use Element::*;

pub(super) fn id(name: &str) -> MoveId {
    MOVES.iter().position(|m| m.name == name).expect(name) as MoveId
}

pub(super) fn fighter(element: Element, level: u8, moves: &[&str]) -> Combatant {
    Combatant {
        name: format!("{element:?}"),
        level,
        element,
        stats: stats_at(level, [31; 6], &Nature::from_index(0)),
        moves: moves.iter().map(|m| id(m)).collect(),
    }
}

/// Both sides pick a slot; returns the turn's events.
pub(super) fn play(b: &mut Battle, a: u8, c: u8) -> Vec<BattleEvent> {
    assert_eq!(b.choose(0, Mv(a)), Ok(None));
    b.choose(1, Mv(c)).unwrap().unwrap()
}

fn used(events: &[BattleEvent]) -> Vec<u8> {
    let sides = events.iter().filter_map(|e| match e {
        E::Used { side, .. } => Some(*side),
        _ => None,
    });
    sides.collect()
}

/// Seeds whose first turn satisfies `pred`.
fn find_seed(a: &Combatant, b: &Combatant, pred: impl Fn(&[BattleEvent]) -> bool) -> u64 {
    (0..10_000)
        .find(|&seed| pred(&play(&mut Battle::new(seed, a.clone(), b.clone()), 0, 0)))
        .expect("no seed")
}

#[test]
fn from_chicken() {
    let mut c = Chicken {
        name: "Nugget".into(),
        color: 0xFF0000,
        moves: vec![0, 1, 250, 2, 3, 4],
        ..Chicken::default()
    };
    assert_eq!(Combatant::from_chicken(&c), None, "egg");
    c.online_secs = mumina_protocol::coop::HATCH_SECS;
    let f = Combatant::from_chicken(&c).unwrap();
    assert_eq!((f.level, f.element, f.moves), (1, Fire, vec![0, 1, 2, 3]));
    c.moves = vec![200];
    assert_eq!(Combatant::from_chicken(&c), None, "no valid move");
}

#[test]
fn deterministic_for_a_seed() {
    let run = |seed| {
        let mut b = Battle::new(
            seed,
            fighter(
                Fire,
                40,
                &[
                    "Cinder Peck",
                    "Pecking Order",
                    "Lullaby Cluck",
                    "Crest Butt",
                ],
            ),
            fighter(
                Water,
                40,
                &["Puddle Splash", "Static Ruffle", "Fox Fang", "Perch"],
            ),
        );
        let mut log = Vec::new();
        let mut pick = Rng::new(seed ^ 1);
        while b.outcome().is_none() {
            let (x, y) = (pick.below(4) as u8, pick.below(4) as u8);
            let _ = b.choose(0, Mv(x));
            if let Ok(Some(ev)) = b.choose(1, Mv(y)) {
                log.extend(ev);
            }
            for side in 0..2 {
                if let Some(ev) = b.time_out(side) {
                    log.extend(ev);
                }
            }
        }
        (log, b.outcome())
    };
    assert_eq!(run(5), run(5));
    assert_ne!(run(5).0, run(6).0);
}

#[test]
fn priority_then_speed_order() {
    // Side 1 is far faster, so it goes first at equal priority.
    let slow = fighter(
        Normal,
        20,
        &["Wing Slap", "Quick Scurry", "Lightning Scramble"],
    );
    let fast = fighter(Normal, 90, &["Wing Slap", "Quick Scurry", "Hunker Down"]);
    for seed in 0..20 {
        let b = || Battle::new(seed, slow.clone(), fast.clone());
        assert_eq!(used(&play(&mut b(), 0, 0))[0], 1);
        assert_eq!(used(&play(&mut b(), 1, 0))[0], 0, "+1 beats speed");
        assert_eq!(
            used(&play(&mut b(), 1, 1))[0],
            1,
            "speed breaks the priority tie"
        );
        assert_eq!(used(&play(&mut b(), 2, 1))[0], 0, "+2 beats +1");
        let ev = play(&mut b(), 2, 2);
        assert_eq!(used(&ev)[0], 1, "+4 protect first");
        assert_eq!(
            &ev[..3],
            &[
                E::Used {
                    side: 1,
                    mv: id("Hunker Down")
                },
                E::Protected { side: 1 },
                E::Used {
                    side: 0,
                    mv: id("Lightning Scramble")
                }
            ]
        );
        assert_eq!(ev[3], E::Protected { side: 1 });
    }
    // Paralysis halves Speed.
    let mut b = Battle::new(
        0,
        fighter(Normal, 50, &["Growl"]),
        fighter(Normal, 50, &["Growl"]),
    );
    b.sides[0].c.stats[5] = 150;
    b.sides[1].c.stats[5] = 100;
    b.sides[0].status = Status::Paralysis;
    assert_eq!(b.faster(), 1);
}

#[test]
fn random_battles_always_end_cleanly() {
    let mut rng = Rng::new(0xC0FFEE);
    let (mut outcomes, mut total_turns) = ([0usize; 3], 0usize);
    for game in 0..1500u64 {
        let make = |rng: &mut Rng| {
            let level = 1 + rng.below(100) as u8;
            let mut moves = Vec::new();
            for _ in 0..1 + rng.below(4) {
                let m = rng.below(MOVES.len() as u64) as MoveId;
                if !moves.contains(&m) {
                    moves.push(m);
                }
            }
            let ivs = std::array::from_fn(|_| rng.below(32) as u8);
            Combatant {
                name: String::new(),
                level,
                element: crate::types::ELEMENTS[rng.below(18) as usize],
                stats: stats_at(level, ivs, &Nature::from_index(rng.below(25) as usize)),
                moves,
            }
        };
        let (a, c) = (make(&mut rng), make(&mut rng));
        let max_pp: Vec<Vec<u8>> = [&a, &c]
            .map(|f| f.moves.iter().map(|&m| move_info(m).pp).collect())
            .into();
        let mut b = Battle::new(game, a, c);
        let mut turns = 0;
        while b.outcome().is_none() {
            for side in 0..2u8 {
                if b.outcome().is_some() || b.chosen()[usize::from(side)] {
                    continue;
                }
                let before = b.state(side);
                let r = rng.below(1000);
                let result = if r < 2 {
                    b.choose(side, BattleAction::Forfeit)
                } else if r < 60 {
                    Ok(b.time_out(side))
                } else {
                    b.choose(side, Mv(rng.below(6) as u8))
                };
                match result {
                    Err(_) => assert_eq!(b.state(side), before, "rejected input changed state"),
                    Ok(Some(events)) => {
                        for e in &events {
                            if let E::Used { mv, .. } = e {
                                assert!(usize::from(*mv) < MOVES.len() || *mv == STRUGGLE);
                            }
                        }
                        turns += 1;
                    }
                    Ok(None) => {}
                }
            }
            assert!(b.turn() <= MAX_TURNS);
            for side in 0..2u8 {
                let (hp, max, _, stages, pp) = b.state(side);
                assert!(hp <= max && max > 0);
                assert!(stages.iter().all(|s| (-6..=6).contains(s)));
                assert!(
                    pp.iter()
                        .zip(&max_pp[usize::from(side)])
                        .all(|(p, m)| p <= m)
                );
            }
            assert!(turns <= usize::from(MAX_TURNS) * 2 + 2, "runaway battle");
        }
        total_turns += usize::from(b.turn());
        outcomes[match b.outcome().unwrap() {
            Outcome::Winner(0) => 0,
            Outcome::Winner(1) => 1,
            Outcome::Winner(_) => unreachable!(),
            Outcome::Draw => 2,
        }] += 1;
        assert_eq!(b.choose(0, Mv(0)), Err("the battle is over"));
        assert_eq!(
            b.choose(1, BattleAction::Forfeit),
            Err("the battle is over")
        );
        assert_eq!(b.time_out(0), None);
        let (hp0, hp1) = (b.state(0).0, b.state(1).0);
        match b.outcome().unwrap() {
            Outcome::Winner(w) if hp0 == 0 || hp1 == 0 => assert!(b.state(w).0 > 0),
            _ => {}
        }
    }
    assert!(outcomes[0] > 300 && outcomes[1] > 300, "{outcomes:?}");
    assert!(total_turns > 1500 * 3, "{total_turns}");
}

#[test]
fn rejects_bad_input_without_panicking() {
    let mut b = Battle::new(
        1,
        fighter(Normal, 10, &["Peck", "Growl"]),
        fighter(Fire, 10, &["Peck"]),
    );
    assert_eq!(b.choose(2, Mv(0)), Err("no such side"));
    assert_eq!(b.choose(255, BattleAction::Forfeit), Err("no such side"));
    assert_eq!(b.time_out(7), None);
    assert_eq!(b.choose(0, Mv(2)), Err("no such move"));
    assert_eq!(b.choose(0, Mv(255)), Err("no such move"));
    b.sides[0].pp[1] = 0;
    assert_eq!(b.choose(0, Mv(1)), Err("that move has no PP left"));
    assert_eq!(b.choose(0, Mv(0)), Ok(None));
    assert_eq!(b.chosen(), [true, false]);
    assert_eq!(
        b.choose(0, Mv(0)),
        Err("an action was already chosen this turn")
    );
    assert_eq!(b.time_out(0), None);
    assert!(b.choose(1, Mv(0)).unwrap().is_some());
    assert_eq!(b.chosen(), [false, false]);
    assert_eq!(b.turn(), 1);
    assert_eq!(b.state(0).4, vec![34, 0]);
    assert_eq!(b.state(9).1, b.state(1).1);
    // Combatants with bad or no moves still battle (Struggle).
    let mut odd = fighter(Normal, 10, &[]);
    odd.moves = vec![250, 251];
    odd.stats = [0; 6];
    let mut b = Battle::new(3, odd, fighter(Normal, 10, &["Growl"]));
    assert!(b.combatant(0).moves.is_empty());
    let ev = play(&mut b, 3, 0);
    assert!(ev.contains(&E::Used {
        side: 0,
        mv: STRUGGLE
    }));
}

#[test]
fn struggle_when_out_of_pp() {
    let mut b = Battle::new(
        2,
        fighter(Normal, 50, &["Peck", "Growl"]),
        fighter(Normal, 50, &["Growl"]),
    );
    b.sides[0].pp = vec![0, 0];
    let max = b.state(0).1;
    let ev = play(&mut b, 3, 0);
    assert!(ev.contains(&E::Used {
        side: 0,
        mv: STRUGGLE
    }));
    assert!(ev.contains(&E::Recoil {
        side: 0,
        amount: max / 4
    }));
    assert!(ev.iter().any(|e| matches!(
        e,
        E::Damage {
            side: 1,
            effectiveness: 4,
            ..
        }
    )));
    assert_eq!(b.state(0).4, vec![0, 0]);
    // Struggle is typeless: it hits Ghosts.
    let mut b = Battle::new(
        2,
        fighter(Normal, 50, &["Peck"]),
        fighter(Ghost, 50, &["Growl"]),
    );
    b.sides[0].pp = vec![0];
    let ev = play(&mut b, 0, 0);
    assert!(ev.iter().any(|e| matches!(
        e,
        E::Damage {
            side: 1,
            amount: 1..,
            ..
        }
    )));
}

#[test]
fn forfeit_ends_at_once() {
    let mut b = Battle::new(
        4,
        fighter(Normal, 5, &["Peck"]),
        fighter(Normal, 5, &["Peck"]),
    );
    assert_eq!(b.choose(0, Mv(0)), Ok(None));
    assert_eq!(
        b.choose(1, BattleAction::Forfeit),
        Ok(Some(vec![E::Forfeited { side: 1 }]))
    );
    assert_eq!(b.outcome(), Some(Outcome::Winner(0)));
    assert_eq!(b.state(1).0, b.state(1).1, "nothing else resolved");
    assert_eq!(b.chosen(), [false, false]);
    assert_eq!(b.choose(1, Mv(0)), Err("the battle is over"));
}

#[test]
fn time_out_picks_a_usable_move() {
    let mut b = Battle::new(
        9,
        fighter(Normal, 5, &["Peck", "Growl"]),
        fighter(Normal, 5, &["Peck"]),
    );
    b.sides[0].pp[0] = 0;
    assert_eq!(b.time_out(0), Some(vec![E::TimedOut { side: 0 }]));
    let ev = b.time_out(1).unwrap();
    assert_eq!(ev[0], E::TimedOut { side: 1 });
    assert!(ev.contains(&E::Used {
        side: 0,
        mv: id("Growl")
    }));
    assert!(ev.contains(&E::Used {
        side: 1,
        mv: id("Peck")
    }));
}

#[test]
fn max_turns_is_a_draw() {
    let mut b = Battle::new(
        4,
        fighter(Normal, 50, &["Growl"]),
        fighter(Normal, 50, &["Growl"]),
    );
    b.turn = MAX_TURNS - 1;
    play(&mut b, 0, 0);
    assert_eq!((b.turn(), b.outcome()), (MAX_TURNS, Some(Outcome::Draw)));
}

#[test]
fn faint_ends_the_battle_immediately() {
    let strong = fighter(Fighting, 100, &["Henhouse Brawl"]);
    let weak = fighter(Normal, 1, &["Wing Slap"]);
    for seed in 0..50 {
        let mut b = Battle::new(seed, strong.clone(), weak.clone());
        let ev = play(&mut b, 0, 0);
        assert_eq!(used(&ev), vec![0], "the fainted side never acts");
        assert_eq!(ev.last(), Some(&E::Fainted { side: 1 }));
        assert_eq!(b.outcome(), Some(Outcome::Winner(0)));
    }
    // Recoil can knock out both: target first, then the attacker. A draw.
    let mut b = Battle::new(
        0,
        fighter(Normal, 90, &["Dive Bomb"]),
        fighter(Normal, 10, &["Growl"]),
    );
    b.sides[0].hp = 1;
    b.sides[1].hp = 1;
    let ev = play(&mut b, 0, 0);
    let n = ev.len();
    assert_eq!(
        &ev[n - 3..],
        &[
            E::Recoil { side: 0, amount: 1 },
            E::Fainted { side: 1 },
            E::Fainted { side: 0 }
        ]
    );
    assert_eq!(b.outcome(), Some(Outcome::Draw));
}

#[test]
fn immunity_stops_damage_and_effects() {
    let mut b = Battle::new(
        0,
        fighter(Normal, 50, &["Crest Butt"]),
        fighter(Ghost, 10, &["Growl"]),
    );
    let ev = play(&mut b, 0, 0);
    let i = ev
        .iter()
        .position(|e| {
            *e == E::Used {
                side: 0,
                mv: id("Crest Butt"),
            }
        })
        .unwrap();
    assert_eq!(
        ev[i + 1],
        E::Damage {
            side: 1,
            amount: 0,
            effectiveness: 0,
            critical: false
        }
    );
    assert_eq!(b.state(1).0, b.state(1).1);
}

#[test]
fn damage_formula_and_burn() {
    // Level 50 neutral Normal Peck (Flying, no STAB) into a Normal chicken: base =
    // (22*35*90/75)/50 + 2 = 20, times 85..=100 %.
    let mut seen = Vec::new();
    for seed in 0..200 {
        let a = fighter(Normal, 50, &["Peck"]);
        let mut b = Battle::new(seed, a.clone(), fighter(Normal, 50, &["Headless Dash"]));
        let ev = play(&mut b, 0, 0);
        let hit = ev.iter().find_map(|e| match e {
            E::Damage {
                amount, critical, ..
            } => Some((*amount, *critical)),
            _ => None,
        });
        let Some((amount, critical)) = hit else {
            continue;
        };
        if critical {
            assert!((25..=30).contains(&amount), "crit {amount}");
        } else {
            assert!((17..=20).contains(&amount), "{amount}");
        }
        seen.push(amount);
        // Same seed, burned attacker: half the damage.
        let mut burned = Battle::new(seed, a, fighter(Normal, 50, &["Headless Dash"]));
        burned.sides[0].status = Status::Burn;
        let ev = play(&mut burned, 0, 0);
        assert!(ev.contains(&E::Damage {
            side: 1,
            amount: amount / 2,
            effectiveness: 4,
            critical
        }));
    }
    assert!(seen.len() > 150);
    // STAB and super effective: Fire Cinder Peck into Grass beats Water Cinder Peck into Grass.
    let dmg = |att, def| {
        let mut b = Battle::new(
            1,
            fighter(att, 50, &["Cinder Peck"]),
            fighter(def, 50, &["Headless Dash"]),
        );
        play(&mut b, 0, 0).iter().find_map(|e| match e {
            E::Damage {
                amount,
                effectiveness,
                ..
            } => Some((*amount, *effectiveness)),
            _ => None,
        })
    };
    let (stab, e1) = dmg(Fire, Grass).unwrap();
    let (plain, e2) = dmg(Water, Grass).unwrap();
    assert_eq!((e1, e2), (8, 8));
    // STAB x1.5 is floored before the x2 effectiveness.
    assert!(
        stab * 2 <= plain * 3 && stab * 2 + 2 >= plain * 3,
        "{stab} vs {plain}"
    );
    assert_eq!(dmg(Water, Water).unwrap().1, 2);
}

#[test]
fn status_moves() {
    let user = |m: &str| fighter(Normal, 30, &[m]);
    let foe = |e| fighter(e, 30, &["Headless Dash"]);
    for seed in 0..100 {
        // Electric chickens can't be paralysed; others are unless it misses.
        let ev = play(
            &mut Battle::new(seed, user("Static Ruffle"), foe(Electric)),
            0,
            0,
        );
        assert!(ev.contains(&E::Failed { side: 0 }) || ev.contains(&E::Missed { side: 0 }));
        let ev = play(
            &mut Battle::new(seed, user("Static Ruffle"), foe(Water)),
            0,
            0,
        );
        assert!(
            ev.contains(&E::Afflicted {
                side: 1,
                status: Status::Paralysis
            }) || ev.contains(&E::Missed { side: 0 })
        );
        let ev = play(&mut Battle::new(seed, user("Hot Coals"), foe(Fire)), 0, 0);
        assert!(!ev.iter().any(|e| matches!(e, E::Afflicted { .. })));
        let ev = play(&mut Battle::new(seed, user("Foul Fumes"), foe(Steel)), 0, 0);
        assert!(!ev.iter().any(|e| matches!(e, E::Afflicted { .. })));
    }
    // Already statused -> fails.
    let mut b = Battle::new(0, user("Lullaby Cluck"), foe(Water));
    b.sides[1].status = Status::Burn;
    let seed_ev = play(&mut b, 0, 0);
    assert!(seed_ev.contains(&E::Failed { side: 0 }) || seed_ev.contains(&E::Missed { side: 0 }));
    // Stat stages clamp at +6 with a 0 delta.
    let mut b = Battle::new(0, user("Cocky Strut"), foe(Water));
    let deltas: Vec<i8> = (0..4)
        .flat_map(|_| play(&mut b, 0, 0))
        .filter_map(|e| match e {
            E::StatChange {
                side: 0,
                stat: Stat::Attack,
                delta,
            } => Some(delta),
            _ => None,
        })
        .collect();
    assert_eq!(deltas, vec![2, 2, 2, 0]);
    // Accuracy drop.
    let ev = play(&mut Battle::new(0, user("Dust Bath"), foe(Water)), 0, 0);
    assert!(ev.contains(&E::StatChange {
        side: 1,
        stat: Stat::Accuracy,
        delta: -1
    }));
    // Heal fails at full HP and heals half otherwise.
    let mut b = Battle::new(0, user("Perch"), foe(Water));
    assert!(play(&mut b, 0, 0).contains(&E::Failed { side: 0 }));
    let max = b.state(0).1;
    b.sides[0].hp = 1;
    assert!(play(&mut b, 0, 0).contains(&E::Healed {
        side: 0,
        amount: max.div_ceil(2)
    }));
}

#[test]
fn sleep_power_nap_and_residuals() {
    let mut b = Battle::new(
        0,
        fighter(Normal, 30, &["Power Nap", "Fluff Up"]),
        fighter(Water, 5, &["Growl"]),
    );
    assert!(
        play(&mut b, 0, 0).contains(&E::Failed { side: 0 }),
        "full HP"
    );
    b.sides[0].hp = 10;
    b.sides[0].status = Status::Poison;
    let max = b.state(0).1;
    let ev = play(&mut b, 0, 0);
    assert!(ev.contains(&E::Healed {
        side: 0,
        amount: max - 10
    }));
    assert!(ev.contains(&E::Afflicted {
        side: 0,
        status: Status::Sleep
    }));
    assert!(
        !ev.iter().any(|e| matches!(e, E::Hurt { .. })),
        "poison cured"
    );
    for _ in 0..2 {
        let ev = play(&mut b, 1, 0);
        assert!(ev.contains(&E::CantMove {
            side: 0,
            status: Status::Sleep
        }));
        assert!(!used(&ev).contains(&0));
    }
    let ev = play(&mut b, 1, 0);
    let woke = ev.iter().position(|e| *e == E::Woke { side: 0 }).unwrap();
    assert_eq!(
        ev[woke + 1],
        E::Used {
            side: 0,
            mv: id("Fluff Up")
        }
    );
    // Burn 1/16 and poison 1/8 at the end of the turn.
    b.sides[0].status = Status::Burn;
    b.sides[1].status = Status::Poison;
    let ev = play(&mut b, 1, 0);
    let foe_max = b.state(1).1;
    assert!(ev.contains(&E::Hurt {
        side: 0,
        status: Status::Burn,
        amount: max / 16
    }));
    assert!(ev.contains(&E::Hurt {
        side: 1,
        status: Status::Poison,
        amount: (foe_max / 8).max(1)
    }));
    // Inflicted sleep lasts 1-3 turns.
    for seed in 0..60 {
        let mut b = Battle::new(
            seed,
            fighter(Normal, 50, &["Lullaby Cluck"]),
            fighter(Water, 50, &["Growl"]),
        );
        let ev = play(&mut b, 0, 0);
        if !ev.contains(&E::Afflicted {
            side: 1,
            status: Status::Sleep,
        }) {
            continue;
        }
        // A slower target already loses this turn's move.
        let mut asleep = usize::from(ev.contains(&E::CantMove {
            side: 1,
            status: Status::Sleep,
        }));
        loop {
            let ev = play(&mut b, 0, 0);
            if ev.contains(&E::Woke { side: 1 }) {
                break;
            }
            assert!(ev.contains(&E::CantMove {
                side: 1,
                status: Status::Sleep
            }));
            asleep += 1;
        }
        assert!((1..=3).contains(&asleep), "slept {asleep}");
    }
}

#[test]
fn freeze_and_paralysis() {
    // Frozen: can't move until it thaws (20 %) or a Fire move thaws it.
    let mut thawed = 0;
    for seed in 0..200 {
        let mut b = Battle::new(
            seed,
            fighter(Normal, 30, &["Growl"]),
            fighter(Water, 30, &["Growl"]),
        );
        b.sides[0].status = Status::Freeze;
        let ev = play(&mut b, 0, 0);
        if ev.contains(&E::Thawed { side: 0 }) {
            thawed += 1;
            assert!(used(&ev).contains(&0));
        } else {
            assert!(ev.contains(&E::CantMove {
                side: 0,
                status: Status::Freeze
            }));
        }
    }
    assert!((15..70).contains(&thawed), "{thawed}");
    let mut b = Battle::new(
        0,
        fighter(Water, 30, &["Growl"]),
        fighter(Fire, 30, &["Cinder Peck"]),
    );
    b.sides[0].c.stats[5] = 1;
    b.sides[0].status = Status::Freeze;
    let ev = play(&mut b, 0, 0);
    let hit = ev
        .iter()
        .position(|e| matches!(e, E::Damage { side: 0, .. }))
        .unwrap();
    assert_eq!(ev[hit + 1], E::Thawed { side: 0 });
    // Fully paralysed about a quarter of the time.
    let mut stuck = 0;
    for seed in 0..400 {
        let mut b = Battle::new(
            seed,
            fighter(Normal, 30, &["Growl"]),
            fighter(Water, 30, &["Growl"]),
        );
        b.sides[0].status = Status::Paralysis;
        if play(&mut b, 0, 0).contains(&E::CantMove {
            side: 0,
            status: Status::Paralysis,
        }) {
            stuck += 1;
        }
    }
    assert!((60..140).contains(&stuck), "{stuck}");
}

#[test]
fn flinch_only_from_a_faster_foe() {
    let fast = fighter(Normal, 90, &["Crest Butt"]);
    let mut slow = fighter(Water, 90, &["Growl"]);
    slow.stats[5] = 10;
    let seed = find_seed(&fast, &slow, |ev| ev.contains(&E::Flinched { side: 1 }));
    let ev = play(&mut Battle::new(seed, fast.clone(), slow.clone()), 0, 0);
    assert_eq!(used(&ev), vec![0]);
    // The slower flincher never makes the foe flinch.
    let mut slow_butt = fast.clone();
    slow_butt.stats[5] = 2;
    for seed in 0..300 {
        let ev = play(
            &mut Battle::new(seed, slow_butt.clone(), slow.clone()),
            0,
            0,
        );
        assert!(!ev.iter().any(|e| matches!(e, E::Flinched { .. })));
    }
}

#[test]
fn protect_chains_get_harder() {
    let guard = fighter(Normal, 50, &["Hunker Down", "Growl"]);
    let foe = fighter(Water, 50, &["Peck"]);
    let mut seconds = 0;
    for seed in 0..600 {
        let mut b = Battle::new(seed, guard.clone(), foe.clone());
        let ev = play(&mut b, 0, 0);
        assert!(
            ev.contains(&E::Protected { side: 0 }),
            "first protect always works"
        );
        assert_eq!(b.state(0).0, b.state(0).1, "nothing got through");
        let ev = play(&mut b, 0, 0);
        if ev.contains(&E::Failed { side: 0 }) {
            assert_eq!(b.sides[0].protect_chain, 0);
        } else {
            seconds += 1;
            assert_eq!(b.sides[0].protect_chain, 2);
        }
        play(&mut b, 1, 0);
        assert_eq!(b.sides[0].protect_chain, 0, "reset by another move");
        assert!(play(&mut b, 0, 0).contains(&E::Protected { side: 0 }));
    }
    assert!((140..260).contains(&seconds), "{seconds}");
}

#[test]
fn multi_hit_drain_and_recoil() {
    let mut counts = [0; 6];
    for seed in 0..400 {
        let mut b = Battle::new(
            seed,
            fighter(Normal, 50, &["Pecking Order"]),
            fighter(Normal, 100, &["Growl"]),
        );
        let ev = play(&mut b, 0, 0);
        if let Some(E::Hits { count }) = ev.iter().find(|e| matches!(e, E::Hits { .. })) {
            let damage = ev
                .iter()
                .filter(|e| matches!(e, E::Damage { side: 1, .. }))
                .count();
            assert_eq!(damage, usize::from(*count));
            counts[usize::from(*count)] += 1;
        }
    }
    assert_eq!(counts[..2], [0, 0]);
    assert!(
        counts[2] > counts[4] && counts[3] > counts[5] && counts[5] > 0,
        "{counts:?}"
    );

    let mut b = Battle::new(
        0,
        fighter(Grass, 50, &["Grain Gulp"]),
        fighter(Water, 50, &["Growl"]),
    );
    b.sides[0].hp = 1;
    let ev = play(&mut b, 0, 0);
    let dealt = ev.iter().find_map(|e| match e {
        E::Damage { amount, .. } => Some(*amount),
        _ => None,
    });
    assert!(ev.contains(&E::Healed {
        side: 0,
        amount: dealt.unwrap().div_ceil(2)
    }));

    let mut b = Battle::new(
        0,
        fighter(Normal, 50, &["Dive Bomb"]),
        fighter(Normal, 100, &["Growl"]),
    );
    let ev = play(&mut b, 0, 0);
    let dealt = ev.iter().find_map(|e| match e {
        E::Damage { amount, .. } => Some(*amount),
        _ => None,
    });
    assert!(ev.contains(&E::Recoil {
        side: 0,
        amount: (dealt.unwrap() / 3).max(1)
    }));

    let mut b = Battle::new(
        0,
        fighter(Fighting, 50, &["Henhouse Brawl"]),
        fighter(Normal, 100, &["Growl"]),
    );
    let ev = play(&mut b, 0, 0);
    assert!(ev.contains(&E::StatChange {
        side: 0,
        stat: Stat::Defense,
        delta: -1
    }));
    assert!(ev.contains(&E::StatChange {
        side: 0,
        stat: Stat::SpDefense,
        delta: -1
    }));
}
