//! The bot's ears and mouth: dedicated OS threads that Opus-decode incoming voice datagrams and
//! Opus-encode + pace outgoing mono voice or stereo music in real time. Nothing here runs on a
//! Tokio worker.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc as std_mpsc;
use std::thread;
use std::time::{Duration, Instant};

use mumina_audio::opus_codec::MAX_OPUS_PACKET_SAMPLES;
use mumina_audio::{
    EncodedVoiceFrame, OpusConfig, OpusDecoder, OpusEncoder, OpusFrameDuration, OpusMusicConfig,
    StereoOpusEncoder,
};
use mumina_protocol::{
    RedBundler, SessionId, VOICE_DATAGRAM_HEADER_LEN, VoiceDatagram, VoiceFlags, decode_red_payload,
};
use mumina_session::ClientSession;
use tokio::sync::mpsc;
use tracing::{debug, warn};

use crate::BotError;
use crate::audio_file::AudioTrackStream;
use crate::bot::{BotEvent, VoiceChunk};
use crate::config::BotAudioMode;
use crate::volume::VolumeGlide;

/// 20 ms at 48 kHz: the bot always speaks/plays in 20 ms Opus frames (per channel).
pub(crate) const SPEAK_FRAME_SAMPLES: usize = 960;
const SPEAK_FRAME: Duration = Duration::from_millis(20);
/// If the speaker thread falls further behind than this, it re-anchors instead of bursting.
const MAX_SPEAK_LAG: Duration = Duration::from_millis(200);

/// Streaming lookahead target in audio frames (~200 ms at 48 kHz).
const STREAM_LOOKAHEAD_FRAMES: usize = SPEAK_FRAME_SAMPLES * 10;
/// Fade-in / fade-out duration in frames (10 ms at 48 kHz = 480 frames).
const RAMP_FRAMES: usize = 480;

pub(crate) enum ListenerMsg {
    Packet(VoiceDatagram),
    Forget(SessionId),
}

/// Decodes every speaker's voice to PCM on its own thread.
pub(crate) struct VoiceListener {
    tx: std_mpsc::SyncSender<ListenerMsg>,
}

impl VoiceListener {
    pub(crate) fn spawn(events: mpsc::Sender<BotEvent>) -> Result<Self, BotError> {
        let (tx, rx) = std_mpsc::sync_channel::<ListenerMsg>(512);
        thread::Builder::new()
            .name("mumina-bot-voice-rx".into())
            .spawn(move || run_listener(&rx, &events))?;
        Ok(Self { tx })
    }

    /// Hand a datagram to the decoder thread (dropped if it is saturated).
    pub(crate) fn push(&self, msg: ListenerMsg) {
        let _ = self.tx.try_send(msg);
    }
}

struct SpeakerDecoder {
    generation: u32,
    decoder: OpusDecoder,
    last_seq: Option<u32>,
}

