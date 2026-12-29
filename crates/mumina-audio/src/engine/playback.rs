//! The playback thread: everyone's voice to the speakers, and single sound cues.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use cpal::Stream;
use ringbuf::traits::{Observer, Producer, Split};
use ringbuf::{HeapProd, HeapRb};

use crate::cues::{CueMixer, CueSound};
use crate::devices::{DeviceChoice, DeviceMatch, Direction, select_device};
use crate::mixer::VoiceMixer;
use crate::resampler::StereoResampler;
use crate::thread_priority::{TimerResolutionGuard, Urgency, raise};
use crate::{AudioError, INTERNAL_SAMPLE_RATE_HZ};

use super::config::{AudioEngineConfig, DeviceState, PlaybackCommand, SharedAudioState};
use super::cpal_io::{build_playback_stream, callback_frames, pick_output_config};
use super::mix_clock::MixClock;
use super::playback_buffer::{MIX_FRAMES, MIX_MS, PlaybackBuffer};
use super::recovery::{DeviceWatch, Step, StreamHealth, open_device};

fn handle_playback_cmd(mixer: &mut VoiceMixer, cues: &mut CueMixer, cmd: PlaybackCommand) {
    match cmd {
        PlaybackCommand::PushPacket {
            sender_id,
            packet,
            arrived_at,
        } => {
            let _ = mixer.push_packet_at(sender_id, packet, arrived_at);
        }
        PlaybackCommand::RemoveSender(sender_id) => {
            mixer.remove_sender(sender_id);
        }
        PlaybackCommand::SetSenderGain { sender_id, gain } => {
            mixer.set_sender_gain(sender_id, gain);
        }
        PlaybackCommand::SetSenderMuted { sender_id, muted } => {
            mixer.set_sender_muted(sender_id, muted);
        }
        PlaybackCommand::SetSenderNormalization { sender_id, enabled } => {
            mixer.set_sender_normalization(sender_id, enabled);
        }
        PlaybackCommand::SetSoftLimiter(enabled) => {
            mixer.set_soft_limiter(enabled);
        }
        PlaybackCommand::SetNormalizer(config) => {
            mixer.set_normalizer(config);
        }
        PlaybackCommand::PlayCue(cue) => {
            cues.play(cue);
        }
        PlaybackCommand::Clear => {
            mixer.clear();
        }
    }
}

/// The longest sound that holds up closing the app: 4 seconds.
const ONESHOT_MAX_FRAMES: usize = 4 * INTERNAL_SAMPLE_RATE_HZ as usize;

/// Play a single short UI sound cue on a temporary output stream when no live `AudioEngine` is
/// running (for example when leaving voice or toggling mute in the lobby).
///
/// Safe to call on a background OS thread; silently no-ops if no audio output device is available.
pub fn play_cue_oneshot(
    output_device: Option<&DeviceChoice>,
    output_volume_pct: u16,
    cue: CueSound,
) {
    static ACTIVE_ONESHOTS: AtomicU8 = AtomicU8::new(0);
    // Avoid spawning a pile of overlapping temporary streams on rapid button mashing.
    if ACTIVE_ONESHOTS.fetch_add(1, Ordering::AcqRel) >= 2 {
        ACTIVE_ONESHOTS.fetch_sub(1, Ordering::AcqRel);
        return;
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            ACTIVE_ONESHOTS.fetch_sub(1, Ordering::AcqRel);
        }
    }
    let _guard = Guard;

    let Ok((device, _)) = select_device(Direction::Output, output_device) else {
        return;
    };
    let Ok((stream_cfg, sample_format)) = pick_output_config(&device, INTERNAL_SAMPLE_RATE_HZ, 20)
    else {
        return;
    };
    let device_rate = stream_cfg.sample_rate;
    let gain = (f32::from(output_volume_pct.min(200)) / 100.0).clamp(0.0, 2.0);
    // The longest that is waited for below.
    let frames = cue.pcm.len() / if cue.stereo { 2 } else { 1 };
    let mut stereo_48k = vec![0.0; frames.min(ONESHOT_MAX_FRAMES) * 2];
    let mut mixer = CueMixer::new();
    mixer.play(cue);
    mixer.mix_into_stereo(&mut stereo_48k, gain);
    let mut resampler = StereoResampler::new(INTERNAL_SAMPLE_RATE_HZ, device_rate);
    let mut resampled = Vec::with_capacity(stereo_48k.len() * 2 + 128);
    resampler.process(&stereo_48k, &mut resampled);
    // Pad ~80 ms of trailing silence so the hardware buffer finishes draining cleanly.
    let pad_pairs = ((device_rate as usize) * 80) / 1000;
    resampled.resize(resampled.len() + pad_pairs * 2, 0.0);

    let rb = HeapRb::<f32>::new(resampled.len().max(4096) + 256);
    let (mut prod, cons) = rb.split();
    let _ = prod.push_slice(&resampled);

    let Ok(_stream) =
        build_playback_stream(&device, &stream_cfg, sample_format, cons, &Arc::default())
    else {
        return;
    };
    let duration_ms = ((resampled.len() / 2) as u64 * 1000) / u64::from(device_rate).max(1);
    thread::sleep(Duration::from_millis(duration_ms.clamp(120, 4100)));
}

