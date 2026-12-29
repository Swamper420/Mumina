//! Hardware-accelerated (with software fallback) H.264 encode/decode via a runtime-loaded FFmpeg.
//!
//! FFmpeg is never linked at build time (see `build.rs` and `csrc/mumina_ffmpeg*.cpp`). If the
//! shared libraries are missing at runtime, every constructor returns
//! `VideoError::CodecUnavailable`, which callers show to the user.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

// Android encodes with MediaCodec. The FFmpeg in the APK only decodes.
#[cfg(mumina_ffmpeg)]
#[cfg_attr(target_os = "android", allow(dead_code))]
pub(crate) mod ffmpeg;
#[cfg(mumina_ffmpeg)]
use ffmpeg as imp;

#[cfg(not(mumina_ffmpeg))]
#[cfg_attr(target_os = "android", allow(dead_code))]
mod stub;
#[cfg(not(mumina_ffmpeg))]
use stub as imp;

/// Android's own codecs. The parts that don't call Android are tested everywhere.
#[cfg(any(test, target_os = "android"))]
pub mod mediacodec;

#[cfg(not(target_os = "android"))]
pub use imp::{H264Decoder, H264Encoder};
#[cfg(target_os = "android")]
pub use mediacodec::{H264Decoder, H264Encoder};

use crate::VideoError;

static SEARCH_DIRS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static LOAD_RESULT: OnceLock<Result<String, String>> = OnceLock::new();

/// Register directories (e.g. the app's bundled `ffmpeg/` resource dir) searched before the OS
/// library path. Must be called before the first codec use to take effect.
pub fn set_ffmpeg_search_dirs(dirs: Vec<PathBuf>) {
    if let Ok(mut guard) = SEARCH_DIRS.lock() {
        *guard = dirs;
    }
}

/// `MUMINA_FFMPEG_LIB_DIR` (user override, e.g. a custom FFmpeg build) comes first, then the
/// directories registered by the app.
pub(crate) fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("MUMINA_FFMPEG_LIB_DIR")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    dirs.extend(SEARCH_DIRS.lock().map(|g| g.clone()).unwrap_or_default());
    dirs
}

/// Load FFmpeg once per process. Returns the runtime version string on success.
pub(crate) fn ensure_loaded() -> Result<&'static str, VideoError> {
    let result = LOAD_RESULT.get_or_init(|| imp::load(&search_dirs()));
    match result {
        Ok(version) => Ok(version.as_str()),
        Err(err) => Err(VideoError::CodecUnavailable(err.clone())),
    }
}

/// Device file of the GPU that VA-API encodes and decodes on, e.g. `/dev/dri/renderD128`.
#[cfg(target_os = "linux")]
pub(crate) fn render_node() -> Option<String> {
    #[cfg(mumina_ffmpeg)]
    return imp::dmabuf::render_node();
    #[cfg(not(mumina_ffmpeg))]
    None
}

/// Load state of the FFmpeg runtime, shown in Settings and diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodecRuntimeStatus {
    /// The FFmpeg shim was compiled into this build.
    pub compiled: bool,
    /// The FFmpeg shared libraries loaded successfully.
    pub loaded: bool,
    pub ffmpeg_version: Option<String>,
    pub error: Option<String>,
}

#[must_use]
pub fn codec_runtime_status() -> CodecRuntimeStatus {
    // Codecs come with the system there, FFmpeg or not.
    #[cfg(target_os = "android")]
    return CodecRuntimeStatus {
        compiled: true,
        loaded: true,
        ffmpeg_version: ensure_loaded().ok().map(str::to_string),
        error: None,
    };
    #[cfg(not(target_os = "android"))]
    match ensure_loaded() {
        Ok(version) => CodecRuntimeStatus {
            compiled: true,
            loaded: true,
            ffmpeg_version: Some(version.to_string()),
            error: None,
        },
        Err(err) => CodecRuntimeStatus {
            compiled: cfg!(mumina_ffmpeg),
            loaded: false,
            ffmpeg_version: None,
            error: Some(err.to_string()),
        },
    }
}

/// Which encoders are acceptable when opening the H.264 screen-share encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncoderPreference {
    /// Hardware first, software (libx264 / OpenH264 / Media Foundation) as fallback.
    #[default]
    Auto,
    /// Only GPU encoders (NVENC, AMF, Quick Sync, VA-API, Media Foundation hardware MFT).
    HardwareOnly,
    /// Only CPU encoders.
    SoftwareOnly,
}

