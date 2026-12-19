//! Persistent, low-latency standalone UI sound-cue player for when no live voice `AudioEngine`
//! is active (disconnected, lobby, settings, music/files/draw pages).
//!
//! Spawns one lightweight OS thread lazily on first cue playback, holds a single warm `cpal`
//! output stream across rapid clicks (true 8-voice stereo polyphony, zero stream-reopen clicks),
//! and releases the audio device automatically after a short idle grace period (zero idle CPU).
//! Real-time invariant: the `cpal` callback only reads from a pre-allocated lock-free `ringbuf`.

use std::sync::mpsc::{self, RecvTimeoutError, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::Stream;
use ringbuf::HeapRb;
use ringbuf::traits::{Observer, Producer, Split};

use crate::INTERNAL_SAMPLE_RATE_HZ;
use crate::cues::{CueMixer, CueRequest, CueSound};
use crate::engine::{build_playback_stream, pick_output_config, select_output_device};
use crate::resampler::StereoResampler;

/// Keep the output stream warm this long after the last cue finishes so consecutive clicks
/// play instantaneously without reopening the OS audio stream.
const IDLE_CLOSE_GRACE: Duration = Duration::from_secs(4);
/// Internal mix cadence (10 ms = 480 stereo frames at 48 kHz) for crisp button responsiveness.
const MIX_FRAME_MS: usize = 10;
const MIX_FRAME_SAMPLES: usize = (INTERNAL_SAMPLE_RATE_HZ as usize * MIX_FRAME_MS) / 1000;

enum CueCommand {
    Play {
        cue: CueSound,
        output_device_id: Option<String>,
        output_volume_pct: u16,
    },
    Shutdown,
}

struct WorkerHandle {
    tx: SyncSender<CueCommand>,
    thread: Option<JoinHandle<()>>,
}

/// Lazily-started, polyphonic standalone cue player. Safe to call from any thread (including UI).
pub struct CuePlayer {
    worker: Mutex<Option<WorkerHandle>>,
}

impl Default for CuePlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl CuePlayer {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            worker: Mutex::new(None),
        }
    }

    /// Queue `cue` for immediate non-blocking playback on `output_device_id` at `output_volume_pct`.
    pub fn play(
        &self,
        output_device_id: Option<String>,
        output_volume_pct: u16,
        cue: impl Into<CueRequest>,
    ) {
        self.send(
            output_device_id,
            output_volume_pct,
            CueSound::Cue(cue.into()),
        );
    }

    /// Queue a mono 48 kHz PCM clip (e.g. a decoded cluck) for immediate non-blocking playback.
    pub fn play_pcm(
        &self,
        output_device_id: Option<String>,
        output_volume_pct: u16,
        pcm: Arc<[f32]>,
    ) {
        self.send(output_device_id, output_volume_pct, CueSound::Pcm(pcm));
    }

    fn send(&self, output_device_id: Option<String>, output_volume_pct: u16, cue: CueSound) {
        let Ok(mut guard) = self.worker.lock() else {
            return;
        };
        if guard.is_none() {
            let (tx, rx) = mpsc::sync_channel::<CueCommand>(32);
            let handle = thread::Builder::new()
                .name("mumina-cue-player".to_string())
                .spawn(move || run_cue_player_thread(rx))
                .ok();
            if let Some(thread) = handle {
                *guard = Some(WorkerHandle {
                    tx,
                    thread: Some(thread),
                });
            }
        }
        if let Some(worker) = guard.as_ref() {
            let _ = worker.tx.try_send(CueCommand::Play {
                cue,
                output_device_id,
                output_volume_pct,
            });
        }
    }
}

impl Drop for CuePlayer {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.worker.lock()
            && let Some(mut worker) = guard.take()
        {
            let _ = worker.tx.try_send(CueCommand::Shutdown);
            drop(worker.tx);
            if let Some(handle) = worker.thread.take() {
                let _ = handle.join();
            }
        }
    }
}

struct ActiveStream {
    _stream: Stream,
    device_id: Option<String>,
    device_rate: u32,
    prod: ringbuf::HeapProd<f32>,
    resampler: StereoResampler,
    target_device_floats: usize,
    low_water_floats: usize,
}

