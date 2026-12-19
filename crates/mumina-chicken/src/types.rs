//! The 18 battle types, the standard modern type chart and feather colour -> type.

use mumina_protocol::coop::Effectiveness;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    Normal,
    Fire,
    Water,
    Grass,
    Electric,
    Ice,
    Fighting,
    Poison,
    Ground,
    Flying,
    Psychic,
    Bug,
    Rock,
    Ghost,
    Dragon,
    Dark,
    Steel,
    Fairy,
}

/// Every type, in chart order (`Element as usize`).
pub const ELEMENTS: [Element; 18] = {
    use Element::*;
    [
        Normal, Fire, Water, Grass, Electric, Ice, Fighting, Poison, Ground, Flying, Psychic, Bug,
        Rock, Ghost, Dragon, Dark, Steel, Fairy,
    ]
};

const NAMES: [&str; 18] = [
    "Normal", "Fire", "Water", "Grass", "Electric", "Ice", "Fighting", "Poison", "Ground",
    "Flying", "Psychic", "Bug", "Rock", "Ghost", "Dragon", "Dark", "Steel", "Fairy",
];

const COLORS: [u32; 18] = [
    0xA8A878, 0xF08030, 0x6890F0, 0x78C850, 0xF8D030, 0x98D8D8, 0xC03028, 0xA040A0, 0xE0C068,
    0xA890F0, 0xF85888, 0xA8B820, 0xB8A038, 0x705898, 0x7038F8, 0x705848, 0xB8B8D0, 0xEE99AC,
];

/// Attacker rows x defender columns, both in `ELEMENTS` order:
/// `+` super effective, `-` not very effective, `0` no effect, `.` neutral.
const CHART: [&[u8; 18]; 18] = [
    //  NFWGEIFPGFPBRGDDSF  (defender)
    b"............-0..-.", // Normal
    b".--+.+.....+-.-.+.", // Fire
    b".+--....+...+.-...", // Water
    b".-+-...-+-.-+.-.-.", // Grass
    b"..+--...0+....-...", // Electric
    b".--+.-..++....+.-.", // Ice
    b"+....+.-.---+0.++-", // Fighting
    b"...+...--...--..0+", // Poison
    b".+.-+..+.0.-+...+.", // Ground
    b"...+-.+....+-...-.", // Flying
    b"......++..-....0-.", // Psychic
    b".-.+..--.-+..-.+--", // Bug
    b".+...+-.-+.+....-.", // Rock
    b"0.........+..+.-..", // Ghost
    b"..............+.-0", // Dragon
    b"......-...+..+.-.-", // Dark
    b".--.-+......+...-+", // Steel
    b".-....+-......++-.", // Fairy
];

impl Element {
    #[must_use]
    pub const fn name(self) -> &'static str {
        NAMES[self as usize]
    }

    /// UI colour `0xRRGGBB`.
    #[must_use]
    pub const fn color(self) -> u32 {
        COLORS[self as usize]
    }
}

/// How well `attack` hits `defend`, in quarters (0, 2, 4 or 8).
#[must_use]
pub const fn effectiveness(attack: Element, defend: Element) -> Effectiveness {
    match CHART[attack as usize][defend as usize] {
        b'+' => 8,
        b'-' => 2,
        b'0' => 0,
        _ => 4,
    }
}

/// A chicken's type from its feather colour `0xRRGGBB` (HSV buckets).
#[must_use]
pub fn element_of(color: u32) -> Element {
    let [_, r, g, b] = color.to_be_bytes().map(f32::from);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let v = max / 255.0;
    if v < 0.20 {
        return Element::Dark;
    }
    let chroma = max - min;
    if chroma / max < 0.18 {
        return if v >= 0.70 {
            Element::Normal
        } else {
            Element::Steel
        };
    }
    let sector = if max == r {
        ((g - b) / chroma).rem_euclid(6.0)
    } else if max == g {
        (b - r) / chroma + 2.0
    } else {
        (r - g) / chroma + 4.0
    };
    let hue = sector * 60.0;
    match hue {
        h if !(15.0..345.0).contains(&h) => Element::Fire,
        h if h < 40.0 && v < 0.60 => Element::Ground,
        h if h < 40.0 => Element::Fighting,
        h if h < 70.0 => Element::Electric,
        h if h < 165.0 => Element::Grass,
        h if h < 200.0 => Element::Ice,
        h if h < 255.0 => Element::Water,
        h if h < 285.0 && v < 0.55 => Element::Ghost,
        h if h < 285.0 => Element::Poison,
        h if h < 320.0 => Element::Psychic,
        _ => Element::Fairy,
    }
}

#[cfg(test)]
mod tests {
    use super::Element::*;
    use super::*;

