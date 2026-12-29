//! Turn audio files into 48 kHz mono or interleaved stereo PCM for bots, stream long music tracks
//! without loading huge uncompressed PCM buffers into memory, and probe media durations.
//!
//! WAV (PCM 8/16/24/32-bit, IEEE float) is parsed in pure Rust so it always works. Every other
//! format (MP3, Ogg, Opus/WebM, M4A/AAC, FLAC, the sound track of MP4/MKV/WebM videos, ...) goes
//! through the FFmpeg libraries Mumina loads at runtime (`mumina_video::MediaDecoder`); without
//! them those formats fail with an explicit error. Blocking: call from `spawn_blocking` or a plain
//! thread.

use std::path::Path;

use mumina_audio::StereoResampler;
use mumina_video::{DecodedPixelFormat, MediaDecoder, MediaDecoderConfig, MediaItem};

use crate::{BOT_SAMPLE_RATE_HZ, BotError};

/// Longest clip a bot loads fully into memory via one-shot `decode_audio_*` (15 minutes).
/// Streaming playback ([`AudioTrackStream`]) has no duration cap.
pub const MAX_SPEAK_SECONDS: u64 = 15 * 60;
const MAX_SPEAK_SAMPLES: usize = (MAX_SPEAK_SECONDS * BOT_SAMPLE_RATE_HZ as u64) as usize;

/// Decode a file to 48 kHz mono `f32`.
pub fn decode_audio_file(path: &Path) -> Result<Vec<f32>, BotError> {
    decode_audio_bytes(std::fs::read(path)?)
}

/// Decode in-memory file bytes to 48 kHz mono `f32`.
pub fn decode_audio_bytes(bytes: Vec<u8>) -> Result<Vec<f32>, BotError> {
    if is_wav(&bytes) {
        let (mono, rate) = parse_wav(&bytes)?;
        return Ok(resample_linear(&mono, rate, BOT_SAMPLE_RATE_HZ));
    }
    decode_with_ffmpeg_mono(bytes)
}

/// Decode a file to 48 kHz interleaved stereo `f32` (`[L0, R0, L1, R1, ...]`).
pub fn decode_audio_file_stereo(path: &Path) -> Result<Vec<f32>, BotError> {
    decode_audio_bytes_stereo(std::fs::read(path)?)
}

/// Decode in-memory file bytes to 48 kHz interleaved stereo `f32` (`[L0, R0, L1, R1, ...]`).
pub fn decode_audio_bytes_stereo(bytes: Vec<u8>) -> Result<Vec<f32>, BotError> {
    if is_wav(&bytes) {
        let (stereo, rate) = parse_wav_stereo(&bytes)?;
        return Ok(resample_stereo_linear(&stereo, rate, BOT_SAMPLE_RATE_HZ));
    }
    decode_with_ffmpeg_stereo(bytes)
}

/// Probe media duration from a file path (`None` when unknown or FFmpeg is unavailable).
#[must_use]
pub fn probe_file_duration_ms(path: &Path) -> Option<u64> {
    let bytes = std::fs::read(path).ok()?;
    probe_duration_ms(bytes)
}

/// Target loudness level in dBFS for automatic music track leveling (similar to -14 LUFS).
pub const TARGET_LOUDNESS_DBFS: f32 = -14.0;
const MIN_NORM_GAIN_DB: f32 = -12.0;
const MAX_NORM_GAIN_DB: f32 = 12.0;
/// Maximum permitted peak amplitude after applying loudness normalization gain.
const MAX_NORM_PEAK: f32 = 0.98;
/// Silence gate threshold for 400 ms loudness measurement windows (-50 dBFS).
const SILENCE_GATE_POWER: f64 = 1e-5; // 10^(-50/10)