impl ActiveStream {
    fn open(device_id: Option<&str>) -> Option<Self> {
        let device = select_output_device(device_id).ok()?;
        let (stream_cfg, sample_format) =
            pick_output_config(&device, INTERNAL_SAMPLE_RATE_HZ, 15).ok()?;
        let device_rate = stream_cfg.sample_rate.0.max(8_000);
        // 0.5 second stereo float ring buffer.
        let rb = HeapRb::<f32>::new((device_rate as usize).max(4096));
        let (mut prod, cons) = rb.split();

        let frame_device_floats = ((device_rate as usize * MIX_FRAME_MS) / 1000).max(64) * 2;
        let target_device_floats = frame_device_floats * 3;
        let low_water_floats = frame_device_floats.max(256 * 2);

        // Pre-fill 20 ms of silence so hardware start never underruns or clicks.
        let prefill = frame_device_floats * 2;
        for _ in 0..(prefill / 2) {
            if prod.vacant_len() < 2 {
                break;
            }
            let _ = prod.try_push(0.0);
            let _ = prod.try_push(0.0);
        }

        let stream = build_playback_stream(&device, &stream_cfg, sample_format, cons).ok()?;
        Some(Self {
            _stream: stream,
            device_id: device_id.map(ToOwned::to_owned),
            device_rate,
            prod,
            resampler: StereoResampler::new(INTERNAL_SAMPLE_RATE_HZ, device_rate),
            target_device_floats,
            low_water_floats,
        })
    }
}

fn run_cue_player_thread(rx: mpsc::Receiver<CueCommand>) {
    let mut cues = CueMixer::new();
    let mut active_stream: Option<ActiveStream> = None;
    let mut volume_pct: u16 = 100;
    let mut mixed_48k = vec![0.0_f32; MIX_FRAME_SAMPLES * 2];
    let mut resampled_out = Vec::<f32>::with_capacity(MIX_FRAME_SAMPLES * 4);
    let frame_duration = Duration::from_millis(MIX_FRAME_MS as u64);
    let mut next_mix_at = Instant::now();
    let mut idle_since: Option<Instant> = None;

    loop {
        // When no stream is open, sleep with zero CPU until a cue arrives.
        if active_stream.is_none() {
            match rx.recv() {
                Ok(CueCommand::Play {
                    cue,
                    output_device_id,
                    output_volume_pct,
                }) => {
                    volume_pct = output_volume_pct;
                    if let Some(stream) = ActiveStream::open(output_device_id.as_deref()) {
                        active_stream = Some(stream);
                        cues.play(cue);
                        next_mix_at = Instant::now();
                        idle_since = None;
                    }
                }
                Ok(CueCommand::Shutdown) | Err(_) => return,
            }
            continue;
        }

        // Drain any queued commands before mixing the next frame.
        loop {
            match rx.try_recv() {
                Ok(CueCommand::Play {
                    cue,
                    output_device_id,
                    output_volume_pct,
                }) => {
                    volume_pct = output_volume_pct;
                    let device_changed = active_stream
                        .as_ref()
                        .is_some_and(|s| s.device_id != output_device_id);
                    if device_changed {
                        active_stream = ActiveStream::open(output_device_id.as_deref());
                    }
                    if active_stream.is_some() {
                        cues.play(cue);
                        idle_since = None;
                    }
                }
                Ok(CueCommand::Shutdown) | Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => break,
            }
        }

        let Some(stream) = active_stream.as_mut() else {
            continue;
        };

        let now = Instant::now();
        let occupied = stream.prod.occupied_len();
        if now >= next_mix_at || occupied < stream.low_water_floats {
            if occupied < stream.target_device_floats {
                mixed_48k.fill(0.0);
                if cues.is_active() {
                    let gain = (f32::from(volume_pct.min(200)) / 100.0).clamp(0.0, 2.0);
                    cues.mix_into_stereo(&mut mixed_48k, gain);
                    idle_since = None;
                } else if idle_since.is_none() {
                    idle_since = Some(now);
                }

                resampled_out.clear();
                stream.resampler.process(&mixed_48k, &mut resampled_out);
                let fit = (stream.prod.vacant_len() / 2).min(resampled_out.len() / 2) * 2;
                let _ = stream.prod.push_slice(&resampled_out[..fit]);

                if occupied < stream.low_water_floats {
                    next_mix_at = now + frame_duration;
                } else {
                    next_mix_at += frame_duration;
                    if now.saturating_duration_since(next_mix_at) > frame_duration * 2 {
                        next_mix_at = now + frame_duration;
                    }
                }
            } else {
                next_mix_at = now + frame_duration;
            }
        }

        // After the idle grace window expires with no active cues, release the audio stream cleanly.
        if !cues.is_active()
            && let Some(since) = idle_since
            && now.saturating_duration_since(since) >= IDLE_CLOSE_GRACE
        {
            // Keep stream rate reference clean (avoids unused warning if refactored later).
            let _ = stream.device_rate;
            active_stream = None;
            idle_since = None;
            continue;
        }

        let wait = next_mix_at
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(4));
        if !wait.is_zero() {
            match rx.recv_timeout(wait) {
                Ok(CueCommand::Play {
                    cue,
                    output_device_id,
                    output_volume_pct,
                }) => {
                    volume_pct = output_volume_pct;
                    let device_changed = active_stream
                        .as_ref()
                        .is_some_and(|s| s.device_id != output_device_id);
                    if device_changed {
                        active_stream = ActiveStream::open(output_device_id.as_deref());
                    }
                    if active_stream.is_some() {
                        cues.play(cue);
                        idle_since = None;
                    }
                }
                Ok(CueCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}
