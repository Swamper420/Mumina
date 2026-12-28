//! Real-time safe `cpal` device selection, buffer sizing, and stream builders.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer};

use crate::{AudioError, INTERNAL_SAMPLE_RATE_HZ};

pub(crate) fn select_input_device(requested_id: Option<&str>) -> Result<cpal::Device, AudioError> {
    let host = cpal::default_host();
    // Android routes audio itself; see `list_audio_devices`. A device saved by an older
    // version would only cost the slow probe and could pick the wrong device.
    let requested_id = requested_id.filter(|_| !cfg!(target_os = "android"));
    if let Some(id) = requested_id
        && let Ok(mut devs) = host.input_devices()
        && let Some(found) = devs.find(|d| d.description().is_ok_and(|desc| desc.name() == id))
    {
        return Ok(found);
    }
    host.default_input_device()
        .ok_or_else(|| AudioError::DeviceError("no audio input device available".to_string()))
}

pub(crate) fn select_output_device(requested_id: Option<&str>) -> Result<cpal::Device, AudioError> {
    let host = cpal::default_host();
    let requested_id = requested_id.filter(|_| !cfg!(target_os = "android"));
    if let Some(id) = requested_id
        && let Ok(mut devs) = host.output_devices()
        && let Some(found) = devs.find(|d| d.description().is_ok_and(|desc| desc.name() == id))
    {
        return Ok(found);
    }
    host.default_output_device()
        .ok_or_else(|| AudioError::DeviceError("no audio output device available".to_string()))
}

/// Compute a safe ALSA `BufferSize::Fixed` frame count for `cpal` on Linux.
///
/// `cpal`'s ALSA backend divides `BufferSize::Fixed(v)` by 4 for `period_size` and uses `v` for
/// total `buffer_size`. Passing 10 ms (480 frames) directly therefore requests a 120-frame (2.5 ms)
/// period, which collapses PipeWire's audio quantum and causes periodic XRUN buzzing even on silent
/// streams. We treat `buffer_ms` as the target period, enforce a 512-frame PipeWire-friendly power-of-two
/// floor (~10.7 ms at 48 kHz), and pass `period * 4` so ALSA gets `period_size == period`.
#[cfg(any(target_os = "linux", test))]
fn compute_alsa_buffer_size(
    sample_rate_hz: u32,
    buffer_size_range: cpal::SupportedBufferSize,
    buffer_ms: u16,
) -> BufferSize {
    let raw_period = (sample_rate_hz.saturating_mul(u32::from(buffer_ms.clamp(5, 60)))) / 1000;
    let period = raw_period.max(512).next_power_of_two().min(4096);
    let total_buffer = period.saturating_mul(4);
    if let cpal::SupportedBufferSize::Range { min, max } = buffer_size_range
        && total_buffer >= min
        && total_buffer <= max
    {
        return BufferSize::Fixed(total_buffer);
    }
    BufferSize::Default
}

/// Compute a safe non-ALSA (WASAPI/CoreAudio) `BufferSize` with a 20 ms minimum floor so
/// Windows shared-mode WASAPI (10 ms engine period) does not glitch on single-period boundaries.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn compute_non_alsa_buffer_size(
    sample_rate_hz: u32,
    buffer_size_range: cpal::SupportedBufferSize,
    buffer_ms: u16,
) -> BufferSize {
    let safe_ms = u32::from(buffer_ms.clamp(20, 60));
    let desired = (sample_rate_hz.saturating_mul(safe_ms)) / 1000;
    if let cpal::SupportedBufferSize::Range { min, max } = buffer_size_range
        && desired >= min
        && desired <= max
        && desired > 0
    {
        return BufferSize::Fixed(desired);
    }
    BufferSize::Default
}

fn apply_buffer_hint(
    mut cfg: StreamConfig,
    buffer_size_range: cpal::SupportedBufferSize,
    buffer_ms: u16,
) -> StreamConfig {
    #[cfg(target_os = "linux")]
    {
        cfg.buffer_size = compute_alsa_buffer_size(cfg.sample_rate, buffer_size_range, buffer_ms);
    }
    #[cfg(not(target_os = "linux"))]
    {
        cfg.buffer_size =
            compute_non_alsa_buffer_size(cfg.sample_rate, buffer_size_range, buffer_ms);
    }
    cfg
}

