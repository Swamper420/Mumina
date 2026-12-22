//! Server-played opponents: three wild chickens that re-roll after every solo battle, and the
//! trainers of the Coop League ([`crate::league`]).
//!
//! Both sides derive the same foes from [`Chicken`] alone, so an [`Encounter`] is only an index.

use crate::ai::Skill;
use crate::breeds::BREEDS;
use crate::hats::HATS;
pub use crate::league::{TRAINERS, Trainer, league_unlocked};
use crate::moves::{Category, Effect, MOVES, Move};
use crate::rng::{Rng, seed_from};
use crate::stats::{ivs, nature, stats_at};
use crate::types::{Element, effectiveness, element_of};
use mumina_protocol::PublicKeyBytes;
use mumina_protocol::coop::{
    Career, Chicken, EGG_SECS, Encounter, MAX_LEVEL, MAX_MOVES, MoveId, xp_at_level,
};

const WILD_SALT: u64 = 0x5749_4C44_0000_0000;

/// A chicken the server plays, ready for `Combatant::from_chicken`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foe {
    /// Who the player faces: a trainer's name, or "Wild chicken".
    pub owner: &'static str,
    pub chicken: Chicken,
    pub level: u8,
    pub skill: Skill,
}

fn npc(name: &str, pubkey: PublicKeyBytes, level: u8, color: u32) -> Chicken {
    Chicken {
        pubkey,
        name: name.into(),
        online_secs: EGG_SECS,
        color,
        learned_level: level,
        career: Some(Career {
            xp: xp_at_level(level),
            ..Career::default()
        }),
        ..Chicken::default()
    }
}

/// A random identity, which sets IVs and nature.
fn identity(rng: &mut Rng) -> PublicKeyBytes {
    let mut pubkey = [0u8; 32];
    for chunk in pubkey.chunks_mut(8) {
        chunk.copy_from_slice(&rng.next_u64().to_le_bytes());
    }
    pubkey
}

/// How strong an identity's IVs and nature make it (its stat total at level 100).
pub(crate) fn build(pubkey: &PublicKeyBytes) -> i32 {
    let stats = stats_at(MAX_LEVEL, ivs(pubkey), &nature(pubkey));
    stats.iter().map(|&s| i32::from(s)).sum()
}

/// Trainer number `id` of the league.
#[must_use]
pub fn league_foe(id: u8) -> Option<Foe> {
    let t = TRAINERS.get(usize::from(id))?;
    let pubkey = identity(&mut Rng::new(t.seed));
    let mut chicken = npc(t.chicken, pubkey, t.level, t.color);
    chicken.breed = t.breed;
    chicken.hat = t.hat;
    chicken.moves = t.moves.to_vec();
    Some(Foe {
        owner: t.name,
        chicken,
        level: t.level,
        skill: t.skill,
    })
}

#[rustfmt::skip]
const NAMES: [&str; 48] = [
    "Drumlin", "Pecksworth", "Yolko", "Henrietta", "Scratch", "Dumpling", "Feathers", "Bawk",
    "Biscuit", "Gravel", "Mabel", "Thistle", "Cluckles", "Sir Pecks", "Beaky", "Pip",
    "Marigold", "Rusty", "Wobbles", "Egbert", "Shelly", "Barnaby", "Tuppence", "Hazel",
    "Mudge", "Bramble", "Captain Fluff", "Olive", "Crumbs", "Gertie", "Flapjack", "Nettle",
    "Pudding", "Old Bess", "Turnip", "Ruckus", "Pebble", "Mildred", "Waffles", "Hopscotch",
    "Squawkins", "Truffle", "Beanpole", "Doris", "Stumpy", "Parsnip", "Kevin", "Moth",
];

/// One feather colour per type a chicken can have.
pub(crate) const COLORS: [u32; 14] = [
    0xF4_F1_EA, 0x8C_8C_96, 0x26_22_2A, 0xD8_35_2A, 0x8B_5A_2B, 0xF0_8A_24, 0xF2_C2_30, 0x4F_A8_3D,
    0x3F_C1_C9, 0x3A_6F_D8, 0x50_30_7A, 0xA4_5B_D6, 0xC9_4F_C0, 0xF0_7A_AE,
];

