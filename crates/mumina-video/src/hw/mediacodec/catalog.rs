//! Which H.264 codecs this device has and which of them fits a stream.
//!
//! The NDK can only list codecs from API 36 on, so the Activity reads `MediaCodecList` and passes
//! it on as text (see `AvcCodecs.java`). Selection happens here, where it can be tested.

use std::sync::OnceLock;

use super::sps::StreamFormat;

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
const PROFILE_CONSTRAINED_HIGH: u32 = 0x8_0000;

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
    fn codecs(&self, encoders: bool, width: u16, height: u16) -> Option<String>;
}

static BRIDGE: OnceLock<&'static dyn CodecBridge> = OnceLock::new();

/// Register the Activity's codec list. Without it the system picks codecs by type.
pub fn install(bridge: &'static dyn CodecBridge) {
    let _ = BRIDGE.set(bridge);
}

/// Codecs for `width` × `height`. `None` when the device can't be asked.
#[must_use]
pub fn query(encoders: bool, width: u16, height: u16) -> Option<Vec<CodecInfo>> {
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

/// `(level_idc, Android constant, macroblocks per second, macroblocks per frame)`, H.264 table A-1.
type Level = (u8, u32, u32, u32);

const LEVELS: [Level; 19] = [
    (10, 0x1, 1_485, 99),
    (11, 0x4, 3_000, 396),
    (12, 0x8, 6_000, 396),
    (13, 0x10, 11_880, 396),
    (20, 0x20, 11_880, 396),
    (21, 0x40, 19_800, 792),
    (22, 0x80, 20_250, 1_620),
    (30, 0x100, 40_500, 1_620),
    (31, 0x200, 108_000, 3_600),
    (32, 0x400, 216_000, 5_120),
    (40, 0x800, 245_760, 8_192),
    (41, 0x1000, 245_760, 8_192),
    (42, 0x2000, 522_240, 8_704),
    (50, 0x4000, 589_824, 22_080),
    (51, 0x8000, 983_040, 36_864),
    (52, 0x1_0000, 2_073_600, 36_864),
    (60, 0x2_0000, 4_177_920, 139_264),
    (61, 0x4_0000, 8_355_840, 139_264),
    (62, 0x8_0000, 16_711_680, 139_264),
];

/// Android constant of the lowest level that carries the format, for encoders.
#[must_use]
pub fn level_for(width: u16, height: u16, fps: f32) -> Option<u32> {
    LEVELS
        .iter()
        .find(|l| level_fits(l, width, height, fps))
        .map(|l| l.1)
}

fn level_fits(level: &Level, width: u16, height: u16, fps: f32) -> bool {
    let frame = u32::from(width).div_ceil(16) * u32::from(height).div_ceil(16);
    frame <= level.3 && frame as f32 * fps <= level.2 as f32
}

impl CodecInfo {
    /// Highest level the codec takes for the stream's profile.
    fn max_level(&self, stream: &StreamFormat) -> Option<u32> {
        // Constrained streams are a subset of the full profile, and baseline without its rarely
        // used extras is a subset of the higher profiles.
        let accepted: &[u32] = match stream.profile_idc {
            66 if stream.constraints & 0x40 != 0 => &[
                PROFILE_BASELINE,
                PROFILE_CONSTRAINED_BASELINE,
                PROFILE_MAIN,
                PROFILE_HIGH,
            ],
            66 => &[PROFILE_BASELINE],
            77 => &[PROFILE_MAIN, PROFILE_HIGH],
            100 if stream.constraints & 0x0C == 0x0C => &[PROFILE_HIGH, PROFILE_CONSTRAINED_HIGH],
            100 => &[PROFILE_HIGH],
            _ => &[],
        };
        self.profiles
            .iter()
            .filter(|(p, _)| accepted.contains(p))
            .map(|(_, l)| *l)
            .max()
    }

    fn reject_reason(&self, stream: &StreamFormat, fps: Option<f32>) -> Option<String> {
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
        let declared = LEVELS.iter().find(|l| l.0 == stream.level_idc);
        let needed_fits = LEVELS
            .iter()
            .filter(|l| l.1 <= max_level)
            .any(|l| level_fits(l, w, h, rate));
        if declared.is_none_or(|l| l.1 > max_level) && !needed_fits {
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
    stream: &StreamFormat,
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
    use super::super::sps::BT709_LIMITED;
    use super::*;

    const LIST: &str = "\
c2.android.avc.decoder\t0\t32\t0\t0\t1\t960\t2135033992,19\t65536:32768,1:32768,2:32768,8:32768
c2.qti.avc.decoder\t1\t16\t0\t0\t1\t240\t21\t1:65536,2:65536,8:65536
c2.qti.avc.decoder.low_latency\t1\t4\t1\t0\t1\t240\t21\t1:65536,2:65536,8:65536
c2.qti.avc.decoder.secure\t1\t2\t0\t0\t1\t240\t21\t8:65536
broken line";

    fn stream(profile: u8, level: u8, width: u16, height: u16) -> StreamFormat {
        StreamFormat {
            profile_idc: profile,
            constraints: 0,
            level_idc: level,
            width,
            height,
            fps: None,
            color: BT709_LIMITED,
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
        let why = |codecs, s: StreamFormat, fps| choose_decoders(codecs, &s, fps).unwrap_err();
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

    #[test]
    fn levels_cover_the_presets() {
        assert_eq!(level_for(1920, 1080, 60.0), Some(0x2000));
        assert_eq!(level_for(2560, 1440, 120.0), Some(0x1_0000));
        assert_eq!(level_for(3840, 2160, 60.0), Some(0x1_0000));
        assert_eq!(level_for(480, 640, 30.0), Some(0x100));
    }
}
