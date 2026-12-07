//! Opus encoder and decoder wrappers for 48 kHz voice (mono) and music (stereo).

use audiopus::{
    Application, Bitrate, Channels, SampleRate, Signal,
    coder::{Decoder, Encoder, GenericCtl},
    ffi,
};

use crate::AudioError;

/// Supported Opus frame durations at 48 kHz (per channel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpusFrameDuration {
    Ms10,
    #[default]
    Ms20,
    Ms40,
}

impl OpusFrameDuration {
    #[must_use]
    pub const fn samples(self) -> usize {
        match self {
            Self::Ms10 => 480,
            Self::Ms20 => 960,
            Self::Ms40 => 1920,
        }
    }

    #[must_use]
    pub const fn ms(self) -> u32 {
        match self {
            Self::Ms10 => 10,
            Self::Ms20 => 20,
            Self::Ms40 => 40,
        }
    }

    pub fn from_samples(samples: usize) -> Result<Self, AudioError> {
        match samples {
            480 => Ok(Self::Ms10),
            960 => Ok(Self::Ms20),
            1920 => Ok(Self::Ms40),
            other => Err(AudioError::InvalidFrameLength {
                got: other,
                expected: 960,
            }),
        }
    }
}

/// Configuration for the 48 kHz mono Opus encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpusConfig {
    pub frame_duration: OpusFrameDuration,
    pub bitrate_kbps: u16,
    pub vbr: bool,
    pub inband_fec: bool,
    pub expected_packet_loss_pct: u8,
    pub dtx: bool,
}

impl Default for OpusConfig {
    fn default() -> Self {
        Self {
            frame_duration: OpusFrameDuration::Ms20,
            bitrate_kbps: 128,
            vbr: true,
            inband_fec: true,
            expected_packet_loss_pct: 5,
            dtx: true,
        }
    }
}

/// Stateful 48 kHz mono Opus encoder.
pub struct OpusEncoder {
    inner: Encoder,
    frame_duration: OpusFrameDuration,
}

impl OpusEncoder {
    pub fn new(config: OpusConfig) -> Result<Self, AudioError> {
        let mut inner = Encoder::new(SampleRate::Hz48000, Channels::Mono, Application::Voip)
            .map_err(|e| AudioError::Codec(e.to_string()))?;

        let bitrate_bps = i32::from(config.bitrate_kbps.clamp(16, 128)) * 1000;
        inner
            .set_bitrate(Bitrate::BitsPerSecond(bitrate_bps))
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_vbr(config.vbr)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_inband_fec(config.inband_fec)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_packet_loss_perc(config.expected_packet_loss_pct.min(50))
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_signal(Signal::Voice)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_encoder_ctl_request(ffi::OPUS_SET_DTX_REQUEST, i32::from(config.dtx))
            .map_err(|e| AudioError::Codec(e.to_string()))?;

        Ok(Self {
            inner,
            frame_duration: config.frame_duration,
        })
    }

    #[must_use]
    pub const fn frame_samples(&self) -> usize {
        self.frame_duration.samples()
    }

    #[must_use]
    pub const fn frame_ms(&self) -> u32 {
        self.frame_duration.ms()
    }

    /// Encode one 48 kHz mono `f32` PCM frame into `out`, returning written byte length.
    pub fn encode_frame(&mut self, pcm: &[f32], out: &mut [u8]) -> Result<usize, AudioError> {
        let expected = self.frame_samples();
        if pcm.len() != expected {
            return Err(AudioError::InvalidFrameLength {
                got: pcm.len(),
                expected,
            });
        }
        self.inner
            .encode_float(pcm, out)
            .map_err(|e| AudioError::Codec(e.to_string()))
    }

    pub fn reset(&mut self) -> Result<(), AudioError> {
        self.inner
            .reset_state()
            .map_err(|e| AudioError::Codec(e.to_string()))
    }
}

