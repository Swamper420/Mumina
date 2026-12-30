//! Cuts videos and makes them smaller (the video editor), with the device's own encoder.
//!
//! [`plan`] decides sizes and bitrates and predicts the size of the file. [`convert`] does it,
//! blocking: the caller runs it on a thread of its own. An encoder is only used after it has
//! really compressed something on this device, and if it still fails halfway the next one starts
//! over: hardware HEVC, hardware H.264, then software H.264.

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::VideoError;

#[cfg(mumina_ffmpeg)]
mod ffi;
#[cfg(mumina_ffmpeg)]
use ffi as imp;
#[cfg(not(mumina_ffmpeg))]
mod stub;
#[cfg(not(mumina_ffmpeg))]
use stub as imp;

mod plan;

pub use plan::{
    AudioPlan, Codec, Fidelity, LINES, Plan, PlanError, Size, Source, VideoPlan, Wish, plan,
    worth_shrinking,
};

/// Encoders of this platform, best first.
#[must_use]
pub fn encoder_names(codec: Codec) -> &'static [&'static str] {
    match codec {
        Codec::Hevc if cfg!(target_os = "windows") => {
            &["hevc_nvenc", "hevc_amf", "hevc_qsv", "hevc_mf:hw"]
        }
        Codec::Hevc if cfg!(target_os = "android") => &["hevc_mediacodec"],
        Codec::Hevc => &["hevc_nvenc", "hevc_vaapi", "hevc_qsv"],
        Codec::H264 if cfg!(target_os = "windows") => &[
            "h264_nvenc",
            "h264_amf",
            "h264_qsv",
            "h264_mf:hw",
            "libx264",
            "libopenh264",
            "h264_mf:sw",
        ],
        Codec::H264 if cfg!(target_os = "android") => &["h264_mediacodec"],
        Codec::H264 => &[
            "h264_nvenc",
            "h264_vaapi",
            "h264_qsv",
            "libx264",
            "libopenh264",
        ],
    }
}

/// One way to run an encoder. `plain` leaves out what some chips can't do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Encoder {
    pub name: &'static str,
    pub plain: bool,
}

/// The encoders that work here for pictures of this size, best first. Tries each one the first
/// time it is asked, which takes a moment: call it off the UI thread.
#[must_use]
pub fn working_encoders(codec: Codec, width: u32, height: u32) -> Vec<Encoder> {
    type Tried = Mutex<HashMap<(Encoder, u32, u32), bool>>;
    static TRIED: OnceLock<Tried> = OnceLock::new();
    if let Err(e) = crate::media::ensure_media_loaded() {
        tracing::debug!("no video conversion: {e}");
        return Vec::new();
    }
    let tried = TRIED.get_or_init(Tried::default);
    let mut out = Vec::new();
    for &name in encoder_names(codec) {
        for plain in [false, true] {
            let encoder = Encoder { name, plain };
            let key = (encoder, width, height);
            let known = tried
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&key)
                .copied();
            let works = known.unwrap_or_else(|| {
                let result = imp::try_encoder(encoder, width, height);
                if let Err(e) = &result {
                    tracing::debug!("{name} (plain: {plain}) at {width}x{height}: {e}");
                }
                tried
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(key, result.is_ok());
                result.is_ok()
            });
            if works {
                out.push(encoder);
                break;
            }
        }
    }
    out
}

/// What a new video is compressed with: HEVC if the hardware here can, and nobody asked for
/// something that plays everywhere.
#[must_use]
pub fn best_codec(compatible: bool) -> Codec {
    static HEVC: OnceLock<bool> = OnceLock::new();
    let hevc =
        !compatible && *HEVC.get_or_init(|| !working_encoders(Codec::Hevc, 1280, 720).is_empty());
    if hevc { Codec::Hevc } else { Codec::H264 }
}

/// A finished conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    pub bytes: u64,
    /// `None` if the video was only cut.
    pub encoder: Option<Encoder>,
}

/// Write `input` to `output` (MP4) as planned. `progress` gets 0 to 1. After an error or when
/// `cancel` is set, `output` is gone.
pub fn convert(
    input: &Path,
    output: &Path,
    plan: &Plan,
    codec: Codec,
    cancel: &AtomicBool,
    progress: impl FnMut(f32),
) -> Result<Converted, VideoError> {
    let mut encoders = Vec::new();
    if let VideoPlan::Encode { width, height, .. } = plan.video {
        encoders = working_encoders(codec, width, height);
        if codec == Codec::Hevc {
            // The bitrate stays, so the picture gets worse, but there is a video.
            encoders.extend(working_encoders(Codec::H264, width, height));
        }
    }
    convert_with(input, output, plan, &encoders, cancel, progress)
}

/// The same with these encoders, in this order.
pub fn convert_with(
    input: &Path,
    output: &Path,
    plan: &Plan,
    encoders: &[Encoder],
    cancel: &AtomicBool,
    mut progress: impl FnMut(f32),
) -> Result<Converted, VideoError> {
    crate::media::ensure_media_loaded()?;
    let result = run(input, output, plan, encoders, cancel, &mut progress);
    if result.is_err() {
        let _ = std::fs::remove_file(output);
    }
    result
}

fn run(
    input: &Path,
    output: &Path,
    plan: &Plan,
    encoders: &[Encoder],
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<Converted, VideoError> {
    if plan.video == VideoPlan::Keep {
        let bytes = imp::run(input, output, plan, None, false, cancel, progress)?;
        return Ok(Converted {
            bytes,
            encoder: None,
        });
    }
    let mut plan = *plan;
    let mut failure = VideoError::CodecUnavailable("this device has no video encoder".into());
    for &encoder in encoders {
        // If the hardware can't read the source, the processor can.
        let mut hardware = true;
        for _ in 0..4 {
            match imp::run(
                input,
                output,
                &plan,
                Some(encoder),
                hardware,
                cancel,
                progress,
            ) {
                Ok(bytes) => match (plan.limit, &mut plan.video) {
                    // Too large after all: once more with as many bits less.
                    (Some(limit), VideoPlan::Encode { kbps, .. }) if bytes > limit => {
                        let share = limit as f64 / bytes as f64 * 0.94;
                        *kbps = ((f64::from(*kbps) * share) as u32).max(80);
                        failure =
                            VideoError::EncodeFailed("it did not get small enough".to_string());
                    }
                    _ => {
                        return Ok(Converted {
                            bytes,
                            encoder: Some(encoder),
                        });
                    }
                },
                Err(VideoError::Cancelled) => return Err(VideoError::Cancelled),
                Err(e) => {
                    tracing::warn!("converting with {} failed: {e}", encoder.name);
                    failure = e;
                    if !std::mem::take(&mut hardware) {
                        break;
                    }
                }
            }
        }
    }
    Err(failure)
}

fn cancelled(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::Relaxed)
}

/// Both handles of the file being written.
fn create(output: &Path) -> std::io::Result<(File, File)> {
    let out = File::create(output)?;
    let reread = File::open(output)?;
    Ok((out, reread))
}