/// Encoder names in priority order for this platform: FFmpeg's, or MediaCodec's on Android.
#[must_use]
pub fn hardware_encoder_candidates() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &["h264_nvenc", "h264_amf", "h264_qsv", "h264_mf:hw"]
    }
    #[cfg(target_os = "android")]
    {
        mediacodec::encoder_names(true)
    }
    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        &["h264_nvenc", "h264_vaapi", "h264_qsv"]
    }
}

#[must_use]
pub fn software_encoder_candidates() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &["libx264", "libopenh264", "h264_mf:sw"]
    }
    #[cfg(target_os = "android")]
    {
        mediacodec::encoder_names(false)
    }
    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        &["libx264", "libopenh264"]
    }
}

#[must_use]
pub fn is_hardware_encoder(name: &str) -> bool {
    hardware_encoder_candidates().contains(&name)
}

/// Ordered list of encoder names to try. A non-empty `forced` name is tried first.
#[must_use]
pub fn encoder_candidates(pref: EncoderPreference, forced: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(name) = forced.map(str::trim).filter(|n| !n.is_empty()) {
        out.push(name.to_string());
    }
    let hw = hardware_encoder_candidates().iter();
    let sw = software_encoder_candidates().iter();
    let ordered: Vec<&&str> = match pref {
        EncoderPreference::Auto => hw.chain(sw).collect(),
        EncoderPreference::HardwareOnly => hw.collect(),
        EncoderPreference::SoftwareOnly => sw.collect(),
    };
    for name in ordered {
        if !out.iter().any(|n| n == name) {
            out.push((*name).to_string());
        }
    }
    out
}

/// Parameters for one H.264 encoder session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct H264EncoderConfig {
    /// Encoded output dimensions (forced even).
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    pub bitrate_kbps: u32,
    /// Peak rate the buffer model is sized for; equal to `bitrate_kbps` for streaming.
    pub max_bitrate_kbps: u32,
    /// Frames between periodic IDR refreshes (on-demand IDRs are always honoured).
    pub keyframe_interval: u32,
    /// Prefer the fastest presets (gameplay) over compression efficiency.
    pub low_latency: bool,
}

impl H264EncoderConfig {
    /// Lowest H.264 level for this format, `None` if there is none.
    #[must_use]
    pub fn level(&self) -> Option<u8> {
        crate::sps::required_level(
            u32::from(self.width),
            u32::from(self.height),
            u32::from(self.fps),
            self.max_bitrate_kbps.max(self.bitrate_kbps),
        )
    }

    /// Decoder buffer the encoder may assume, in kbit. It bounds the size of a keyframe: a quarter
    /// of a second at the peak rate goes out quickly, and even the highest rates stay far below
    /// the largest frame the protocol carries.
    #[must_use]
    pub fn vbv_kbit(&self) -> u32 {
        const MAX_KBIT: u32 = 12_000;
        (self.max_bitrate_kbps.max(self.bitrate_kbps) / 4).clamp(50, MAX_KBIT)
    }
}

/// What it takes to give a running encoder a new bitrate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveBitrate {
    /// Nothing but opening it again.
    Unsupported,
    /// Applies to the next frame, which goes on referring to the ones before.
    Seamless,
    /// Applies to the next frame, but the encoder may start over with a keyframe there.
    WithKeyframe,
}

/// One compressed H.264 access unit from the encoder (Annex-B).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedPacket {
    pub data: Vec<u8>,
    pub keyframe: bool,
}

/// Pixel layout produced by `H264Decoder` for the UI renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecodedPixelFormat {
    /// Planar Y, U, V (4:2:0, BT.709 limited range).
    I420,
    /// Y plane, then interleaved U and V (4:2:0, BT.709 limited range). What hardware decoders
    /// produce, so at native size it only takes a copy.
    Nv12,
    /// Packed 8-bit RGBA.
    Rgba,
}

impl DecodedPixelFormat {
    #[must_use]
    pub const fn buffer_len(self, width: u16, height: u16) -> usize {
        let (w, h) = (width as usize, height as usize);
        match self {
            Self::I420 | Self::Nv12 => w * h * 3 / 2,
            Self::Rgba => w * h * 4,
        }
    }
}

/// What the viewer wants from the decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecodeTarget {
    /// Layout of pictures in CPU memory.
    pub format: DecodedPixelFormat,
    /// Pictures in CPU memory are scaled down to fit this.
    pub max_width: u16,
    pub max_height: u16,
    /// The viewer can draw a [`GpuSurface`](crate::GpuSurface). Those come at their native size.
    pub allow_gpu: bool,
}

