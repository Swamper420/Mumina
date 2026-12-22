//! The Coop League: the fixed ladder of trainers, one badge each. Append-only (badges are bits
//! by index), at most 32 entries.

use crate::ai::Skill;
use mumina_protocol::coop::{Chicken, HatId, MAX_MOVES, MoveId};

/// A league trainer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trainer {
    pub name: &'static str,
    pub title: &'static str,
    /// Said before the fight.
    pub quote: &'static str,
    pub badge: &'static str,
    pub chicken: &'static str,
    pub level: u8,
    /// Feather colour, which sets the type.
    pub color: u32,
    pub breed: u8,
    pub hat: Option<HatId>,
    pub moves: [MoveId; MAX_MOVES],
    pub skill: Skill,
    /// Its identity (IVs and nature), picked for a fair fight at its level.
    pub(crate) seed: u64,
}

/// The Coop League in ladder order: beating trainer `i` unlocks trainer `i + 1`.
/// The tests spell out each trainer's type and moves by name.
pub const TRAINERS: &[Trainer] = &[
    Trainer {
        name: "Farmer Greta",
        title: "Gatekeeper of the yard",
        quote: "Mind the puddles. And my hen.",
        badge: "Muddy Boot",
        chicken: "Clementine",
        level: 4,
        color: 0xF4_F1_EA,
        breed: 0,
        hat: None,
        moves: [0, 1, 2, 3],
        skill: Skill::Novice,
        seed: 29,
    },
    Trainer {
        name: "Captain Puddles",
        title: "Admiral of the duck pond",
        quote: "The ducks voted. I'm still in charge.",
        badge: "Rubber Anchor",
        chicken: "Bilge",
        level: 9,
        color: 0x3A_6F_D8,
        breed: 3,
        hat: Some(14),
        moves: [8, 5, 10, 3],
        skill: Skill::Novice,
        seed: 3,
    },
    Trainer {
        name: "Nana Clover",
        title: "Terror of the allotment",
        quote: "Sit down, dear. This won't take long.",
        badge: "Prize Marrow",
        chicken: "Dandelion",
        level: 15,
        color: 0x4F_A8_3D,
        breed: 1,
        hat: Some(9),
        moves: [22, 12, 24, 25],
        skill: Skill::Steady,
        seed: 28,
    },
    Trainer {
        name: "Sparky Odom",
        title: "Unlicensed electrician",
        quote: "It's only live if you touch it.",
        badge: "Blown Fuse",
        chicken: "Fusebox",
        level: 22,
        color: 0xF2_C2_30,
        breed: 4,
        hat: Some(12),
        moves: [17, 27, 20, 24],
        skill: Skill::Steady,
        seed: 18,
    },
    Trainer {
        name: "Chef Paprika",
        title: "Owner of a strictly vegetarian grill",
        quote: "Relax. Tonight's special is aubergine.",
        badge: "Golden Whisk",
        chicken: "Cayenne",
        level: 30,
        color: 0xD8_35_2A,
        breed: 2,
        hat: Some(8),
        moves: [7, 33, 40, 15],
        skill: Skill::Steady,
        seed: 49,
    },
    Trainer {
        name: "Nils Frostbeak",
        title: "Keeper of the walk-in freezer",
        quote: "Close the door. You're letting the cold out.",
        badge: "Lost Mitten",
        chicken: "Popsicle",
        level: 38,
        color: 0x3F_C1_C9,
        breed: 7,
        hat: Some(1),
        moves: [48, 51, 46, 35],
        skill: Skill::Sharp,
        seed: 23,
    },
    Trainer {
        name: "Coach Brunhilda",
        title: "Undefeated at the county fair",
        quote: "Feet apart! Beak up! Now cry about it!",
        badge: "Sweaty Headband",
        chicken: "Dumbbell",
        level: 47,
        color: 0xF0_8A_24,
        breed: 5,
        hat: Some(15),
        moves: [58, 38, 66, 39],
        skill: Skill::Steady,
        seed: 14,
    },
    Trainer {
        name: "Professor Stenchworth",
        title: "Doctor of applied compost",
        quote: "Breathe in. That's tenure you're smelling.",
        badge: "Clothes Peg",
        chicken: "Petri",
        level: 56,
        color: 0xA4_5B_D6,
        breed: 6,
        hat: Some(10),
        moves: [50, 30, 85, 36],
        skill: Skill::Sharp,
        seed: 36,
    },
    Trainer {
        name: "Mortimer Roost",
        title: "Night watchman since 1874",
        quote: "Nobody ever checks if I went home.",
        badge: "Cold Lantern",
        chicken: "Whisper",
        level: 66,
        color: 0x50_30_7A,
        breed: 11,
        hat: Some(6),
        moves: [43, 90, 28, 81],
        skill: Skill::Sharp,
        seed: 54,
    },
    Trainer {
        name: "Madame Yolanda",
        title: "Reads tea leaves and your next move",
        quote: "You will lose. Or win. The yolk is runny.",
        badge: "Cracked Crystal",
        chicken: "Omen",
        level: 77,
        color: 0xC9_4F_C0,
        breed: 9,
        hat: Some(16),
        moves: [76, 96, 53, 35],
        skill: Skill::Sharp,
        seed: 31,
    },
    Trainer {
        name: "Reynard Foxley",
        title: "Definitely a chicken farmer",
        quote: "I adore chickens. As friends, naturally.",
        badge: "Henhouse Key",
        chicken: "Not A Fox",
        level: 88,
        color: 0x26_22_2A,
        breed: 10,
        hat: Some(7),
        moves: [88, 84, 23, 31],
        skill: Skill::Sharp,
        seed: 8,
    },
    Trainer {
        name: "Queen Philippa IX",
        title: "Ruler of the roost",
        quote: "One does not cluck at the crown.",
        badge: "Golden Wishbone",
        chicken: "Her Eggcellency",
        level: 100,
        color: 0xF0_7A_AE,
        breed: 8,
        hat: Some(18),
        moves: [106, 108, 59, 25],
        skill: Skill::Sharp,
        seed: 15,
    },
];

