//! Tests for the newer move effects: charge, sacrifice, fixed damage, one-hit KOs, random
//! types, stolen boosts, self-cure, HP-scaled power, sure crits and Protect-piercing moves.

use super::tests::{fighter, id, play};
use super::*;
use BattleAction::Move as Mv;
use BattleEvent as E;
use Element::*;

fn damage_to(ev: &[BattleEvent], side: u8) -> Vec<(u16, u8, bool)> {
    let hits = ev.iter().filter_map(|e| match *e {
        E::Damage {
            side: s,
            amount,
            effectiveness,
            critical,
        } if s == side => Some((amount, effectiveness, critical)),
        _ => None,
    });
    hits.collect()
}

#[test]
fn charge_moves_strike_on_the_second_turn() {
    let mut b = Battle::new(
        0,
        fighter(Normal, 50, &["Featherstorm"]),
        fighter(Normal, 100, &["Growl"]),
    );
    let ev = play(&mut b, 0, 0);
    let storm = id("Featherstorm");
    let charge = [E::Used { side: 0, mv: storm }, E::Charging { side: 0 }];
    assert!(ev.windows(2).any(|w| w == charge), "{ev:?}");
    assert!(damage_to(&ev, 1).is_empty());
    assert_eq!(b.state(0).4, vec![4], "PP is spent on the charge turn");
    assert_eq!(b.chosen(), [true, false], "locked into the strike");
    assert_eq!(
        b.choose(0, Mv(0)),
        Err("an action was already chosen this turn")
    );
    assert_eq!(b.time_out(0), None);
    let ev = b.choose(1, Mv(0)).unwrap().unwrap();
    assert!(ev.contains(&E::Used { side: 0, mv: storm }));
    assert!(!ev.contains(&E::Charging { side: 0 }));
    assert_eq!(damage_to(&ev, 1).len(), 1);
    assert_eq!(b.state(0).4, vec![4], "the strike costs no PP");
    assert_eq!(b.chosen(), [false, false]);
    assert!(play(&mut b, 0, 0).contains(&E::Charging { side: 0 }));

    // Both charging: the strike turn resolves straight away.
    let corn = || fighter(Grass, 60, &["Corn Cannon"]);
    let mut b = Battle::new(0, corn(), corn());
    let ev = play(&mut b, 0, 0);
    assert_eq!(b.turn(), 2);
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e, E::Charging { .. }))
            .count(),
        2
    );
    assert!(!damage_to(&ev, 0).is_empty() && !damage_to(&ev, 1).is_empty());
    assert_eq!(b.chosen(), [false, false]);

    // Falling asleep loses the charge.
    let mut b = Battle::new(
        0,
        fighter(Ground, 60, &["Worm Tunnel"]),
        fighter(Normal, 100, &["Growl"]),
    );
    play(&mut b, 0, 0);
    (b.sides[0].status, b.sides[0].sleep) = (Status::Sleep, 1);
    let ev = b.choose(1, Mv(0)).unwrap().unwrap();
    assert!(ev.contains(&E::CantMove {
        side: 0,
        status: Status::Sleep
    }));
    assert_eq!((b.sides[0].charging, b.chosen()), (None, [false, false]));
}

#[test]
fn final_clutch_always_faints_the_user() {
    let user = || fighter(Normal, 80, &["Final Clutch"]);
    let mut b = Battle::new(0, user(), fighter(Normal, 100, &["Growl"]));
    let ev = play(&mut b, 0, 0);
    assert_eq!(damage_to(&ev, 1).len(), 1);
    assert!(ev.contains(&E::Fainted { side: 0 }));
    assert_eq!((b.state(0).0, b.outcome()), (0, Some(Outcome::Winner(1))));
    // Even when it does nothing to a Ghost.
    let mut b = Battle::new(0, user(), fighter(Ghost, 100, &["Growl"]));
    let ev = play(&mut b, 0, 0);
    assert_eq!(damage_to(&ev, 1), vec![(0, 0, false)]);
    assert_eq!(b.outcome(), Some(Outcome::Winner(1)));
    // Taking the foe down with it is a draw.
    let mut b = Battle::new(0, user(), fighter(Normal, 10, &["Growl"]));
    let ev = play(&mut b, 0, 0);
    assert!(ev.ends_with(&[E::Fainted { side: 1 }, E::Fainted { side: 0 }]));
    assert_eq!(b.outcome(), Some(Outcome::Draw));
}

