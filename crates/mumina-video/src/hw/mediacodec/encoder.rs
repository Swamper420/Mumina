//! H.264 encoding for the phone's cameras.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use ndk::media::media_format::MediaFormat;
use tracing::{debug, info};

use super::catalog::{self, Acceleration, COLOR_PLANAR, COLOR_SEMI_PLANAR, CodecInfo, MIME};
use super::codec::{Codec, CodecError, Dequeued};
use super::yuv::{InputLayout, RgbToYuv};
use crate::h264::{ParameterSetCache, contains_idr};
use crate::hw::{EncodedPacket, H264EncoderConfig, LiveBitrate};
use crate::{CapturedFrame, GpuSurface, PixelFormat, VideoError};

/// Candidate name when the codec list can't be read: whatever the system prefers.
const SYSTEM_CHOICE: &str = "mediacodec";
/// Without a free input buffer for this long the encoder counts as hung.
const INPUT_TIMEOUT: Duration = Duration::from_secs(1);
const KEYFRAME_RETRY: Duration = Duration::from_millis(500);
/// After this many frames that didn't come out in time the encoder is known to work ahead, and
/// nobody waits for it any more.
const PATIENCE: u32 = 8;

// MediaFormat values.
const BITRATE_MODE_CBR: i32 = 2;
const COLOR_STANDARD_BT709: i32 = 1;
const COLOR_RANGE_LIMITED: i32 = 2;
const COLOR_TRANSFER_SDR: i32 = 3;

/// The device's H.264 encoders with their acceleration, best first. Fixed for the process.
fn encoders() -> &'static [(&'static str, Acceleration)] {
    static NAMES: OnceLock<Vec<(&'static str, Acceleration)>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let Some(mut list) = catalog::query(true, 640, 480) else {
            return vec![(SYSTEM_CHOICE, Acceleration::Unverified)];
        };
        list.sort_by_key(|c| c.acceleration);
        list.into_iter()
            .map(|c| (&*Box::leak(c.name.into_boxed_str()), c.acceleration))
            .collect()
    })
}

