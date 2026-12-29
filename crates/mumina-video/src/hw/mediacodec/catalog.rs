//! Which H.264 codecs this device has and which of them fits a stream.
//!
//! The NDK can only list codecs from API 36 on, so the Activity reads `MediaCodecList` and passes
//! it on as text (see `AvcCodecs.java`). Selection happens here, where it can be tested.

use std::sync::OnceLock;

use crate::sps::{SpsInfo, required_level};

pub const MIME: &str = "video/avc";

/// `MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Planar`.
pub const COLOR_PLANAR: i32 = 19;
/// `COLOR_FormatYUV420SemiPlanar`.
pub const COLOR_SEMI_PLANAR: i32 = 21;

/// `MediaCodecInfo.CodecProfileLevel` values.
pub const PROFILE_BASELINE: u32 = 1;
pub const PROFILE_MAIN: u32 = 2;
pub const PROFILE_HIGH: u32 = 8;
const PROFILE_CONSTRAINED_BASELINE: u32 = 0x1_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Acceleration {
    /// The system says so (Android 10 or newer).
    Hardware,
    /// Android 8 and 9 can't tell. The name isn't one of Google's software codecs.
    Unverified,
    Software,
}

/// One codec, with its limits for the size that was asked about.
#[derive(Debug, Clone, PartialEq)]
pub struct CodecInfo {
    pub name: String,
    pub acceleration: Acceleration,
    /// Sessions the codec claims to run at once.
    pub max_instances: usize,
    pub low_latency: bool,
    pub constant_bitrate: bool,
    pub size_supported: bool,
    /// Highest rate at that size, 0 when unknown.
    pub max_fps: f32,
    pub color_formats: Vec<i32>,
    /// Android profile and level constants.
    pub profiles: Vec<(u32, u32)>,
}

/// Asks the platform about codecs. Runs on codec and settings threads, never on the UI thread.
pub trait CodecBridge: Sync {
    /// One line per `video/avc` codec, see [`parse`]. `None` if the list can't be read.
    fn codecs(&self, encoders: bool, width: u32, height: u32) -> Option<String>;
}

static BRIDGE: OnceLock<&'static dyn CodecBridge> = OnceLock::new();

/// Register the Activity's codec list. Without it the system picks codecs by type.
pub fn install(bridge: &'static dyn CodecBridge) {
    let _ = BRIDGE.set(bridge);
}

/// Codecs for `width` × `height`. `None` when the device can't be asked.
#[must_use]
pub fn query(encoders: bool, width: u32, height: u32) -> Option<Vec<CodecInfo>> {
    let text = BRIDGE.get()?.codecs(encoders, width, height)?;
    Some(parse(&text)).filter(|codecs| !codecs.is_empty())
}

/// `name, acceleration (1 hardware, 0 software, -1 unknown), instances, low latency, constant
/// bitrate, size supported, highest rate, colour formats, profile:level pairs`, separated by tabs.
/// Lines that don't fit are skipped, as are codecs only usable for protected playback.
#[must_use]
pub fn parse(text: &str) -> Vec<CodecInfo> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next().filter(|n| !n.is_empty())?.to_string();
            if name.ends_with(".secure") || name.ends_with(".tunneled") {
                return None;
            }
            let acceleration = match fields.next()? {
                "1" => Acceleration::Hardware,
                "0" => Acceleration::Software,
                _ if is_google_software(&name) => Acceleration::Software,
                _ => Acceleration::Unverified,
            };
            Some(CodecInfo {
                name,
                acceleration,
                max_instances: fields.next()?.parse().ok()?,
                low_latency: fields.next()? == "1",
                constant_bitrate: fields.next()? == "1",
                size_supported: fields.next()? == "1",
                max_fps: fields.next()?.parse().ok()?,
                color_formats: fields
                    .next()?
                    .split(',')
                    .filter_map(|c| c.parse().ok())
                    .collect(),
                profiles: fields
                    .next()?
                    .split(',')
                    .filter_map(|p| {
                        let (profile, level) = p.split_once(':')?;
                        Some((profile.parse().ok()?, level.parse().ok()?))
                    })
                    .collect(),
            })
        })
        .collect()
}

fn is_google_software(name: &str) -> bool {
    ["OMX.google.", "c2.android.", "c2.google."]
        .iter()
        .any(|p| name.starts_with(p))
}

/// `(level_idc, Android constant)`.
const LEVELS: [(u8, u32); 19] = [
    (10, 0x1),
    (11, 0x4),
    (12, 0x8),
    (13, 0x10),
    (20, 0x20),
    (21, 0x40),
    (22, 0x80),
    (30, 0x100),
    (31, 0x200),
    (32, 0x400),
    (40, 0x800),
    (41, 0x1000),
    (42, 0x2000),
    (50, 0x4000),
    (51, 0x8000),
    (52, 0x1_0000),
    (60, 0x2_0000),
    (61, 0x4_0000),
    (62, 0x8_0000),
];

/// Android's constant for a `level_idc`.
#[must_use]
pub fn android_level(level_idc: u8) -> Option<u32> {
    LEVELS.iter().find(|l| l.0 == level_idc).map(|l| l.1)
}