/// Below this level chickens may know nothing but Peck, so wild ones never resist it.
const PECK_LEVELS: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Easy,
    Even,
    Hard,
}

impl Tier {
    /// The foe's level for a player of level `l`, before clamping.
    fn level(self, l: u8) -> i32 {
        let l = i32::from(l);
        match self {
            Self::Easy if l < 4 => l,
            Self::Easy => l - 1 - l / 50,
            Self::Even => l,
            // A level is a big step for a chicken with two or three moves.
            Self::Hard if l < 4 => l,
            Self::Hard => l + 1 + l / 40,
        }
    }

    /// Weak moves and few of them leave young players less room to outsmart anyone.
    const fn skill(self, l: u8) -> Skill {
        match (self, l) {
            (Self::Easy, _) | (Self::Even, ..8) | (Self::Hard, 4..12) => Skill::Novice,
            (Self::Even, _) | (Self::Hard, 12..25) => Skill::Steady,
            (Self::Hard, _) => Skill::Sharp,
        }
    }

    /// The build to look for, relative to the player's own (see [`build`]): this evens out
    /// lucky and unlucky identities. At the level cap it also stands in for `missing` levels.
    /// Below level 10 a stat point is a tenth of the whole, so there it only takes some away.
    const fn build(self, l: u8, missing: i32) -> i32 {
        match self {
            Self::Hard if l >= 4 && l < 10 => -30,
            Self::Easy => -60,
            Self::Even => 0,
            Self::Hard => 60 + 20 * missing,
        }
    }

    /// Which part of its attacks, best first, it picks from (percent), and how many it knows.
    /// Young players choose from few offers, so their foes don't get the pick of the crop.
    fn attacks(self, l: u8) -> (usize, usize, usize) {
        let l = usize::from(l);
        match self {
            Self::Easy => (30, 80, 2),
            Self::Even if l > 90 => (0, 20, 3),
            Self::Even => (
                25usize.saturating_sub(2 * l),
                90usize.saturating_sub(3 * l).max(35),
                3,
            ),
            Self::Hard if l < 10 => (50 - 3 * l, 95 - 2 * l, 3),
            Self::Hard if l > 90 => (0, 10, 3),
            Self::Hard => (
                40usize.saturating_sub(3 * l),
                95usize.saturating_sub(2 * l).max(45),
                3,
            ),
        }
    }
}

/// The wild chickens `me` can fight now (weaker, even, stronger); empty while an egg.
#[must_use]
pub fn wild_foes(me: &Chicken) -> Vec<Foe> {
    let (Some(my_level), Some(career)) = (me.level(), me.career) else {
        return Vec::new();
    };
    let salt = WILD_SALT ^ u64::from(career.solo_battles);
    let mut rng = Rng::new(seed_from(&me.pubkey, salt));
    let mine = build(&me.pubkey);
    // Drawn without putting back, so the trio never shares a name, a type or a breed.
    let mut names = NAMES.to_vec();
    let mut breeds: Vec<u8> = (0..BREEDS.len() as u8).collect();
    let mut colors = COLORS.to_vec();
    if my_level < PECK_LEVELS {
        colors.retain(|&c| peck_against(c) >= 4);
    }
    [Tier::Easy, Tier::Even, Tier::Hard]
        .into_iter()
        .map(|tier| {
            let wanted = tier.level(my_level);
            let color = if tier == Tier::Easy && my_level < 4 {
                // The first fights should be won: a type that Peck is super effective against.
                let soft = |c: &u32| peck_against(*c) > 4;
                let mut soft: Vec<u32> = colors.iter().copied().filter(soft).collect();
                let color = draw(&mut soft, &mut rng);
                colors.retain(|&c| c != color);
                color
            } else {
                draw(&mut colors, &mut rng)
            };
            let level = wanted.clamp(1, i32::from(MAX_LEVEL)) as u8;
            let ideal = mine + tier.build(my_level, (wanted - i32::from(level)).max(0));
            let pubkey = (0..12)
                .map(|_| identity(&mut rng))
                .min_by_key(|key| (build(key) - ideal).abs())
                .unwrap_or_default();
            let mut chicken = npc(draw(&mut names, &mut rng), pubkey, level, color);
            chicken.breed = draw(&mut breeds, &mut rng);
            chicken.hat = rng.chance(25).then(|| rng.below(HATS.len() as u64) as u8);
            chicken.moves = wild_moves(level, element_of(color), tier, &mut rng);
            Foe {
                owner: "Wild chicken",
                chicken,
                level,
                skill: tier.skill(my_level),
            }
        })
        .collect()
}

