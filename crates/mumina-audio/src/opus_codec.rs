//! Opus encoder and decoder wrappers configured for 48 kHz mono low-latency voice.

use audiopus::{
    Application, Bitrate, Channels, SampleRate, Signal,
    coder::{Decoder, Encoder, GenericCtl},
    ffi,
};

use crate::AudioError;

/// Supported Opus frame durations at 48 kHz mono.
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

/// Shortest legal Opus frame at 48 kHz (2.5 ms).
pub const OPUS_MIN_FRAME_SAMPLES: usize = 120;

/// Longest legal Opus packet at 48 kHz (120 ms).
pub const MAX_OPUS_PACKET_SAMPLES: usize = 5760;

/// Duration of `packet` in 48 kHz samples, read from its TOC header without decoding.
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