/// Measure a track's active gated RMS loudness and sample peak, returning a recommended
/// peak-protected normalization gain in dB (clamped to `[-12.0, +12.0]`).
///
/// Blocking: call from `tokio::task::spawn_blocking` or a worker thread.
#[must_use]
pub fn measure_track_loudness_db(path: &Path) -> Option<f32> {
    let mut stream = AudioTrackStream::open(path).ok()?;
    const WINDOW_FRAMES: usize = 19_200; // 400 ms @ 48 kHz
    let mut chunk = Vec::with_capacity(8192);
    let mut window_energy = 0.0_f64;
    let mut window_frames = 0usize;
    let mut active_power_sum = 0.0_f64;
    let mut active_windows = 0u64;
    let mut fallback_energy = 0.0_f64;
    let mut total_frames = 0u64;
    let mut peak = 0.0_f32;

    loop {
        chunk.clear();
        match stream.next_chunk(&mut chunk) {
            Ok(true) => {
                for &[l, r] in chunk.as_chunks::<2>().0 {
                    let l = if l.is_finite() { l } else { 0.0 };
                    let r = if r.is_finite() { r } else { 0.0 };
                    peak = peak.max(l.abs().max(r.abs()));
                    let power = 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r));
                    window_energy += power;
                    fallback_energy += power;
                    window_frames += 1;
                    total_frames += 1;
                    if window_frames >= WINDOW_FRAMES {
                        let mean_p = window_energy / window_frames as f64;
                        if mean_p >= SILENCE_GATE_POWER {
                            active_power_sum += mean_p;
                            active_windows += 1;
                        }
                        window_energy = 0.0;
                        window_frames = 0;
                    }
                }
            }
            Ok(false) => break,
            Err(_) => return None,
        }
    }
    if window_frames > 0 {
        let mean_p = window_energy / window_frames as f64;
        if mean_p >= SILENCE_GATE_POWER {
            active_power_sum += mean_p;
            active_windows += 1;
        }
    }
    if total_frames == 0 || peak < 1e-5 {
        return Some(0.0);
    }

    let mean_power = if active_windows > 0 {
        active_power_sum / active_windows as f64
    } else {
        fallback_energy / total_frames as f64
    };
    if mean_power <= 1e-12 {
        return Some(0.0);
    }
    let rms_db = (10.0 * mean_power.log10()) as f32;
    let mut gain_db = (TARGET_LOUDNESS_DBFS - rms_db).clamp(MIN_NORM_GAIN_DB, MAX_NORM_GAIN_DB);
    // Peak protection: never push sample peaks above MAX_NORM_PEAK (-0.17 dBFS).
    let max_gain_for_peak_db = 20.0 * (MAX_NORM_PEAK / peak).log10();
    if gain_db > max_gain_for_peak_db {
        gain_db = max_gain_for_peak_db.clamp(MIN_NORM_GAIN_DB, MAX_NORM_GAIN_DB);
    }
    Some(gain_db)
}

/// Media duration via WAV header or FFmpeg (`None` when unknown or FFmpeg is unavailable).
#[must_use]
pub fn probe_duration_ms(bytes: Vec<u8>) -> Option<u64> {
    if is_wav(&bytes) {
        return parse_wav_header(&bytes)
            .ok()
            .map(|w| w.total_frames as u64 * 1000 / u64::from(w.rate.max(1)));
    }
    let config = MediaDecoderConfig {
        prefer_hardware: false,
        allow_gpu: false,
        max_width: 16,
        max_height: 16,
        format: DecodedPixelFormat::I420,
        audio_rate: None,
    };
    MediaDecoder::open(bytes, &config)
        .ok()
        .and_then(|(_, info)| info.duration_ms)
}

fn decode_with_ffmpeg_mono(bytes: Vec<u8>) -> Result<Vec<f32>, BotError> {
    let config = MediaDecoderConfig {
        prefer_hardware: false,
        allow_gpu: false,
        max_width: 16,
        max_height: 16,
        format: DecodedPixelFormat::I420,
        audio_rate: Some(BOT_SAMPLE_RATE_HZ),
    };
    let (mut decoder, info) =
        MediaDecoder::open(bytes, &config).map_err(|e| BotError::Audio(e.to_string()))?;
    if !info.has_audio {
        return Err(BotError::Audio("the file has no audio track".into()));
    }
    let mut mono = Vec::new();
    loop {
        match decoder
            .next_item()
            .map_err(|e| BotError::Audio(e.to_string()))?
        {
            MediaItem::Audio { samples, .. } => {
                mono.extend(
                    samples
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|[l, r]| 0.5 * (l + r)),
                );
                if mono.len() >= MAX_SPEAK_SAMPLES {
                    mono.truncate(MAX_SPEAK_SAMPLES);
                    break;
                }
            }
            MediaItem::Video { .. } => {}
            MediaItem::End => break,
        }
    }
    Ok(mono)
}