fn peck_against(color: u32) -> u8 {
    effectiveness(Element::Flying, element_of(color))
}

fn draw<T>(from: &mut Vec<T>, rng: &mut Rng) -> T {
    from.swap_remove(rng.below(from.len() as u64) as usize)
}

/// A rough worth of an attack for ordering: average damage, same-type bonus included.
pub(crate) fn worth(mv: &Move, own: Element) -> u32 {
    let accuracy = if mv.accuracy == 0 { 100 } else { mv.accuracy };
    let percent = match mv.effect {
        Effect::MultiHit => 310,
        Effect::Charge => 55,
        Effect::Sacrifice => 20,
        Effect::HpPower => 70,
        Effect::Drain | Effect::SureCrit => 130,
        Effect::Ailment(..) | Effect::Foe(..) | Effect::Flinch(_) => 110,
        _ => 100,
    };
    let stab = if mv.element == own { 3 } else { 2 };
    u32::from(mv.power) * u32::from(accuracy) * percent * stab / 2
}

/// Up to four moves of `level`: an attack of its own type when there is one, attacks of other
/// types, and status moves for the rest.
fn wild_moves(level: u8, own: Element, tier: Tier, rng: &mut Rng) -> Vec<MoveId> {
    // One-hit KOs and blowing itself up make for a poor wild encounter.
    let known = (0..MOVES.len() as MoveId).filter(|&id| {
        let mv = &MOVES[usize::from(id)];
        mv.min_level <= level && !matches!(mv.effect, Effect::Ohko | Effect::Sacrifice)
    });
    let is_attack = |id: &MoveId| MOVES[usize::from(*id)].category != Category::Status;
    let (mut attacks, mut tricks): (Vec<_>, Vec<_>) = known.partition(is_attack);
    attacks.sort_by_key(|&id| std::cmp::Reverse(worth(&MOVES[usize::from(id)], own)));
    let (from, to, count) = tier.attacks(level);
    // A random one from the tier's part of `pool`.
    let pick = |pool: &[MoveId], rng: &mut Rng| {
        let n = pool.len();
        let start = (n * from / 100).min(n.checked_sub(1)?);
        let end = (n * to).div_ceil(100).clamp(start + 1, n);
        Some(pool[start + rng.below((end - start) as u64) as usize])
    };
    let element = |id: MoveId| MOVES[usize::from(id)].element;
    let mut moves: Vec<MoveId> = Vec::with_capacity(MAX_MOVES);
    let stab: Vec<MoveId> = attacks
        .iter()
        .copied()
        .filter(|&m| element(m) == own)
        .collect();
    moves.extend(pick(&stab, rng));
    while moves.len() < count {
        let pool: Vec<MoveId> = attacks
            .iter()
            .copied()
            .filter(|&m| moves.iter().all(|&k| element(k) != element(m)))
            .collect();
        let Some(id) = pick(&pool, rng) else { break };
        moves.push(id);
    }
    // No more moves than a player can have by then (a new one has two).
    let room = MAX_MOVES.min(usize::from(level) + usize::from(tier != Tier::Easy));
    moves.truncate(room);
    while moves.len() < room && !tricks.is_empty() {
        moves.push(draw(&mut tricks, rng));
    }
    moves
}