/// Stateful 48 kHz mono Opus decoder.
pub struct OpusDecoder {
    inner: Decoder,
    frame_samples: usize,
}

impl OpusDecoder {
    pub fn new(frame_samples: usize) -> Result<Self, AudioError> {
        OpusFrameDuration::from_samples(frame_samples)?;
        let inner = Decoder::new(SampleRate::Hz48000, Channels::Mono)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        Ok(Self {
            inner,
            frame_samples,
        })
    }

    #[must_use]
    pub const fn frame_samples(&self) -> usize {
        self.frame_samples
    }

    /// Decode an Opus packet into `out_pcm`, returning the number of decoded samples.
    pub fn decode_frame(
        &mut self,
        packet: &[u8],
        out_pcm: &mut [f32],
        fec: bool,
    ) -> Result<usize, AudioError> {
        if out_pcm.len() < self.frame_samples {
            return Err(AudioError::InvalidFrameLength {
                got: out_pcm.len(),
                expected: self.frame_samples,
            });
        }
        if packet.is_empty() {
            out_pcm[..self.frame_samples].fill(0.0);
            return Ok(self.frame_samples);
        }
        self.inner
            .decode_float(Some(packet), &mut out_pcm[..self.frame_samples], fec)
            .map_err(|e| AudioError::Codec(e.to_string()))
    }

    /// Generate one frame of Opus Packet Loss Concealment (PLC).
    pub fn decode_plc(&mut self, out_pcm: &mut [f32]) -> Result<usize, AudioError> {
        if out_pcm.len() < self.frame_samples {
            return Err(AudioError::InvalidFrameLength {
                got: out_pcm.len(),
                expected: self.frame_samples,
            });
        }
        self.inner
            .decode_float(None::<&[u8]>, &mut out_pcm[..self.frame_samples], false)
            .map_err(|e| AudioError::Codec(e.to_string()))
    }

    /// Decode a packet of *any* legal Opus duration (2.5–120 ms) into `out_pcm`.
    ///
    /// Unlike [`Self::decode_frame`], the output length is dictated by the packet itself, so
    /// receivers keep working when a peer changes its Opus frame duration mid-session.
    /// `out_pcm` must hold at least [`MAX_OPUS_PACKET_SAMPLES`] samples.
    pub fn decode_packet(
        &mut self,
        packet: &[u8],
        out_pcm: &mut [f32],
    ) -> Result<usize, AudioError> {
        if out_pcm.len() < MAX_OPUS_PACKET_SAMPLES {
            return Err(AudioError::InvalidFrameLength {
                got: out_pcm.len(),
                expected: MAX_OPUS_PACKET_SAMPLES,
            });
        }
        self.inner
            .decode_float(Some(packet), out_pcm, false)
            .map_err(|e| AudioError::Codec(e.to_string()))
    }

    /// Generate exactly `samples` of Packet Loss Concealment (a multiple of 2.5 ms).
    pub fn decode_plc_samples(
        &mut self,
        out_pcm: &mut [f32],
        samples: usize,
    ) -> Result<usize, AudioError> {
        if samples == 0
            || !samples.is_multiple_of(OPUS_MIN_FRAME_SAMPLES)
            || out_pcm.len() < samples
        {
            return Err(AudioError::InvalidFrameLength {
                got: samples,
                expected: self.frame_samples,
            });
        }
        self.inner
            .decode_float(None::<&[u8]>, &mut out_pcm[..samples], false)
            .map_err(|e| AudioError::Codec(e.to_string()))
    }

    pub fn reset(&mut self) -> Result<(), AudioError> {
        self.inner
            .reset_state()
            .map_err(|e| AudioError::Codec(e.to_string()))
    }
}

/// Shortest legal Opus frame at 48 kHz (2.5 ms, per channel).
pub const OPUS_MIN_FRAME_SAMPLES: usize = 120;

/// Longest legal Opus packet at 48 kHz (120 ms, per channel).
pub const MAX_OPUS_PACKET_SAMPLES: usize = 5760;

