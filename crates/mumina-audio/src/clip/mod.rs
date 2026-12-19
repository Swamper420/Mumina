//! Short voice clips (pet chicken clucks): recording, Opus encoding and decoding.
//!
//! A clip is up to [`MAX_CLUCK_PACKETS`] mono 48 kHz 20 ms Opus packets, each at most
//! [`MAX_CLUCK_PACKET_BYTES`] long. Decoded clips play through the cue paths
//! (`CuePlayer::play_pcm`, `AudioEngine::play_pcm`, `AudioCueHandle::play_pcm`).

mod recorder;

pub use recorder::ClipRecorder;

use crate::opus_codec::{
    MAX_OPUS_PACKET_SAMPLES, OpusConfig, OpusDecoder, OpusEncoder, OpusFrameDuration,
};
use crate::{AudioError, DPDFNET_HOP_SAMPLES, compute_rms_db};

// Copies of `mumina_protocol::coop::{CLUCK_FRAME_SAMPLES, MAX_CLUCK_PACKETS,
// MAX_CLUCK_PACKET_BYTES}`; mumina-audio keeps the cluck codec independent of the wire crate.
// Keep them in sync.
const CLUCK_FRAME_SAMPLES: usize = 960;
const MAX_CLUCK_PACKETS: usize = 100;
const MAX_CLUCK_PACKET_BYTES: usize = 400;

/// 10 ms windows quieter than this (RMS) count as silence when trimming.
const TRIM_SILENCE_DB: f32 = -45.0;
/// Audio kept on each side of the loud part (20 ms).
const TRIM_MARGIN_SAMPLES: usize = 2 * DPDFNET_HOP_SAMPLES;
/// Peak normalization target: −3 dBFS.
const TARGET_PEAK: f32 = 0.707_945_8;
/// Largest boost applied when normalizing quiet clips: +24 dB.
const MAX_GAIN: f32 = 15.848_932;
const CLUCK_BITRATE_KBPS: u16 = 32;