#[test]
fn level_damage_is_fixed() {
    let peck = |foe| {
        let mut b = Battle::new(
            3,
            fighter(Fighting, 37, &["Seniority Peck"]),
            fighter(foe, 100, &["Growl"]),
        );
        damage_to(&play(&mut b, 0, 0), 1)
    };
    assert_eq!(peck(Normal), vec![(37, 4, false)]);
    assert_eq!(peck(Rock), vec![(37, 4, false)], "no super effective bonus");
    assert_eq!(peck(Psychic), vec![(37, 4, false)], "no resistance either");
    assert_eq!(peck(Ghost), vec![(0, 0, false)], "immunity still applies");
    let mut b = Battle::new(
        3,
        fighter(Ghost, 90, &["Midnight Crow"]),
        fighter(Ghost, 100, &["Growl"]),
    );
    b.sides[1].hp = 20;
    assert_eq!(damage_to(&play(&mut b, 0, 0), 1), vec![(20, 4, false)]);
}

#[test]
fn one_hit_ko_rules() {
    let chop = |level, foe: Element, foe_level| {
        (0..400)
            .map(|seed| {
                let mut b = Battle::new(
                    seed,
                    fighter(Steel, level, &["Chopping Block"]),
                    fighter(foe, foe_level, &["Growl"]),
                );
                play(&mut b, 0, 0)
            })
            .collect::<Vec<_>>()
    };
    let kos = |runs: &[Vec<BattleEvent>]| {
        runs.iter()
            .filter(|ev| ev.contains(&E::OneHitKo { side: 1 }))
            .count()
    };
    let even = chop(75, Normal, 75);
    assert!((80..160).contains(&kos(&even)), "~30%: {}", kos(&even));
    let ko = even
        .iter()
        .find(|ev| ev.contains(&E::OneHitKo { side: 1 }))
        .unwrap();
    let max = stats_at_level(75);
    assert!(ko.ends_with(&[
        E::Damage {
            side: 1,
            amount: max,
            effectiveness: 4,
            critical: false
        },
        E::OneHitKo { side: 1 },
        E::Fainted { side: 1 }
    ]));
    assert!(
        even.iter()
            .all(|ev| ev.contains(&E::OneHitKo { side: 1 }) || ev.contains(&E::Missed { side: 0 }))
    );
    let gap = chop(100, Normal, 50);
    assert!(kos(&gap) > 280, "~80%: {}", kos(&gap));
    assert!(
        chop(75, Normal, 76)
            .iter()
            .all(|ev| ev.contains(&E::Failed { side: 0 }))
    );
    // Ground can't touch Flying.
    let mut b = Battle::new(
        0,
        fighter(Ground, 100, &["Coop Quake"]),
        fighter(Flying, 1, &["Growl"]),
    );
    assert_eq!(damage_to(&play(&mut b, 0, 0), 1), vec![(0, 0, false)]);
}

fn stats_at_level(level: u8) -> u16 {
    fighter(Normal, level, &["Growl"]).stats[0]
}

#[test]
fn mystery_egg_rolls_a_type_each_use() {
    let mut seen = std::collections::HashSet::new();
    for seed in 0..300 {
        let mut b = Battle::new(
            seed,
            fighter(Normal, 50, &["Mystery Egg"]),
            fighter(Ghost, 100, &["Growl"]),
        );
        let ev = play(&mut b, 0, 0);
        let Some(&E::ElementRolled { side: 0, element }) =
            ev.iter().find(|e| matches!(e, E::ElementRolled { .. }))
        else {
            panic!("no roll: {ev:?}");
        };
        let rolled = crate::types::ELEMENTS[usize::from(element)];
        seen.insert(element);
        if let Some(&(_, eff, _)) = damage_to(&ev, 1).first() {
            assert_eq!(eff, crate::types::effectiveness(rolled, Ghost));
        }
    }
    assert_eq!(seen.len(), 18);
}