/// Names of the encoders that run in hardware (or may, where Android can't tell), or in software.
#[must_use]
pub fn encoder_names(hardware: bool) -> &'static [&'static str] {
    static SPLIT: OnceLock<[Vec<&'static str>; 2]> = OnceLock::new();
    let split = SPLIT.get_or_init(|| {
        [true, false].map(|hw| {
            encoders()
                .iter()
                .filter(|(_, a)| (*a != Acceleration::Software) == hw)
                .map(|(name, _)| *name)
                .collect()
        })
    });
    &split[usize::from(!hardware)]
}

/// One way to configure an encoder. Devices refuse different things, so several are tried.
#[derive(Debug, Clone, Copy)]
struct Attempt {
    color_format: i32,
    /// High profile, constant bitrate, no B-frames. Otherwise the encoder's defaults.
    tuned: bool,
}

pub struct H264Encoder {
    codec: Codec,
    name: String,
    hardware: bool,
    config: H264EncoderConfig,
    layout: InputLayout,
    converter: RgbToYuv,
    params: ParameterSetCache,
    started: Instant,
    last_timestamp_us: Option<u64>,
    /// A keyframe was asked for and hasn't come out yet.
    keyframe_wanted: bool,
    keyframe_asked: Option<Instant>,
    slow_frames: u32,
}

impl From<CodecError> for EncodeError {
    fn from(err: CodecError) -> Self {
        Self(VideoError::EncodeFailed(err.to_string()))
    }
}

/// So that `?` turns codec errors into encode errors here and decode errors in the decoder.
struct EncodeError(VideoError);

impl From<VideoError> for EncodeError {
    fn from(err: VideoError) -> Self {
        Self(err)
    }
}

impl H264Encoder {
    /// Open the MediaCodec encoder `name`.
    pub fn open(name: &str, config: &H264EncoderConfig) -> Result<Self, VideoError> {
        let (width, height) = (config.width & !1, config.height & !1);
        let info = catalog::query(true, width.into(), height.into())
            .and_then(|list| list.into_iter().find(|c| c.name == name));
        if info.is_none() && name != SYSTEM_CHOICE && !encoder_names(true).contains(&name) {
            // A forced name from the settings, or one this device doesn't have.
            Codec::create(Some(name), true)
                .map_err(|_| VideoError::CodecUnavailable(format!("no encoder called {name}")))?;
        }
        if info.as_ref().is_some_and(|i| !i.size_supported) {
            return Err(VideoError::CodecUnavailable(format!(
                "{name} can't encode {width} × {height}"
            )));
        }
        let mut last = VideoError::CodecUnavailable(format!("{name} takes no known colour format"));
        for attempt in attempts(info.as_ref()) {
            match Self::start(name, config, (width, height), info.as_ref(), attempt) {
                Ok(encoder) => return Ok(encoder),
                Err(err) => {
                    debug!(encoder = name, ?attempt, error = %err, "encoder setup refused");
                    last = VideoError::CodecUnavailable(format!("{name}: {err}"));
                }
            }
        }
        Err(last)
    }

    fn start(
        name: &str,
        config: &H264EncoderConfig,
        (width, height): (u16, u16),
        info: Option<&CodecInfo>,
        attempt: Attempt,
    ) -> Result<Self, CodecError> {
        let fps = config.fps.clamp(1, 240);
        let mut codec = Codec::create((name != SYSTEM_CHOICE).then_some(name), true)?;
        let mut format = MediaFormat::new();
        format.set_str("mime", MIME);
        format.set_i32("width", i32::from(width));
        format.set_i32("height", i32::from(height));
        format.set_i32("color-format", attempt.color_format);
        format.set_i32("bitrate", bits_per_second(config.bitrate_kbps));
        format.set_i32("frame-rate", i32::from(fps));
        let seconds = config.keyframe_interval.max(1).div_ceil(u32::from(fps));
        format.set_i32("i-frame-interval", seconds.clamp(1, 60) as i32);
        format.set_i32("color-standard", COLOR_STANDARD_BT709);
        format.set_i32("color-range", COLOR_RANGE_LIMITED);
        format.set_i32("color-transfer", COLOR_TRANSFER_SDR);
        format.set_i32("priority", 0); // real time
        if attempt.tuned {
            format.set_i32("latency", 1);
            format.set_i32("max-bframes", 0);
            if info.is_some_and(|i| i.constant_bitrate) {
                format.set_i32("bitrate-mode", BITRATE_MODE_CBR);
            }
            // A profile needs its level next to it.
            let best = info.and_then(|i| i.encoder_profile());
            let level = config.level().and_then(catalog::android_level);
            if let (Some((profile, max)), Some(level)) = (best, level)
                && level <= max
            {
                format.set_i32("profile", profile as i32);
                format.set_i32("level", level as i32);
            }
        }
        codec.start(&format, None, true)?;
        // Encoders say how they lay out their input from Android 9 on. Before that, sizes in
        // whole macroblocks (all common camera sizes) have no padding.
        let (stride, slice_height) = codec
            .input_geometry()
            .unwrap_or((usize::from(width), usize::from(height)));
        let layout = InputLayout {
            semi_planar: attempt.color_format == COLOR_SEMI_PLANAR,
            stride: stride.max(usize::from(width)),
            slice_height: slice_height.max(usize::from(height)),
        };
        debug!(
            encoder = name,
            ?attempt,
            ?layout,
            "configured H.264 encoder"
        );
        Ok(Self {
            codec,
            name: name.to_string(),
            hardware: info.map_or_else(
                || encoder_names(true).contains(&name),
                |i| i.acceleration != Acceleration::Software,
            ),
            config: *config,
            layout,
            converter: RgbToYuv::default(),
            params: ParameterSetCache::new(),
            started: Instant::now(),
            last_timestamp_us: None,
            keyframe_wanted: false,
            keyframe_asked: None,
            slow_frames: 0,
        })
    }

    /// Open and prove that the encoder works: it has to put out a picture and answer a keyframe
    /// request in mid-stream, or viewers who join late never see anything.
    /// Cameras deliver pictures in main memory, so `_gpu` is always `None` in practice.
    pub fn open_verified(
        name: &str,
        config: &H264EncoderConfig,
        _gpu: Option<&GpuSurface>,
    ) -> Result<Self, VideoError> {
        const PROBE_FRAMES: u32 = 24;
        let mut encoder = Self::open(name, config)?;
        let (w, h) = (
            usize::from(config.width & !1),
            usize::from(config.height & !1),
        );
        let probe = CapturedFrame::cpu(
            w as u32,
            h as u32,
            w * 3,
            PixelFormat::Rgb24,
            vec![0u8; w * h * 3],
        );
        let mut keyframes = 0;
        let mut asked_again = false;
        for i in 0..PROBE_FRAMES {
            let force = i == 0 || (keyframes == 1 && !asked_again);
            asked_again |= force && i > 0;
            for packet in encoder.encode(&probe, force)? {
                if packet.keyframe && !contains_idr(&packet.data) {
                    return Err(VideoError::CodecUnavailable(format!(
                        "{name} marks frames as keyframes that aren't"
                    )));
                }
                keyframes += u32::from(packet.keyframe);
            }
            if keyframes >= 2 {
                info!(encoder = name, frames = i + 1, "verified H.264 encoder");
                // A fresh one: test pictures may still be on their way through this one.
                drop(encoder);
                return Self::open(name, config);
            }
            // Working ahead of a real camera would make a pipelined encoder look broken.
            std::thread::sleep(Duration::from_millis(5));
        }
        Err(VideoError::CodecUnavailable(if keyframes == 0 {
            format!("{name} put out no keyframe")
        } else {
            format!("{name} ignored a keyframe request")
        }))
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn is_hardware(&self) -> bool {
        self.hardware
    }

    #[must_use]
    pub const fn config(&self) -> &H264EncoderConfig {
        &self.config
    }

    /// Whether pictures in this GPU memory can be encoded without a copy.
    #[must_use]
    pub const fn accepts(&self, _surface: &GpuSurface) -> bool {
        false
    }

    #[must_use]
    pub const fn live_bitrate(&self) -> LiveBitrate {
        LiveBitrate::Seamless
    }

    /// Change the bitrate of the running encoder. `Ok(false)` if it has to be reopened for that.
    pub fn set_bitrate_kbps(&mut self, kbps: u32) -> Result<bool, VideoError> {
        match self
            .codec
            .set_parameter("video-bitrate", bits_per_second(kbps))
        {
            Ok(()) => {
                self.config.bitrate_kbps = kbps;
                self.config.max_bitrate_kbps = kbps;
                Ok(true)
            }
            Err(err) => {
                debug!(encoder = %self.name, error = %err, "live bitrate change refused");
                Ok(false)
            }
        }
    }

    /// Encode one picture, scaled down to the encoder's size, and return what has come out.
    pub fn encode(
        &mut self,
        frame: &CapturedFrame,
        force_idr: bool,
    ) -> Result<Vec<EncodedPacket>, VideoError> {
        self.try_encode(frame, force_idr).map_err(|err| err.0)
    }

    fn try_encode(
        &mut self,
        frame: &CapturedFrame,
        force_idr: bool,
    ) -> Result<Vec<EncodedPacket>, EncodeError> {
        let mut out = Vec::new();
        let size = (
            usize::from(self.config.width & !1),
            usize::from(self.config.height & !1),
        );
        let started = Instant::now();
        let index = loop {
            if let Some(index) = self.codec.dequeue_input(Duration::from_millis(5))? {
                break index;
            }
            self.drain(Duration::ZERO, &mut out)?;
            if started.elapsed() > INPUT_TIMEOUT {
                return Err(VideoError::EncodeFailed(format!(
                    "{} stopped taking pictures",
                    self.name
                ))
                .into());
            }
        };
        let buffer = self.codec.input(index)?;
        // Some buffers lack the padding of the last row.
        let bytes = self.layout.size(size.1).min(buffer.len());
        let filled = self.converter.fill(frame, size, self.layout, buffer);
        if let Err(err) = filled {
            // The buffer has to go back, or the encoder runs out of them.
            self.codec
                .queue(index, 0, self.last_timestamp_us.unwrap_or(0))?;
            return Err(err.into());
        }
        // Rate control needs the real distance between pictures, and strictly rising times.
        let captured = frame
            .captured_at
            .saturating_duration_since(self.started)
            .as_micros() as u64;
        let timestamp_us = self
            .last_timestamp_us
            .map_or(captured, |last| captured.max(last + 1_000));
        self.last_timestamp_us = Some(timestamp_us);
        self.keyframe_wanted |= force_idr;
        // One request is enough for encoders that work a few pictures ahead. Ask again if it got
        // lost.
        let due = self
            .keyframe_asked
            .is_none_or(|asked| asked.elapsed() > KEYFRAME_RETRY);
        if force_idr || (self.keyframe_wanted && due) {
            self.keyframe_asked = Some(Instant::now());
            self.codec.set_parameter("request-sync", 0)?;
        }
        self.codec.queue(index, bytes, timestamp_us)?;
        self.collect(timestamp_us, &mut out)?;
        Ok(out)
    }

    /// Take finished packets, giving the encoder time to finish the picture just put in.
    fn collect(
        &mut self,
        timestamp_us: u64,
        out: &mut Vec<EncodedPacket>,
    ) -> Result<(), EncodeError> {
        if self.slow_frames >= PATIENCE {
            self.drain(Duration::ZERO, out)?;
            return Ok(());
        }
        let budget = Duration::from_secs(1) / u32::from(self.config.fps.clamp(1, 240)) * 3 / 4;
        let deadline = Instant::now() + budget;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if self.drain(left, out)? >= Some(timestamp_us) {
                self.slow_frames = 0;
                return Ok(());
            }
            if left.is_zero() {
                self.slow_frames += 1;
                if self.slow_frames == PATIENCE {
                    debug!(encoder = %self.name, "encoder works ahead; no longer waiting for it");
                }
                return Ok(());
            }
        }
    }

    /// Everything finished by now, after waiting up to `wait` for the first. Returns the time of
    /// the newest picture.
    fn drain(
        &mut self,
        mut wait: Duration,
        out: &mut Vec<EncodedPacket>,
    ) -> Result<Option<u64>, CodecError> {
        let mut newest = None;
        loop {
            let packet = match self.codec.dequeue_output(wait)? {
                Dequeued::Output(packet) => packet,
                Dequeued::Changed => continue,
                Dequeued::Nothing => return Ok(newest),
            };
            if !packet.is_empty() {
                let data = self.codec.read(&packet)?;
                if packet.is_config() {
                    // SPS and PPS come once, ahead of the first picture.
                    let _ = self.params.normalise_access_unit(&data);
                } else {
                    wait = Duration::ZERO;
                    newest = Some(packet.timestamp_us);
                    let (data, idr) = self.params.normalise_access_unit(&data);
                    let keyframe = idr || packet.is_keyframe();
                    self.keyframe_wanted &= !keyframe;
                    out.push(EncodedPacket { data, keyframe });
                }
            }
            self.codec.release(packet.index, false)?;
        }
    }
}

impl CodecInfo {
    /// Best profile of an encoder with its highest level.
    fn encoder_profile(&self) -> Option<(u32, u32)> {
        let levels: HashMap<u32, u32> = self.profiles.iter().copied().collect();
        [
            catalog::PROFILE_HIGH,
            catalog::PROFILE_MAIN,
            catalog::PROFILE_BASELINE,
        ]
        .into_iter()
        .find_map(|p| levels.get(&p).map(|level| (p, *level)))
    }
}

fn attempts(info: Option<&CodecInfo>) -> Vec<Attempt> {
    let known = [COLOR_SEMI_PLANAR, COLOR_PLANAR];
    let formats: Vec<i32> = known
        .into_iter()
        .filter(|c| info.is_none_or(|i| i.color_formats.contains(c)))
        .collect();
    [true, false]
        .into_iter()
        .flat_map(|tuned| {
            formats.iter().map(move |&color_format| Attempt {
                color_format,
                tuned,
            })
        })
        .collect()
}

fn bits_per_second(kbps: u32) -> i32 {
    (kbps.clamp(100, 200_000) * 1_000) as i32
}
