//! Battle stats: species base stats, per-chicken IVs and nature, and the level formulas.
//! Stat arrays are `[HP, Attack, Defense, Sp. Atk, Sp. Def, Speed]`.

use crate::rng::{Rng, seed_from};
use mumina_protocol::PublicKeyBytes;
use mumina_protocol::coop::{Chicken, Stat};

pub const BASE: [u16; 6] = [60, 70, 55, 55, 55, 75];
const IV_SALT: u64 = 0x4956_5300_0000_0000;
const NATURE_SALT: u64 = 0x4E41_5400_0000_0000;

/// The stats a nature can raise or lower, in nature order.
const NATURE_STATS: [Stat; 5] = [
    Stat::Attack,
    Stat::Defense,
    Stat::SpAttack,
    Stat::SpDefense,
    Stat::Speed,
];

/// Nature `n` raises `NATURE_STATS[n / 5]` and lowers `NATURE_STATS[n % 5]`.
pub const NATURES: [&str; 25] = [
    "Plucky", "Scrappy", "Feisty", "Peckish", "Burly", // +Attack
    "Fluffy", "Broody", "Stout", "Puffed", "Nesting", // +Defense
    "Clever", "Curious", "Dreamy", "Witty", "Pensive", // +Sp. Atk
    "Mellow", "Prim", "Wary", "Cozy", "Dozy", // +Sp. Def
    "Flighty", "Skittish", "Peppy", "Frantic", "Clucky", // +Speed
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nature {
    pub name: &'static str,
    pub up: Option<Stat>,
    pub down: Option<Stat>,
}

impl Nature {
    /// Nature number `n` (taken modulo 25).
    #[must_use]
    pub fn from_index(n: usize) -> Self {
        let n = n % NATURES.len();
        let (up, down) = (n / 5, n % 5);
        let (up, down) = if up == down {
            (None, None)
        } else {
            (Some(NATURE_STATS[up]), Some(NATURE_STATS[down]))
        };
        Self {
            name: NATURES[n],
            up,
            down,
        }
    }

    /// Percent multiplier for `stat`: 110, 100 or 90.
    #[must_use]
    pub fn percent(&self, stat: Stat) -> u32 {
        if self.up == Some(stat) {
            110
        } else if self.down == Some(stat) {
            90
        } else {
            100
        }
    }
}

/// Individual values 0..=31, fixed per identity.
#[must_use]
pub fn ivs(pubkey: &PublicKeyBytes) -> [u8; 6] {
    let mut rng = Rng::new(seed_from(pubkey, IV_SALT));
    std::array::from_fn(|_| rng.below(32) as u8)
}

#[must_use]
pub fn nature(pubkey: &PublicKeyBytes) -> Nature {
    Nature::from_index(Rng::new(seed_from(pubkey, NATURE_SALT)).below(25) as usize)
}

/// Extra HP that keeps fights between equals at several turns once moves get strong.
const fn stamina(level: u32) -> u32 {
    let ramp = if level < 16 {
        level.saturating_sub(4)
    } else {
        12
    };
    level * ramp / 6
}

/// Stats at `level` for these IVs and nature (integer floors throughout).
#[must_use]
pub fn stats_at(level: u8, ivs: [u8; 6], nature: &Nature) -> [u16; 6] {
    let level = u32::from(level);
    let core = |i: usize| (2 * u32::from(BASE[i]) + u32::from(ivs[i].min(31))) * level / 100;
    std::array::from_fn(|i| {
        let value = match i.checked_sub(1) {
            None => core(0) + level + 10 + stamina(level),
            Some(s) => (core(i) + 5) * nature.percent(NATURE_STATS[s]) / 100,
        };
        value as u16
    })
}

/// The chicken's current stats, `None` while it is an egg.
#[must_use]
pub fn stats(chicken: &Chicken) -> Option<[u16; 6]> {
    let level = chicken.level()?;
    Some(stats_at(
        level,
        ivs(&chicken.pubkey),
        &nature(&chicken.pubkey),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::coop::{HATCH_SECS, LEVEL_SECS};

    #[test]
    fn formula_matches_known_values() {
        let adamant_like = Nature::from_index(2); // +Attack -Sp. Atk
        assert_eq!(adamant_like.up, Some(Stat::Attack));
        assert_eq!(adamant_like.down, Some(Stat::SpAttack));
        // HP (120+31)*50/100 = 75, +60 +100; Atk (85+5)*1.1 = 99; Def (70+5) = 75;
        // SpA 75*0.9 = 67.5 -> 67; Spe (181*50/100 = 90) + 5 = 95.
        assert_eq!(
            stats_at(50, [31; 6], &adamant_like),
            [235, 99, 75, 67, 75, 95]
        );
        let neutral = Nature::from_index(0);
        assert_eq!(neutral.up, None);
        assert_eq!(
            stats_at(100, [31; 6], &neutral),
            [461, 176, 146, 146, 146, 186]
        );
        assert_eq!(stats_at(1, [0; 6], &neutral), [12, 6, 6, 6, 6, 6]);
        let slow = Nature::from_index(4); // +Atk -Spe
        assert_eq!(stats_at(100, [31; 6], &slow)[5], 167);
    }

    #[test]
    fn natures_cover_every_pair() {
        let mut seen = std::collections::HashSet::new();
        for n in 0..25 {
            let nat = Nature::from_index(n);
            assert_eq!(nat.up.is_none(), n % 6 == 0);
            assert_eq!(nat.up.is_none(), nat.down.is_none());
            assert_ne!(nat.up.zip(nat.down).map(|(u, d)| u == d), Some(true));
            assert!(seen.insert(nat.name));
        }
    }

    #[test]
    fn ivs_and_nature_are_deterministic() {
        let (a, b) = ([7u8; 32], [8u8; 32]);
        assert_eq!(ivs(&a), ivs(&a));
        assert_eq!(nature(&a), nature(&a));
        assert!(ivs(&a).iter().all(|&iv| iv <= 31));
        let differ = (0..32u8).any(|i| ivs(&[i; 32]) != ivs(&b));
        assert!(differ);
        let natures: std::collections::HashSet<_> =
            (0..=255u8).map(|i| nature(&[i; 32]).name).collect();
        assert!(natures.len() > 15);
    }

    #[test]
    fn eggs_have_no_stats_and_stats_grow() {
        let mut c = Chicken {
            pubkey: [3; 32],
            ..Chicken::default()
        };
        assert_eq!(stats(&c), None);
        c.online_secs = HATCH_SECS;
        let low = stats(&c).unwrap();
        c.online_secs = HATCH_SECS + 99 * LEVEL_SECS;
        let high = stats(&c).unwrap();
        assert!(low.iter().zip(high).all(|(l, h)| *l < h));
    }
}
