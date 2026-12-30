//! What a conversion will do and how large the result gets, decided before anything runs.

use serde::{Deserialize, Serialize};

use crate::MediaInfo;

/// How the result is compressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Codec {
    /// Half the size of H.264, made and played by the hardware of nearly every device since 2016.
    Hevc,
    /// Plays everywhere.
    H264,
}

/// How large the picture gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    /// Only cut. Nothing is compressed again.
    #[default]
    Original,
    /// Its shorter side, like the 1080 of "1080p".
    Lines(u16),
    /// Whatever fits into this many bytes.
    Under(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fidelity {
    Best,
    #[default]
    Balanced,
    Small,
}

/// What someone chose in the video editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wish {
    pub size: Size,
    pub fidelity: Fidelity,
    pub sound: bool,
    pub start_ms: u64,
    /// `None`: to the end.
    pub end_ms: Option<u64>,
}

impl Default for Wish {
    fn default() -> Self {
        Self {
            size: Size::default(),
            fidelity: Fidelity::default(),
            sound: true,
            start_ms: 0,
            end_ms: None,
        }
    }
}

/// The source, as the converter needs to know it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub bytes: u64,
    pub duration_ms: u64,
    /// Upright.
    pub width: u32,
    pub height: u32,
    pub fps_milli: u32,
    /// Everything that is not sound, when the file does not say.
    pub video_kbps: u32,
    pub audio_kbps: u32,
    pub video_codec: String,
    pub audio_codec: Option<String>,
}

impl Source {
    /// `None` without a video or its length: there is nothing to cut.
    #[must_use]
    pub fn new(info: &MediaInfo, bytes: u64) -> Option<Self> {
        let duration_ms = info.duration_ms.filter(|&d| d > 0)?;
        if !info.has_video || info.source_width < 16 || info.source_height < 16 {
            return None;
        }
        let whole = u32::try_from(bytes.saturating_mul(8) / duration_ms).unwrap_or(u32::MAX);
        let audio_kbps = match (info.has_audio, info.audio_kbps) {
            (false, _) => 0,
            (true, 0) => 128.min(whole / 4),
            (true, kbps) => kbps,
        };
        let video_kbps = match info.video_kbps {
            0 => whole.saturating_sub(audio_kbps),
            kbps => kbps,
        };
        Some(Self {
            bytes,
            duration_ms,
            width: info.source_width,
            height: info.source_height,
            fps_milli: match info.fps_milli {
                1_000..=240_000 => info.fps_milli,
                _ => 30_000,
            },
            video_kbps: video_kbps.max(1),
            audio_kbps,
            video_codec: info.video_codec.clone().unwrap_or_default(),
            audio_codec: info.audio_codec.clone().filter(|_| info.has_audio),
        })
    }

    #[must_use]
    pub fn lines(&self) -> u32 {
        self.width.min(self.height)
    }

    /// Whether the video can go into an MP4 the way it is.
    #[must_use]
    pub fn can_keep_video(&self) -> bool {
        matches!(
            self.video_codec.as_str(),
            "h264" | "hevc" | "av1" | "vp9" | "mpeg4"
        )
    }