/// A decoded picture ready to hand to the UI.
#[derive(Debug, Clone)]
pub struct DecodedPicture {
    pub width: u16,
    pub height: u16,
    pub format: DecodedPixelFormat,
    /// Pixels in CPU memory, tightly packed. Empty when the picture is a `surface`.
    pub data: Vec<u8>,
    pub surface: Option<crate::GpuSurface>,
    /// Presentation time of this picture, from decoders that finish pictures later than the access
    /// unit they came with. `None` is the time of the access unit just passed in.
    pub timestamp_us: Option<u64>,
}

/// `(encoder name, error)` pairs for candidates that failed to open or verify.
pub type SkippedEncoders = Vec<(String, String)>;

/// Opens the first working encoder from `candidates`, verifying it by encoding a test frame.
/// Returns the encoder and the list of `(name, error)` pairs that were skipped.
pub fn open_best_encoder(
    candidates: &[String],
    cfg: &H264EncoderConfig,
) -> Result<(H264Encoder, SkippedEncoders), (VideoError, SkippedEncoders)> {
    open_best_encoder_for(candidates, cfg, None)
}

/// [`open_best_encoder`] for pictures like `gpu`, which stay on the GPU.
pub fn open_best_encoder_for(
    candidates: &[String],
    cfg: &H264EncoderConfig,
    gpu: Option<&crate::GpuSurface>,
) -> Result<(H264Encoder, SkippedEncoders), (VideoError, SkippedEncoders)> {
    let mut skipped = Vec::new();
    #[cfg(not(target_os = "android"))]
    if let Err(err) = ensure_loaded() {
        return Err((err, skipped));
    }
    for name in candidates {
        match H264Encoder::open_verified(name, cfg, gpu) {
            Ok(enc) => return Ok((enc, skipped)),
            Err(err) => skipped.push((name.clone(), err.to_string())),
        }
    }
    Err((
        VideoError::CodecUnavailable(format!(
            "no working H.264 encoder ({})",
            skipped
                .iter()
                .map(|(n, e)| format!("{n}: {e}"))
                .collect::<Vec<_>>()
                .join("; ")
        )),
        skipped,
    ))
}

/// Aspect-fit `(src_w, src_h)` into `(max_w, max_h)` with even output dimensions, never upscaling.
#[must_use]
pub fn fit_dimensions(src_w: u16, src_h: u16, max_w: u16, max_h: u16) -> (u16, u16) {
    let (sw, sh) = (f64::from(src_w.max(2)), f64::from(src_h.max(2)));
    let (mw, mh) = (f64::from(max_w.max(2)), f64::from(max_h.max(2)));
    let scale = (mw / sw).min(mh / sh).min(1.0);
    let w = ((sw * scale).round() as u16).max(2) & !1;
    let h = ((sh * scale).round() as u16).max(2) & !1;
    (w.max(2), h.max(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframes_stay_far_below_the_largest_wire_frame() {
        for kbps in [450, 8_000, 32_000, 100_000] {
            let cfg = H264EncoderConfig {
                width: 3840,
                height: 2160,
                fps: 60,
                bitrate_kbps: kbps,
                max_bitrate_kbps: kbps,
                keyframe_interval: 120,
                low_latency: true,
            };
            let bytes = cfg.vbv_kbit() as usize * 1000 / 8;
            assert!(bytes * 2 < mumina_protocol::MAX_VIDEO_FRAME_BYTES, "{kbps}");
        }
    }

    #[test]
    fn candidate_ordering_respects_preference_and_forced_name() {
        let auto = encoder_candidates(EncoderPreference::Auto, None);
        assert_eq!(auto.first().map(String::as_str), Some("h264_nvenc"));
        assert!(auto.iter().any(|n| n == "libx264"));

        let hw = encoder_candidates(EncoderPreference::HardwareOnly, None);
        assert!(hw.iter().all(|n| is_hardware_encoder(n)));

        let sw = encoder_candidates(EncoderPreference::SoftwareOnly, Some("h264_vaapi"));
        assert_eq!(sw[0], "h264_vaapi");
        assert!(sw[1..].iter().all(|n| !is_hardware_encoder(n)));
    }

    #[test]
    fn fit_dimensions_is_even_and_never_upscales() {
        assert_eq!(fit_dimensions(1920, 1080, 1280, 720), (1280, 720));
        assert_eq!(fit_dimensions(1280, 720, 1920, 1080), (1280, 720));
        let (w, h) = fit_dimensions(1919, 1079, 4096, 4096);
        assert_eq!((w % 2, h % 2), (0, 0));
    }
}
