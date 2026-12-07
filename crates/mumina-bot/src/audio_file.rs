//! Turn audio files into the 48 kHz mono PCM a bot speaks, and probe media durations.
//!
//! WAV (PCM 8/16/24/32-bit, IEEE float) is parsed in pure Rust so it always works. Every other
//! format (MP3, Ogg, FLAC, the sound track of MP4/MKV/WebM videos, ...) goes through the FFmpeg
//! libraries Mumina loads at runtime (`mumina_video::MediaDecoder`); without them those formats
//! fail with an explicit error. Blocking: call from `spawn_blocking` or a plain thread.

use std::path::Path;

use mumina_video::{DecodedPixelFormat, MediaDecoder, MediaDecoderConfig, MediaItem};

use crate::{BOT_SAMPLE_RATE_HZ, BotError};

/// Longest clip a bot loads into memory to speak (30 minutes of 48 kHz mono `f32` ≈ 330 MiB is
/// too much; 15 minutes ≈ 165 MiB is the cap).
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
    decode_with_ffmpeg(bytes)
}

/// Media duration via FFmpeg (`None` when unknown or FFmpeg is unavailable).
#[must_use]
pub fn probe_duration_ms(bytes: Vec<u8>) -> Option<u64> {
    if is_wav(&bytes) {
        return parse_wav(&bytes)
            .ok()
            .map(|(mono, rate)| mono.len() as u64 * 1000 / u64::from(rate.max(1)));
    }
    let config = MediaDecoderConfig {
        max_width: 16,
        max_height: 16,
        format: DecodedPixelFormat::I420,
        audio_rate: None,
    };
    MediaDecoder::open(bytes, &config)
        .ok()
        .and_then(|(_, info)| info.duration_ms)
}

fn decode_with_ffmpeg(bytes: Vec<u8>) -> Result<Vec<f32>, BotError> {
    let config = MediaDecoderConfig {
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

fn is_wav(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

/// Parse a RIFF/WAVE file into mono `f32` (channels averaged) and its sample rate.
pub fn parse_wav(bytes: &[u8]) -> Result<(Vec<f32>, u32), BotError> {
    let bad = |what: &str| BotError::Audio(format!("unsupported WAV file: {what}"));
    if !is_wav(bytes) {
        return Err(bad("missing RIFF/WAVE header"));
    }
    let mut pos = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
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
            b"data" => data = Some(body),
            _ => {}
        }
        // Chunks are word-aligned.
        pos = body_start.saturating_add(len).saturating_add(len & 1);
    }
    let (format, channels, rate, bits) = fmt.ok_or_else(|| bad("no fmt chunk"))?;
    let data = data.ok_or_else(|| bad("no data chunk"))?;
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
    let frames = (data.len() / frame_bytes).min(MAX_SPEAK_SAMPLES);
    let scale = 1.0 / f32::from(channels);
    let mono = data
        .chunks_exact(frame_bytes)
        .take(frames)
        .map(|frame| {
            let sum: f32 = frame.chunks_exact(width).map(decode).sum();
            let v = sum * scale;
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        })
        .collect();
    Ok((mono, rate))
}

/// Linear-interpolation resampler (good enough for speech and bot sound effects).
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
}
