//! Customisation helpers: the pattern palette and grid, growth and level features.

use mumina_protocol::coop::{MAX_LEVEL, PATTERN_BYTES, PATTERN_SIDE};

/// Pattern colours `0xRRGGBB`; pattern value `v` in 1..=15 is `PATTERN_PALETTE[v - 1]`.
pub const PATTERN_PALETTE: [u32; 15] = [
    0x1C_1C_22, // black
    0xFF_FF_FF, // white
    0xE0_2A_2A, // red
    0xFF_8C_1A, // orange
    0xFF_E0_3A, // yellow
    0x3C_B0_43, // green
    0x1F_B5_A8, // teal
    0x2F_6F_E0, // blue
    0x8A_3F_D1, // purple
    0xFF_7E_B6, // pink
    0x8B_5A_2B, // brown
    0x8C_8C_94, // grey
    0xD4_A0_17, // gold
    0x1F_2A_6B, // navy
    0x8F_D3_FF, // sky blue
];

/// Colour of pattern value `v` (`None` for 0 = transparent, or out of range).
#[must_use]
pub fn palette_color(v: u8) -> Option<u32> {
    PATTERN_PALETTE.get(usize::from(v).checked_sub(1)?).copied()
}

/// Pattern value at a grid cell (0 for an empty pattern or out-of-range coordinates).
#[must_use]
pub fn pattern_pixel(pattern: &[u8], x: usize, y: usize) -> u8 {
    if x >= PATTERN_SIDE || y >= PATTERN_SIDE || pattern.len() != PATTERN_BYTES {
        return 0;
    }
    let i = y * PATTERN_SIDE + x;
    let byte = pattern[i / 2];
    if i.is_multiple_of(2) {
        byte >> 4
    } else {
        byte & 0x0F
    }
}

/// Set a grid cell to `v & 0x0F`, allocating a blank `PATTERN_BYTES` pattern on first write.
/// Out-of-range coordinates are ignored.
pub fn set_pattern_pixel(pattern: &mut Vec<u8>, x: usize, y: usize, v: u8) {
    if x >= PATTERN_SIDE || y >= PATTERN_SIDE {
        return;
    }
    if pattern.len() != PATTERN_BYTES {
        pattern.clear();
        pattern.resize(PATTERN_BYTES, 0);
    }
    let i = y * PATTERN_SIDE + x;
    let byte = &mut pattern[i / 2];
    let v = v & 0x0F;
    *byte = if i.is_multiple_of(2) {
        (*byte & 0x0F) | (v << 4)
    } else {
        (*byte & 0xF0) | v
    };
}

/// Which grid cells (row-major) touch the body and head silhouette, the same at every level.
/// Cells outside it never show on the sprite.
#[must_use]
pub fn pattern_mask() -> [bool; PATTERN_SIDE * PATTERN_SIDE] {
    let mut mask = [false; PATTERN_SIDE * PATTERN_SIDE];
    for (i, cell) in mask.iter_mut().enumerate() {
        let (x, y) = ((i % PATTERN_SIDE) as f32, (i / PATTERN_SIDE) as f32);
        *cell = [0.1, 0.5, 0.9].iter().any(|dy| {
            [0.1, 0.5, 0.9]
                .iter()
                .any(|dx| crate::sprite::in_pattern_silhouette(x + dx, y + dy))
        });
    }
    mask
}

/// Sprite size factor: 0.45 at level 1 growing linearly to 1.0 at level 40, flat after.
#[must_use]
pub fn scale(level: u8) -> f32 {
    let l = f32::from(level.clamp(1, 40) - 1);
    0.45 + 0.55 * l / 39.0
}

/// Cosmetic features and the level that unlocks each.
pub const FEATURES: &[(u8, &str)] = &[
    (1, "Fluffy chick"),
    (3, "Comb"),
    (5, "Wattle"),
    (8, "Tail feathers"),
    (12, "Big comb"),
    (16, "Wing-tip feathers"),
    (20, "Leg spurs"),
    (25, "Sickle tail plume"),
    (30, "Head crest"),
    (40, "Golden beak and feet"),
    (50, "Sparkling eyes"),
    (60, "Neck hackle cape"),
    (75, "Shimmering aura"),
    (MAX_LEVEL, "Royal golden comb"),
];

/// True when a chicken of `level` has unlocked the feature of level `min`.
#[must_use]
pub const fn has(level: u8, min: u8) -> bool {
    level >= min
}

/// Names of the features unlocked at `level`.
pub fn features(level: u8) -> impl Iterator<Item = &'static str> {
    FEATURES
        .iter()
        .filter(move |(min, _)| has(level, *min))
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_round_trip() {
        let mut p = Vec::new();
        assert_eq!(pattern_pixel(&p, 3, 4), 0);
        set_pattern_pixel(&mut p, 40, 0, 5);
        assert!(p.is_empty(), "out of range writes do nothing");
        set_pattern_pixel(&mut p, 3, 4, 7);
        assert_eq!(p.len(), PATTERN_BYTES);
        assert_eq!(pattern_pixel(&p, 3, 4), 7);
        set_pattern_pixel(&mut p, 2, 4, 0x1F);
        assert_eq!(pattern_pixel(&p, 2, 4), 0x0F);
        assert_eq!(pattern_pixel(&p, 3, 4), 7, "neighbour nibble kept");
        set_pattern_pixel(&mut p, 31, 31, 15);
        assert_eq!(pattern_pixel(&p, 31, 31), 15);
        assert_eq!(pattern_pixel(&p, 32, 31), 0);
        assert_eq!(pattern_pixel(&p, 0, 99), 0);
        set_pattern_pixel(&mut p, 3, 4, 0);
        assert_eq!(pattern_pixel(&p, 3, 4), 0);
        assert_eq!(
            pattern_pixel(&[0xFF; 3], 0, 0),
            0,
            "malformed patterns read as blank"
        );
    }

    #[test]
    fn palette_is_distinct() {
        assert_eq!(palette_color(0), None);
        assert_eq!(palette_color(1), Some(PATTERN_PALETTE[0]));
        assert_eq!(palette_color(16), None);
        for (i, a) in PATTERN_PALETTE.iter().enumerate() {
            assert!(PATTERN_PALETTE[i + 1..].iter().all(|b| a != b));
        }
    }

    #[test]
    fn mask_covers_a_chicken_shape() {
        let mask = pattern_mask();
        let n = mask.iter().filter(|m| **m).count();
        assert!(n > 300 && n < 900, "{n} cells");
        assert!(!mask[0], "top-left corner is outside");
    }

    #[test]
    fn growth_and_features() {
        assert!((scale(1) - 0.45).abs() < 1e-6);
        assert!((scale(40) - 1.0).abs() < 1e-6);
        assert!((scale(100) - 1.0).abs() < 1e-6);
        assert!(scale(20) > scale(10));
        assert_eq!(features(1).count(), 1);
        assert_eq!(features(MAX_LEVEL).count(), FEATURES.len());
        assert!(features(12).any(|f| f == "Big comb"));
        assert!(has(5, 5) && !has(4, 5));
    }
}