fn run_listener(rx: &std_mpsc::Receiver<ListenerMsg>, events: &mpsc::Sender<BotEvent>) {
    let mut speakers: HashMap<SessionId, SpeakerDecoder> = HashMap::new();
    let mut pcm = vec![0.0_f32; MAX_OPUS_PACKET_SAMPLES];
    while let Ok(msg) = rx.recv() {
        let dgram = match msg {
            ListenerMsg::Packet(dgram) => dgram,
            ListenerMsg::Forget(session_id) => {
                speakers.remove(&session_id);
                continue;
            }
        };
        if let Some(old) = speakers.get(&dgram.sender_id)
            && old.generation != dgram.generation
        {
            if dgram.generation.wrapping_sub(old.generation) > u32::MAX / 2 {
                continue;
            }
            speakers.remove(&dgram.sender_id);
        }
        let speaker = match speakers.entry(dgram.sender_id) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                match OpusDecoder::new(SPEAK_FRAME_SAMPLES) {
                    Ok(decoder) => e.insert(SpeakerDecoder {
                        generation: dgram.generation,
                        decoder,
                        last_seq: None,
                    }),
                    Err(err) => {
                        warn!(error = %err, "cannot create Opus decoder");
                        continue;
                    }
                }
            }
        };
        let Ok((primary_payload, mut red_entries)) =
            decode_red_payload(dgram.flags, dgram.opus_payload)
        else {
            continue;
        };
        let prev_seq = speaker.last_seq;
        if let Some(last) = prev_seq {
            let diff = dgram.seq.wrapping_sub(last) as i32;
            if diff <= 0 {
                continue; // duplicate or late packet: already played past it
            }
            // Recover any missing frames carried by RED in chronological order before primary.
            if diff > 1 && !red_entries.is_empty() {
                red_entries.sort_by_key(|e| std::cmp::Reverse(e.seq_offset));
                for entry in red_entries {
                    let red_seq = dgram.seq.wrapping_sub(u32::from(entry.seq_offset));
                    let from_last = red_seq.wrapping_sub(last) as i32;
                    if from_last > 0
                        && !entry.payload.is_empty()
                        && let Ok(n) = speaker.decoder.decode_packet(&entry.payload, &mut pcm)
                        && n > 0
                    {
                        let chunk = VoiceChunk {
                            session_id: dgram.sender_id,
                            channel_id: dgram.channel_id,
                            seq: red_seq,
                            samples: pcm[..n].to_vec(),
                        };
                        let _ = events.try_send(BotEvent::Voice(chunk));
                    }
                }
            }
        }
        speaker.last_seq = Some(dgram.seq);
        let ended = dgram.flags.contains(VoiceFlags::END_OF_STREAM);
        if !primary_payload.is_empty() {
            match speaker.decoder.decode_packet(&primary_payload, &mut pcm) {
                Ok(n) if n > 0 => {
                    let chunk = VoiceChunk {
                        session_id: dgram.sender_id,
                        channel_id: dgram.channel_id,
                        seq: dgram.seq,
                        samples: pcm[..n].to_vec(),
                    };
                    if events.try_send(BotEvent::Voice(chunk)).is_err() {
                        debug!("bot event queue full: dropped a voice chunk");
                    }
                }
                Ok(_) => {}
                Err(err) => debug!(error = %err, "dropping undecodable voice packet"),
            }
        }
        if ended {
            let _ = events.try_send(BotEvent::VoiceEnded {
                session_id: dgram.sender_id,
            });
        }
    }
}

enum SpeakCmd {
    PcmMono(Vec<f32>),
    PcmStereo(Vec<f32>),
    PlayTrack {
        track_id: u64,
        path: PathBuf,
        gain_db: f32,
    },
    Pause,
    Resume,
    Seek(u64),
    Bitrate(u16),
    Stop,
}

enum SpeakerEncoder {
    Mono(OpusEncoder),
    Stereo(StereoOpusEncoder),
}

impl SpeakerEncoder {
    fn new(mode: BotAudioMode, bitrate_kbps: u16) -> Result<Self, BotError> {
        match mode {
            BotAudioMode::VoiceMono => {
                let enc = OpusEncoder::new(OpusConfig {
                    frame_duration: OpusFrameDuration::Ms20,
                    bitrate_kbps: bitrate_kbps.clamp(16, 128),
                    vbr: true,
                    inband_fec: true,
                    expected_packet_loss_pct: 5,
                    // Music and film audio must not be gated into comfort noise.
                    dtx: false,
                })
                .map_err(|e| BotError::Audio(e.to_string()))?;
                Ok(Self::Mono(enc))
            }
            BotAudioMode::MusicStereo => {
                let enc = StereoOpusEncoder::new(OpusMusicConfig {
                    frame_duration: OpusFrameDuration::Ms20,
                    bitrate_kbps: bitrate_kbps.clamp(32, 256),
                    vbr: true,
                    inband_fec: true,
                    expected_packet_loss_pct: 5,
                    dtx: false,
                })
                .map_err(|e| BotError::Audio(e.to_string()))?;
                Ok(Self::Stereo(enc))
            }
        }
    }

