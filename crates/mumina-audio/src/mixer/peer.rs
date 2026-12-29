//! Per-sender Opus stereo decoder, jitter buffer, and pending playout state for [`super::VoiceMixer`].

use mumina_protocol::VoiceFlags;

use crate::jitter::{JitterBuffer, JitterBufferConfig, JitterPop};
use crate::normalizer::VoiceNormalizer;
use crate::opus_codec::{
    MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES, StereoOpusDecoder,
};
use crate::splice;
use crate::{AudioError, INTERNAL_SAMPLE_RATE_HZ};

/// A sender's packet duration until its first packet tells (20 ms). The decoder takes any.
pub(super) const START_PACKET_SAMPLES: usize = 960;

/// Local per-sender settings remembered across a sender's channel being created and dropped.
#[derive(Debug, Clone, Copy)]
pub(super) struct SenderOverride {
    pub(super) gain: f32,
    pub(super) muted: bool,
    /// Whether automatic level normalization applies (off for bots, whose music is pre-mastered).
    pub(super) normalize: bool,
}

impl Default for SenderOverride {
    fn default() -> Self {
        Self {
            gain: 1.0,
            muted: false,
            normalize: true,
        }
    }
}

pub(super) struct SenderChannel {
    pub(super) generation: u32,
    pub(super) jitter: JitterBuffer,
    pub(super) decoder: StereoOpusDecoder,
    pub(super) gain: f32,
    pub(super) muted: bool,
    pub(super) speaking: bool,
    pub(super) normalize: bool,
    pub(super) normalizer: VoiceNormalizer,
    /// Duration of this sender's most recent packet in 48 kHz samples per channel. Senders choose
    /// their own Opus frame duration, which need not match the local mix tick.
    pub(super) packet_samples: usize,
    /// One decoded stereo packet (interleaved L/R, sized for the longest legal Opus packet).
    decode_buf: Vec<f32>,
    /// Decoded interleaved stereo samples not yet mixed; `pending[..pending_frames * 2]` is valid.
    /// Pre-allocated so the mixer thread never reallocates.
    pub(super) pending: Vec<f32>,
    pub(super) pending_frames: usize,
    /// Frames of audio to skip because the voice delay is longer than the connection needs. A
    /// packet was already taken early to make up for them.
    pub(super) surplus_frames: usize,
    /// The most recent packet was near silence, so filler added now is not heard.
    quiet: bool,
}

impl SenderChannel {
    pub(super) fn new(
        generation: u32,
        jitter_config: JitterBufferConfig,
        override_cfg: SenderOverride,
        frame_samples: usize,
    ) -> Result<Self, AudioError> {
        let decoder = StereoOpusDecoder::new(START_PACKET_SAMPLES)?;
        Ok(Self {
            generation,
            jitter: JitterBuffer::new(jitter_config),
            decoder,
            gain: override_cfg.gain,
            muted: override_cfg.muted,
            speaking: false,
            normalize: override_cfg.normalize,
            normalizer: VoiceNormalizer::new(),
            packet_samples: START_PACKET_SAMPLES,
            decode_buf: vec![0.0; MAX_OPUS_STEREO_PACKET_SAMPLES],
            pending: vec![
                0.0;
                (frame_samples + MAX_OPUS_PACKET_SAMPLES + splice::MAX_STRETCH_PAD) * 2
            ],
            pending_frames: 0,
            surplus_frames: 0,
            quiet: false,
        })
    }

    pub(super) fn reset_generation(&mut self, generation: u32) -> Result<(), AudioError> {
        self.decoder = StereoOpusDecoder::new(START_PACKET_SAMPLES)?;
        self.jitter.reset();
        self.pending_frames = 0;
        self.surplus_frames = 0;
        self.speaking = false;
        self.normalizer = VoiceNormalizer::new();
        self.generation = generation;
        Ok(())
    }