/// Whether `me` may fight trainer `id`: the first one, or every trainer before it is beaten.
#[must_use]
pub fn league_unlocked(me: &Chicken, id: u8) -> bool {
    let badges = me.career.map_or(0, |c| c.badges);
    usize::from(id) < TRAINERS.len() && (0..id).all(|i| badges & (1 << i) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::{Category, MOVES};
    use crate::types::Element::{self, *};
    use crate::types::element_of;
    use mumina_protocol::coop::{Career, MAX_CHICKEN_NAME_CHARS};
    use std::collections::HashSet;

    type Row = (
        &'static str,
        Element,
        &'static str,
        [&'static str; MAX_MOVES],
    );

    /// Frozen: append new trainers, never change what a badge bit means.
    #[rustfmt::skip]
    const LADDER: [Row; 12] = [
        ("Farmer Greta", Normal, "Classic Hen", ["Peck", "Growl", "Wing Slap", "Dust Bath"]),
        ("Captain Puddles", Water, "Bantam", ["Puddle Splash", "Quick Scurry", "Wing Buffet", "Dust Bath"]),
        ("Nana Clover", Grass, "Silkie", ["Grain Gulp", "Mud Kick", "Crest Butt", "Fluff Up"]),
        ("Sparky Odom", Electric, "Frizzle", ["Zap Peck", "Static Ruffle", "Iron Beak", "Crest Butt"]),
        ("Chef Paprika", Fire, "Rooster", ["Cinder Peck", "Hot Coals", "Raptor Claw", "Spur Kick"]),
        ("Nils Frostbeak", Ice, "Cochin", ["Hailstorm Flap", "Locust Swarm", "Thundercluck", "Meditative Brood"]),
        ("Coach Brunhilda", Fighting, "Naked Neck", ["Henhouse Brawl", "Draining Spur", "Fence Phase", "Chicken Dance"]),
        ("Professor Stenchworth", Poison, "Polish", ["Muck Bomb", "Foul Fumes", "Shell Shock", "Scheming Cluck"]),
        ("Mortimer Roost", Ghost, "Ayam Cemani", ["Ghostly Cackle", "Freezer Burn", "Lullaby Cluck", "Scarecrow Smash"]),
        ("Madame Yolanda", Psychic, "Araucana", ["Scrambled Brain", "Pond Deluge", "Moonrise Crow", "Meditative Brood"]),
        ("Reynard Foxley", Dark, "Sebright", ["Fox Raid", "Wet Hen Fury", "Shrill Squawk", "Perch"]),
        ("Queen Philippa IX", Fairy, "Phoenix", ["Golden Egg Blessing", "Mother Hen's Wrath", "Dawn Chorus", "Fluff Up"]),
    ];

    #[test]
    fn the_ladder_is_what_it_says() {
        assert_eq!(TRAINERS.len(), LADDER.len());
        for (t, (name, element, breed, moves)) in TRAINERS.iter().zip(LADDER) {
            assert_eq!(t.name, name);
            assert_eq!(element_of(t.color), element, "{name}");
            assert_eq!(crate::breeds::BREEDS[usize::from(t.breed)].name, breed);
            let real = t.moves.map(|id| MOVES[usize::from(id)].name);
            assert_eq!(real, moves, "{name}");
        }
    }

    #[test]
    fn trainers_are_legal_and_distinct() {
        assert!(TRAINERS.len() <= 32, "badges are bits of a u32");
        assert!(TRAINERS.is_sorted_by(|a, b| a.level < b.level));
        let (mut words, mut types, mut breeds) = (HashSet::new(), HashSet::new(), HashSet::new());
        for t in TRAINERS {
            for text in [t.name, t.title, t.quote, t.badge, t.chicken] {
                assert!(!text.is_empty() && words.insert(text), "{text}");
            }
            assert!(t.quote.len() <= 60 && t.title.len() <= 40, "{}", t.name);
            assert!(t.chicken.chars().count() <= MAX_CHICKEN_NAME_CHARS);
            assert!(types.insert(element_of(t.color)) && breeds.insert(t.breed));
            assert!(t.hat.is_none_or(|h| crate::hats::hat_info(h).is_some()));
            let moves = t.moves.map(|id| &MOVES[usize::from(id)]);
            assert_eq!(t.moves.iter().collect::<HashSet<_>>().len(), MAX_MOVES);
            for mv in moves {
                assert!(mv.min_level <= t.level, "{}: {}", t.name, mv.name);
            }
            let own = |m: &&crate::moves::Move| {
                m.element == element_of(t.color) && m.category != Category::Status
            };
            assert!(moves.iter().any(own), "{} attacks with its type", t.name);
        }
    }

    #[test]
    fn badges_unlock_the_next_trainer() {
        let mut me = Chicken::default();
        assert!(league_unlocked(&me, 0) && !league_unlocked(&me, 1));
        me.career = Some(Career {
            badges: 0b1011,
            ..Career::default()
        });
        assert!(league_unlocked(&me, 2) && !league_unlocked(&me, 3));
        me.career = Some(Career {
            badges: u32::MAX,
            ..Career::default()
        });
        assert!(league_unlocked(&me, 11));
        assert!(!league_unlocked(&me, 12) && !league_unlocked(&me, 255));
    }
}