    fn set_bitrate_kbps(&mut self, kbps: u16) {
        let result = match self {
            Self::Mono(enc) => enc.set_bitrate_kbps(kbps.clamp(16, 128)),
            Self::Stereo(enc) => enc.set_bitrate_kbps(kbps),
        };
        if let Err(err) = result {
            warn!(error = %err, "could not change the bitrate");
        }
    }

    fn channels(&self) -> usize {
        match self {
            Self::Mono(_) => 1,
            Self::Stereo(_) => 2,
        }
    }

    fn encode_frame(&mut self, pcm: &[f32], packet: &mut [u8]) -> Result<usize, BotError> {
        match self {
            Self::Mono(enc) => enc
                .encode_frame(pcm, packet)
                .map_err(|e| BotError::Audio(e.to_string())),
            Self::Stereo(enc) => enc
                .encode_frame(pcm, packet)
                .map_err(|e| BotError::Audio(e.to_string())),
        }
    }
}

/// Opus-encodes queued PCM or streaming audio tracks and sends them as voice datagrams in real time.
pub(crate) struct VoiceSpeaker {
    tx: std_mpsc::Sender<SpeakCmd>,
    speaking: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    volume_pct: Arc<AtomicU8>,
    queued_frames: Arc<AtomicUsize>,
    position_ms: Arc<AtomicU64>,
    active_track_id: Arc<AtomicU64>,
}

impl VoiceSpeaker {
    pub(crate) fn spawn(
        session: Arc<ClientSession>,
        channel: Arc<AtomicU16>,
        audio_mode: BotAudioMode,
        bitrate_kbps: u16,
        events: mpsc::Sender<BotEvent>,
    ) -> Result<Self, BotError> {
        let encoder = SpeakerEncoder::new(audio_mode, bitrate_kbps)?;
        let channels = encoder.channels();
        let (tx, rx) = std_mpsc::channel::<SpeakCmd>();
        let speaking = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));
        let volume_pct = Arc::new(AtomicU8::new(100));
        let queued_frames = Arc::new(AtomicUsize::new(0));
        let position_ms = Arc::new(AtomicU64::new(0));
        let active_track_id = Arc::new(AtomicU64::new(0));
        let worker = SpeakerWorker {
            session,
            channel,
            events,
            encoder,
            channels,
            speaking: Arc::clone(&speaking),
            paused: Arc::clone(&paused),
            volume_pct: Arc::clone(&volume_pct),
            queued_frames: Arc::clone(&queued_frames),
            position_ms: Arc::clone(&position_ms),
            active_track_id: Arc::clone(&active_track_id),
            queue: VecDeque::new(),
            stream: None,
            stream_track_id: None,
            stream_played_frames: 0,
            track_gain: 1.0,
            current_gain: 1.0,
            volume: VolumeGlide::full(),
            fade_in_remaining: 0,
            seq: 0,
            timestamp: 0,
            red: RedBundler::new(),
            decode_scratch: Vec::with_capacity(8192),
        };
        thread::Builder::new()
            .name("mumina-bot-voice-tx".into())
            .spawn(move || worker.run(&rx))?;
        Ok(Self {
            tx,
            speaking,
            paused,
            volume_pct,
            queued_frames,
            position_ms,
            active_track_id,
        })
    }

    pub(crate) fn speak(&self, samples: Vec<f32>) {
        if samples.is_empty() {
            return;
        }
        self.queued_frames
            .fetch_add(samples.len(), Ordering::AcqRel);
        self.speaking.store(true, Ordering::Release);
        let _ = self.tx.send(SpeakCmd::PcmMono(samples));
    }

    pub(crate) fn speak_stereo(&self, interleaved_samples: Vec<f32>) {
        let frames = interleaved_samples.len() / 2;
        if frames == 0 {
            return;
        }
        self.queued_frames.fetch_add(frames, Ordering::AcqRel);
        self.speaking.store(true, Ordering::Release);
        let _ = self.tx.send(SpeakCmd::PcmStereo(interleaved_samples));
    }

    pub(crate) fn play_track(&self, track_id: u64, path: PathBuf, gain_db: f32) {
        self.paused.store(false, Ordering::Release);
        self.speaking.store(true, Ordering::Release);
        self.position_ms.store(0, Ordering::Release);
        self.active_track_id.store(track_id, Ordering::Release);
        let _ = self.tx.send(SpeakCmd::PlayTrack {
            track_id,
            path,
            gain_db,
        });
    }

    pub(crate) fn pause(&self) {
        self.paused.store(true, Ordering::Release);
        let _ = self.tx.send(SpeakCmd::Pause);
    }

    pub(crate) fn resume(&self) {
        self.paused.store(false, Ordering::Release);
        let _ = self.tx.send(SpeakCmd::Resume);
    }

    pub(crate) fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    pub(crate) fn seek(&self, position_ms: u64) {
        self.position_ms.store(position_ms, Ordering::Release);
        let _ = self.tx.send(SpeakCmd::Seek(position_ms));
    }

    pub(crate) fn set_bitrate_kbps(&self, kbps: u16) {
        let _ = self.tx.send(SpeakCmd::Bitrate(kbps));
    }

    pub(crate) fn set_volume_pct(&self, pct: u8) {
        self.volume_pct.store(pct.min(100), Ordering::Release);
    }

    pub(crate) fn volume_pct(&self) -> u8 {
        self.volume_pct.load(Ordering::Acquire)
    }

    pub(crate) fn stop(&self) {
        self.paused.store(false, Ordering::Release);
        let _ = self.tx.send(SpeakCmd::Stop);
    }

    pub(crate) fn is_speaking(&self) -> bool {
        self.speaking.load(Ordering::Acquire)
    }

    pub(crate) fn queued_ms(&self) -> u64 {
        (self.queued_frames.load(Ordering::Acquire) / 48) as u64
    }

    pub(crate) fn playback_position_ms(&self) -> u64 {
        self.position_ms.load(Ordering::Acquire)
    }

    pub(crate) fn active_track_id(&self) -> Option<u64> {
        let id = self.active_track_id.load(Ordering::Acquire);
        (id != 0).then_some(id)
    }
}