/// The foe of `encounter` for `me`, when it exists and is unlocked.
#[must_use]
pub fn foe_for(me: &Chicken, encounter: Encounter) -> Option<Foe> {
    me.level()?;
    match encounter {
        Encounter::Wild { slot } => {
            let mut foes = wild_foes(me);
            (usize::from(slot) < foes.len()).then(|| foes.swap_remove(usize::from(slot)))
        }
        Encounter::League { trainer } => {
            league_unlocked(me, trainer).then(|| league_foe(trainer))?
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::Combatant;
    use std::collections::HashSet;

    fn player(id: u8, level: u8, solo_battles: u32) -> Chicken {
        let mut c = npc("Me", [id; 32], level, 0);
        c.career.as_mut().unwrap().solo_battles = solo_battles;
        c
    }

    #[test]
    fn wild_trios_are_legal_varied_and_re_roll() {
        let mut names = HashSet::new();
        for level in 1..=MAX_LEVEL {
            for id in 0..8 {
                let me = player(id, level, u32::from(level) * 99);
                let foes = wild_foes(&me);
                assert_eq!(foes, wild_foes(&me), "derived on both ends");
                assert_eq!(foes.len(), 3);
                assert!(foes.is_sorted_by_key(|f| f.level));
                let distinct = |key: fn(&Foe) -> String| {
                    foes.iter().map(key).collect::<HashSet<_>>().len() == 3
                };
                assert!(distinct(|f| f.chicken.name.clone()));
                assert!(distinct(|f| format!("{:?}", element_of(f.chicken.color))));
                assert!(distinct(|f| f.chicken.breed.to_string()));
                for f in &foes {
                    assert_eq!(f.chicken.level(), Some(f.level));
                    assert!(Combatant::from_chicken(&f.chicken).is_some());
                    let moves = &f.chicken.moves;
                    assert!(!moves.is_empty() && moves.len() <= MAX_MOVES);
                    assert_eq!(moves.iter().collect::<HashSet<_>>().len(), moves.len());
                    let infos = || moves.iter().map(|&m| &MOVES[usize::from(m)]);
                    assert!(infos().all(|m| m.min_level <= f.level));
                    assert!(infos().any(|m| m.category != Category::Status));
                    names.insert(f.chicken.name.clone());
                }
                let next = player(id, level, u32::from(level) * 99 + 1);
                assert_ne!(foes, wild_foes(&next), "a new trio after every battle");
            }
        }
        assert_eq!(names.len(), NAMES.len());
        assert_eq!(NAMES.iter().collect::<HashSet<_>>().len(), NAMES.len());
        let types: HashSet<_> = COLORS.iter().map(|&c| element_of(c)).collect();
        assert_eq!(types.len(), COLORS.len());
        assert!(
            wild_foes(&Chicken::default()).is_empty(),
            "eggs don't fight"
        );
    }

    #[test]
    fn young_chickens_never_meet_a_foe_that_resists_peck() {
        for level in 1..PECK_LEVELS {
            for n in 0..200 {
                for f in wild_foes(&player(3, level, n)) {
                    let own = element_of(f.chicken.color);
                    assert!(effectiveness(Element::Flying, own) >= 4);
                }
            }
        }
    }

    #[test]
    fn encounters_resolve() {
        let me = player(1, 10, 0);
        for slot in 0..3u8 {
            let foe = foe_for(&me, Encounter::Wild { slot }).unwrap();
            assert_eq!(foe, wild_foes(&me)[usize::from(slot)]);
        }
        assert_eq!(foe_for(&me, Encounter::Wild { slot: 3 }), None);
        let greta = foe_for(&me, Encounter::League { trainer: 0 }).unwrap();
        assert_eq!((greta.owner, greta.level), ("Farmer Greta", 4));
        assert_eq!(foe_for(&me, Encounter::League { trainer: 1 }), None);
        assert_eq!(league_foe(TRAINERS.len() as u8), None);
        let egg = Chicken::default();
        assert_eq!(foe_for(&egg, Encounter::League { trainer: 0 }), None);
        for id in 0..TRAINERS.len() as u8 {
            assert!(Combatant::from_chicken(&league_foe(id).unwrap().chicken).is_some());
        }
    }
}
