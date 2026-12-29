//! Playback of watched presenters' screen-share sound.
//!
//! One dedicated OS thread per presenter decodes the stereo Opus packets and feeds a separate
//! `cpal` output stream (`MediaAudioOutput`: RT-safe ring buffer, mixed with voice by the OS).
//! Packets arrive in order on a stream of their own. A small cushion absorbs network bursts, a
//! latency cap drops sound rather than letting it pile up, and [`AvSync`] keeps it in step with
//! the pictures.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use bytes::Bytes;
use mumina_audio::share_audio::{SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ};
use mumina_audio::{
    AudioError, DeviceChoice, MediaAudioOutput, ShareAudioDecoder, StereoResampler,
};
use mumina_protocol::SessionId;
use tracing::{debug, warn};

use super::av_sync::{AvClock, AvSync, Step};

/// How long after losing the output device to open one again.
const REOPEN_AFTER: Duration = Duration::from_secs(1);
/// Packets buffered in front of a player thread (~2.5 s of 40 ms packets).
const PACKET_QUEUE: usize = 64;
/// Silence queued after an underrun so the next packets play without crackle.
const CUSHION_MS: f32 = 60.0;
/// Queued audio beyond this is skipped so sound never lags far behind the picture.
const MAX_QUEUED_MS: f32 = 300.0;
/// Device buffer for share playback (same default as voice).
const OUTPUT_BUFFER_MS: u16 = 20;

/// Per-presenter playback counters (telemetry and tests).
#[derive(Debug, Default)]
pub struct ShareAudioStats {
    pub packets: AtomicU64,
    pub decoded: AtomicU64,
    pub skipped: AtomicU64,
    /// Compares the sound with the pictures.
    pub clock: Arc<AvClock>,
    /// The output device opened (false in headless environments or on device errors).
    pub playing: AtomicBool,
}

struct Packet {
    timestamp_us: u64,
    opus: Bytes,
}

struct Player {
    tx: SyncSender<Packet>,
    stop: Arc<AtomicBool>,
    stats: Arc<ShareAudioStats>,
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// Volume of one presenter's sound, as set in the UI.
#[derive(Debug, Clone, Copy)]
struct Level {
    pct: u16,
    muted: bool,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            pct: 100,
            muted: false,
        }
    }
}

#[derive(Default)]
struct Inner {
    players: HashMap<SessionId, Player>,
    gains: HashMap<SessionId, Arc<AtomicU32>>,
    levels: HashMap<SessionId, Level>,
    output_device: Option<DeviceChoice>,
    deafened: bool,
}

impl Inner {
    fn gain_for(&self, level: Level) -> f32 {
        if self.deafened || level.muted {
            0.0
        } else {
            f32::from(level.pct) / 100.0
        }
    }

    fn refresh_gains(&self) {
        for (presenter, gain) in &self.gains {
            let level = self.levels.get(presenter).copied().unwrap_or_default();
            gain.store(self.gain_for(level).to_bits(), Ordering::Relaxed);
        }
    }
}

/// Owns every presenter's share-audio player.
#[derive(Default)]
pub struct ShareAudioRx {
    inner: Mutex<Inner>,
}

impl ShareAudioRx {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Reopen active outputs on their next packet. Keep presenter levels
    /// and deafen state, and leave the video subscription untouched.
    pub fn set_output_device(&self, device: Option<DeviceChoice>) {
        let mut inner = self.lock();
        if inner.output_device != device {
            inner.output_device = device;
            inner.players.clear();
            inner.gains.clear();
        }
    }

    /// Deafen silences shared sound too.
    pub fn set_deafened(&self, deafened: bool) {
        let mut inner = self.lock();
        inner.deafened = deafened;
        inner.refresh_gains();
    }

    /// Set one presenter's volume (0–200 %) and mute; remembered for later shares.
    pub fn set_level(&self, presenter: SessionId, pct: u16, muted: bool) {
        let mut inner = self.lock();
        inner.levels.insert(
            presenter,
            Level {
                pct: pct.min(200),
                muted,
            },
        );
        inner.refresh_gains();
    }

    /// `(volume %, muted)` for a presenter.
    #[must_use]
    pub fn level(&self, presenter: SessionId) -> (u16, bool) {
        let level = self
            .lock()
            .levels
            .get(&presenter)
            .copied()
            .unwrap_or_default();
        (level.pct, level.muted)
    }