struct SpeakerWorker {
    session: Arc<ClientSession>,
    channel: Arc<AtomicU16>,
    events: mpsc::Sender<BotEvent>,
    encoder: SpeakerEncoder,
    channels: usize,
    speaking: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    volume_pct: Arc<AtomicU8>,
    queued_frames: Arc<AtomicUsize>,
    position_ms: Arc<AtomicU64>,
    active_track_id: Arc<AtomicU64>,
    /// Interleaved samples matching `self.channels` (`1` or `2` floats per frame).
    queue: VecDeque<f32>,
    stream: Option<AudioTrackStream>,
    stream_track_id: Option<u64>,
    stream_played_frames: u64,
    /// Per-track loudness normalization multiplier (`10^(gain_db / 20)`).
    track_gain: f32,
    /// Gain of the last sample sent: volume times `track_gain`.
    current_gain: f32,
    volume: VolumeGlide,
    fade_in_remaining: usize,
    seq: u32,
    timestamp: u32,
    red: RedBundler,
    decode_scratch: Vec<f32>,
}

impl SpeakerWorker {
    fn run(mut self, rx: &std_mpsc::Receiver<SpeakCmd>) {
        let frame_floats = SPEAK_FRAME_SAMPLES * self.channels;
        let mut frame = vec![0.0_f32; frame_floats];
        let mut packet = vec![0u8; 1500];
        let mut deadline: Option<Instant> = None;

        loop {
            let is_paused = self.paused.load(Ordering::Acquire);
            if is_paused || (self.queue.is_empty() && self.stream.is_none()) {
                if !is_paused {
                    self.speaking.store(false, Ordering::Release);
                }
                deadline = None;
                // Idle or paused: block until the next command (exits when the bot is dropped).
                match rx.recv() {
                    Ok(cmd) => self.apply(cmd, &mut frame, &mut packet),
                    Err(_) => return,
                }
            }
            loop {
                match rx.try_recv() {
                    Ok(cmd) => self.apply(cmd, &mut frame, &mut packet),
                    Err(std_mpsc::TryRecvError::Empty) => break,
                    Err(std_mpsc::TryRecvError::Disconnected) => return,
                }
            }

            if self.paused.load(Ordering::Acquire) {
                continue;
            }

            // Refill lookahead buffer from the active streaming track when low.
            self.pump_stream();

            if self.queue.is_empty() && self.stream.is_none() {
                continue;
            }

            let available_frames = self.queue.len() / self.channels;
            let take_frames = available_frames.min(SPEAK_FRAME_SAMPLES);
            let take_floats = take_frames * self.channels;

            self.volume.step(self.volume_pct.load(Ordering::Acquire));
            let target_gain = self.volume.gain() * self.track_gain;
            let start_gain = self.current_gain;

            for i in 0..take_frames {
                let along = (i + 1) as f32 / take_frames as f32;
                self.current_gain = start_gain + (target_gain - start_gain) * along;
                let fade = if self.fade_in_remaining > 0 {
                    let done = RAMP_FRAMES - self.fade_in_remaining;
                    self.fade_in_remaining -= 1;
                    done as f32 / RAMP_FRAMES as f32
                } else {
                    1.0
                };
                let g = self.current_gain * fade;
                if self.channels == 2 {
                    let l = self.queue.pop_front().unwrap_or(0.0) * g;
                    let r = self.queue.pop_front().unwrap_or(0.0) * g;
                    let (sl, sr) = soft_limit_stereo(l, r);
                    frame[i * 2] = sl;
                    frame[i * 2 + 1] = sr;
                } else {
                    let src = self.queue.pop_front().unwrap_or(0.0) * g;
                    frame[i] = soft_limit_sample(src);
                }
            }
            frame[take_floats..].fill(0.0);

            if self.stream_track_id.is_some() {
                self.stream_played_frames =
                    self.stream_played_frames.saturating_add(take_frames as u64);
                let pos_ms = self.stream_played_frames * 1000 / 48_000;
                self.position_ms.store(pos_ms, Ordering::Release);
            } else {
                let prev = self.queued_frames.load(Ordering::Acquire);
                self.queued_frames
                    .store(prev.saturating_sub(take_frames), Ordering::Release);
            }

            // Re-check if stream finished right after draining this frame.
            self.pump_stream();
            let last = self.queue.is_empty() && self.stream.is_none();

            let now = Instant::now();
            let due = match deadline {
                Some(d) if now.saturating_duration_since(d) <= MAX_SPEAK_LAG => d,
                _ => now,
            };
            if due > now {
                thread::sleep(due - now);
            }
            deadline = Some(due + SPEAK_FRAME);
            self.send_frame(&frame, &mut packet, last);

            if last && let Some(finished_id) = self.stream_track_id.take() {
                self.active_track_id.store(0, Ordering::Release);
                self.speaking.store(false, Ordering::Release);
                let _ = self.events.try_send(BotEvent::TrackFinished {
                    track_id: finished_id,
                });
            }
        }
    }

