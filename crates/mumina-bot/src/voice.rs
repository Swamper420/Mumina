//! The bot's ears and mouth: dedicated OS threads that Opus-decode incoming voice datagrams and
//! Opus-encode + pace outgoing PCM in real time. Nothing here runs on a Tokio worker.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering};
use std::sync::mpsc as std_mpsc;
use std::thread;
use std::time::{Duration, Instant};

use mumina_audio::opus_codec::MAX_OPUS_PACKET_SAMPLES;
use mumina_audio::{EncodedVoiceFrame, OpusConfig, OpusDecoder, OpusEncoder, OpusFrameDuration};
use mumina_client_core::ClientSession;
use mumina_protocol::{SessionId, VoiceDatagram, VoiceFlags};
use tokio::sync::mpsc;
use tracing::{debug, warn};

use crate::BotError;
use crate::bot::{BotEvent, VoiceChunk};

/// 20 ms at 48 kHz: the bot always speaks in 20 ms Opus frames.
pub(crate) const SPEAK_FRAME_SAMPLES: usize = 960;
const SPEAK_FRAME: Duration = Duration::from_millis(20);
/// If the speaker thread falls further behind than this, it re-anchors instead of bursting.
const MAX_SPEAK_LAG: Duration = Duration::from_millis(200);
/// Sequence numbers this far "behind" the newest are treated as a restarted sender.
const SEQ_RESTART_WINDOW: i32 = 1_000;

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
        let speaker = match speakers.entry(dgram.sender_id) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                match OpusDecoder::new(SPEAK_FRAME_SAMPLES) {
                    Ok(decoder) => e.insert(SpeakerDecoder {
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
        if let Some(last) = speaker.last_seq {
            let diff = dgram.seq.wrapping_sub(last) as i32;
            if diff <= 0 && diff > -SEQ_RESTART_WINDOW {
                continue; // duplicate or late packet: already played past it
            }
        }
        speaker.last_seq = Some(dgram.seq);
        let ended = dgram.flags.contains(VoiceFlags::END_OF_STREAM);
        if !dgram.opus_payload.is_empty() {
            match speaker.decoder.decode_packet(&dgram.opus_payload, &mut pcm) {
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
    Pcm(Vec<f32>),
    Stop,
}

/// Opus-encodes queued PCM and sends it as voice datagrams in real time.
pub(crate) struct VoiceSpeaker {
    tx: std_mpsc::Sender<SpeakCmd>,
    speaking: Arc<AtomicBool>,
    queued_samples: Arc<AtomicUsize>,
}

impl VoiceSpeaker {
    pub(crate) fn spawn(
        session: Arc<ClientSession>,
        channel: Arc<AtomicU16>,
        bitrate_kbps: u16,
    ) -> Result<Self, BotError> {
        let encoder = OpusEncoder::new(OpusConfig {
            frame_duration: OpusFrameDuration::Ms20,
            bitrate_kbps: bitrate_kbps.clamp(16, 128),
            vbr: true,
            inband_fec: true,
            expected_packet_loss_pct: 5,
            // Music and film audio must not be gated into comfort noise.
            dtx: false,
        })
        .map_err(|e| BotError::Audio(e.to_string()))?;
        let (tx, rx) = std_mpsc::channel::<SpeakCmd>();
        let speaking = Arc::new(AtomicBool::new(false));
        let queued_samples = Arc::new(AtomicUsize::new(0));
        let worker = SpeakerWorker {
            session,
            channel,
            encoder,
            speaking: Arc::clone(&speaking),
            queued_samples: Arc::clone(&queued_samples),
            queue: VecDeque::new(),
            seq: 0,
            timestamp: 0,
        };
        thread::Builder::new()
            .name("mumina-bot-voice-tx".into())
            .spawn(move || worker.run(&rx))?;
        Ok(Self {
            tx,
            speaking,
            queued_samples,
        })
    }

    pub(crate) fn speak(&self, samples: Vec<f32>) {
        if samples.is_empty() {
            return;
        }
        self.queued_samples
            .fetch_add(samples.len(), Ordering::AcqRel);
        self.speaking.store(true, Ordering::Release);
        let _ = self.tx.send(SpeakCmd::Pcm(samples));
    }

    pub(crate) fn stop(&self) {
        let _ = self.tx.send(SpeakCmd::Stop);
    }

    pub(crate) fn is_speaking(&self) -> bool {
        self.speaking.load(Ordering::Acquire)
    }

    pub(crate) fn queued_ms(&self) -> u64 {
        (self.queued_samples.load(Ordering::Acquire) / 48) as u64
    }
}

struct SpeakerWorker {
    session: Arc<ClientSession>,
    channel: Arc<AtomicU16>,
    encoder: OpusEncoder,
    speaking: Arc<AtomicBool>,
    queued_samples: Arc<AtomicUsize>,
    queue: VecDeque<f32>,
    seq: u32,
    timestamp: u32,
}

impl SpeakerWorker {
    fn run(mut self, rx: &std_mpsc::Receiver<SpeakCmd>) {
        let mut frame = vec![0.0_f32; SPEAK_FRAME_SAMPLES];
        let mut packet = vec![0u8; 1500];
        let mut deadline: Option<Instant> = None;
        loop {
            if self.queue.is_empty() {
                self.speaking.store(false, Ordering::Release);
                deadline = None;
                // Idle: block until there is something to say (exits when the bot is dropped).
                match rx.recv() {
                    Ok(cmd) => self.apply(cmd),
                    Err(_) => return,
                }
            }
            loop {
                match rx.try_recv() {
                    Ok(cmd) => self.apply(cmd),
                    Err(std_mpsc::TryRecvError::Empty) => break,
                    Err(std_mpsc::TryRecvError::Disconnected) => return,
                }
            }
            if self.queue.is_empty() {
                continue;
            }

            let take = self.queue.len().min(SPEAK_FRAME_SAMPLES);
            for (dst, src) in frame.iter_mut().zip(self.queue.drain(..take)) {
                *dst = src.clamp(-1.0, 1.0);
            }
            frame[take..].fill(0.0);
            self.queued_samples.fetch_sub(take, Ordering::AcqRel);
            let last = self.queue.is_empty();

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
        }
    }

    fn apply(&mut self, cmd: SpeakCmd) {
        match cmd {
            SpeakCmd::Pcm(samples) => self.queue.extend(samples),
            SpeakCmd::Stop => {
                if !self.queue.is_empty() {
                    let dropped = self.queue.len();
                    self.queue.clear();
                    self.queued_samples.fetch_sub(dropped, Ordering::AcqRel);
                    // Close the talkspurt so listeners' speaking LEDs turn off at once.
                    let silence = vec![0.0_f32; SPEAK_FRAME_SAMPLES];
                    let mut packet = vec![0u8; 1500];
                    self.send_frame(&silence, &mut packet, true);
                }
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
        let frame = EncodedVoiceFrame {
            flags: if end_of_stream {
                VoiceFlags::END_OF_STREAM
            } else {
                VoiceFlags::NONE
            },
            seq,
            timestamp,
            opus_payload: packet[..len].to_vec().into(),
        };
        if let Err(err) = self.session.send_voice_frame(channel_id, frame) {
            debug!(error = %err, "voice datagram not sent");
        }
    }
}