    #[test]
    fn chart_spot_checks() {
        let cases = [
            (Fire, Grass, 8),
            (Water, Fire, 8),
            (Normal, Ghost, 0),
            (Ground, Flying, 0),
            (Dragon, Fairy, 0),
            (Electric, Ground, 0),
            (Fighting, Ghost, 0),
            (Poison, Steel, 0),
            (Psychic, Dark, 0),
            (Ghost, Normal, 0),
            (Fire, Water, 2),
            (Grass, Steel, 2),
            (Fairy, Dragon, 8),
            (Steel, Fairy, 8),
            (Ice, Dragon, 8),
            (Bug, Fairy, 2),
            (Normal, Normal, 4),
            (Dark, Ghost, 8),
            (Ghost, Dark, 2),
        ];
        for (a, d, e) in cases {
            assert_eq!(effectiveness(a, d), e, "{a:?} -> {d:?}");
        }
    }

    /// The chart again, written per attacker as (super effective, not very effective, immune).
    #[test]
    fn chart_matches_independent_listing() {
        type Row = (
            Element,
            &'static [Element],
            &'static [Element],
            &'static [Element],
        );
        let rows: [Row; 18] = [
            (Normal, &[], &[Rock, Steel], &[Ghost]),
            (
                Fire,
                &[Grass, Ice, Bug, Steel],
                &[Fire, Water, Rock, Dragon],
                &[],
            ),
            (Water, &[Fire, Ground, Rock], &[Water, Grass, Dragon], &[]),
            (
                Grass,
                &[Water, Ground, Rock],
                &[Fire, Grass, Poison, Flying, Bug, Dragon, Steel],
                &[],
            ),
            (
                Electric,
                &[Water, Flying],
                &[Electric, Grass, Dragon],
                &[Ground],
            ),
            (
                Ice,
                &[Grass, Ground, Flying, Dragon],
                &[Fire, Water, Ice, Steel],
                &[],
            ),
            (
                Fighting,
                &[Normal, Ice, Rock, Dark, Steel],
                &[Poison, Flying, Psychic, Bug, Fairy],
                &[Ghost],
            ),
            (
                Poison,
                &[Grass, Fairy],
                &[Poison, Ground, Rock, Ghost],
                &[Steel],
            ),
            (
                Ground,
                &[Fire, Electric, Poison, Rock, Steel],
                &[Grass, Bug],
                &[Flying],
            ),
            (
                Flying,
                &[Grass, Fighting, Bug],
                &[Electric, Rock, Steel],
                &[],
            ),
            (Psychic, &[Fighting, Poison], &[Psychic, Steel], &[Dark]),
            (
                Bug,
                &[Grass, Psychic, Dark],
                &[Fire, Fighting, Poison, Flying, Ghost, Steel, Fairy],
                &[],
            ),
            (
                Rock,
                &[Fire, Ice, Flying, Bug],
                &[Fighting, Ground, Steel],
                &[],
            ),
            (Ghost, &[Psychic, Ghost], &[Dark], &[Normal]),
            (Dragon, &[Dragon], &[Steel], &[Fairy]),
            (Dark, &[Psychic, Ghost], &[Fighting, Dark, Fairy], &[]),
            (
                Steel,
                &[Ice, Rock, Fairy],
                &[Fire, Water, Electric, Steel],
                &[],
            ),
            (
                Fairy,
                &[Fighting, Dragon, Dark],
                &[Fire, Poison, Steel],
                &[],
            ),
        ];
        let mut counts = [0; 4];
        for (i, (a, se, nve, imm)) in rows.into_iter().enumerate() {
            assert_eq!(a, ELEMENTS[i]);
            for d in ELEMENTS {
                let want = if se.contains(&d) {
                    8
                } else if nve.contains(&d) {
                    2
                } else if imm.contains(&d) {
                    0
                } else {
                    4
                };
                assert_eq!(effectiveness(a, d), want, "{a:?} -> {d:?}");
                counts[match want {
                    8 => 0,
                    2 => 1,
                    0 => 2,
                    _ => 3,
                }] += 1;
            }
        }
        assert_eq!(counts, [51, 61, 8, 204]);
    }

    #[test]
    fn names_and_order() {
        for (i, e) in ELEMENTS.into_iter().enumerate() {
            assert_eq!(e as usize, i);
            assert_eq!(format!("{e:?}"), e.name());
        }
    }

    #[test]
    fn colour_buckets() {
        let cases = [
            (0x000000, Dark),
            (0x202020, Dark),
            (0xFFFFFF, Normal),
            (0xC0C0C0, Normal),
            (0x808080, Steel),
            (0xFF0000, Fire),
            (0xFF2010, Fire),
            (0xFF0030, Fire),
            (0x804010, Ground),
            (0xFF7F00, Fighting),
            (0xFFFF00, Electric),
            (0x00FF00, Grass),
            (0x00FFFF, Ice),
            (0x0000FF, Water),
            (0x400080, Ghost),
            (0x8000FF, Poison),
            (0xFF00FF, Psychic),
            (0xFF0080, Fairy),
        ];
        for (c, e) in cases {
            assert_eq!(element_of(c), e, "{c:06X}");
        }
        // Only the low 24 bits matter.
        assert_eq!(element_of(0xFF00_FF00), Grass);
    }
}
