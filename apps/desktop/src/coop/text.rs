//! Pure text and colour formatting for the chickens page.

use mumina_client_core::chicken::{
    Category, Chicken, Element, HATCH_SECS, LEVEL_SECS, MAX_LEVEL, Nature, Stat, Status,
    element_of, level_for_xp, stat_name, xp_at_level, xp_to_next,
};

/// Preset feather colours, one per type a chicken can have.
pub const SWATCHES: [u32; 14] = [
    0xF4F1EA, 0x8C8C96, 0x26222A, 0xD8352A, 0x8B5A2B, 0xF08A24, 0xF2C230, 0x4FA83D, 0x3FC1C9,
    0x3A6FD8, 0x50307A, 0xA45BD6, 0xC94FC0, 0xF07AAE,
];

/// Stat row labels, in `stats()` order.
pub const STAT_NAMES: [&str; 6] = ["HP", "Attack", "Defense", "Sp. Atk", "Sp. Def", "Speed"];

/// The nature stat of each `stats()` index (HP has none).
pub const STAT_OF: [Option<Stat>; 6] = [
    None,
    Some(Stat::Attack),
    Some(Stat::Defense),
    Some(Stat::SpAttack),
    Some(Stat::SpDefense),
    Some(Stat::Speed),
];

/// `0xRRGGBB` as a Slint colour.
pub fn color(rgb: u32) -> slint::Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    slint::Color::from_rgb_u8(r, g, b)
}

/// A Slint colour as `0xRRGGBB` (alpha dropped).
pub fn rgb(c: slint::Color) -> u32 {
    u32::from_be_bytes([0, c.red(), c.green(), c.blue()])
}