/// The open speakers with the voice queued for them.
struct Output {
    _stream: Stream,
    prod: HeapProd<f32>,
    resampler: StereoResampler,
    resampled: Vec<f32>,
    buffer: PlaybackBuffer,
    health: Arc<StreamHealth>,
    fit: DeviceMatch,
}

impl Output {
    fn open(config: &AudioEngineConfig) -> Result<Self, AudioError> {
        let choice = config.output_device.as_ref();
        let (mut output, fit) = open_device(Direction::Output, choice, |device| {
            let (stream_cfg, sample_format) = pick_output_config(
                device,
                config.preferred_sample_rate_hz,
                config.audio_buffer_ms,
            )?;
            let device_rate = stream_cfg.sample_rate;
            // Interleaved stereo ring buffer (1 second of stereo floats).
            let (prod, cons) = HeapRb::<f32>::new(device_rate as usize * 2).split();
            let health = Arc::new(StreamHealth::default());
            let stream = build_playback_stream(device, &stream_cfg, sample_format, cons, &health)?;
            let buffer = PlaybackBuffer::new(
                device_rate,
                callback_frames(&stream, device_rate),
                config.audio_buffer_ms,
            );
            Ok(Self {
                _stream: stream,
                prod,
                resampler: StereoResampler::new(INTERNAL_SAMPLE_RATE_HZ, device_rate),
                resampled: Vec::with_capacity(MIX_FRAMES * 4),
                buffer,
                health,
                fit: DeviceMatch::Exact,
            })
        })?;
        output.fit = fit;
        // Pre-fill with silence so the first hardware callback does not underrun and force
        // `mix_frame_stereo()` to burst-drain the jitter buffer.
        output.push_silence(output.buffer.target());
        output.health.take_gaps();
        Ok(output)
    }

    /// Frames the device has not taken yet.
    fn queued(&self) -> usize {
        self.prod.occupied_len() / 2
    }

    fn push_silence(&mut self, frames: usize) {
        for _ in 0..frames.min(self.prod.vacant_len() / 2) * 2 {
            let _ = self.prod.try_push(0.0);
        }
    }

    fn push(&mut self, mixed_48k: &[f32]) {
        self.resampled.clear();
        self.resampler.process(mixed_48k, &mut self.resampled);
        // Always push whole stereo pairs so L/R alignment in the ring buffer never shifts.
        let fit = (self.prod.vacant_len() / 2).min(self.resampled.len() / 2) * 2;
        let _ = self.prod.push_slice(&self.resampled[..fit]);
    }
}

/// Mix `MIX_MS` of voice and cues into `mixed_48k` at the current volume.
fn mix_step(
    mixer: &mut VoiceMixer,
    cues: &mut CueMixer,
    shared: &SharedAudioState,
    mixed_48k: &mut [f32],
    playout_now: Instant,
) -> bool {
    if mixer.mix_frame_stereo_at(mixed_48k, playout_now).is_err() {
        return false;
    }
    let out_gain = f32::from(shared.output_volume_pct.load(Ordering::Relaxed)) / 100.0;
    if shared.deafened.load(Ordering::Relaxed) {
        mixed_48k.fill(0.0);
    } else {
        for s in mixed_48k.iter_mut() {
            *s = (*s * out_gain).clamp(-1.0, 1.0);
        }
    }
    // Local UI cues (mute/deafen/join/leave) still mix in even when deafened so
    // deafening plays its confirmation chime.
    if cues.is_active() {
        cues.mix_into_stereo(mixed_48k, out_gain);
    }
    true
}

