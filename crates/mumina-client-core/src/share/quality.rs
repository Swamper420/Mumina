//! Which resolution and frame-rate pairs a screen share may use, and what each one costs.
//!
//! One table serves the picker, the encoder, the adaptation and the tests. Rates are integer bits
//! per second of H.264 video at the full frame rate of the pair.

use serde::{Deserialize, Serialize};

/// Reserved for the sound of a share: its 128 kbit/s Opus track and the headers around it.
pub const SOUND_RESERVE_BPS: u64 = 160_000;

/// Frame rates of the table, highest first.
pub const FRAME_RATES: [u8; 4] = [120, 60, 30, 15];

/// The numbers of one resolution. `None` is never offered.
struct Row {
    resolution: Resolution,
    /// kbit/s at 15, 30, 60 and 120 fps.
    kbps: [Option<u32>; 4],
}

const TABLE: [Row; 6] = [
    row(Resolution::P360, [Some(450), Some(750), Some(1_200), None]),
    row(
        Resolution::P480,
        [Some(750), Some(1_200), Some(2_000), None],
    ),
    row(
        Resolution::P720,
        [Some(1_500), Some(2_500), Some(4_000), Some(7_000)],
    ),
    row(
        Resolution::P1080,
        [Some(3_000), Some(5_000), Some(8_000), Some(14_000)],
    ),
    row(
        Resolution::P1440,
        [Some(5_000), Some(9_000), Some(15_000), Some(28_000)],
    ),
    row(
        Resolution::P2160,
        [Some(10_000), Some(18_000), Some(32_000), None],
    ),
];

const fn row(resolution: Resolution, kbps: [Option<u32>; 4]) -> Row {
    Row { resolution, kbps }
}

/// A picture size the picker offers. Sources of another shape are fitted into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    P360,
    P480,
    P720,
    P1080,
    P1440,
    P2160,
}

impl Resolution {
    /// Smallest first.
    pub const ALL: [Self; 6] = [
        Self::P360,
        Self::P480,
        Self::P720,
        Self::P1080,
        Self::P1440,
        Self::P2160,
    ];

    /// The largest picture in it.
    #[must_use]
    pub const fn size(self) -> (u16, u16) {
        match self {
            Self::P360 => (640, 360),
            Self::P480 => (854, 480),
            Self::P720 => (1280, 720),
            Self::P1080 => (1920, 1080),
            Self::P1440 => (2560, 1440),
            Self::P2160 => (3840, 2160),
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::P360 => "360p",
            Self::P480 => "480p",
            Self::P720 => "720p",
            Self::P1080 => "1080p",
            Self::P1440 => "1440p",
            Self::P2160 => "4K",
        }
    }

    /// The next smaller one.
    #[must_use]
    pub fn lower(self) -> Option<Self> {
        let at = Self::ALL.iter().position(|&r| r == self)?;
        at.checked_sub(1).map(|i| Self::ALL[i])
    }

    /// The one with exactly this size.
    #[must_use]
    pub fn from_size(width: u16, height: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.size() == (width, height))
    }
}

/// One resolution and frame rate of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Quality {
    pub resolution: Resolution,
    pub fps: u8,
}

impl Quality {
    #[must_use]
    pub const fn new(resolution: Resolution, fps: u8) -> Self {
        Self { resolution, fps }
    }

    /// Every pair of the table, best first: larger pictures before smaller ones, and higher
    /// frame rates before lower ones.
    #[must_use]
    pub fn all() -> Vec<Self> {
        Resolution::ALL
            .into_iter()
            .rev()
            .flat_map(|r| FRAME_RATES.map(|fps| Self::new(r, fps)))
            .filter(|q| q.video_bps().is_some())
            .collect()
    }

    /// Video bitrate of the pair, or `None` when the table does not have it.
    #[must_use]
    pub fn video_bps(self) -> Option<u64> {
        let column = match self.fps {
            15 => 0,
            30 => 1,
            60 => 2,
            120 => 3,
            _ => return None,
        };
        TABLE
            .iter()
            .find(|row| row.resolution == self.resolution)
            .and_then(|row| row.kbps[column])
            .map(|kbps| u64::from(kbps) * 1_000)
    }

    /// Share budget the pair needs, or `None` when the table does not have it.
    #[must_use]
    pub fn required_bps(self, sound: bool) -> Option<u64> {
        self.video_bps().map(|video| required_bps(video, sound))
    }

    /// The next lower frame rate of the table.
    #[must_use]
    pub fn lower_fps(self) -> Option<Self> {
        FRAME_RATES
            .into_iter()
            .find(|&fps| fps < self.fps)
            .map(|fps| Self { fps, ..self })
            .filter(|q| q.video_bps().is_some())
    }

    #[must_use]
    pub fn label(self) -> String {
        format!("{} at {} fps", self.resolution.label(), self.fps)
    }
}

/// Budget for `video_bps` of video: 5% for framing and rate variation, plus the sound.
#[must_use]
pub fn required_bps(video_bps: u64, sound: bool) -> u64 {
    let video = (u128::from(video_bps) * 105).div_ceil(100);
    let total = video
        + if sound {
            u128::from(SOUND_RESERVE_BPS)
        } else {
            0
        };
    u64::try_from(total).unwrap_or(u64::MAX)
}

/// Video bitrate that fits into `budget_bps`. The inverse of [`required_bps`].
#[must_use]
pub fn video_bps_within(budget_bps: u64, sound: bool) -> u64 {
    let budget = budget_bps.saturating_sub(if sound { SOUND_RESERVE_BPS } else { 0 });
    u64::try_from(u128::from(budget) * 100 / 105).unwrap_or(u64::MAX)
}