/// "1 h 12 min", "5 min", "less than a minute" (minutes rounded up).
pub fn duration(secs: u64) -> String {
    let minutes = secs.div_ceil(60);
    match (minutes / 60, minutes % 60) {
        (0, 0) => "less than a minute".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Progress (0..=1) towards hatching or the next level, with its explanation. `online` is the
/// online time by now, which may run ahead of the chicken as last sent.
pub fn progress(me: &Chicken, online: u64) -> (f32, String) {
    match (me.level(), &me.career) {
        (None, _) => {
            let hatch = me.hatch_secs();
            let left = hatch.saturating_sub(online);
            let text = if left == 0 {
                "About to hatch".into()
            } else {
                format!("Hatches after {} more online", duration(left))
            };
            (1.0 - left as f32 / hatch as f32, text)
        }
        (Some(level), _) if level >= MAX_LEVEL => (1.0, "Highest level reached".into()),
        (Some(level), Some(career)) => (
            xp_into(career.xp, level) as f32 / xp_to_next(level) as f32,
            format!("{} to level {}", xp(career.xp), level + 1),
        ),
        // Servers without XP: levels come with online time.
        (Some(level), None) => {
            let next = HATCH_SECS + u64::from(level) * LEVEL_SECS;
            let left = next.saturating_sub(online);
            let text = if left == 0 {
                format!("About to reach level {}", level + 1)
            } else {
                format!("Level {} after {} more online", level + 1, duration(left))
            };
            (1.0 - left as f32 / LEVEL_SECS as f32, text)
        }
    }
}

fn xp_into(total: u32, level: u8) -> u32 {
    total.saturating_sub(xp_at_level(level))
}

/// "120 / 240 XP" within the level that `total` XP has reached.
pub fn xp(total: u32) -> String {
    let level = level_for_xp(total);
    if level >= MAX_LEVEL {
        return "Highest level reached".into();
    }
    format!("{} / {} XP", xp_into(total, level), xp_to_next(level))
}

/// "0:42" for a countdown in milliseconds (rounded up to whole seconds).
pub fn countdown(ms: u64) -> String {
    let secs = ms.div_ceil(1000);
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// "Lv 12" or "Egg".
pub fn level_label(level: Option<u8>) -> String {
    level.map_or_else(|| "Egg".into(), |l| format!("Lv {l}"))
}

/// "3W 1L".
pub fn record(wins: u32, losses: u32) -> String {
    format!("{wins}W {losses}L")
}

/// "Plucky (+Attack, −Sp. Atk)" or "Prim (neutral)".
pub fn nature(n: &Nature) -> String {
    match (n.up, n.down) {
        (Some(up), Some(down)) => {
            format!("{} (+{}, −{})", n.name, stat_name(up), stat_name(down))
        }
        _ => format!("{} (neutral)", n.name),
    }
}

/// How a feather colour reads, by the same buckets that decide the type.
pub fn feather_name(element: Element) -> &'static str {
    match element {
        Element::Normal => "White",
        Element::Steel => "Grey",
        Element::Dark => "Black",
        Element::Fire => "Red",
        Element::Ground => "Brown",
        Element::Fighting => "Orange",
        Element::Electric => "Yellow",
        Element::Grass => "Green",
        Element::Ice => "Cyan",
        Element::Water => "Blue",
        Element::Ghost => "Dark purple",
        Element::Poison => "Purple",
        Element::Psychic => "Magenta",
        Element::Fairy => "Pink",
        // Move-only types never come from a feather colour.
        _ => "Odd",
    }
}

/// "Red feathers: Fire type".
pub fn type_text(feathers: u32) -> String {
    let element = element_of(feathers);
    format!(
        "{} feathers: {} type",
        feather_name(element),
        element.name()
    )
}

pub fn category(c: Category) -> &'static str {
    match c {
        Category::Physical => "Physical",
        Category::Special => "Special",
        Category::Status => "Status",
    }
}

/// Power or accuracy, "—" for none (0).
pub fn figure(value: u8, suffix: &str) -> String {
    if value == 0 {
        "—".into()
    } else {
        format!("{value}{suffix}")
    }
}

/// Short status label and its colour.
pub fn status(s: Status) -> (&'static str, u32) {
    match s {
        Status::None => ("", 0),
        Status::Burn => ("BRN", 0xF08030),
        Status::Poison => ("PSN", 0xA040A0),
        Status::Paralysis => ("PAR", 0xF8D030),
        Status::Sleep => ("SLP", 0xA8A8A8),
        Status::Freeze => ("FRZ", 0x98D8D8),
    }
}

/// Short battle stage names, indexed like `Stat`.
pub const STAGE_NAMES: [&str; 7] = ["Atk", "Def", "SpA", "SpD", "Spe", "Acc", "Eva"];

/// Changed battle stages, e.g. "Atk +2  Spe −1" (indexed like `Stat`).
pub fn stages(stages: &[i8; 7]) -> String {
    stages
        .iter()
        .zip(STAGE_NAMES)
        .filter(|(s, _)| **s != 0)
        .map(|(s, name)| {
            if *s > 0 {
                format!("{name} +{s}")
            } else {
                format!("{name} −{}", s.unsigned_abs())
            }
        })
        .collect::<Vec<_>>()
        .join("  ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_client_core::chicken::{Career, EGG_SECS};
    use std::collections::HashSet;

    #[test]
    fn durations_round_up_to_minutes() {
        assert_eq!(duration(0), "less than a minute");
        assert_eq!(duration(1), "1 min");
        assert_eq!(duration(60), "1 min");
        assert_eq!(duration(61), "2 min");
        assert_eq!(duration(3600), "1 h");
        assert_eq!(duration(3600 + 12 * 60 - 30), "1 h 12 min");
    }

    /// Progress of a chicken without a career (an older server) after `secs` online.
    fn by_time(secs: u64) -> (f32, String) {
        let me = Chicken {
            online_secs: secs,
            ..Chicken::default()
        };
        progress(&me, secs)
    }

    #[test]
    fn without_xp_progress_follows_online_time() {
        assert_eq!(by_time(0), (0.0, "Hatches after 3 h more online".into()));
        let (p, text) = by_time(HATCH_SECS - 72 * 60);
        assert!(p > 0.5 && p < 1.0);
        assert_eq!(text, "Hatches after 1 h 12 min more online");
        let (p, text) = by_time(HATCH_SECS);
        assert_eq!(p, 0.0);
        assert_eq!(text, "Level 2 after 3 h more online");
        let (p, text) = by_time(HATCH_SECS + LEVEL_SECS + LEVEL_SECS / 2);
        assert!((p - 0.5).abs() < 1e-6);
        assert_eq!(text, "Level 3 after 1 h 30 min more online");
        assert_eq!(by_time(u64::MAX / 2), (1.0, "Highest level reached".into()));
        // The local clock runs past the level before the server says so.
        let me = Chicken {
            online_secs: HATCH_SECS,
            ..Chicken::default()
        };
        let (p, text) = progress(&me, HATCH_SECS + LEVEL_SECS + 9);
        assert_eq!((p, text.as_str()), (1.0, "About to reach level 2"));
    }

    #[test]
    fn with_a_career_progress_is_xp() {
        let mut me = Chicken {
            online_secs: 60,
            career: Some(Career::default()),
            ..Chicken::default()
        };
        assert_eq!(progress(&me, 120).1, "Hatches after 8 min more online");
        assert_eq!(progress(&me, EGG_SECS + 1), (1.0, "About to hatch".into()));
        me.online_secs = EGG_SECS;
        let at = |me: &mut Chicken, xp| {
            me.career.as_mut().unwrap().xp = xp;
            progress(me, u64::MAX / 2)
        };
        assert_eq!(at(&mut me, 0), (0.0, "0 / 48 XP to level 2".into()));
        let half = xp_at_level(12) + xp_to_next(12) / 2;
        assert_eq!(at(&mut me, half), (0.5, "68 / 136 XP to level 13".into()));
        assert_eq!(xp(half), "68 / 136 XP");
        let top = xp_at_level(MAX_LEVEL);
        assert_eq!(at(&mut me, top), (1.0, "Highest level reached".into()));
        assert_eq!(xp(top), "Highest level reached");
    }

    #[test]
    fn countdowns_and_labels() {
        assert_eq!(countdown(0), "0:00");
        assert_eq!(countdown(1), "0:01");
        assert_eq!(countdown(42_000), "0:42");
        assert_eq!(countdown(60_000), "1:00");
        assert_eq!(level_label(None), "Egg");
        assert_eq!(level_label(Some(12)), "Lv 12");
        assert_eq!(record(3, 1), "3W 1L");
    }

    #[test]
    fn stages_list_only_changes() {
        assert_eq!(stages(&[0; 7]), "");
        assert_eq!(stages(&[2, 0, 0, 0, -1, 0, 0]), "Atk +2  Spe −1");
    }

    #[test]
    fn swatches_cover_every_feather_type() {
        let types: HashSet<_> = SWATCHES.iter().map(|&c| element_of(c)).collect();
        assert_eq!(types.len(), SWATCHES.len());
        for c in SWATCHES {
            assert_ne!(feather_name(element_of(c)), "Odd");
        }
        assert_eq!(type_text(0xD8352A), "Red feathers: Fire type");
    }

    #[test]
    fn colours_round_trip() {
        assert_eq!(rgb(color(0x12_34_56)), 0x12_34_56);
    }
}