/// Longest legal stereo Opus packet at 48 kHz (120 ms, interleaved L/R floats).
pub const MAX_OPUS_STEREO_PACKET_SAMPLES: usize = MAX_OPUS_PACKET_SAMPLES * 2;

/// Configuration for the 48 kHz stereo music Opus encoder (`Application::Audio`, `Signal::Music`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpusMusicConfig {
    pub frame_duration: OpusFrameDuration,
    /// Target bitrate in kbps (`32..=256`; default `192` kbps).
    pub bitrate_kbps: u16,
    pub vbr: bool,
    pub inband_fec: bool,
    pub expected_packet_loss_pct: u8,
    pub dtx: bool,
}

impl Default for OpusMusicConfig {
    fn default() -> Self {
        Self {
            frame_duration: OpusFrameDuration::Ms20,
            bitrate_kbps: 192,
            vbr: true,
            inband_fec: true,
            expected_packet_loss_pct: 5,
            dtx: false,
        }
    }
}

/// Stateful 48 kHz stereo Opus encoder tuned for high-fidelity music playback.
pub struct StereoOpusEncoder {
    inner: Encoder,
    frame_duration: OpusFrameDuration,
}

impl StereoOpusEncoder {
    pub fn new(config: OpusMusicConfig) -> Result<Self, AudioError> {
        let mut inner = Encoder::new(SampleRate::Hz48000, Channels::Stereo, Application::Audio)
            .map_err(|e| AudioError::Codec(e.to_string()))?;

        let bitrate_bps = i32::from(config.bitrate_kbps.clamp(32, 256)) * 1000;
        inner
            .set_bitrate(Bitrate::BitsPerSecond(bitrate_bps))
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_vbr(config.vbr)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_inband_fec(config.inband_fec)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_packet_loss_perc(config.expected_packet_loss_pct.min(50))
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_signal(Signal::Music)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        inner
            .set_encoder_ctl_request(ffi::OPUS_SET_DTX_REQUEST, i32::from(config.dtx))
            .map_err(|e| AudioError::Codec(e.to_string()))?;

        Ok(Self {
            inner,
            frame_duration: config.frame_duration,
        })
    }

    /// Samples per channel in one encoded frame.
    #[must_use]
    pub const fn frame_samples(&self) -> usize {
        self.frame_duration.samples()
    }

    /// Interleaved `f32` stereo samples (`frame_samples() * 2`) expected per encode call.
    #[must_use]
    pub const fn interleaved_frame_len(&self) -> usize {
        self.frame_duration.samples() * 2
    }

    #[must_use]
    pub const fn frame_ms(&self) -> u32 {
        self.frame_duration.ms()
    }

    /// Encode one 48 kHz interleaved stereo `f32` PCM frame into `out`, returning byte length.
    pub fn encode_frame(
        &mut self,
        pcm_stereo: &[f32],
        out: &mut [u8],
    ) -> Result<usize, AudioError> {
        let expected = self.interleaved_frame_len();
        if pcm_stereo.len() != expected {
            return Err(AudioError::InvalidFrameLength {
                got: pcm_stereo.len(),
                expected,
            });
        }
        self.inner
            .encode_float(pcm_stereo, out)
            .map_err(|e| AudioError::Codec(e.to_string()))
    }

    pub fn reset(&mut self) -> Result<(), AudioError> {
        self.inner
            .reset_state()
            .map_err(|e| AudioError::Codec(e.to_string()))
    }
}

/// Stateful 48 kHz stereo Opus decoder.
///
/// Decodes both stereo and mono Opus packets seamlessly: mono voice packets are automatically
/// centered (`L == R`) by libopus while stereo music packets preserve full L/R separation.
pub struct StereoOpusDecoder {
    inner: Decoder,
    frame_samples: usize,
}

