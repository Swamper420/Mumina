//! Battle progress: XP, levels, streaks, the first-win bonus, badges and solo hat drops.
//! The server applies these; clients use [`xp_preview`] to show what a fight is worth.

use crate::foes::TRAINERS;
use crate::hats::random_hat;
use crate::rng::Rng;
use mumina_protocol::coop::{
    BattleReward, Career, Chicken, HATCH_SECS, LEVEL_SECS, MAX_HATS, MAX_LEVEL, Opponent,
    level_for, xp_at_level, xp_to_next,
};

/// Online seconds per passive XP point (20 XP an hour): company, not the way to level.
pub const SECS_PER_XP: u64 = 180;
/// The first win of a UTC day earns this many percent extra.
pub const DAILY_BONUS_PERCENT: u32 = 100;
/// Extra percent per win already in the streak, and its cap.
pub const STREAK_PERCENT: u32 = 5;
pub const STREAK_CAP_PERCENT: u32 = 25;
/// Levels above mine up to which a foe is worth more.
const MAX_GAP: u8 = 10;
/// Turns a battle must last before the other side's forfeit pays XP and extends the streak.
const MIN_FORFEIT_TURNS: u16 = 3;
/// Chance that a beaten wild chicken drops a hat.
pub const WILD_HAT_PERCENT: u64 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Won,
    Lost,
    Drew,
}

/// One side's view of a finished battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleResult {
    pub verdict: Verdict,
    pub opponent: Opponent,
    pub foe_level: u8,
    /// The battle ended by a forfeit (either side's).
    pub forfeit: bool,
    /// Turns resolved.
    pub turns: u16,
    /// Unix day (UTC) of the result.
    pub today: u32,
}

/// Give a chicken from before careers one that keeps its level and progress. True when added.
pub fn ensure_career(chicken: &mut Chicken) -> bool {
    if chicken.career.is_some() {
        return false;
    }
    let xp = level_for(chicken.online_secs).map_or(0, |level| {
        let into = (chicken.online_secs - HATCH_SECS) % LEVEL_SECS;
        let part = if level < MAX_LEVEL {
            u64::from(xp_to_next(level)) * into / LEVEL_SECS
        } else {
            0
        };
        xp_at_level(level) + part as u32
    });
    chicken.career = Some(Career {
        xp,
        ..Career::default()
    });
    true
}

/// Add connected time, with its trickle of XP once hatched.
pub fn credit_online(chicken: &mut Chicken, secs: u64) {
    let before = chicken.online_secs;
    chicken.online_secs = before.saturating_add(secs);
    let hatch = chicken.hatch_secs();
    if let Some(career) = &mut chicken.career {
        let points = |at: u64| at.saturating_sub(hatch) / SECS_PER_XP;
        let gained = points(chicken.online_secs) - points(before);
        add_xp(career, u32::try_from(gained).unwrap_or(u32::MAX));
    }
}

fn add_xp(career: &mut Career, xp: u32) -> u32 {
    let before = career.xp;
    career.xp = before
        .saturating_add(xp)
        .min(xp_at_level(MAX_LEVEL))
        .max(before);
    career.xp - before
}

/// XP for beating `opponent` at these levels, before the daily and streak bonuses.
#[must_use]
pub fn xp_preview(my_level: u8, foe_level: u8, opponent: Opponent, first_badge: bool) -> u32 {
    // No fortune for beating (or having a friend throw the fight with) a far stronger chicken.
    let base = 16 + 3 * u32::from(foe_level.min(my_level.saturating_add(MAX_GAP)));
    let gap = i32::from(foe_level) - i32::from(my_level);
    // Weaker foes pay less, and a level means less the higher both are.
    let gap_percent = if gap >= 0 {
        100 + (gap * 15).min(60)
    } else {
        (100 + gap * 400 / (i32::from(my_level) + 30)).max(5)
    };
    let kind_percent = match opponent {
        Opponent::Player => 125,
        Opponent::Wild => 100,
        Opponent::League { .. } if first_badge => 250,
        Opponent::League { .. } => 100,
    };
    (base * gap_percent.unsigned_abs() / 100 * kind_percent / 100).max(1)
}

/// Apply a finished battle to `chicken`: record, XP, streak, badge and a solo hat drop.
pub fn settle(chicken: &mut Chicken, result: &BattleResult, rng: &mut Rng) -> BattleReward {
    let level = chicken.level().unwrap_or(1);
    let solo = result.opponent != Opponent::Player;
    let won = result.verdict == Verdict::Won;
    // A foe that quits before a real fight earns nobody anything but the entry in the record.
    let fought = won && (!result.forfeit || result.turns >= MIN_FORFEIT_TURNS);
    let mut career = chicken.career.unwrap_or_default();
    let mut reward = BattleReward {
        xp_before: career.xp,
        ..BattleReward::default()
    };
    let badge = match result.opponent {
        Opponent::League { trainer } if usize::from(trainer) < TRAINERS.len() => {
            (fought && career.badges & (1 << trainer) == 0).then_some(trainer)
        }
        _ => None,
    };
    let full = xp_preview(level, result.foe_level, result.opponent, badge.is_some());
    // Effort pays, but losing to a giant is no shortcut: at most what an equal is worth.
    let even = xp_preview(level, level, result.opponent, false).min(full);
    // Quitting pays the quitter nothing, and the other side only half (no win trading).
    let base = match result.verdict {
        Verdict::Won if !fought => 0,
        Verdict::Won if result.forfeit => full / 2,
        Verdict::Won => full,
        _ if result.forfeit || result.turns == 0 => 0,
        Verdict::Lost => even / 4,
        Verdict::Drew => even / 2,
    };
    if fought {
        let streak = (u32::from(career.streak) * STREAK_PERCENT).min(STREAK_CAP_PERCENT);
        reward.streak_xp = base * streak / 100;
        if career.bonus_day != result.today && !result.forfeit {
            reward.daily_xp = base * DAILY_BONUS_PERCENT / 100;
            career.bonus_day = result.today;
        }
        career.streak = career.streak.saturating_add(1);
        career.best_streak = career.best_streak.max(career.streak);
    } else if result.verdict == Verdict::Lost {
        career.streak = 0;
    }
    // At the level cap less than that (or nothing) fits; the parts never exceed the total.
    reward.xp = add_xp(&mut career, base + reward.streak_xp + reward.daily_xp);
    reward.daily_xp = reward.daily_xp.min(reward.xp);
    reward.streak_xp = reward.streak_xp.min(reward.xp - reward.daily_xp);
    reward.streak = career.streak;
    let count = |n: &mut u32| *n = n.saturating_add(1);
    match (solo, result.verdict) {
        (true, Verdict::Won) => count(&mut career.solo_wins),
        (true, Verdict::Lost) => count(&mut career.solo_losses),
        (false, Verdict::Won) => count(&mut chicken.wins),
        (false, Verdict::Lost) => count(&mut chicken.losses),
        (_, Verdict::Drew) => {}
    }
    if solo {
        career.solo_battles = career.solo_battles.wrapping_add(1);
    }
    if let Some(trainer) = badge {
        career.badges |= 1 << trainer;
        reward.badge = Some(trainer);
    }
    let drops = badge.is_some()
        || (fought && result.opponent == Opponent::Wild && rng.chance(WILD_HAT_PERCENT));
    if drops && chicken.hats.len() < MAX_HATS {
        let hat = random_hat(rng);
        chicken.hats.push(hat);
        reward.hat = Some(hat);
    }
    chicken.career = Some(career);
    reward
}

#[cfg(test)]
mod tests;