fn publish_telemetry(mixer: &VoiceMixer, shared: &SharedAudioState) {
    if let Ok(mut guard) = shared.speaking_senders.lock() {
        *guard = if shared.deafened.load(Ordering::Relaxed) {
            Vec::new()
        } else {
            mixer.speaking_senders()
        };
    }
    if let Ok(mut guard) = shared.mixer_telemetry.lock() {
        *guard = mixer.telemetry();
    }
}

pub(super) fn run_playback_thread(
    config: AudioEngineConfig,
    shared: Arc<SharedAudioState>,
    playback_rx: Receiver<PlaybackCommand>,
) {
    // Declared before the stream, so that it is let go of after the device has closed.
    let Some(_turn) = shared.wait_turn(&config.device_turns.output) else {
        return;
    };
    let _timer_guard = TimerResolutionGuard::acquire();
    raise(Urgency::Mixer);
    let mut watch = DeviceWatch::new(Direction::Output, config.output_device.clone());
    let mut output: Option<Output> = None;
    let mut mixer = VoiceMixer::new(MIX_FRAMES, config.jitter_config, config.soft_limiter);
    mixer.set_normalizer(config.normalizer);
    let mut cues = CueMixer::new();
    let mut mixed_48k = vec![0.0_f32; MIX_FRAMES * 2];
    let step_dur = Duration::from_millis(MIX_MS as u64);
    let mut clock = MixClock::new(step_dur, Instant::now());
    let mut last_playout_now = Instant::now();

    while !shared.stop.load(Ordering::Acquire) {
        loop {
            match playback_rx.try_recv() {
                Ok(cmd) => handle_playback_cmd(&mut mixer, &mut cues, cmd),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        match watch.step(Instant::now()) {
            Step::Keep => {}
            Step::Lost => {
                output = None;
                shared.output_state.set(DeviceState::Missing);
            }
            Step::Open => {
                // Some devices can only be opened once.
                drop(output.take());
                match Output::open(&config) {
                    Ok(opened) => {
                        watch.opened(Instant::now(), &opened.health, opened.fit);
                        shared.output_state.set(DeviceState::of(opened.fit));
                        output = Some(opened);
                    }
                    Err(_) => {
                        watch.open_failed(Instant::now());
                        shared.output_state.set(DeviceState::Missing);
                    }
                }
                clock.restart(Instant::now());
            }
        }

        if let Some(output) = &mut output
            && let gaps @ 1.. = output.health.take_gaps()
        {
            shared.underruns.fetch_add(gaps, Ordering::Relaxed);
            let missing = output.buffer.grow();
            output.push_silence(missing);
        }

        // Without a device the voice is still mixed on schedule and thrown away, so that it is up
        // to date when sound returns and the speaking indicators keep working.
        let levels = |output: &Option<Output>| {
            output.as_ref().map_or((0, 0, 1), |o| {
                (o.queued(), o.buffer.low(), o.buffer.target())
            })
        };
        let now = Instant::now();
        let (mut queued, low, target) = levels(&output);
        shared.playback_depth_ms.store(
            output.as_ref().map_or(0, |o| o.buffer.depth_ms(queued)),
            Ordering::Relaxed,
        );
        let mut mixed = false;
        let mut step_index: u32 = 0;
        while clock.due(now, queued, low, target) {
            // Advance logical playout time monotonically across multi-step catch-up loops so
            // catch-up steps do not pull future packets early at the same wall-clock instant.
            let playout_now = if step_index == 0 {
                now.max(last_playout_now)
            } else {
                last_playout_now + step_dur
            };
            last_playout_now = playout_now;
            step_index += 1;
            if !mix_step(&mut mixer, &mut cues, &shared, &mut mixed_48k, playout_now) {
                break;
            }
            if let Some(output) = &mut output {
                output.push(&mixed_48k);
                output.buffer.note_clean_step();
            }
            queued = levels(&output).0;
            mixed = true;
        }
        if mixed {
            publish_telemetry(&mixer, &shared);
        }

        match clock.wait(&playback_rx) {
            Ok(cmd) => handle_playback_cmd(&mut mixer, &mut cues, cmd),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