    fn can_keep_audio(&self) -> bool {
        matches!(
            self.audio_codec.as_deref(),
            Some("aac" | "mp3" | "opus" | "ac3" | "eac3" | "flac" | "alac")
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoPlan {
    Keep,
    Encode {
        width: u32,
        height: u32,
        kbps: u32,
        /// Pictures above this rate are left out. `None`: all stay.
        max_fps_milli: Option<u32>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioPlan {
    None,
    Keep,
    Encode { kbps: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub video: VideoPlan,
    pub audio: AudioPlan,
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    pub duration_ms: u64,
    /// About how large the file gets.
    pub bytes: u64,
    /// The file must not get larger than this.
    pub limit: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    /// This length does not fit into the wanted size in a quality worth watching.
    TooLong,
    /// An MP4 cannot hold the video as it is.
    MustConvert,
    /// Nothing is left between start and end.
    Empty,
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::TooLong => "It is too long for this size. Cut it shorter or allow more MB.",
            Self::MustConvert => "This kind of video can only be converted. Choose another size.",
            Self::Empty => "There is nothing between start and end.",
        })
    }
}

/// The sizes on offer; a video only gets those it can fill.
pub const LINES: [u16; 5] = [2160, 1440, 1080, 720, 480];

/// Kilobit per second of a balanced 1080p30 HEVC video.
const BASE_KBPS: f64 = 5000.0;
/// H.264 needs this much more for the same picture.
const H264_COST: f64 = 1.6;
/// The lowest share of the balanced rate that is still worth watching.
const WATCHABLE: f64 = 0.45;

/// Sensible for this many pixels and pictures. Twice the pixels don't need twice the bits:
/// neighbours are more alike the closer they are, in the picture and in time.
fn balanced_kbps(width: u32, height: u32, fps_milli: u32, codec: Codec) -> f64 {
    let pixels = f64::from(width) * f64::from(height) / (1920.0 * 1080.0);
    let speed = (f64::from(fps_milli) / 30_000.0).max(0.5);
    let cost = match codec {
        Codec::Hevc => 1.0,
        Codec::H264 => H264_COST,
    };
    BASE_KBPS * pixels.powf(0.75) * speed.powf(0.6) * cost
}

/// Converting cannot bring back what the source has lost, so more bits than this are wasted.
fn useful_kbps(source: &Source, codec: Codec, share: f64) -> f64 {
    let efficient = matches!(source.video_codec.as_str(), "hevc" | "av1" | "vp9");
    let worth = match (efficient, codec) {
        (true, Codec::Hevc) | (false, Codec::H264) => 1.0,
        (true, Codec::H264) => H264_COST,
        (false, Codec::Hevc) => 0.75,
    };
    f64::from(source.video_kbps) * worth * share.min(1.0)
}

/// Aspect-fit, both sides even.
fn sized(source: &Source, lines: u32) -> (u32, u32) {
    let scale = (f64::from(lines) / f64::from(source.lines())).min(1.0);
    let side = |v: u32| (((f64::from(v) * scale / 2.0).round() as u32) * 2).max(16);
    (side(source.width), side(source.height))
}

pub fn plan(source: &Source, wish: &Wish, codec: Codec) -> Result<Plan, PlanError> {
    let start_ms = wish.start_ms.min(source.duration_ms);
    let end = wish
        .end_ms
        .unwrap_or(source.duration_ms)
        .min(source.duration_ms);
    let duration_ms = end.saturating_sub(start_ms);
    if duration_ms == 0 {
        return Err(PlanError::Empty);
    }
    let end_ms = (end < source.duration_ms).then_some(end);
    let small = wish.fidelity == Fidelity::Small;
    let audio_kbps = if small { 96 } else { 128 };
    let audio = match (&source.audio_codec, wish.size) {
        _ if !wish.sound => AudioPlan::None,
        (None, _) => AudioPlan::None,
        (Some(_), Size::Original) if source.can_keep_audio() => AudioPlan::Keep,
        // Recorders write raw sound: that many bits are only right for the original.
        (Some(_), Size::Original) => AudioPlan::Encode { kbps: 192 },
        // No second loss for a few saved kilobytes.
        (Some(codec), _) if codec == "aac" && source.audio_kbps <= audio_kbps * 5 / 4 => {
            AudioPlan::Keep
        }
        _ => AudioPlan::Encode { kbps: audio_kbps },
    };
    let mut plan = Plan {
        video: VideoPlan::Keep,
        audio,
        start_ms,
        end_ms,
        duration_ms,
        bytes: 0,
        limit: None,
    };
    let encode = |lines: u32, max_fps_milli: Option<u32>, kbps: f64| {
        let (width, height) = sized(source, lines);
        VideoPlan::Encode {
            width,
            height,
            kbps: (kbps.round() as u32).clamp(80, 80_000),
            max_fps_milli,
        }
    };
    let slower = (source.fps_milli > 33_000).then_some(30_000);
    match wish.size {
        Size::Original if !source.can_keep_video() => return Err(PlanError::MustConvert),
        Size::Original => {}
        Size::Lines(lines) => {
            let lines = u32::from(lines).min(source.lines());
            let max_fps = if small { slower } else { None };
            let (w, h) = sized(source, lines);
            let fps = max_fps.unwrap_or(source.fps_milli);
            let share = match wish.fidelity {
                Fidelity::Best => 1.6,
                Fidelity::Balanced => 1.0,
                Fidelity::Small => 0.55,
            };
            let kbps = (balanced_kbps(w, h, fps, codec) * share).min(useful_kbps(
                source,
                codec,
                0.6 + 0.4 * share,
            ));
            plan.video = encode(lines, max_fps, kbps);
        }
        Size::Under(limit) => {
            plan.limit = Some(limit);
            plan.video = fit(source, &plan, limit, codec, slower)
                .map(|(lines, fps, kbps)| encode(lines, fps, kbps))
                .ok_or(PlanError::TooLong)?;
        }
    }
    plan.bytes = size_of(source, &plan);
    Ok(plan)
}

/// The largest picture that still looks right with the bits there are.
fn fit(
    source: &Source,
    plan: &Plan,
    limit: u64,
    codec: Codec,
    slower: Option<u32>,
) -> Option<(u32, Option<u32>, f64)> {
    // Encoders miss their target by a few percent.
    let total = limit as f64 * 8.0 * 0.93 / plan.duration_ms as f64;
    let video = total - f64::from(sound_kbps(source, plan)) - 4.0;
    let mut sizes = vec![source.lines().min(2160)];
    sizes.extend(LINES.iter().map(|&l| u32::from(l)).chain([360, 240]));
    sizes.retain(|&l| l <= source.lines());
    let looks = |lines: u32, fps: u32, least: f64| {
        let (w, h) = sized(source, lines);
        video >= balanced_kbps(w, h, fps, codec) * least
    };
    let found = sizes.iter().find_map(|&lines| {
        if looks(lines, source.fps_milli, 0.7) {
            return Some((lines, None));
        }
        let fps = slower.filter(|&fps| looks(lines, fps, 0.7));
        fps.map(|fps| (lines, Some(fps)))
    });
    let (lines, fps) = found.or_else(|| {
        let least = *sizes.last()?;
        let fps = slower.unwrap_or(source.fps_milli);
        looks(least, fps, WATCHABLE).then_some((least, slower))
    })?;
    let (w, h) = sized(source, lines);
    let most = (balanced_kbps(w, h, fps.unwrap_or(source.fps_milli), codec) * 1.6)
        .min(useful_kbps(source, codec, 1.0));
    Some((lines, fps, video.min(most)))
}

fn sound_kbps(source: &Source, plan: &Plan) -> u32 {
    match plan.audio {
        AudioPlan::None => 0,
        AudioPlan::Keep => source.audio_kbps,
        AudioPlan::Encode { kbps } => kbps,
    }
}

fn size_of(source: &Source, plan: &Plan) -> u64 {
    let video = match plan.video {
        VideoPlan::Encode { kbps, .. } => u64::from(kbps),
        // From the size of the file: rates in its header are often wrong.
        VideoPlan::Keep => {
            (source.bytes * 8 / source.duration_ms).saturating_sub(u64::from(source.audio_kbps))
        }
    };
    let bytes = (video + u64::from(sound_kbps(source, plan)) + 4) * plan.duration_ms / 8;
    match plan.video {
        VideoPlan::Keep => bytes.min(source.bytes),
        VideoPlan::Encode { .. } => bytes,
    }
}

/// Whether to suggest making a video smaller: it is large, and a balanced conversion at its own
/// size (1080p at most) would save at least half.
#[must_use]
pub fn worth_shrinking(source: &Source, codec: Codec) -> bool {
    const LARGE: u64 = 25 * 1024 * 1024;
    let wish = Wish {
        size: Size::Lines(1080),
        ..Wish::default()
    };
    source.bytes >= LARGE && plan(source, &wish, codec).is_ok_and(|p| p.bytes * 2 <= source.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;

    /// A minute from a phone.
    fn phone() -> Source {
        Source {
            bytes: 45_000 * 60_000 / 8,
            duration_ms: 60_000,
            width: 2160,
            height: 3840,
            fps_milli: 60_000,
            video_kbps: 44_800,
            audio_kbps: 192,
            video_codec: "hevc".into(),
            audio_codec: Some("aac".into()),
        }
    }

    fn wish(size: Size, fidelity: Fidelity) -> Wish {
        Wish {
            size,
            fidelity,
            ..Wish::default()
        }
    }

    fn kbps(plan: &Plan) -> u32 {
        match plan.video {
            VideoPlan::Encode { kbps, .. } => kbps,
            VideoPlan::Keep => 0,
        }
    }

    #[test]
    fn rates_match_the_table_in_the_plan() {
        let film = Source {
            width: 3840,
            height: 2160,
            fps_milli: 30_000,
            ..phone()
        };
        for (lines, hevc, h264) in [
            (2160, 14_142, 22_627),
            (1440, 7_698, 12_317),
            (1080, 5_000, 8_000),
            (720, 2_722, 4_355),
            (480, 1_482, 2_371),
        ] {
            let wish = wish(Size::Lines(lines), Fidelity::Balanced);
            let near = |a: u32, b: u32| a.abs_diff(b) <= b / 100;
            assert!(near(kbps(&plan(&film, &wish, Codec::Hevc).unwrap()), hevc));
            assert!(near(kbps(&plan(&film, &wish, Codec::H264).unwrap()), h264));
        }
    }

    #[test]
    fn portrait_stays_portrait_and_small_is_smaller() {
        let small = plan(
            &phone(),
            &wish(Size::Lines(720), Fidelity::Small),
            Codec::Hevc,
        )
        .unwrap();
        let VideoPlan::Encode {
            width,
            height,
            max_fps_milli,
            ..
        } = small.video
        else {
            panic!()
        };
        assert_eq!((width, height), (720, 1280));
        assert_eq!(max_fps_milli, Some(30_000));
        assert_eq!(small.audio, AudioPlan::Encode { kbps: 96 });
        let of = |f| {
            plan(&phone(), &wish(Size::Lines(720), f), Codec::Hevc)
                .unwrap()
                .bytes
        };
        assert!(of(Fidelity::Best) > of(Fidelity::Balanced));
        assert!(of(Fidelity::Balanced) > of(Fidelity::Small));
        assert!(of(Fidelity::Best) < phone().bytes / 5);
    }

    #[test]
    fn a_poor_source_gets_no_more_bits_than_it_has() {
        let poor = Source {
            bytes: 900 * 60_000 / 8,
            width: 1920,
            height: 1080,
            fps_milli: 30_000,
            video_kbps: 800,
            audio_kbps: 96,
            video_codec: "h264".into(),
            ..phone()
        };
        for fidelity in [Fidelity::Best, Fidelity::Balanced, Fidelity::Small] {
            for codec in [Codec::Hevc, Codec::H264] {
                let plan = plan(&poor, &wish(Size::Lines(1080), fidelity), codec).unwrap();
                assert!(kbps(&plan) <= 800);
                assert_eq!(plan.audio, AudioPlan::Keep);
            }
        }
        assert!(!worth_shrinking(&poor, Codec::Hevc));
        assert!(worth_shrinking(&phone(), Codec::Hevc));
        // Nothing is made larger than it was.
        let plan = plan(&poor, &wish(Size::Lines(2160), Fidelity::Best), Codec::Hevc).unwrap();
        assert!(matches!(
            plan.video,
            VideoPlan::Encode {
                width: 1920,
                height: 1080,
                ..
            }
        ));
    }

    #[test]
    fn under_a_size_takes_the_largest_picture_that_fits() {
        let lines = |mb: u64, duration_ms: u64| {
            let source = Source {
                duration_ms,
                ..phone()
            };
            let size = Size::Under(mb * MB);
            plan(&source, &wish(size, Fidelity::Balanced), Codec::Hevc).map(|p| {
                assert!(p.bytes <= mb * MB, "{} > {mb} MB", p.bytes);
                assert_eq!(p.limit, Some(mb * MB));
                match p.video {
                    VideoPlan::Encode { width, .. } => width,
                    VideoPlan::Keep => unreachable!(),
                }
            })
        };
        let sizes: Vec<_> = [8, 25, 50, 100, 200]
            .map(|mb| lines(mb, 60_000).unwrap())
            .into();
        assert!(sizes.is_sorted(), "{sizes:?}");
        assert!(sizes[0] >= 360 && sizes[4] >= 1440, "{sizes:?}");
        assert_eq!(lines(8, 3_600_000), Err(PlanError::TooLong));
    }

    #[test]
    fn original_only_cuts() {
        let mut cut = wish(Size::Original, Fidelity::Small);
        cut.start_ms = 15_000;
        cut.end_ms = Some(30_000);
        let p = plan(&phone(), &cut, Codec::Hevc).unwrap();
        assert_eq!((p.video, p.audio), (VideoPlan::Keep, AudioPlan::Keep));
        assert!(p.bytes.abs_diff(phone().bytes / 4) < phone().bytes / 100);
        cut.sound = false;
        assert_eq!(
            plan(&phone(), &cut, Codec::Hevc).unwrap().audio,
            AudioPlan::None
        );
        cut.end_ms = Some(15_000);
        assert_eq!(plan(&phone(), &cut, Codec::Hevc), Err(PlanError::Empty));
        let old = Source {
            video_codec: "vp8".into(),
            audio_codec: Some("pcm_s16le".into()),
            ..phone()
        };
        let all = wish(Size::Original, Fidelity::Balanced);
        assert_eq!(plan(&old, &all, Codec::Hevc), Err(PlanError::MustConvert));
        let p = plan(
            &old,
            &wish(Size::Lines(480), Fidelity::Balanced),
            Codec::H264,
        )
        .unwrap();
        assert_eq!(p.audio, AudioPlan::Encode { kbps: 128 });
    }
}