fn pick_f32_config(
    ranges: impl Iterator<Item = cpal::SupportedStreamConfigRange>,
    preferred_rate_hz: u32,
    preferred_channels: u16,
    buffer_ms: u16,
) -> Option<(StreamConfig, SampleFormat)> {
    let target_rates = if preferred_rate_hz == INTERNAL_SAMPLE_RATE_HZ {
        [INTERNAL_SAMPLE_RATE_HZ, INTERNAL_SAMPLE_RATE_HZ]
    } else {
        [preferred_rate_hz, INTERNAL_SAMPLE_RATE_HZ]
    };

    let collected: Vec<_> = ranges.collect();
    for match_channels in [true, false] {
        for target_rate in target_rates {
            for r in &collected {
                if r.sample_format() == SampleFormat::F32
                    && r.min_sample_rate() <= target_rate
                    && r.max_sample_rate() >= target_rate
                    && (!match_channels || r.channels() == preferred_channels)
                {
                    let chosen = (*r).with_sample_rate(target_rate);
                    let buf_range = *chosen.buffer_size();
                    let cfg = apply_buffer_hint(chosen.into(), buf_range, buffer_ms);
                    return Some((cfg, SampleFormat::F32));
                }
            }
        }
    }
    None
}

pub(crate) fn pick_input_config(
    device: &cpal::Device,
    preferred_rate_hz: u32,
    buffer_ms: u16,
) -> Result<(StreamConfig, SampleFormat), AudioError> {
    let default_cfg = device
        .default_input_config()
        .map_err(|e| AudioError::DeviceError(format!("default input config: {e}")))?;

    if let Ok(ranges) = device.supported_input_configs()
        && let Some(picked) =
            pick_f32_config(ranges, preferred_rate_hz, default_cfg.channels(), buffer_ms)
    {
        return Ok(picked);
    }

    let fmt = default_cfg.sample_format();
    Ok((default_cfg.into(), fmt))
}

pub(crate) fn pick_output_config(
    device: &cpal::Device,
    preferred_rate_hz: u32,
    buffer_ms: u16,
) -> Result<(StreamConfig, SampleFormat), AudioError> {
    let default_cfg = device
        .default_output_config()
        .map_err(|e| AudioError::DeviceError(format!("default output config: {e}")))?;

    if let Ok(ranges) = device.supported_output_configs()
        && let Some(picked) =
            pick_f32_config(ranges, preferred_rate_hz, default_cfg.channels(), buffer_ms)
    {
        return Ok(picked);
    }

    let fmt = default_cfg.sample_format();
    Ok((default_cfg.into(), fmt))
}