/// The most a share may send: 60% of the measured upload, and never more than the server allows.
#[must_use]
pub fn share_cap_bps(upload_bps: u64, server_cap_kbps: Option<u32>) -> u64 {
    let measured = u64::try_from(u128::from(upload_bps) * 3 / 5).unwrap_or(u64::MAX);
    server_cap_kbps.map_or(measured, |kbps| measured.min(u64::from(kbps) * 1_000))
}

/// The pair to preselect among `choices`: `previous` while it is still there, then 1080p60, then
/// the best up to 1080p at 60 fps, then at 30, then at 15, then whatever is left.
#[must_use]
pub fn recommend(choices: &[Quality], previous: Option<Quality>) -> Option<Quality> {
    if let Some(previous) = previous.filter(|p| choices.contains(p)) {
        return Some(previous);
    }
    [60, 30, 15]
        .into_iter()
        .find_map(|fps| {
            choices
                .iter()
                .filter(|q| q.fps == fps && q.resolution <= Resolution::P1080)
                .max_by_key(|q| q.resolution)
        })
        .or_else(|| choices.iter().min_by_key(|q| q.video_bps()))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_has_exactly_the_planned_pairs() {
        let all = Quality::all();
        assert_eq!(all.len(), 21);
        assert_eq!(all[0], Quality::new(Resolution::P2160, 60));
        assert_eq!(
            Quality::new(Resolution::P1080, 60).video_bps(),
            Some(8_000_000)
        );
        assert_eq!(
            Quality::new(Resolution::P1440, 120).video_bps(),
            Some(28_000_000)
        );
        for never in [Resolution::P2160, Resolution::P480, Resolution::P360] {
            assert_eq!(Quality::new(never, 120).video_bps(), None);
        }
        assert_eq!(Quality::new(Resolution::P1080, 50).video_bps(), None);
        // More pixels or more frames always cost more.
        for q in &all {
            if let Some(lower) = q.lower_fps() {
                assert!(lower.video_bps() < q.video_bps(), "{q:?}");
            }
            if let Some(smaller) = q.resolution.lower() {
                let smaller = Quality::new(smaller, q.fps);
                assert!(smaller.video_bps() < q.video_bps(), "{q:?}");
            }
        }
    }

    /// The smallest measured upload that admits `q`.
    fn upload_for(q: Quality, sound: bool) -> u64 {
        (q.required_bps(sound).unwrap() * 5).div_ceil(3)
    }

    #[test]
    fn every_pair_is_admitted_exactly_at_its_threshold() {
        for q in Quality::all() {
            for sound in [false, true] {
                let need = q.required_bps(sound).unwrap();
                let upload = upload_for(q, sound);
                assert!(share_cap_bps(upload, None) >= need, "{q:?} {sound}");
                assert!(share_cap_bps(upload - 1, None) < need, "{q:?} {sound}");
                assert!(video_bps_within(need, sound) >= q.video_bps().unwrap());
                assert!(video_bps_within(need - 1, sound) < q.video_bps().unwrap());
            }
        }
    }

    #[test]
    fn the_worked_examples_of_the_plan_hold() {
        let q = Quality::new;
        let fits = |q: Quality, upload_mbps: u64, sound| {
            q.required_bps(sound).unwrap() <= share_cap_bps(upload_mbps * 1_000_000, None)
        };
        assert_eq!(share_cap_bps(10_000_000, None), 6_000_000);
        assert!(fits(q(Resolution::P1080, 30), 10, true));
        assert!(fits(q(Resolution::P720, 60), 10, true));
        assert!(!fits(q(Resolution::P1080, 60), 10, true));
        assert_eq!(q(Resolution::P1080, 60).required_bps(true), Some(8_560_000));
        assert!(fits(q(Resolution::P1080, 60), 15, true));
        assert_eq!(upload_for(q(Resolution::P1440, 120), true), 49_266_667);
        assert_eq!(upload_for(q(Resolution::P2160, 60), true), 56_266_667);
    }

    #[test]
    fn a_server_cap_only_lowers_the_budget() {
        assert_eq!(share_cap_bps(100_000_000, Some(9_000)), 9_000_000);
        assert_eq!(share_cap_bps(10_000_000, Some(9_000)), 6_000_000);
        assert_eq!(share_cap_bps(10_000_000, Some(0)), 0);
        assert_eq!(share_cap_bps(u64::MAX, None), u64::MAX / 5 * 3);
        assert_eq!(required_bps(u64::MAX, true), u64::MAX);
    }

    #[test]
    fn the_recommendation_prefers_what_was_used_then_smooth_1080p() {
        let all = Quality::all();
        let q = Quality::new;
        let best = q(Resolution::P1080, 60);
        assert_eq!(recommend(&all, None), Some(best));
        let previous = q(Resolution::P2160, 30);
        assert_eq!(recommend(&all, Some(previous)), Some(previous));
        let gone = q(Resolution::P2160, 120);
        assert_eq!(recommend(&all, Some(gone)), Some(best));
        // 720p60 before 1080p30.
        let slow = [
            q(Resolution::P1080, 30),
            q(Resolution::P720, 60),
            q(Resolution::P720, 30),
        ];
        assert_eq!(recommend(&slow, None), Some(slow[1]));
        assert_eq!(recommend(&slow[2..], None), Some(slow[2]));
        assert_eq!(recommend(&[], None), None);
        let only_large = [q(Resolution::P2160, 60), q(Resolution::P1440, 60)];
        assert_eq!(recommend(&only_large, None), Some(only_large[1]));
    }
}