    /// Hand one received Opus packet to the presenter's player, starting it on first use.
    pub fn push(&self, presenter: SessionId, timestamp_us: u64, opus: Bytes) {
        let mut inner = self.lock();
        if !inner.players.contains_key(&presenter) {
            let level = inner.levels.get(&presenter).copied().unwrap_or_default();
            let gain = Arc::new(AtomicU32::new(inner.gain_for(level).to_bits()));
            inner.gains.insert(presenter, Arc::clone(&gain));
            let device = inner.output_device.clone();
            match spawn_player(presenter, device, gain) {
                Some(player) => {
                    inner.players.insert(presenter, player);
                }
                None => return,
            }
        }
        let Some(player) = inner.players.get(&presenter) else {
            return;
        };
        player.stats.packets.fetch_add(1, Ordering::Relaxed);
        if let Err(TrySendError::Full(_)) = player.tx.try_send(Packet { timestamp_us, opus }) {
            player.stats.skipped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A picture with this timestamp is on the screen now.
    pub fn on_picture(&self, presenter: SessionId, timestamp_us: u64) {
        if let Some(player) = self.lock().players.get(&presenter) {
            player.stats.clock.on_picture(timestamp_us);
        }
    }

    /// Stop a presenter's player (share ended or no longer watched).
    pub fn stop(&self, presenter: SessionId) {
        let mut inner = self.lock();
        inner.players.remove(&presenter);
        inner.gains.remove(&presenter);
    }

    pub fn stop_all(&self) {
        let mut inner = self.lock();
        inner.players.clear();
        inner.gains.clear();
    }

    #[must_use]
    pub fn stats(&self, presenter: SessionId) -> Option<Arc<ShareAudioStats>> {
        self.lock()
            .players
            .get(&presenter)
            .map(|p| Arc::clone(&p.stats))
    }
}

/// The device a share plays on, with its resampler.
struct ShareOutput {
    out: MediaAudioOutput,
    resampler: StereoResampler,
    resampled: Vec<f32>,
    silence: Vec<f32>,
    /// Frames per millisecond.
    per_ms: f32,
    sync: AvSync,
}

impl ShareOutput {
    fn open(device: Option<&DeviceChoice>) -> Result<Self, AudioError> {
        let out = MediaAudioOutput::open(device, OUTPUT_BUFFER_MS)?;
        out.shared().set_paused(false);
        let rate = out.sample_rate();
        Ok(Self {
            out,
            resampler: StereoResampler::new(SHARE_AUDIO_RATE_HZ, rate),
            resampled: Vec::new(),
            silence: Vec::new(),
            per_ms: rate as f32 / 1_000.0,
            sync: AvSync::default(),
        })
    }

    fn is_lost(&self) -> bool {
        self.out.shared().has_failed()
    }

    /// Returns false when so much is queued already that `samples` had to be skipped.
    fn play(&mut self, samples: &[f32], timestamp_us: u64, clock: &AvClock, gain: f32) -> bool {
        self.out.shared().set_volume(gain);
        let queued = self.out.queued_frames() as f32 / self.per_ms;
        if queued > MAX_QUEUED_MS {
            return false;
        }
        let packet_ms = samples.len() as f32 / 2.0 / (SHARE_AUDIO_RATE_HZ as f32 / 1_000.0);
        let ahead = if queued > 0.0 { queued } else { CUSHION_MS };
        let ahead = ahead + f32::from(OUTPUT_BUFFER_MS);
        let step = self
            .sync
            .step(clock, timestamp_us, ahead, packet_ms, MAX_QUEUED_MS);
        let wait = match step {
            Step::Skip => return false,
            Step::WaitMs(ms) => ms,
            Step::Play => 0.0,
        };
        let cushion = if queued > 0.0 { 0.0 } else { CUSHION_MS };
        let frames = ((wait + cushion) * self.per_ms) as usize;
        if frames > 0 {
            self.silence.resize(frames * 2, 0.0);
            self.out.push(&self.silence);
        }
        self.resampled.clear();
        self.resampler.process(samples, &mut self.resampled);
        self.out.push(&self.resampled);
        true
    }
}

fn spawn_player(
    presenter: SessionId,
    device: Option<DeviceChoice>,
    gain: Arc<AtomicU32>,
) -> Option<Player> {
    let (tx, rx) = sync_channel::<Packet>(PACKET_QUEUE);
    let stop = Arc::new(AtomicBool::new(false));
    let stats = Arc::new(ShareAudioStats::default());
    let t_stop = Arc::clone(&stop);
    let t_stats = Arc::clone(&stats);
    let spawned = thread::Builder::new()
        .name("mumina-share-audio-play".to_string())
        .spawn(move || {
            let mut decoder = match ShareAudioDecoder::new() {
                Ok(d) => d,
                Err(err) => {
                    warn!(presenter, error = %err, "screen-share audio decoder unavailable");
                    return;
                }
            };
            // `cpal::Stream` is not Send everywhere: open (and drop) it on this thread.
            let open = || match ShareOutput::open(device.as_ref()) {
                Ok(out) => {
                    t_stats.playing.store(true, Ordering::Relaxed);
                    Some(out)
                }
                Err(err) => {
                    warn!(presenter, error = %err, "no output device for screen-share audio");
                    None
                }
            };
            let mut output = open();
            let mut lost_at = None;
            let mut pcm = vec![0f32; SHARE_AUDIO_MAX_DECODE_LEN];
            while !t_stop.load(Ordering::Acquire) {
                let packet = match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(p) => p,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                let n = match decoder.decode(&packet.opus, &mut pcm) {
                    Ok(n) => n,
                    Err(err) => {
                        debug!(presenter, error = %err, "share audio decode failed");
                        continue;
                    }
                };
                t_stats.decoded.fetch_add(1, Ordering::Relaxed);
                if output.as_ref().is_some_and(ShareOutput::is_lost) {
                    output = None;
                    t_stats.playing.store(false, Ordering::Relaxed);
                    lost_at = Some(Instant::now());
                }
                if lost_at.is_some_and(|at| at.elapsed() >= REOPEN_AFTER) {
                    output = open();
                    lost_at = output.is_none().then(Instant::now);
                }
                let Some(out) = output.as_mut() else {
                    continue;
                };
                let gain = f32::from_bits(gain.load(Ordering::Relaxed));
                if !out.play(&pcm[..n], packet.timestamp_us, &t_stats.clock, gain) {
                    t_stats.skipped.fetch_add(1, Ordering::Relaxed);
                }
            }
        });
    match spawned {
        Ok(_) => Some(Player { tx, stop, stats }),
        Err(err) => {
            warn!(presenter, error = %err, "failed to spawn screen-share audio thread");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_audio::ShareAudioEncoder;
    use mumina_audio::share_audio::SHARE_AUDIO_FRAME_LEN;

    #[test]
    fn decodes_packets_and_tracks_levels() {
        let rx = ShareAudioRx::default();
        let mut enc = ShareAudioEncoder::new().expect("encoder");
        let pcm = vec![0.1f32; SHARE_AUDIO_FRAME_LEN];
        let mut buf = vec![0u8; 4000];
        for _ in 0..5 {
            let n = enc.encode(&pcm, &mut buf).expect("encode");
            rx.push(7, 0, Bytes::copy_from_slice(&buf[..n]));
        }
        let stats = rx.stats(7).expect("player started");
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while stats.decoded.load(Ordering::Relaxed) < 5 && std::time::Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(stats.packets.load(Ordering::Relaxed), 5);
        assert_eq!(stats.decoded.load(Ordering::Relaxed), 5);

        assert_eq!(rx.level(7), (100, false));
        rx.set_level(7, 500, true);
        assert_eq!(rx.level(7), (200, true));
        rx.set_output_device(None);
        assert!(Arc::ptr_eq(&stats, &rx.stats(7).unwrap()));
        rx.set_output_device(Some(DeviceChoice::legacy("another output")));
        assert!(rx.stats(7).is_none());
        let n = enc.encode(&pcm, &mut buf).unwrap();
        rx.push(7, 0, Bytes::copy_from_slice(&buf[..n]));
        assert!(!Arc::ptr_eq(&stats, &rx.stats(7).unwrap()));
        assert_eq!(rx.level(7), (200, true));
        assert_eq!(
            rx.lock().gains[&7].load(Ordering::Relaxed),
            0.0f32.to_bits()
        );
        rx.stop(7);
        assert!(rx.stats(7).is_none());
    }
}
