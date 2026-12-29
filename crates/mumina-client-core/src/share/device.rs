//! Looks at a source and at how fast this computer encodes it. Blocks, so it runs on a blocking
//! thread. Nothing here talks to the network.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use mumina_video::{
    CaptureConfig, EncodeTrial, EncoderPreference, ScreenCapturer, ScreenEncoderConfig,
    ScreenSource, ScreenSourceKind, VideoError, encode_trial, open_screen_capturer,
};
use tracing::{info, warn};

use super::eligible::Source;
use super::quality::Quality;

/// Time for one encoding trial.
const TRIAL: Duration = Duration::from_millis(350);
/// Sustained rate that a frame rate needs, in percent. Games want the graphics card, too.
const HEADROOM_PCT: f32 = 120.0;
/// Wait for a first picture when the source does not say how large it is.
const FIRST_PICTURE: Duration = Duration::from_secs(3);

/// Which encoder the settings ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderChoice {
    pub preference: EncoderPreference,
    pub forced: Option<String>,
}

impl EncoderChoice {
    #[must_use]
    pub fn config(&self, quality: Quality, (width, height): (u16, u16)) -> ScreenEncoderConfig {
        let kbps = quality.video_bps().unwrap_or_default() / 1_000;
        ScreenEncoderConfig {
            encoder_preference: self.preference,
            forced_encoder: self.forced.clone(),
            max_width: width,
            max_height: height,
            fps: quality.fps,
            bitrate_kbps: u32::try_from(kbps).unwrap_or(u32::MAX),
            keyframe_interval_secs: 2,
            low_latency: true,
        }
    }
}

/// One measured output size.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Speed {
    pixels: u32,
    fps: f32,
    /// The stream says that decoders need no more than the standard promises for it.
    declared: bool,
}

/// How fast this computer encodes a source.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Speeds {
    measured: Vec<Speed>,
    pub encoder: Option<String>,
}

impl Speeds {
    #[cfg(test)]
    pub(crate) fn unlimited() -> Self {
        Self {
            measured: vec![Speed {
                pixels: u32::MAX,
                fps: 10_000.0,
                declared: true,
            }],
            encoder: Some("test".into()),
        }
    }

    #[must_use]
    pub fn keeps_up(&self, (width, height): (u16, u16), fps: u8) -> bool {
        let pixels = u32::from(width) * u32::from(height);
        self.measured.iter().any(|speed| {
            speed.declared
                && speed.pixels >= pixels
                && speed.fps * 100.0 >= f32::from(fps) * HEADROOM_PCT
        })
    }

    /// Try the largest and fastest pairs first. What a larger picture proves needs no trial.
    fn measure(
        source: &Source,
        mut trial: impl FnMut(Quality, (u16, u16)) -> Result<EncodeTrial, VideoError>,
    ) -> Result<Self, VideoError> {
        let mut speeds = Self::default();
        let mut failed = None;
        for quality in source.pairs() {
            let size = source.output(quality.resolution);
            let pixels = u32::from(size.0) * u32::from(size.1);
            // The pairs come sorted, so the first of a size is its fastest.
            let done = speeds.measured.iter().any(|speed| speed.pixels == pixels);
            if done || speeds.keeps_up(size, quality.fps) {
                continue;
            }
            match trial(quality, size) {
                Ok(result) => {
                    info!(quality = %quality.label(), ?result, "encoding trial");
                    speeds.encoder.get_or_insert(result.encoder_name);
                    speeds.measured.push(Speed {
                        pixels,
                        fps: result.sustained_fps,
                        declared: result.level_ok,
                    });
                }
                Err(err) => {
                    warn!(quality = %quality.label(), error = %err, "encoding trial failed");
                    failed = Some(err);
                }
            }
        }
        match failed {
            Some(err) if speeds.measured.is_empty() => Err(err),
            _ => Ok(speeds),
        }
    }
}

type TrialKey = (EncoderChoice, u32, u32, (u16, u16), u8);