/// Trim silence, normalize and encode 48 kHz mono `pcm` into cluck Opus packets.
///
/// Returns an empty list when the input is empty or silent.
pub fn encode_clip(pcm: &[f32]) -> Result<Vec<Vec<u8>>, AudioError> {
    let Some((start, end)) = loud_bounds(pcm) else {
        return Ok(Vec::new());
    };
    let end = end.min(start + MAX_CLUCK_PACKETS * CLUCK_FRAME_SAMPLES);
    let clip = &pcm[start..end];
    let peak = clip
        .iter()
        .filter(|s| s.is_finite())
        .fold(0.0_f32, |m, s| m.max(s.abs()));
    if peak <= 1e-5 {
        return Ok(Vec::new());
    }
    let gain = (TARGET_PEAK / peak).min(MAX_GAIN);

    let mut encoder = OpusEncoder::new(OpusConfig {
        frame_duration: OpusFrameDuration::Ms20,
        bitrate_kbps: CLUCK_BITRATE_KBPS,
        vbr: true,
        inband_fec: false,
        expected_packet_loss_pct: 0,
        dtx: false,
    })?;
    let mut frame = [0.0_f32; CLUCK_FRAME_SAMPLES];
    let mut buf = [0_u8; MAX_CLUCK_PACKET_BYTES];
    let mut packets = Vec::with_capacity(clip.len().div_ceil(CLUCK_FRAME_SAMPLES));
    for chunk in clip.chunks(CLUCK_FRAME_SAMPLES) {
        frame.fill(0.0);
        for (out, &s) in frame.iter_mut().zip(chunk) {
            *out = if s.is_finite() {
                (s * gain).clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
        let len = encoder.encode_frame(&frame, &mut buf)?;
        if len == 0 {
            return Err(AudioError::Codec(
                "Opus produced an empty packet".to_string(),
            ));
        }
        packets.push(buf[..len].to_vec());
    }
    Ok(packets)
}

/// Decode cluck Opus packets into 48 kHz mono PCM. Packets past the cap are ignored.
pub fn decode_clip<P: AsRef<[u8]>>(packets: &[P]) -> Result<Vec<f32>, AudioError> {
    let packets = &packets[..packets.len().min(MAX_CLUCK_PACKETS)];
    let mut decoder = OpusDecoder::new(CLUCK_FRAME_SAMPLES)?;
    let mut buf = vec![0.0_f32; MAX_OPUS_PACKET_SAMPLES];
    let mut pcm = Vec::with_capacity(packets.len() * CLUCK_FRAME_SAMPLES);
    for packet in packets.iter().map(AsRef::as_ref) {
        if packet.is_empty() || packet.len() > MAX_CLUCK_PACKET_BYTES {
            return Err(AudioError::Codec(format!(
                "invalid cluck packet length {}",
                packet.len()
            )));
        }
        let n = decoder.decode_packet(packet, &mut buf)?;
        pcm.extend_from_slice(&buf[..n]);
    }
    Ok(pcm)
}

/// Sample range covering every 10 ms window louder than [`TRIM_SILENCE_DB`], plus the margin.
fn loud_bounds(pcm: &[f32]) -> Option<(usize, usize)> {
    let is_loud = |w: &[f32]| compute_rms_db(w) >= TRIM_SILENCE_DB;
    let mut windows = pcm.chunks(DPDFNET_HOP_SAMPLES);
    let first = windows.position(is_loud)?;
    let last = pcm
        .chunks(DPDFNET_HOP_SAMPLES)
        .rposition(is_loud)
        .unwrap_or(first);
    let start = (first * DPDFNET_HOP_SAMPLES).saturating_sub(TRIM_MARGIN_SAMPLES);
    let end = ((last + 1) * DPDFNET_HOP_SAMPLES + TRIM_MARGIN_SAMPLES).min(pcm.len());
    Some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compute_peak_db;

    fn tone(secs: f32, amp: f32) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (secs * 48_000.0) as usize;
        (0..n)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f32 / 48_000.0;
                amp * (std::f32::consts::TAU * 440.0 * t).sin()
            })
            .collect()
    }

    fn assert_valid(packets: &[Vec<u8>]) {
        assert!(packets.len() <= MAX_CLUCK_PACKETS);
        assert!(
            packets
                .iter()
                .all(|p| !p.is_empty() && p.len() <= MAX_CLUCK_PACKET_BYTES)
        );
    }

    #[test]
    fn clip_round_trip_of_one_second_tone() {
        let packets = encode_clip(&tone(1.0, 0.1)).expect("encode");
        assert_valid(&packets);
        assert_eq!(packets.len(), 50);
        let pcm = decode_clip(&packets).expect("decode");
        assert_eq!(pcm.len(), 48_000);
        assert!(pcm.iter().all(|s| s.is_finite()));
        // Normalized from −20 dBFS up to about −3 dBFS.
        let peak = compute_peak_db(&pcm[4_800..]);
        assert!((-6.0..=0.0).contains(&peak), "peak {peak} dBFS");
    }

    #[test]
    fn clip_trims_leading_and_trailing_silence() {
        let mut padded = vec![0.0_f32; 24_000];
        padded.extend(tone(1.0, 0.5));
        padded.extend(vec![0.0_f32; 24_000]);
        let packets = encode_clip(&padded).expect("encode");
        assert_valid(&packets);
        // 1 s of tone plus 20 ms margins: 52 frames instead of 100.
        assert!((50..=53).contains(&packets.len()), "{}", packets.len());
        let pcm = decode_clip(&packets).expect("decode");
        assert!(pcm.len() < padded.len());
    }

    #[test]
    fn silent_or_empty_clip_encodes_to_nothing() {
        assert!(encode_clip(&[]).expect("empty").is_empty());
        assert!(encode_clip(&vec![0.0; 48_000]).expect("silent").is_empty());
        assert!(encode_clip(&vec![1e-4; 48_000]).expect("quiet").is_empty());
        assert!(decode_clip::<Vec<u8>>(&[]).expect("decode").is_empty());
    }

    #[test]
    fn long_clip_is_capped_to_max_packets() {
        let packets = encode_clip(&tone(3.0, 0.5)).expect("encode");
        assert_valid(&packets);
        assert_eq!(packets.len(), MAX_CLUCK_PACKETS);
        let pcm = decode_clip(&packets).expect("decode");
        assert_eq!(pcm.len(), MAX_CLUCK_PACKETS * CLUCK_FRAME_SAMPLES);
    }

    #[test]
    fn decode_clip_rejects_oversized_packets() {
        assert!(decode_clip(&[vec![0_u8; MAX_CLUCK_PACKET_BYTES + 1]]).is_err());
        assert!(decode_clip(&[Vec::<u8>::new()]).is_err());
    }
}