impl CodecInfo {
    /// Highest level the codec takes for the stream's profile.
    fn max_level(&self, stream: &SpsInfo) -> Option<u32> {
        // No encoder in use writes the baseline extras that the higher profiles lack.
        let accepted: &[u32] = match stream.profile_idc {
            66 => &[
                PROFILE_BASELINE,
                PROFILE_CONSTRAINED_BASELINE,
                PROFILE_MAIN,
                PROFILE_HIGH,
            ],
            77 => &[PROFILE_MAIN, PROFILE_HIGH],
            100 => &[PROFILE_HIGH],
            _ => &[],
        };
        self.profiles
            .iter()
            .filter(|(p, _)| accepted.contains(p))
            .map(|(_, l)| *l)
            .max()
    }

    fn reject_reason(&self, stream: &SpsInfo, fps: Option<f32>) -> Option<String> {
        let (w, h) = (stream.width, stream.height);
        let Some(max_level) = self.max_level(stream) else {
            return Some(format!("H.264 profile {}", stream.profile_idc));
        };
        if !self.size_supported {
            return Some(format!("{w} × {h}"));
        }
        let rate = fps.unwrap_or(30.0);
        if fps.is_some() && self.max_fps > 0.0 && rate > self.max_fps * 1.05 {
            return Some(format!("{w} × {h} at {rate:.0} fps"));
        }
        // Encoders often announce a higher level than the stream needs. What it really takes
        // decides.
        let fits = |level: Option<u8>| {
            level
                .and_then(android_level)
                .is_some_and(|level| level <= max_level)
        };
        if !fits(Some(stream.level_idc)) && !fits(required_level(w, h, rate.ceil() as u32, 0)) {
            return Some(format!(
                "{w} × {h} at H.264 level {:.1}",
                f32::from(stream.level_idc) / 10.0
            ));
        }
        None
    }
}

/// Decoders worth trying for `stream`, best first, or why there is none.
pub fn choose_decoders(
    codecs: Vec<CodecInfo>,
    stream: &SpsInfo,
    fps: Option<f32>,
) -> Result<Vec<CodecInfo>, String> {
    let mut reason = None;
    let mut usable: Vec<_> = codecs
        .into_iter()
        .filter(|c| match c.reject_reason(stream, fps) {
            Some(why) => {
                // The hardware's limit says more than that of the slow fallback.
                if reason.is_none() || c.acceleration != Acceleration::Software {
                    reason = Some(why);
                }
                false
            }
            None => true,
        })
        .collect();
    usable.sort_by_key(|c| (c.acceleration, !c.low_latency));
    if usable.is_empty() {
        let why = reason.unwrap_or_else(|| "H.264".into());
        return Err(format!("This device can't decode {why}."));
    }
    Ok(usable)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "\
c2.android.avc.decoder\t0\t32\t0\t0\t1\t960\t2135033992,19\t65536:32768,1:32768,2:32768,8:32768
c2.qti.avc.decoder\t1\t16\t0\t0\t1\t240\t21\t1:65536,2:65536,8:65536
c2.qti.avc.decoder.low_latency\t1\t4\t1\t0\t1\t240\t21\t1:65536,2:65536,8:65536
c2.qti.avc.decoder.secure\t1\t2\t0\t0\t1\t240\t21\t8:65536
broken line";

    fn stream(profile: u8, level: u8, width: u32, height: u32) -> SpsInfo {
        SpsInfo {
            profile_idc: profile,
            level_idc: level,
            width,
            height,
            bt709_limited: true,
            no_reordering: true,
        }
    }

    #[test]
    fn low_latency_hardware_first_and_software_last() {
        let codecs = parse(LIST);
        assert_eq!(codecs.len(), 3, "secure and broken entries are skipped");
        let order = choose_decoders(codecs, &stream(100, 42, 1920, 1080), Some(60.0)).unwrap();
        let names: Vec<_> = order.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "c2.qti.avc.decoder.low_latency",
                "c2.qti.avc.decoder",
                "c2.android.avc.decoder"
            ]
        );
    }

    #[test]
    fn old_android_does_not_claim_hardware() {
        let got = parse(
            "OMX.Exynos.avc.dec\t-1\t1\t0\t0\t1\t60\t21\t8:4096\n\
             OMX.google.h264.decoder\t-1\t1\t0\t0\t1\t60\t19\t8:4096",
        );
        assert_eq!(got[0].acceleration, Acceleration::Unverified);
        assert_eq!(got[1].acceleration, Acceleration::Software);
    }

    #[test]
    fn limits_give_a_reason() {
        let phone = |max_fps: f32, size_supported: bool| {
            vec![CodecInfo {
                name: "hw".into(),
                acceleration: Acceleration::Hardware,
                max_instances: 1,
                low_latency: false,
                constant_bitrate: false,
                size_supported,
                max_fps,
                color_formats: vec![],
                profiles: vec![(PROFILE_HIGH, 0x2000)], // level 4.2
            }]
        };
        let why = |codecs, s: SpsInfo, fps| choose_decoders(codecs, &s, fps).unwrap_err();
        let qhd = stream(100, 52, 2560, 1440);
        let hd = stream(100, 42, 1920, 1080);
        assert!(why(phone(120.0, false), qhd, Some(120.0)).contains("2560 × 1440"));
        assert!(why(phone(60.0, true), hd, Some(120.0)).contains("120 fps"));
        assert!(why(phone(120.0, true), qhd, Some(120.0)).contains("level 5.2"));
        let hi10 = stream(110, 42, 1920, 1080);
        assert!(why(phone(60.0, true), hi10, None).contains("profile 110"));
        // A stream that announces level 5.2 but only needs 4.2 plays.
        let modest = stream(100, 52, 1920, 1080);
        assert!(choose_decoders(phone(60.0, true), &modest, Some(60.0)).is_ok());
    }
}