    fn pump_stream(&mut self) {
        let min_floats = STREAM_LOOKAHEAD_FRAMES * self.channels;
        while self.queue.len() < min_floats {
            let Some(stream) = self.stream.as_mut() else {
                return;
            };
            self.decode_scratch.clear();
            match stream.next_chunk(&mut self.decode_scratch) {
                Ok(true) => {
                    if self.channels == 2 {
                        self.queue.extend(self.decode_scratch.iter().copied());
                    } else {
                        for lr in self.decode_scratch.as_chunks::<2>().0 {
                            self.queue.push_back(0.5 * (lr[0] + lr[1]));
                        }
                    }
                }
                Ok(false) => {
                    // Reached natural EOF of the streaming track.
                    self.stream = None;
                    return;
                }
                Err(err) => {
                    warn!(error = %err, "streaming audio decode failed");
                    self.stream = None;
                    if let Some(track_id) = self.stream_track_id.take() {
                        self.active_track_id.store(0, Ordering::Release);
                        let _ = self.events.try_send(BotEvent::TrackError {
                            track_id,
                            message: err.to_string(),
                        });
                    }
                    return;
                }
            }
        }
    }

    fn push_mono(&mut self, samples: Vec<f32>) {
        if self.channels == 1 {
            self.queue.extend(samples);
        } else {
            self.queue.reserve(samples.len() * 2);
            for s in samples {
                self.queue.push_back(s);
                self.queue.push_back(s);
            }
        }
    }