fn decode_with_ffmpeg_stereo(bytes: Vec<u8>) -> Result<Vec<f32>, BotError> {
    let config = MediaDecoderConfig {
        prefer_hardware: false,
        allow_gpu: false,
        max_width: 16,
        max_height: 16,
        format: DecodedPixelFormat::I420,
        audio_rate: Some(BOT_SAMPLE_RATE_HZ),
    };
    let (mut decoder, info) =
        MediaDecoder::open(bytes, &config).map_err(|e| BotError::Audio(e.to_string()))?;
    if !info.has_audio {
        return Err(BotError::Audio("the file has no audio track".into()));
    }
    let max_floats = MAX_SPEAK_SAMPLES * 2;
    let mut stereo = Vec::new();
    loop {
        match decoder
            .next_item()
            .map_err(|e| BotError::Audio(e.to_string()))?
        {
            MediaItem::Audio { samples, .. } => {
                stereo.extend_from_slice(samples);
                if stereo.len() >= max_floats {
                    stereo.truncate(max_floats);
                    break;
                }
            }
            MediaItem::Video { .. } => {}
            MediaItem::End => break,
        }
    }
    Ok(stereo)
}

/// Incremental 48 kHz interleaved stereo decoder for long music files (no 15-minute PCM RAM cap).
pub struct AudioTrackStream {
    inner: TrackStreamInner,
    duration_ms: Option<u64>,
}

enum TrackStreamInner {
    Wav {
        bytes: Vec<u8>,
        data_offset: usize,
        total_frames: usize,
        cursor_frame: usize,
        channels: u16,
        width: usize,
        decode: fn(&[u8]) -> f32,
        rate: u32,
        resampler: Box<StereoResampler>,
        raw_stereo: Vec<f32>,
    },
    Ffmpeg {
        decoder: MediaDecoder,
        skip_until_ms: Option<i64>,
    },
}

impl AudioTrackStream {
    /// Open an audio (or video) file for incremental 48 kHz stereo streaming.
    pub fn open(path: &Path) -> Result<Self, BotError> {
        let bytes = std::fs::read(path)?;
        Self::open_bytes(bytes)
    }

    /// Open in-memory media bytes for incremental 48 kHz stereo streaming.
    pub fn open_bytes(bytes: Vec<u8>) -> Result<Self, BotError> {
        if is_wav(&bytes) {
            let hdr = parse_wav_header(&bytes)?;
            let duration_ms = Some(hdr.total_frames as u64 * 1000 / u64::from(hdr.rate.max(1)));
            return Ok(Self {
                inner: TrackStreamInner::Wav {
                    bytes,
                    data_offset: hdr.data_offset,
                    total_frames: hdr.total_frames,
                    cursor_frame: 0,
                    channels: hdr.channels,
                    width: hdr.width,
                    decode: hdr.decode,
                    rate: hdr.rate,
                    resampler: Box::new(StereoResampler::new(hdr.rate, BOT_SAMPLE_RATE_HZ)),
                    raw_stereo: Vec::with_capacity(4096),
                },
                duration_ms,
            });
        }

        let config = MediaDecoderConfig {
            prefer_hardware: false,
            allow_gpu: false,
            max_width: 16,
            max_height: 16,
            format: DecodedPixelFormat::I420,
            audio_rate: Some(BOT_SAMPLE_RATE_HZ),
        };
        let (decoder, info) =
            MediaDecoder::open(bytes, &config).map_err(|e| BotError::Audio(e.to_string()))?;
        if !info.has_audio {
            return Err(BotError::Audio("the file has no audio track".into()));
        }
        Ok(Self {
            inner: TrackStreamInner::Ffmpeg {
                decoder,
                skip_until_ms: None,
            },
            duration_ms: info.duration_ms,
        })
    }