pub(crate) fn build_capture_stream(
    device: &cpal::Device,
    stream_cfg: &StreamConfig,
    sample_format: SampleFormat,
    mut prod: ringbuf::HeapProd<f32>,
) -> Result<Stream, AudioError> {
    let channels = usize::from(stream_cfg.channels).max(1);
    let err_cb = |_| {};

    let stream = match sample_format {
        SampleFormat::F32 => device.build_input_stream(
            *stream_cfg,
            move |data: &[f32], _| {
                let inv = 1.0 / channels as f32;
                for frame in data.chunks_exact(channels) {
                    let mut sum = 0.0_f32;
                    for &s in frame {
                        sum += s;
                    }
                    let _ = prod.try_push(sum * inv);
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            *stream_cfg,
            move |data: &[i16], _| {
                let inv = 1.0 / (channels as f32 * 32_768.0);
                for frame in data.chunks_exact(channels) {
                    let mut sum = 0.0_f32;
                    for &s in frame {
                        sum += f32::from(s);
                    }
                    let _ = prod.try_push(sum * inv);
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            *stream_cfg,
            move |data: &[u16], _| {
                let inv = 1.0 / (channels as f32 * 32_768.0);
                for frame in data.chunks_exact(channels) {
                    let mut sum = 0.0_f32;
                    for &s in frame {
                        sum += f32::from(s) - 32_768.0;
                    }
                    let _ = prod.try_push(sum * inv);
                }
            },
            err_cb,
            None,
        ),
        other => {
            return Err(AudioError::DeviceError(format!(
                "unsupported input sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::DeviceError(format!("build input stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::DeviceError(format!("start input stream: {e}")))?;
    Ok(stream)
}

#[inline]
fn write_stereo_frame<T: Copy>(frame: &mut [T], l: f32, r: f32, convert: &impl Fn(f32) -> T) {
    match frame.len() {
        0 => {}
        1 => frame[0] = convert(0.5 * (l + r)),
        _ => {
            frame[0] = convert(l);
            frame[1] = convert(r);
            for extra in &mut frame[2..] {
                *extra = convert(0.0);
            }
        }
    }
}

pub(crate) fn build_playback_stream(
    device: &cpal::Device,
    stream_cfg: &StreamConfig,
    sample_format: SampleFormat,
    mut cons: ringbuf::HeapCons<f32>,
) -> Result<Stream, AudioError> {
    let channels = usize::from(stream_cfg.channels).max(1);
    let err_cb = |_| {};

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            *stream_cfg,
            move |data: &mut [f32], _| {
                for frame in data.chunks_exact_mut(channels) {
                    let (l, r) = if cons.occupied_len() >= 2 {
                        (cons.try_pop().unwrap_or(0.0), cons.try_pop().unwrap_or(0.0))
                    } else {
                        (0.0, 0.0)
                    };
                    write_stereo_frame(frame, l, r, &|s| s);
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            *stream_cfg,
            move |data: &mut [i16], _| {
                for frame in data.chunks_exact_mut(channels) {
                    let (l, r) = if cons.occupied_len() >= 2 {
                        (cons.try_pop().unwrap_or(0.0), cons.try_pop().unwrap_or(0.0))
                    } else {
                        (0.0, 0.0)
                    };
                    write_stereo_frame(frame, l, r, &|s| (s.clamp(-1.0, 1.0) * 32_767.0) as i16);
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            *stream_cfg,
            move |data: &mut [u16], _| {
                for frame in data.chunks_exact_mut(channels) {
                    let (l, r) = if cons.occupied_len() >= 2 {
                        (cons.try_pop().unwrap_or(0.0), cons.try_pop().unwrap_or(0.0))
                    } else {
                        (0.0, 0.0)
                    };
                    write_stereo_frame(frame, l, r, &|s| {
                        ((s.clamp(-1.0, 1.0) * 32_767.0) + 32_768.0).clamp(0.0, 65_535.0) as u16
                    });
                }
            },
            err_cb,
            None,
        ),
        other => {
            return Err(AudioError::DeviceError(format!(
                "unsupported output sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::DeviceError(format!("build output stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::DeviceError(format!("start output stream: {e}")))?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::super::config::{AudioEngineConfig, SharedAudioState};
    use super::*;

    #[test]
    fn privacy_controls_are_in_place_before_capture_starts() {
        let cfg = AudioEngineConfig {
            initially_muted: true,
            initially_deafened: true,
            mic_test_playback: Some(false),
            ..Default::default()
        };
        let shared = SharedAudioState::from_config(&cfg);
        assert!(shared.muted.load(Ordering::Relaxed));
        assert!(shared.deafened.load(Ordering::Relaxed));
        assert!(shared.loopback_enabled.load(Ordering::Relaxed));
        assert!(!shared.loopback_playback.load(Ordering::Relaxed));
    }

    #[test]
    fn alsa_buffer_size_avoids_tiny_periods() {
        let range = cpal::SupportedBufferSize::Range {
            min: 64,
            max: 16_384,
        };

        // Default 10 ms -> 512-frame period (10.67 ms), 2048-frame total ALSA buffer (v / 4 = 512).
        assert_eq!(
            compute_alsa_buffer_size(48_000, range, 10),
            BufferSize::Fixed(2048)
        );
        // 5 ms still stays floored at 512-frame period so PipeWire never drops to 120 frames.
        assert_eq!(
            compute_alsa_buffer_size(48_000, range, 5),
            BufferSize::Fixed(2048)
        );
        // 20 ms -> 1024-frame period (21.33 ms), 4096-frame total ALSA buffer.
        assert_eq!(
            compute_alsa_buffer_size(48_000, range, 20),
            BufferSize::Fixed(4096)
        );
        // Out-of-range hardware cap falls back cleanly to Default.
        let tiny_range = cpal::SupportedBufferSize::Range { min: 64, max: 1024 };
        assert_eq!(
            compute_alsa_buffer_size(48_000, tiny_range, 10),
            BufferSize::Default
        );
    }

    #[test]
    fn non_alsa_buffer_size_enforces_20ms_floor() {
        let range = cpal::SupportedBufferSize::Range {
            min: 64,
            max: 16_384,
        };
        assert_eq!(
            compute_non_alsa_buffer_size(48_000, range, 10),
            BufferSize::Fixed(960)
        );
        assert_eq!(
            compute_non_alsa_buffer_size(48_000, range, 40),
            BufferSize::Fixed(1920)
        );
    }
}
