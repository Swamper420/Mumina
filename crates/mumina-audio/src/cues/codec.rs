//! Pure-Rust Ogg Opus (RFC 7845) and PCM WAV decoders for real audio cue files.
//!
//! Uses `mumina-audio`'s existing `audiopus` decoder and `StereoResampler` — zero new crate
//! dependencies and zero C build changes. Decodes bundled `.opus` files (and optional user
//! override `.opus` / `.wav` files) into 48 kHz interleaved stereo `f32` PCM (`[L, R, ...]`).

use std::f32::consts::PI;

use audiopus::coder::Decoder as OpusRawDecoder;
use audiopus::{Channels, SampleRate};

use crate::INTERNAL_SAMPLE_RATE_HZ;
use crate::resampler::StereoResampler;

/// Maximum per-frame decoded Opus duration at 48 kHz (120 ms = 5760 stereo frames).
const MAX_OPUS_FRAME_SAMPLES: usize = 5760;

/// Decode a standard Ogg Opus (RFC 7845) byte stream into 48 kHz interleaved stereo `f32` PCM.
pub(crate) fn decode_ogg_opus_stereo(data: &[u8]) -> Result<Vec<f32>, String> {
    let mut pos = 0_usize;
    let mut packets: Vec<(Vec<u8>, Option<u64>)> = Vec::new();
    let mut pending_packet: Vec<u8> = Vec::new();

    while pos + 27 <= data.len() {
        if &data[pos..pos + 4] != b"OggS" {
            return Err("invalid Ogg capture pattern".to_string());
        }
        let header_type = data[pos + 5];
        let continued = (header_type & 0x01) != 0;
        let granule = u64::from_le_bytes(
            data[pos + 6..pos + 14]
                .try_into()
                .map_err(|_| "truncated Ogg granule".to_string())?,
        );
        let seg_count = usize::from(data[pos + 26]);
        let seg_table_start = pos + 27;
        let body_start = seg_table_start + seg_count;
        if body_start > data.len() {
            return Err("truncated Ogg segment table".to_string());
        }
        let seg_table = &data[seg_table_start..body_start];
        let body_len: usize = seg_table.iter().map(|&s| usize::from(s)).sum();
        let page_end = body_start + body_len;
        if page_end > data.len() {
            return Err("truncated Ogg page body".to_string());
        }

        if !continued && !pending_packet.is_empty() {
            pending_packet.clear();
        }

        let mut cursor = body_start;
        let mut page_finished_indices: Vec<usize> = Vec::new();
        for &lacing in seg_table {
            let len = usize::from(lacing);
            pending_packet.extend_from_slice(&data[cursor..cursor + len]);
            cursor += len;
            if lacing < 255 {
                let pkt = std::mem::take(&mut pending_packet);
                page_finished_indices.push(packets.len());
                packets.push((pkt, None));
            }
        }
        if let Some(&last_idx) = page_finished_indices.last()
            && granule != u64::MAX
        {
            packets[last_idx].1 = Some(granule);
        }

        pos = page_end;
    }

    if packets.len() < 3 {
        return Err("Ogg Opus stream missing header or audio packets".to_string());
    }

    let (head, _) = &packets[0];
    if head.len() < 19 || &head[0..8] != b"OpusHead" {
        return Err("missing OpusHead identification header".to_string());
    }
    let pre_skip = usize::from(u16::from_le_bytes([head[10], head[11]]));
    let output_gain_q8 = i16::from_le_bytes([head[16], head[17]]);
    let output_gain = if output_gain_q8 == 0 {
        1.0_f32
    } else {
        10.0_f32.powf(f32::from(output_gain_q8) / (20.0 * 256.0))
    };

    if !packets[1].0.starts_with(b"OpusTags") {
        return Err("missing OpusTags comment header".to_string());
    }

    let mut decoder = OpusRawDecoder::new(SampleRate::Hz48000, Channels::Stereo)
        .map_err(|e| format!("create stereo Opus decoder: {e}"))?;
    let mut frame_buf = vec![0.0_f32; MAX_OPUS_FRAME_SAMPLES * 2];
    let mut out_stereo = Vec::<f32>::new();
    let mut final_granule: Option<u64> = None;

    for (pkt, granule) in &packets[2..] {
        if pkt.is_empty() {
            continue;
        }
        let decoded_frames = decoder
            .decode_float(Some(pkt.as_slice()), frame_buf.as_mut_slice(), false)
            .map_err(|e| format!("decode Opus packet: {e}"))?;
        out_stereo.extend_from_slice(&frame_buf[..decoded_frames * 2]);
        if let Some(g) = *granule {
            final_granule = Some(g);
        }
    }

    // Apply RFC 7845 end-trimming using the last audio page's granule position.
    if let Some(g) = final_granule {
        let max_samples = usize::try_from(g).unwrap_or(usize::MAX).saturating_mul(2);
        if max_samples < out_stereo.len() {
            out_stereo.truncate(max_samples);
        }
    }
    // Trim encoder pre-skip delay at the beginning.
    let skip_samples = pre_skip.saturating_mul(2).min(out_stereo.len());
    if skip_samples > 0 {
        out_stereo.drain(..skip_samples);
    }

    if (output_gain - 1.0).abs() > 1.0e-5 {
        for s in &mut out_stereo {
            *s = (*s * output_gain).clamp(-1.0, 1.0);
        }
    }

    apply_click_guard(&mut out_stereo);
    Ok(out_stereo)
}

