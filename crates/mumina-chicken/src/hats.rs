//! Hat catalog and drops. Ids are indices into [`HATS`] (append-only).

use crate::rng::Rng;
use mumina_protocol::coop::HatId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Legendary,
}

impl Rarity {
    pub const ALL: [Self; 4] = [Self::Common, Self::Uncommon, Self::Rare, Self::Legendary];

    /// Chance in percent that a drop is of this rarity (sums to 100).
    #[must_use]
    pub const fn weight(self) -> u64 {
        match self {
            Self::Common => 60,
            Self::Uncommon => 28,
            Self::Rare => 10,
            Self::Legendary => 2,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Uncommon => "Uncommon",
            Self::Rare => "Rare",
            Self::Legendary => "Legendary",
        }
    }

    /// UI colour `0xRRGGBB`.
    #[must_use]
    pub const fn color(self) -> u32 {
        match self {
            Self::Common => 0x9A_A0_A8,
            Self::Uncommon => 0x3F_B9_50,
            Self::Rare => 0x3A_7B_E8,
            Self::Legendary => 0xF0_B0_20,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hat {
    pub name: &'static str,
    pub rarity: Rarity,
}

const fn hat(name: &'static str, rarity: Rarity) -> Hat {
    Hat { name, rarity }
}

/// Every hat; the index is its [`HatId`]. Append only.
pub static HATS: &[Hat] = &[
    hat("Party Hat", Rarity::Common),
    hat("Beanie", Rarity::Common),
    hat("Baseball Cap", Rarity::Common),
    hat("Bucket Hat", Rarity::Common),
    hat("Bow", Rarity::Common),
    hat("Eggshell Cap", Rarity::Common),
    hat("Top Hat", Rarity::Uncommon),
    hat("Cowboy Hat", Rarity::Uncommon),
    hat("Chef Hat", Rarity::Uncommon),
    hat("Flower Crown", Rarity::Uncommon),
    hat("Beret", Rarity::Uncommon),
    hat("Fez", Rarity::Uncommon),
    hat("Propeller Cap", Rarity::Uncommon),
    hat("Sombrero", Rarity::Rare),
    hat("Pirate Hat", Rarity::Rare),
    hat("Viking Helmet", Rarity::Rare),
    hat("Wizard Hat", Rarity::Rare),
    hat("Tiara", Rarity::Rare),
    hat("Crown", Rarity::Legendary),
    hat("Halo", Rarity::Legendary),
];

/// Chance in percent that a correct Draw & Guess guess drops a hat.
pub const HAT_DROP_PERCENT: u64 = 25;

#[must_use]
pub fn hat_info(id: HatId) -> Option<&'static Hat> {
    HATS.get(usize::from(id))
}

/// The hat's display name; unknown ids are a "Mystery Hat".
#[must_use]
pub fn hat_name(id: HatId) -> &'static str {
    hat_info(id).map_or("Mystery Hat", |h| h.name)
}

/// A hat drop for a correct guess: `None` most of the time (see [`HAT_DROP_PERCENT`]).
pub fn roll_hat(rng: &mut Rng) -> Option<HatId> {
    rng.chance(HAT_DROP_PERCENT).then(|| random_hat(rng))
}

/// A random hat: pick a rarity by weight, then a hat of that rarity uniformly.
pub fn random_hat(rng: &mut Rng) -> HatId {
    let mut roll = rng.below(100);
    let rarity = Rarity::ALL
        .into_iter()
        .find(|r| {
            let hit = roll < r.weight();
            roll = roll.saturating_sub(r.weight());
            hit
        })
        .unwrap_or(Rarity::Common);
    let of_rarity = || {
        HATS.iter()
            .enumerate()
            .filter(move |(_, h)| h.rarity == rarity)
    };
    let count = of_rarity().count() as u64;
    let pick = rng.below(count.max(1)) as usize;
    of_rarity().nth(pick).map_or(0, |(id, _)| id as HatId)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_and_names() {
        assert_eq!(HATS.len(), 20);
        assert_eq!(hat_name(0), "Party Hat");
        assert_eq!(hat_name(19), "Halo");
        assert_eq!(hat_name(200), "Mystery Hat");
        assert_eq!(Rarity::ALL.iter().map(|r| r.weight()).sum::<u64>(), 100);
        for r in Rarity::ALL {
            assert!(HATS.iter().any(|h| h.rarity == r), "{r:?} has hats");
        }
    }

    #[test]
    fn drops_follow_weights() {
        let mut rng = Rng::new(42);
        let rolls = 200_000u32;
        let mut drops = 0u32;
        let mut by_rarity = [0u32; 4];
        let mut by_hat = [0u32; 20];
        for _ in 0..rolls {
            if let Some(id) = roll_hat(&mut rng) {
                drops += 1;
                let hat = hat_info(id).expect("valid id");
                by_rarity[Rarity::ALL.iter().position(|r| *r == hat.rarity).unwrap()] += 1;
                by_hat[usize::from(id)] += 1;
            }
        }
        let drop_pct = f64::from(drops) * 100.0 / f64::from(rolls);
        assert!((drop_pct - 25.0).abs() < 0.6, "drop rate {drop_pct}");
        for (i, r) in Rarity::ALL.iter().enumerate() {
            let pct = f64::from(by_rarity[i]) * 100.0 / f64::from(drops);
            assert!((pct - r.weight() as f64).abs() < 1.0, "{r:?} {pct}");
        }
        assert!(by_hat.iter().all(|&n| n > 0), "every hat drops: {by_hat:?}");
    }
}