impl StereoOpusDecoder {
    pub fn new(frame_samples: usize) -> Result<Self, AudioError> {
        OpusFrameDuration::from_samples(frame_samples)?;
        let inner = Decoder::new(SampleRate::Hz48000, Channels::Stereo)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        Ok(Self {
            inner,
            frame_samples,
        })
    }

    #[must_use]
    pub const fn frame_samples(&self) -> usize {
        self.frame_samples
    }

    /// Decode a packet of any legal Opus duration (2.5–120 ms, mono or stereo) into interleaved
    /// stereo `out_pcm` (at least [`MAX_OPUS_STEREO_PACKET_SAMPLES`] floats).
    ///
    /// Returns the number of decoded **stereo frames** (samples per channel; `2 * n` floats written).
    pub fn decode_packet(
        &mut self,
        packet: &[u8],
        out_pcm: &mut [f32],
    ) -> Result<usize, AudioError> {
        if out_pcm.len() < MAX_OPUS_STEREO_PACKET_SAMPLES {
            return Err(AudioError::InvalidFrameLength {
                got: out_pcm.len(),
                expected: MAX_OPUS_STEREO_PACKET_SAMPLES,
            });
        }
        self.inner
            .decode_float(
                Some(packet),
                &mut out_pcm[..MAX_OPUS_STEREO_PACKET_SAMPLES],
                false,
            )
            .map_err(|e| AudioError::Codec(e.to_string()))
    }

    /// Generate `samples_per_channel` stereo frames of Packet Loss Concealment (multiple of 2.5 ms).
    ///
    /// Writes `samples_per_channel * 2` interleaved floats into `out_pcm` and returns
    /// `samples_per_channel`.
    pub fn decode_plc_samples(
        &mut self,
        out_pcm: &mut [f32],
        samples_per_channel: usize,
    ) -> Result<usize, AudioError> {
        let needed = samples_per_channel.saturating_mul(2);
        if samples_per_channel == 0
            || !samples_per_channel.is_multiple_of(OPUS_MIN_FRAME_SAMPLES)
            || out_pcm.len() < needed
        {
            return Err(AudioError::InvalidFrameLength {
                got: samples_per_channel,
                expected: self.frame_samples,
            });
        }
        self.inner
            .decode_float(None::<&[u8]>, &mut out_pcm[..needed], false)
            .map_err(|e| AudioError::Codec(e.to_string()))
    }

    pub fn reset(&mut self) -> Result<(), AudioError> {
        self.inner
            .reset_state()
            .map_err(|e| AudioError::Codec(e.to_string()))
    }
}

/// Duration of `packet` in 48 kHz samples (per channel), read from its TOC header without decoding.
///
/// Returns `None` for empty or malformed packets.
#[must_use]
pub fn opus_packet_samples(packet: &[u8]) -> Option<usize> {
    if packet.is_empty() {
        return None;
    }
    // libopus reports errors as negative values; the `as usize` cast inside audiopus turns
    // those into huge numbers, which the range check below rejects.
    let n = audiopus::packet::nb_samples(packet, SampleRate::Hz48000).ok()?;
    ((OPUS_MIN_FRAME_SAMPLES..=MAX_OPUS_PACKET_SAMPLES).contains(&n)
        && n.is_multiple_of(OPUS_MIN_FRAME_SAMPLES))
    .then_some(n)
}