    /// Move one item from the jitter buffer into `pending`. Returns false if there is nothing to
    /// play.
    fn pull(&mut self, now_ms: f64) -> bool {
        match self.jitter.pop(now_ms) {
            JitterPop::Packet(pkt) => {
                let is_dtx = pkt.flags.contains(VoiceFlags::DTX);
                let is_eos = pkt.flags.contains(VoiceFlags::END_OF_STREAM);
                if pkt.payload.is_empty() {
                    self.append_silence(self.packet_samples);
                    self.quiet = true;
                } else {
                    // A corrupt packet from one sender is concealed; it must never
                    // abort the mix for everyone else.
                    match self
                        .decoder
                        .decode_packet(&pkt.payload, &mut self.decode_buf)
                    {
                        Ok(n) if n > 0 => {
                            self.append_decoded(n);
                            self.quiet = splice::is_quiet(&self.decode_buf[..n * 2]);
                        }
                        _ => self.append_concealment(),
                    }
                }
                self.speaking = !(is_dtx || (is_eos && !self.jitter.is_active()));
                true
            }
            JitterPop::Fec(next_payload) => {
                let frames = self.packet_samples;
                match self
                    .decoder
                    .decode_fec_samples(&next_payload, &mut self.decode_buf, frames)
                {
                    Ok(n) if n > 0 => {
                        self.append_decoded(n.min(frames));
                        self.quiet = splice::is_quiet(&self.decode_buf[..n.min(frames) * 2]);
                    }
                    _ => self.append_concealment(),
                }
                self.speaking = true;
                true
            }
            JitterPop::Plc => {
                self.append_concealment();
                self.speaking = true;
                true
            }
            JitterPop::Silence => false,
        }
    }

    /// Queue at least `frame_samples` of this sender's audio, if it has any, keeping its delay
    /// near what the connection needs.
    pub(super) fn fill(&mut self, frame_samples: usize, now_ms: f64) {
        if self.quiet && self.pending_frames < frame_samples && self.jitter.grow_due() {
            self.jitter.adjusted();
            self.append_silence(self.packet_samples);
        }
        // Pull packets until one local mix tick is covered: a 10 ms sender needs two pops
        // per 20 ms tick, a 40 ms sender one pop every other tick.
        while self.pending_frames < frame_samples {
            if !self.pull(now_ms) {
                self.surplus_frames = 0;
                if self.pending_frames > 0 {
                    // Stream ended mid-tick: pad the tail with silence.
                    self.append_silence(frame_samples - self.pending_frames);
                } else {
                    self.speaking = false;
                }
                return;
            }
        }

        // Proactively lengthen decoded audio via WSOLA stretch during continuous speech/music
        // whenever the jitter buffer asks to grow—absorbing jitter or clock drift before underrun.
        if self.jitter.grow_due() {
            let added = splice::stretch(
                &mut self.pending,
                self.pending_frames,
                self.packet_samples.min(splice::MAX_VOICED_CUT),
            );
            if added > 0 {
                self.pending_frames += added;
                self.surplus_frames = 0;
                self.jitter.adjusted();
                return;
            }
        }

        let has_room = (self.pending_frames + self.packet_samples) * 2 <= self.pending.len();
        if self.surplus_frames < splice::MIN_CUT
            && has_room
            && let Some(ms) = self.jitter.shrink_due()
        {
            self.jitter.adjusted();
            let excess = (ms * f64::from(INTERNAL_SAMPLE_RATE_HZ) / 1000.0) as usize;
            self.surplus_frames += excess.min(self.packet_samples);
            self.pull(now_ms);
        }
        if self.surplus_frames >= splice::MIN_CUT {
            let spare = self.pending_frames - frame_samples;
            let cut = splice::cut(
                &mut self.pending[..self.pending_frames * 2],
                self.surplus_frames.min(spare),
            );
            self.pending_frames -= cut;
            self.surplus_frames -= cut;
        }
    }

    /// `frames`, or as many as `pending` still has room for. Queued packets may be longer than
    /// `packet_samples` when a sender switches durations.
    fn fitting(&self, frames: usize) -> usize {
        frames.min(self.pending.len() / 2 - self.pending_frames)
    }

    fn append_decoded(&mut self, frames: usize) {
        let frames = self.fitting(frames);
        let start = self.pending_frames * 2;
        let len = frames * 2;
        self.pending[start..start + len].copy_from_slice(&self.decode_buf[..len]);
        self.pending_frames += frames;
    }

    fn append_silence(&mut self, frames: usize) {
        let frames = self.fitting(frames);
        let start = self.pending_frames * 2;
        let len = frames * 2;
        self.pending[start..start + len].fill(0.0);
        self.pending_frames += frames;
    }

    /// Conceal one missing packet; falls back to silence if the decoder rejects PLC.
    fn append_concealment(&mut self) {
        let frames = self.packet_samples;
        match self
            .decoder
            .decode_plc_samples(&mut self.decode_buf, frames)
        {
            Ok(n) => self.append_decoded(n.min(frames)),
            Err(_) => self.append_silence(frames),
        }
    }
}