/// Decode a standard uncompressed PCM/float WAV file into 48 kHz interleaved stereo `f32` PCM.
///
/// Supports 16-bit PCM, 24-bit PCM, and 32-bit IEEE float, mono or stereo, at any sample rate.
pub(crate) fn decode_wav_stereo(data: &[u8]) -> Result<Vec<f32>, String> {
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".to_string());
    }

    let mut pos = 12_usize;
    let mut format_tag: Option<u16> = None;
    let mut channels: u16 = 0;
    let mut sample_rate: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut pcm_bytes: Option<&[u8]> = None;

    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size).min(data.len());
        let body = &data[body_start..body_end];

        if id == b"fmt " && body.len() >= 16 {
            format_tag = Some(u16::from_le_bytes([body[0], body[1]]));
            channels = u16::from_le_bytes([body[2], body[3]]);
            sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits_per_sample = u16::from_le_bytes([body[14], body[15]]);
        } else if id == b"data" {
            pcm_bytes = Some(body);
        }

        // RIFF chunks are padded to even byte boundaries.
        pos = body_start.saturating_add(size + (size & 1));
    }

    let fmt = format_tag.ok_or_else(|| "WAV missing fmt chunk".to_string())?;
    let raw = pcm_bytes.ok_or_else(|| "WAV missing data chunk".to_string())?;
    if !(1..=2).contains(&channels) || !(8_000..=192_000).contains(&sample_rate) {
        return Err(format!(
            "unsupported WAV geometry: {channels}ch @ {sample_rate} Hz"
        ));
    }

    let ch = usize::from(channels);
    let mut stereo_src = Vec::<f32>::new();
    match (fmt, bits_per_sample) {
        (1, 16) => {
            let frame_bytes = ch * 2;
            stereo_src.reserve((raw.len() / frame_bytes) * 2);
            for frame in raw.chunks_exact(frame_bytes) {
                let l = f32::from(i16::from_le_bytes([frame[0], frame[1]])) / 32_768.0;
                let r = if ch == 2 {
                    f32::from(i16::from_le_bytes([frame[2], frame[3]])) / 32_768.0
                } else {
                    l
                };
                stereo_src.push(l);
                stereo_src.push(r);
            }
        }
        (1, 24) => {
            let frame_bytes = ch * 3;
            stereo_src.reserve((raw.len() / frame_bytes) * 2);
            for frame in raw.chunks_exact(frame_bytes) {
                let decode24 = |b: &[u8]| -> f32 {
                    let v = i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8;
                    #[allow(clippy::cast_precision_loss)]
                    let f = (v as f32) / 8_388_608.0;
                    f
                };
                let l = decode24(&frame[0..3]);
                let r = if ch == 2 { decode24(&frame[3..6]) } else { l };
                stereo_src.push(l);
                stereo_src.push(r);
            }
        }
        (3, 32) => {
            let frame_bytes = ch * 4;
            stereo_src.reserve((raw.len() / frame_bytes) * 2);
            for frame in raw.chunks_exact(frame_bytes) {
                let l =
                    f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]).clamp(-1.0, 1.0);
                let r = if ch == 2 {
                    f32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]).clamp(-1.0, 1.0)
                } else {
                    l
                };
                stereo_src.push(l);
                stereo_src.push(r);
            }
        }
        _ => {
            return Err(format!(
                "unsupported WAV format tag {fmt} ({bits_per_sample}-bit)"
            ));
        }
    }

    let mut stereo_48k = if sample_rate == INTERNAL_SAMPLE_RATE_HZ {
        stereo_src
    } else {
        let mut resampler = StereoResampler::new(sample_rate, INTERNAL_SAMPLE_RATE_HZ);
        let mut out = Vec::with_capacity(stereo_src.len() * 2);
        resampler.process(&stereo_src, &mut out);
        out
    };

    apply_click_guard(&mut stereo_48k);
    Ok(stereo_48k)
}

/// Apply a tiny 1 ms raised-cosine guard on sample 0 and the final 4 ms so clips never pop.
fn apply_click_guard(stereo: &mut [f32]) {
    let frames = stereo.len() / 2;
    if frames < 8 {
        return;
    }
    let in_len = 48_usize.min(frames / 4).max(1);
    for k in 0..in_len {
        #[allow(clippy::cast_precision_loss)]
        let env = 0.5 - 0.5 * (PI * k as f32 / in_len as f32).cos();
        stereo[k * 2] *= env;
        stereo[k * 2 + 1] *= env;
    }
    let out_len = 192_usize.min(frames / 4).max(1);
    let start = frames - out_len;
    for k in 0..out_len {
        #[allow(clippy::cast_precision_loss)]
        let rem = (out_len - k) as f32 / out_len as f32;
        let env = 0.5 - 0.5 * (PI * rem).cos();
        let f = start + k;
        stereo[f * 2] *= env;
        stereo[f * 2 + 1] *= env;
    }
}