/// Channel count (`1` for mono, `2` for stereo) read from an Opus packet's TOC header.
#[must_use]
pub fn opus_packet_channels(packet: &[u8]) -> Option<usize> {
    if packet.is_empty() {
        return None;
    }
    match audiopus::packet::nb_channels(packet).ok()? {
        Channels::Mono => Some(1),
        Channels::Stereo => Some(2),
        Channels::Auto => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn stereo_opus_preserves_left_right_separation() {
        let mut enc = StereoOpusEncoder::new(OpusMusicConfig::default()).expect("stereo enc");
        let mut dec = StereoOpusDecoder::new(enc.frame_samples()).expect("stereo dec");
        let n = enc.frame_samples();
        let mut pkt = vec![0u8; 1500];
        let mut out = vec![0.0_f32; MAX_OPUS_STEREO_PACKET_SAMPLES];

        let mut left_energy = 0.0_f32;
        let mut right_energy = 0.0_f32;
        for frame_idx in 0..8usize {
            let mut pcm = Vec::with_capacity(n * 2);
            for i in 0..n {
                let t = (frame_idx * n + i) as f32 / 48_000.0;
                // Tone strictly on the left channel, silence on the right channel.
                pcm.push(0.4 * (TAU * 440.0 * t).sin());
                pcm.push(0.0);
            }
            let len = enc.encode_frame(&pcm, &mut pkt).expect("encode");
            assert_eq!(opus_packet_channels(&pkt[..len]), Some(2));
            assert_eq!(opus_packet_samples(&pkt[..len]), Some(n));
            let decoded_frames = dec.decode_packet(&pkt[..len], &mut out).expect("decode");
            assert_eq!(decoded_frames, n);
            if frame_idx >= 3 {
                for ch in out[..decoded_frames * 2].as_chunks::<2>().0 {
                    left_energy += ch[0] * ch[0];
                    right_energy += ch[1] * ch[1];
                }
            }
        }
        assert!(
            left_energy > 50.0 && left_energy > right_energy * 100.0,
            "expected strong L/R separation, left={left_energy}, right={right_energy}"
        );
    }

    #[test]
    fn stereo_decoder_centers_mono_voice_and_mono_decoder_downmixes_stereo() {
        let mut mono_enc = OpusEncoder::new(OpusConfig {
            dtx: false,
            ..OpusConfig::default()
        })
        .expect("mono enc");
        let mut stereo_dec = StereoOpusDecoder::new(mono_enc.frame_samples()).expect("stereo dec");
        let n = mono_enc.frame_samples();
        let mut pkt = vec![0u8; 1500];
        let mut out_stereo = vec![0.0_f32; MAX_OPUS_STEREO_PACKET_SAMPLES];

        for frame_idx in 0..5usize {
            let pcm: Vec<f32> = (0..n)
                .map(|i| 0.35 * (TAU * 600.0 * (frame_idx * n + i) as f32 / 48_000.0).sin())
                .collect();
            let len = mono_enc.encode_frame(&pcm, &mut pkt).expect("encode mono");
            assert_eq!(opus_packet_channels(&pkt[..len]), Some(1));
            let got = stereo_dec
                .decode_packet(&pkt[..len], &mut out_stereo)
                .expect("decode mono as stereo");
            assert_eq!(got, n);
            for ch in out_stereo[..got * 2].as_chunks::<2>().0 {
                assert!(
                    (ch[0] - ch[1]).abs() < 1e-5,
                    "mono packet should decode identically to L and R"
                );
            }
        }

        // Backwards compatibility: older mono decoders must decode stereo packets cleanly.
        let mut stereo_enc = StereoOpusEncoder::new(OpusMusicConfig::default()).expect("st enc");
        let mut mono_dec = OpusDecoder::new(n).expect("mono dec");
        let mut out_mono = vec![0.0_f32; MAX_OPUS_PACKET_SAMPLES];
        let mut stereo_pcm = Vec::with_capacity(n * 2);
        for i in 0..n {
            let v = 0.4 * (TAU * 440.0 * i as f32 / 48_000.0).sin();
            stereo_pcm.push(v);
            stereo_pcm.push(-v * 0.25);
        }
        let len = stereo_enc
            .encode_frame(&stereo_pcm, &mut pkt)
            .expect("encode stereo");
        let got = mono_dec
            .decode_packet(&pkt[..len], &mut out_mono)
            .expect("mono decode stereo");
        assert_eq!(got, n);
        assert!(out_mono[..got].iter().all(|s| s.is_finite()));
    }
}