#[test]
fn nest_robbery_steals_boosts() {
    let mut b = Battle::new(
        0,
        fighter(Dark, 50, &["Nest Robbery", "Fox Raid"]),
        fighter(Normal, 50, &["Growl"]),
    );
    b.sides[1].stages[Stat::Attack as usize] = 2;
    b.sides[1].stages[Stat::Speed as usize] = 1;
    b.sides[1].stages[Stat::Defense as usize] = -1;
    b.sides[0].stages[Stat::Speed as usize] = 6;
    let ev = play(&mut b, 0, 0);
    let change = |side, stat, delta| E::StatChange { side, stat, delta };
    for e in [
        change(1, Stat::Attack, -2),
        change(0, Stat::Attack, 2),
        change(1, Stat::Speed, -1),
        change(0, Stat::Speed, 0),
    ] {
        assert!(ev.contains(&e), "{e:?} in {ev:?}");
    }
    assert_eq!(b.sides[1].stages, [0, -1, 0, 0, 0, 0, 0]);
    assert_eq!(b.sides[0].stages[Stat::Attack as usize], 1, "+2 then Growl");
    assert!(play(&mut b, 0, 0).contains(&E::Failed { side: 0 }));
    // Fox Raid steals before it hits, and still hits with nothing to steal.
    b.sides[1].stages[Stat::Evasion as usize] = 1;
    let ev = play(&mut b, 1, 0);
    let stole = ev
        .iter()
        .position(|e| *e == change(0, Stat::Evasion, 1))
        .unwrap();
    let hit = ev
        .iter()
        .position(|e| matches!(e, E::Damage { side: 1, .. }))
        .unwrap();
    assert!(stole < hit);
    assert_eq!(damage_to(&play(&mut b, 1, 0), 1).len(), 1);
}

#[test]
fn preen_cures_the_user() {
    let mut b = Battle::new(
        0,
        fighter(Normal, 30, &["Preen"]),
        fighter(Normal, 30, &["Growl"]),
    );
    assert!(play(&mut b, 0, 0).contains(&E::Failed { side: 0 }));
    b.sides[0].status = Status::Poison;
    let ev = play(&mut b, 0, 0);
    assert!(ev.contains(&E::Cured {
        side: 0,
        status: Status::Poison
    }));
    assert!(!ev.iter().any(|e| matches!(e, E::Hurt { .. })));
    assert_eq!(b.state(0).2, Status::None);
}

#[test]
fn hp_scaled_power() {
    let mut b = Battle::new(
        0,
        fighter(Normal, 70, &["Rooster Roar", "Last Cluck Stand"]),
        fighter(Normal, 70, &["Growl"]),
    );
    let (roar, stand) = (
        move_info(id("Rooster Roar")),
        move_info(id("Last Cluck Stand")),
    );
    let max = b.sides[0].max_hp();
    assert_eq!((b.power(0, roar), b.power(0, stand)), (140, 50));
    b.sides[0].hp = max / 2;
    assert!((69..=70).contains(&b.power(0, roar)));
    assert!((99..=101).contains(&b.power(0, stand)));
    b.sides[0].hp = 1;
    assert_eq!(b.power(0, roar), 1);
    assert!((148..=150).contains(&b.power(0, stand)));
}

#[test]
fn sure_crits_and_protect_piercing() {
    for seed in 0..50 {
        let mut b = Battle::new(
            seed,
            fighter(Dark, 40, &["Fowl Play"]),
            fighter(Normal, 100, &["Growl"]),
        );
        assert!(damage_to(&play(&mut b, 0, 0), 1)[0].2, "seed {seed}");
    }
    let mut b = Battle::new(
        0,
        fighter(Ghost, 30, &["Fence Phase", "Peck"]),
        fighter(Normal, 90, &["Hunker Down", "Growl"]),
    );
    let ev = play(&mut b, 1, 0);
    assert!(ev.contains(&E::Protected { side: 1 }));
    assert!(damage_to(&ev, 1).is_empty(), "Peck is blocked");
    play(&mut b, 1, 1);
    let ev = play(&mut b, 0, 0);
    assert!(ev.contains(&E::Protected { side: 1 }));
    assert_eq!(damage_to(&ev, 1).len(), 1, "Fence Phase goes through");
}
