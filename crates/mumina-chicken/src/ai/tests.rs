use super::*;
use crate::battle::Combatant;
use crate::moves::MOVES;
use crate::stats::{Nature, stats_at};
use crate::types::Element::{self, *};
use mumina_protocol::coop::BattleEvent;

fn id(name: &str) -> u8 {
    MOVES.iter().position(|m| m.name == name).expect(name) as u8
}

fn fighter(element: Element, level: u8, moves: &[&str]) -> Combatant {
    Combatant {
        name: "Test".into(),
        level,
        element,
        stats: stats_at(level, [15; 6], &Nature::from_index(0)),
        moves: moves.iter().map(|m| id(m)).collect(),
    }
}

fn act(b: &mut Battle, mine: u8, theirs: u8) -> Vec<BattleEvent> {
    b.choose(0, BattleAction::Move(mine)).unwrap();
    let ev = b.choose(1, BattleAction::Move(theirs)).unwrap();
    ev.expect("both chose")
}

/// The move side 0 plays most over many tries.
fn favourite(b: &Battle, skill: Skill) -> &'static str {
    let mut counts = [0; 4];
    for seed in 0..60 {
        let BattleAction::Move(slot) = pick(b, 0, skill, &mut Rng::new(seed)) else {
            panic!("never forfeits");
        };
        counts[usize::from(slot)] += 1;
    }
    let slot = (0..4).max_by_key(|&i| counts[i]).unwrap();
    move_info(b.combatant(0).moves[slot]).name
}

fn sharp(b: &Battle) -> &'static str {
    favourite(b, Skill::Sharp)
}

#[test]
fn reads_types_and_immunity() {
    let me = fighter(
        Normal,
        30,
        &["Wing Buffet", "Phantom Peck", "Zap Peck", "Mud Kick"],
    );
    let against = |e| sharp(&Battle::new(1, me.clone(), fighter(e, 30, &["Peck"])));
    assert_eq!(against(Water), "Zap Peck");
    assert_eq!(against(Grass), "Wing Buffet");
    assert_eq!(against(Electric), "Mud Kick");
    assert_eq!(against(Ghost), "Phantom Peck");
}

#[test]
fn takes_the_knock_out() {
    // Dive Bomb hits harder, but only the scramble lands before the faster foe finishes it.
    let mut me = fighter(
        Water,
        50,
        &["Dive Bomb", "Lightning Scramble", "Cocky Strut"],
    );
    let mut foe = fighter(Fire, 50, &["Raptor Claw"]);
    (me.stats[0], foe.stats[0], foe.stats[5]) = (30, 40, 400);
    let b = Battle::new(1, me.clone(), foe.clone());
    assert_eq!(sharp(&b), "Lightning Scramble");
    // Safe from harm, it still finishes the job instead of showing off.
    me.stats[0] = 300;
    assert_ne!(sharp(&Battle::new(1, me, foe)), "Cocky Strut");
}

#[test]
fn heals_when_hurt_and_not_before() {
    let me = fighter(Water, 50, &["Puddle Splash", "Perch"]);
    let mut foe = fighter(Normal, 50, &["Wing Buffet"]);
    foe.stats[0] = 700;
    let mut b = Battle::new(3, me, foe);
    assert_eq!(sharp(&b), "Puddle Splash", "full HP");
    while b.state(0).0 * 3 > b.state(0).1 {
        act(&mut b, 0, 0);
    }
    assert_eq!(sharp(&b), "Perch");
}

#[test]
fn ailments_and_cures_are_not_repeated() {
    let me = fighter(
        Normal,
        40,
        &["Wing Slap", "Static Ruffle", "Foul Fumes", "Preen"],
    );
    let mut foe = fighter(Water, 60, &["Wing Buffet"]);
    foe.stats[0] = 400;
    let mut b = Battle::new(5, me, foe);
    let first = sharp(&b);
    assert!(["Static Ruffle", "Foul Fumes"].contains(&first), "{first}");
    while b.state(1).2 == mumina_protocol::coop::Status::None {
        act(&mut b, 2, 0);
    }
    assert_eq!(sharp(&b), "Wing Slap");
    // Electric chickens can't be paralyzed.
    let me = fighter(Normal, 40, &["Wing Slap", "Static Ruffle"]);
    let b = Battle::new(5, me, fighter(Electric, 60, &["Wing Buffet"]));
    assert_eq!(sharp(&b), "Wing Slap");
}