    /// Known track duration in milliseconds, if reported by the container.
    #[must_use]
    pub const fn duration_ms(&self) -> Option<u64> {
        self.duration_ms
    }

    /// Decode the next chunk of 48 kHz interleaved stereo `f32` samples into `out`.
    /// Returns `Ok(true)` if samples were produced, or `Ok(false)` at end of track.
    pub fn next_chunk(&mut self, out: &mut Vec<f32>) -> Result<bool, BotError> {
        let before = out.len();
        match &mut self.inner {
            TrackStreamInner::Wav {
                bytes,
                data_offset,
                total_frames,
                cursor_frame,
                channels,
                width,
                decode,
                resampler,
                raw_stereo,
                ..
            } => {
                if *cursor_frame >= *total_frames {
                    return Ok(false);
                }
                const CHUNK_FRAMES: usize = 2048;
                let frame_bytes = *width * usize::from(*channels);
                let take = (*total_frames - *cursor_frame).min(CHUNK_FRAMES);
                let byte_start = *data_offset + *cursor_frame * frame_bytes;
                let byte_end = byte_start + take * frame_bytes;
                let slice = &bytes[byte_start..byte_end];

                raw_stereo.clear();
                decode_wav_frames_stereo(slice, *channels, *width, *decode, raw_stereo);
                *cursor_frame += take;

                resampler.process(raw_stereo, out);
                Ok(out.len() > before || *cursor_frame < *total_frames)
            }
            TrackStreamInner::Ffmpeg {
                decoder,
                skip_until_ms,
            } => loop {
                match decoder
                    .next_item()
                    .map_err(|e| BotError::Audio(e.to_string()))?
                {
                    MediaItem::Audio { pts_ms, samples } => {
                        if let Some(target_ms) = *skip_until_ms {
                            let chunk_ms =
                                (samples.len() / 2) as i64 * 1000 / i64::from(BOT_SAMPLE_RATE_HZ);
                            if pts_ms + chunk_ms < target_ms {
                                continue;
                            }
                            *skip_until_ms = None;
                            if pts_ms < target_ms {
                                let drop_frames = ((target_ms - pts_ms) as usize
                                    * BOT_SAMPLE_RATE_HZ as usize)
                                    / 1000;
                                let drop_floats = (drop_frames * 2).min(samples.len());
                                out.extend_from_slice(&samples[drop_floats..]);
                                if out.len() > before {
                                    return Ok(true);
                                }
                                continue;
                            }
                        }
                        if !samples.is_empty() {
                            out.extend_from_slice(samples);
                            return Ok(true);
                        }
                    }
                    MediaItem::Video { .. } => {}
                    MediaItem::End => return Ok(false),
                }
            },
        }
    }

    /// Seek to `position_ms` (clamped to duration if known). Returns the effective target position.
    pub fn seek_ms(&mut self, position_ms: u64) -> Result<u64, BotError> {
        let clamped = self
            .duration_ms
            .map_or(position_ms, |dur| position_ms.min(dur));
        match &mut self.inner {
            TrackStreamInner::Wav {
                total_frames,
                cursor_frame,
                rate,
                resampler,
                ..
            } => {
                let target_frame = ((clamped as u128 * u128::from(*rate)) / 1000) as usize;
                *cursor_frame = target_frame.min(*total_frames);
                resampler.reset();
                Ok(clamped)
            }
            TrackStreamInner::Ffmpeg {
                decoder,
                skip_until_ms,
            } => {
                decoder
                    .seek(clamped)
                    .map_err(|e| BotError::Audio(e.to_string()))?;
                *skip_until_ms = Some(i64::try_from(clamped).unwrap_or(i64::MAX / 2));
                Ok(clamped)
            }
        }
    }
}