    fn push_stereo(&mut self, interleaved: Vec<f32>) {
        let pairs = interleaved.len() / 2;
        let slice = &interleaved[..pairs * 2];
        if self.channels == 2 {
            self.queue.extend(slice.iter().copied());
        } else {
            self.queue.reserve(pairs);
            for lr in slice.as_chunks::<2>().0 {
                self.queue.push_back(0.5 * (lr[0] + lr[1]));
            }
        }
    }

    fn send_fadeout_eos(&mut self, frame: &mut [f32], packet: &mut [u8]) {
        // Build a short 20 ms fade-out from the next queued samples (or silence) and end stream.
        let fade_frames = RAMP_FRAMES.min(SPEAK_FRAME_SAMPLES);
        let gain = self.current_gain;
        for i in 0..SPEAK_FRAME_SAMPLES {
            let env = if i < fade_frames {
                1.0 - (i as f32 / fade_frames as f32)
            } else {
                0.0
            };
            for c in 0..self.channels {
                let s = self.queue.pop_front().unwrap_or(0.0);
                frame[i * self.channels + c] = (s * gain * env).clamp(-1.0, 1.0);
            }
        }
        self.send_frame(frame, packet, true);
    }

    /// Take the set volume at once when nothing is playing that could be heard jumping.
    fn snap_volume_if_silent(&mut self) {
        if self.queue.is_empty() && self.stream.is_none() {
            self.volume.snap(self.volume_pct.load(Ordering::Acquire));
            self.current_gain = self.volume.gain() * self.track_gain;
        }
    }

    fn apply(&mut self, cmd: SpeakCmd, frame: &mut [f32], packet: &mut [u8]) {
        match cmd {
            SpeakCmd::PcmMono(samples) => {
                self.track_gain = 1.0;
                self.snap_volume_if_silent();
                self.push_mono(samples);
            }
            SpeakCmd::PcmStereo(samples) => {
                self.track_gain = 1.0;
                self.snap_volume_if_silent();
                self.push_stereo(samples);
            }
            SpeakCmd::PlayTrack {
                track_id,
                path,
                gain_db,
            } => {
                if !self.queue.is_empty() || self.stream.is_some() {
                    self.send_fadeout_eos(frame, packet);
                }
                self.queue.clear();
                self.queued_frames.store(0, Ordering::Release);
                self.stream = None;
                self.stream_track_id = None;
                self.stream_played_frames = 0;
                self.position_ms.store(0, Ordering::Release);
                self.paused.store(false, Ordering::Release);
                self.track_gain = if gain_db.is_finite() {
                    10.0_f32.powf(gain_db.clamp(-18.0, 18.0) / 20.0)
                } else {
                    1.0
                };
                self.snap_volume_if_silent();
                self.current_gain = self.volume.gain() * self.track_gain;

                match AudioTrackStream::open(&path) {
                    Ok(stream) => {
                        self.stream = Some(stream);
                        self.stream_track_id = Some(track_id);
                        self.active_track_id.store(track_id, Ordering::Release);
                        self.fade_in_remaining = RAMP_FRAMES;
                        self.speaking.store(true, Ordering::Release);
                    }
                    Err(err) => {
                        self.active_track_id.store(0, Ordering::Release);
                        self.speaking.store(false, Ordering::Release);
                        let _ = self.events.try_send(BotEvent::TrackError {
                            track_id,
                            message: err.to_string(),
                        });
                    }
                }
            }
            SpeakCmd::Pause => {
                if !self.queue.is_empty() || self.stream.is_some() {
                    // Send a silence EOS packet so listeners' speaking LEDs turn off immediately
                    // while preserving all buffered stream samples for seamless resume.
                    frame.fill(0.0);
                    self.send_frame(frame, packet, true);
                }
                self.speaking.store(false, Ordering::Release);
            }
            SpeakCmd::Resume => {
                if !self.queue.is_empty() || self.stream.is_some() {
                    self.fade_in_remaining = RAMP_FRAMES;
                    self.speaking.store(true, Ordering::Release);
                }
            }
            SpeakCmd::Bitrate(kbps) => self.encoder.set_bitrate_kbps(kbps),
            SpeakCmd::Seek(target_ms) => {
                if let Some(stream) = self.stream.as_mut() {
                    match stream.seek_ms(target_ms) {
                        Ok(effective_ms) => {
                            self.queue.clear();
                            self.stream_played_frames = (effective_ms * 48_000) / 1000;
                            self.position_ms.store(effective_ms, Ordering::Release);
                            self.fade_in_remaining = RAMP_FRAMES;
                        }
                        Err(err) => {
                            warn!(error = %err, "seek failed");
                        }
                    }
                }
            }
            SpeakCmd::Stop => {
                let was_active = !self.queue.is_empty() || self.stream.is_some();
                if was_active {
                    self.send_fadeout_eos(frame, packet);
                }
                self.queue.clear();
                self.queued_frames.store(0, Ordering::Release);
                self.stream = None;
                self.stream_track_id = None;
                self.stream_played_frames = 0;
                self.position_ms.store(0, Ordering::Release);
                self.active_track_id.store(0, Ordering::Release);
                self.paused.store(false, Ordering::Release);
                self.speaking.store(false, Ordering::Release);
            }
        }
    }