#[test]
fn boosts_early_then_attacks() {
    let me = fighter(Fighting, 50, &["Wing Slap", "Cocky Strut"]);
    let mut foe = fighter(Water, 50, &["Growl", "Peck"]);
    foe.stats[0] = 500;
    let mut b = Battle::new(5, me, foe);
    assert_eq!(sharp(&b), "Cocky Strut");
    for _ in 0..3 {
        act(&mut b, 1, 1);
    }
    assert_eq!(sharp(&b), "Wing Slap", "maxed out");
}

#[test]
fn protects_against_a_charged_strike_only() {
    let me = fighter(Fire, 60, &["Cinder Peck", "Hunker Down"]);
    let foe = fighter(Ground, 60, &["Worm Tunnel", "Growl"]);
    let mut b = Battle::new(5, me, foe);
    assert_eq!(sharp(&b), "Cinder Peck");
    act(&mut b, 0, 0);
    assert_eq!(sharp(&b), "Hunker Down");
    act_locked(&mut b, 1);
    assert_eq!(sharp(&b), "Cinder Peck", "no spam");
}

/// Side 1 is locked into its charged move.
fn act_locked(b: &mut Battle, mine: u8) {
    b.choose(0, BattleAction::Move(mine)).unwrap().unwrap();
}

#[test]
fn never_peeks_at_the_pending_choice() {
    let me = fighter(
        Fire,
        60,
        &["Cinder Peck", "Hunker Down", "Perch", "Cocky Strut"],
    );
    let foe = fighter(Ground, 60, &["Tremor Stomp", "Growl", "Hunker Down"]);
    let b = Battle::new(5, me, foe);
    for skill in [Skill::Novice, Skill::Steady, Skill::Sharp] {
        for seed in 0..100 {
            let plain = pick(&b, 0, skill, &mut Rng::new(seed));
            for choice in 0..3 {
                let mut b = b.clone();
                b.choose(1, BattleAction::Move(choice)).unwrap();
                assert_eq!(pick(&b, 0, skill, &mut Rng::new(seed)), plain);
            }
        }
    }
}

/// The model's damage must match what the engine really deals.
#[test]
fn damage_estimate_matches_the_engine() {
    let names = [
        "Peck",
        "Pecking Order",
        "Fowl Play",
        "Spur Kick",
        "Rooster Roar",
        "Cornered Critter",
        "Seniority Peck",
        "Puddle Splash",
        "Mystery Egg",
        "Worm Tunnel",
    ];
    for name in names {
        for level in [1, 12, 60] {
            let me = fighter(Fighting, level, &[name]);
            let mut foe = fighter(Water, level, &["Headless Dash"]);
            foe.stats[0] = 2000;
            let (mut total, mut hits) = (0.0, 0.0);
            let mut estimate = 0.0;
            for seed in 0..1500 {
                let mut b = Battle::new(seed, me.clone(), foe.clone());
                let mv = &MOVES[usize::from(me.moves[0])];
                estimate = model::expected_damage(&b, 0, mv);
                b.choose(1, BattleAction::Move(0)).unwrap();
                let ev = b.choose(0, BattleAction::Move(0)).unwrap().unwrap();
                let missed = ev
                    .iter()
                    .any(|e| matches!(e, BattleEvent::Missed { side: 0 }));
                let charging = b.telegraphed(0).0.is_some();
                if charging {
                    b.choose(1, BattleAction::Move(0)).unwrap();
                }
                if !missed {
                    total += f32::from(2000 - b.state(1).0);
                    hits += 1.0;
                }
            }
            let real = total / hits;
            assert!(
                (estimate - real).abs() <= real * 0.04 + 0.1,
                "{name} at {level}: {estimate} vs {real}"
            );
        }
    }
}

#[test]
fn every_state_gets_a_valid_pick() {
    let mut rng = Rng::new(77);
    for round in 0..150u64 {
        let mut side = || {
            let level = 1 + rng.below(100) as u8;
            let mut c = fighter(crate::types::ELEMENTS[rng.below(18) as usize], level, &[]);
            c.moves = (0..1 + rng.below(4))
                .map(|_| rng.below(MOVES.len() as u64) as u8)
                .collect();
            c
        };
        let mut b = Battle::new(round, side(), side());
        let skills = [Skill::Novice, Skill::Steady, Skill::Sharp];
        while b.outcome().is_none() {
            for s in [0, 1] {
                if b.outcome().is_none() && !b.chosen()[usize::from(s)] {
                    let action = pick(&b, s, skills[rng.below(3) as usize], &mut rng);
                    b.choose(s, action).expect("a valid pick");
                }
            }
        }
    }
}