/// A trial says the same thing every time, and takes a moment.
fn cached_trial(
    encoder: &EncoderChoice,
    source: &Source,
    quality: Quality,
    size: (u16, u16),
) -> Result<EncodeTrial, VideoError> {
    static DONE: Mutex<Vec<(TrialKey, EncodeTrial)>> = Mutex::new(Vec::new());
    // Held during the trial: two at a time would slow each other down.
    let mut done = DONE.lock().unwrap_or_else(PoisonError::into_inner);
    let key = (
        encoder.clone(),
        source.width,
        source.height,
        size,
        quality.fps,
    );
    if let Some((_, known)) = done.iter().find(|(known, _)| *known == key) {
        return Ok(known.clone());
    }
    let result = encode_trial(
        &encoder.config(quality, size),
        source.width,
        source.height,
        TRIAL,
    )?;
    done.push((key, result.clone()));
    Ok(result)
}

/// A source that works.
pub struct Checked {
    pub id: Option<String>,
    pub info: ScreenSource,
    pub source: Source,
    pub speeds: Speeds,
    /// Kept open when opening it again would ask the user again.
    pub capturer: Option<Box<dyn ScreenCapturer>>,
}

/// Open the source, see what it delivers, and time the encoder with it.
pub fn check(id: Option<String>, encoder: &EncoderChoice) -> Result<Checked, VideoError> {
    let config = CaptureConfig {
        max_width: 3840,
        max_height: 2160,
        fps: 120,
        allow_gpu: true,
    };
    let mut capturer = open_screen_capturer(id.as_deref(), &config)?;
    let mut info = capturer.source_info();
    if info.width == 0 || info.height == 0 {
        let picture = capturer.next_frame(FIRST_PICTURE)?.ok_or_else(|| {
            VideoError::CaptureFailed("the source does not deliver a picture".into())
        })?;
        (info.width, info.height) = (picture.width, picture.height);
    }
    let source = Source {
        width: info.width,
        height: info.height,
        refresh_hz: info.refresh_hz,
        capture_fps: capturer.max_fps().map(u16::from),
    };
    let speeds = Speeds::measure(&source, |quality, size| {
        cached_trial(encoder, &source, quality, size)
    })?;
    let picked = info.kind == ScreenSourceKind::Portal;
    Ok(Checked {
        id,
        info,
        source,
        speeds,
        capturer: picked.then_some(capturer),
    })
}

#[cfg(test)]
mod tests {
    use super::super::quality::Resolution::{P720, P1080, P1440, P2160};
    use super::*;

    const SCREEN: Source = Source {
        width: 3840,
        height: 2160,
        refresh_hz: Some(144),
        capture_fps: None,
    };

    fn speeds(pixels_per_second: f64) -> (Speeds, Vec<Quality>) {
        let mut tried = Vec::new();
        let speeds = Speeds::measure(&SCREEN, |quality, (w, h)| {
            tried.push(quality);
            Ok(EncodeTrial {
                encoder_name: "test".into(),
                hardware: true,
                frames: 30,
                sustained_fps: (pixels_per_second / f64::from(w) / f64::from(h)) as f32,
                p95_ms: 1.0,
                level_ok: true,
            })
        })
        .expect("speeds");
        (speeds, tried)
    }

    #[test]
    fn a_fast_encoder_needs_two_trials() {
        let (speeds, tried) = speeds(1.0e9);
        let q = Quality::new;
        assert_eq!(tried, [q(P2160, 60), q(P1440, 120)]);
        assert!(speeds.keeps_up((3840, 2160), 60));
        assert!(speeds.keeps_up((1280, 720), 120));
        assert_eq!(speeds.encoder.as_deref(), Some("test"));
    }

    #[test]
    fn a_slow_encoder_is_tried_down_to_what_it_can_do() {
        let (speeds, tried) = speeds(1.5e8);
        assert!(tried.iter().any(|q| q.resolution == P720));
        assert!(!speeds.keeps_up((3840, 2160), 30));
        assert!(speeds.keeps_up((3840, 2160), 15));
        assert!(speeds.keeps_up((1920, 1080), 60));
        assert!(!speeds.keeps_up((1920, 1080), 120));
        assert!(speeds.keeps_up((1280, 720), 120));
        assert!(tried.iter().filter(|q| q.resolution == P1080).count() == 1);
    }

    #[test]
    fn no_encoder_is_an_error_not_an_empty_list() {
        let failed = Speeds::measure(&SCREEN, |_, _| {
            Err(VideoError::CodecUnavailable("no encoder".into()))
        });
        assert!(matches!(failed, Err(VideoError::CodecUnavailable(_))));
    }
}