fn is_wav(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

struct WavHeader {
    channels: u16,
    rate: u32,
    width: usize,
    decode: fn(&[u8]) -> f32,
    data_offset: usize,
    total_frames: usize,
}

fn parse_wav_header(bytes: &[u8]) -> Result<WavHeader, BotError> {
    let bad = |what: &str| BotError::Audio(format!("unsupported WAV file: {what}"));
    if !is_wav(bytes) {
        return Err(bad("missing RIFF/WAVE header"));
    }
    let mut pos = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<(usize, usize)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(len).min(bytes.len());
        let body = &bytes[body_start..body_end];
        match id {
            b"fmt " if body.len() >= 16 => {
                let le16 = |o: usize| u16::from_le_bytes([body[o], body[o + 1]]);
                let mut format = le16(0);
                let channels = le16(2);
                let rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                let bits = le16(14);
                // WAVE_FORMAT_EXTENSIBLE: the real format is the first 2 bytes of the sub-GUID.
                if format == 0xFFFE && body.len() >= 26 {
                    format = le16(24);
                }
                fmt = Some((format, channels, rate, bits));
            }
            b"data" => data = Some((body_start, body_end - body_start)),
            _ => {}
        }
        // Chunks are word-aligned.
        pos = body_start.saturating_add(len).saturating_add(len & 1);
    }
    let (format, channels, rate, bits) = fmt.ok_or_else(|| bad("no fmt chunk"))?;
    let (data_offset, data_len) = data.ok_or_else(|| bad("no data chunk"))?;
    if channels == 0 || rate == 0 {
        return Err(bad("zero channels or sample rate"));
    }
    let width = usize::from(bits / 8);
    let decode: fn(&[u8]) -> f32 = match (format, bits) {
        (1, 8) => |b| (f32::from(b[0]) - 128.0) / 128.0,
        (1, 16) => |b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0,
        (1, 24) => |b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
        (1, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
        (3, 32) => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        _ => return Err(bad(&format!("format {format} with {bits} bits per sample"))),
    };
    let frame_bytes = width * usize::from(channels);
    if frame_bytes == 0 {
        return Err(bad("zero-width sample frame"));
    }
    let total_frames = data_len / frame_bytes;
    Ok(WavHeader {
        channels,
        rate,
        width,
        decode,
        data_offset,
        total_frames,
    })
}

fn sanitize_sample(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn decode_wav_frames_stereo(
    data: &[u8],
    channels: u16,
    width: usize,
    decode: fn(&[u8]) -> f32,
    out: &mut Vec<f32>,
) {
    let ch = usize::from(channels);
    let frame_bytes = width * ch;
    out.reserve((data.len() / frame_bytes) * 2);
    for frame in data.chunks_exact(frame_bytes) {
        match ch {
            1 => {
                let s = sanitize_sample(decode(&frame[..width]));
                out.push(s);
                out.push(s);
            }
            2 => {
                let l = sanitize_sample(decode(&frame[..width]));
                let r = sanitize_sample(decode(&frame[width..width * 2]));
                out.push(l);
                out.push(r);
            }
            _ => {
                // Multi-channel WAV: fold even channels to L, odd channels to R.
                let mut l_sum = 0.0_f32;
                let mut r_sum = 0.0_f32;
                let mut l_cnt = 0.0_f32;
                let mut r_cnt = 0.0_f32;
                for (i, sample_bytes) in frame.chunks_exact(width).enumerate() {
                    let s = decode(sample_bytes);
                    if i % 2 == 0 {
                        l_sum += s;
                        l_cnt += 1.0;
                    } else {
                        r_sum += s;
                        r_cnt += 1.0;
                    }
                }
                out.push(sanitize_sample(l_sum / l_cnt.max(1.0)));
                out.push(sanitize_sample(r_sum / r_cnt.max(1.0)));
            }
        }
    }
}

/// Parse a RIFF/WAVE file into mono `f32` (channels averaged) and its sample rate.
pub fn parse_wav(bytes: &[u8]) -> Result<(Vec<f32>, u32), BotError> {
    let hdr = parse_wav_header(bytes)?;
    let frame_bytes = hdr.width * usize::from(hdr.channels);
    let frames = hdr.total_frames.min(MAX_SPEAK_SAMPLES);
    let data = &bytes[hdr.data_offset..hdr.data_offset + frames * frame_bytes];
    let scale = 1.0 / f32::from(hdr.channels);
    let mono = data
        .chunks_exact(frame_bytes)
        .map(|frame| {
            let sum: f32 = frame.chunks_exact(hdr.width).map(hdr.decode).sum();
            sanitize_sample(sum * scale)
        })
        .collect();
    Ok((mono, hdr.rate))
}

/// Parse a RIFF/WAVE file into interleaved stereo `f32` (`[L0, R0, ...]`) and its sample rate.
pub fn parse_wav_stereo(bytes: &[u8]) -> Result<(Vec<f32>, u32), BotError> {
    let hdr = parse_wav_header(bytes)?;
    let frame_bytes = hdr.width * usize::from(hdr.channels);
    let frames = hdr.total_frames.min(MAX_SPEAK_SAMPLES);
    let data = &bytes[hdr.data_offset..hdr.data_offset + frames * frame_bytes];
    let mut stereo = Vec::with_capacity(frames * 2);
    decode_wav_frames_stereo(data, hdr.channels, hdr.width, hdr.decode, &mut stereo);
    Ok((stereo, hdr.rate))
}

/// Linear-interpolation resampler for mono PCM.
#[must_use]
pub fn resample_linear(input: &[f32], from_hz: u32, to_hz: u32) -> Vec<f32> {
    if from_hz == to_hz || input.is_empty() {
        return input.to_vec();
    }
    let ratio = f64::from(from_hz) / f64::from(to_hz);
    let out_len = ((input.len() as f64) / ratio).floor() as usize;
    (0..out_len)
        .map(|i| {
            let src = i as f64 * ratio;
            let idx = src.floor() as usize;
            let frac = (src - idx as f64) as f32;
            let a = input[idx.min(input.len() - 1)];
            let b = input[(idx + 1).min(input.len() - 1)];
            a + (b - a) * frac
        })
        .collect()
}

/// Linear-interpolation resampler for interleaved stereo PCM (`[L0, R0, ...]`).
#[must_use]
pub fn resample_stereo_linear(input: &[f32], from_hz: u32, to_hz: u32) -> Vec<f32> {
    let in_frames = input.len() / 2;
    if from_hz == to_hz || in_frames == 0 {
        return input[..in_frames * 2].to_vec();
    }
    let ratio = f64::from(from_hz) / f64::from(to_hz);
    let out_frames = ((in_frames as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let src = i as f64 * ratio;
        let idx = src.floor() as usize;
        let frac = (src - idx as f64) as f32;
        let a_idx = idx.min(in_frames - 1) * 2;
        let b_idx = (idx + 1).min(in_frames - 1) * 2;
        out.push(input[a_idx] + (input[b_idx] - input[a_idx]) * frac);
        out.push(input[a_idx + 1] + (input[b_idx + 1] - input[a_idx + 1]) * frac);
    }
    out
}

/// Encode 16-bit PCM mono WAV bytes (for tests and for bots that synthesize sound).
#[must_use]
pub fn encode_wav_pcm16(samples: &[f32], rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// Encode 16-bit PCM interleaved stereo WAV bytes (`[L0, R0, ...]`).
#[must_use]
pub fn encode_wav_stereo_pcm16(interleaved_stereo: &[f32], rate: u32) -> Vec<u8> {
    let pairs = interleaved_stereo.len() / 2;
    let samples = &interleaved_stereo[..pairs * 2];
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trip_and_resample() {
        let tone: Vec<f32> = (0..1600).map(|i| 0.5 * (i as f32 * 0.05).sin()).collect();
        let wav = encode_wav_pcm16(&tone, 16_000);
        let (mono, rate) = parse_wav(&wav).expect("parse");
        assert_eq!(rate, 16_000);
        assert_eq!(mono.len(), tone.len());
        assert!(mono.iter().zip(&tone).all(|(a, b)| (a - b).abs() < 1e-3));

        let pcm = decode_audio_bytes(wav.clone()).expect("decode");
        assert_eq!(pcm.len(), 4_800); // 0.1 s at 48 kHz
        assert_eq!(probe_duration_ms(wav), Some(100));
    }

    #[test]
    fn stereo_float_wav_is_downmixed() {
        let mut wav = Vec::new();
        let frames: [[f32; 2]; 3] = [[1.0, 0.0], [0.5, 0.5], [-1.0, -1.0]];
        let data_len = (frames.len() * 8) as u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&3u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&(48_000u32 * 8).to_le_bytes());
        wav.extend_from_slice(&8u16.to_le_bytes());
        wav.extend_from_slice(&32u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        for [l, r] in frames {
            wav.extend_from_slice(&l.to_le_bytes());
            wav.extend_from_slice(&r.to_le_bytes());
        }
        let (mono, rate) = parse_wav(&wav).expect("parse float");
        assert_eq!(rate, 48_000);
        assert_eq!(mono, vec![0.5, 0.5, -1.0]);
    }

    #[test]
    fn rejects_non_wav_garbage_without_ffmpeg_panics() {
        assert!(parse_wav(b"RIFF\0\0\0\0WAVE").is_err());
        assert!(decode_audio_bytes(b"definitely not media".to_vec()).is_err());
    }

    #[test]
    fn stereo_wav_round_trip_stream_and_seek() {
        let frames = 4800; // 100 ms @ 48 kHz
        let mut stereo = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let v = if i < frames / 2 { 0.5 } else { -0.5 };
            stereo.push(v); // L
            stereo.push(-v); // R (inverted)
        }
        let wav = encode_wav_stereo_pcm16(&stereo, 48_000);
        let decoded = decode_audio_bytes_stereo(wav.clone()).expect("decode stereo");
        assert_eq!(decoded.len(), frames * 2);
        assert!((decoded[0] - 0.5).abs() < 1e-3);
        assert!((decoded[1] + 0.5).abs() < 1e-3);

        let mut stream = AudioTrackStream::open_bytes(wav).expect("open stream");
        assert_eq!(stream.duration_ms(), Some(100));
        // Seek halfway (50 ms -> second half where L = -0.5, R = +0.5).
        assert_eq!(stream.seek_ms(50).expect("seek"), 50);
        let mut out = Vec::new();
        while stream.next_chunk(&mut out).expect("chunk") {}
        assert_eq!(out.len(), (frames / 2) * 2);
        assert!((out[0] + 0.5).abs() < 1e-3);
        assert!((out[1] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn measures_loudness_normalization_gain_with_peak_protection() {
        use std::f32::consts::TAU;

        let dir = std::env::temp_dir().join(format!("mumina-norm-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");

        // Quiet 440 Hz sine (amplitude 0.05 -> RMS ~ -29 dBFS): should get strong positive boost
        // capped at +12 dB (and well below peak limit).
        let frames = 48_000; // 1.0 s
        let mut quiet = Vec::with_capacity(frames * 2);
        let mut loud = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let s = (TAU * 440.0 * i as f32 / 48_000.0).sin();
            quiet.push(0.05 * s);
            quiet.push(0.05 * s);
            loud.push(0.95 * s);
            loud.push(0.95 * s);
        }
        let quiet_path = dir.join("quiet.wav");
        let loud_path = dir.join("loud.wav");
        std::fs::write(&quiet_path, encode_wav_stereo_pcm16(&quiet, 48_000)).expect("write quiet");
        std::fs::write(&loud_path, encode_wav_stereo_pcm16(&loud, 48_000)).expect("write loud");

        let quiet_gain = measure_track_loudness_db(&quiet_path).expect("quiet gain");
        let loud_gain = measure_track_loudness_db(&loud_path).expect("loud gain");
        assert!(
            quiet_gain > 8.0 && quiet_gain <= 12.0,
            "expected positive boost for quiet track, got {quiet_gain} dB"
        );
        assert!(
            (-12.0..-6.0).contains(&loud_gain),
            "expected attenuation for loud track, got {loud_gain} dB"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