    fn send_frame(&mut self, pcm: &[f32], packet: &mut [u8], end_of_stream: bool) {
        let len = match self.encoder.encode_frame(pcm, packet) {
            Ok(len) => len,
            Err(err) => {
                warn!(error = %err, "Opus encode failed");
                return;
            }
        };
        let seq = self.seq;
        let timestamp = self.timestamp;
        self.seq = self.seq.wrapping_add(1);
        self.timestamp = self.timestamp.wrapping_add(SPEAK_FRAME_SAMPLES as u32);
        let channel_id = self.channel.load(Ordering::Acquire);
        if channel_id == 0 {
            return; // not in a voice channel: speech goes nowhere (but time still passes)
        }
        let max_payload = usize::from(self.session.max_datagram_bytes())
            .saturating_sub(VOICE_DATAGRAM_HEADER_LEN);
        let depth = self.session.recommended_red_depth();
        let frame = self.red.bundle(
            EncodedVoiceFrame {
                flags: if end_of_stream {
                    VoiceFlags::END_OF_STREAM
                } else {
                    VoiceFlags::NONE
                },
                seq,
                timestamp,
                opus_payload: packet[..len].to_vec().into(),
            },
            depth,
            max_payload,
        );
        if let Err(err) = self.session.send_voice_frame(channel_id, frame) {
            debug!(error = %err, "voice datagram not sent");
        }
    }
}

#[inline]
fn soft_limit_sample(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    const KNEE: f32 = 0.92;
    let abs = x.abs();
    if abs <= KNEE {
        x
    } else {
        let excess = (abs - KNEE) / (1.0 - KNEE);
        x.signum() * (KNEE + (1.0 - KNEE) * excess.tanh())
    }
}

#[inline]
fn soft_limit_stereo(l: f32, r: f32) -> (f32, f32) {
    let l = if l.is_finite() { l } else { 0.0 };
    let r = if r.is_finite() { r } else { 0.0 };
    const KNEE: f32 = 0.92;
    let peak = l.abs().max(r.abs());
    if peak <= KNEE {
        (l, r)
    } else {
        let limited = soft_limit_sample(peak);
        let scale = limited / peak;
        (l * scale, r * scale)
    }
}
