//! What a game plays. A thread of its own feeds the speakers, because an audio stream has to
//! stay on the thread that opened it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use mumina_arcade::abi::AUDIO_RATE;
use mumina_audio::media_output::MediaAudioShared;
use mumina_audio::{DeviceChoice, MediaAudioOutput, StereoResampler};

/// Hint for the output stream's buffer.
const BUFFER_MS: u16 = 20;
const FRAMES_PER_SEC: u64 = AUDIO_RATE as u64;

/// The open output, for the game's thread to look at.
struct Playing {
    shared: Arc<MediaAudioShared>,
    rate: u32,
}

pub(crate) struct Sound {
    samples: Option<SyncSender<Vec<f32>>>,
    playing: Arc<OnceLock<Option<Playing>>>,
    volume: Arc<Volume>,
    device: Option<DeviceChoice>,
    /// Frames queued so far.
    queued: u64,
    silent: SilentClock,
}

/// Loudness that can change while a game runs (1 is normal), as `f32` bits.
pub(crate) struct Volume(AtomicU32);

impl Volume {
    pub(crate) fn new(volume: f32) -> Self {
        Self(AtomicU32::new(volume.to_bits()))
    }

    pub(crate) fn set(&self, volume: f32) {
        self.0.store(volume.to_bits(), Ordering::Relaxed);
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// Pretends to play when there are no speakers, so that a game's sound keeps its pace.
#[derive(Default)]
struct SilentClock {
    since: Option<Instant>,
    before: u64,
}

impl SilentClock {
    /// Frames played by now of `queued`.
    fn played(&mut self, queued: u64) -> u64 {
        let since = *self.since.get_or_insert_with(Instant::now);
        let gone = u64::try_from(since.elapsed().as_micros()).unwrap_or(u64::MAX);
        let played = self.before + gone.saturating_mul(FRAMES_PER_SEC) / 1_000_000;
        if played >= queued {
            // Everything was heard. The clock waits for more.
            self.before = queued;
            self.since = None;
        }
        played.min(queued)
    }
}

impl Sound {
    pub(crate) fn new(device: Option<DeviceChoice>, volume: Arc<Volume>) -> Self {
        Self {
            samples: None,
            playing: Arc::default(),
            volume,
            device,
            queued: 0,
            silent: SilentClock::default(),
        }
    }

    /// Queue interleaved stereo at 48 kHz. Returns the frames that wait to be heard. The speakers
    /// open with the first sound.
    pub(crate) fn play(&mut self, stereo: &[f32]) -> usize {
        if !stereo.is_empty() {
            let samples = self.samples.get_or_insert_with(|| {
                let (tx, rx) = sync_channel(16);
                let playing = Arc::clone(&self.playing);
                let volume = Arc::clone(&self.volume);
                let device = self.device.clone();
                let thread = std::thread::Builder::new().name("arcade-sound".into());
                if let Err(e) = thread.spawn(move || run(&rx, &playing, &volume, device.as_ref())) {
                    tracing::warn!("a game has no sound: {e}");
                }
                tx
            });
            match samples.try_send(stereo.to_vec()) {
                Ok(()) => {
                    self.queued += stereo.len() as u64 / 2;
                }
                Err(TrySendError::Full(_)) => {
                    // Drop excess frames so queued audio stays bounded.
                }
                Err(TrySendError::Disconnected(_)) => {
                    // The thread is gone. The silent clock takes over.
                    self.samples = None;
                    self.playing = Arc::new(OnceLock::from(None));
                }
            }
        }
        let played = match self.playing.get() {
            // Still opening. Nothing is heard yet.
            None => 0,
            Some(Some(playing)) if !playing.shared.has_failed() => {
                playing.shared.played_frames() * FRAMES_PER_SEC / u64::from(playing.rate)
            }
            Some(_) => self.silent.played(self.queued),
        };
        usize::try_from(self.queued.saturating_sub(played)).unwrap_or(usize::MAX)
    }
}

fn run(
    samples: &Receiver<Vec<f32>>,
    playing: &OnceLock<Option<Playing>>,
    volume: &Volume,
    device: Option<&DeviceChoice>,
) {
    let mut output = match MediaAudioOutput::open(device, BUFFER_MS) {
        Ok(output) => output,
        Err(e) => {
            tracing::info!("a game plays without sound: {e}");
            let _ = playing.set(None);
            return;
        }
    };
    let shared = output.shared();
    shared.set_volume(volume.get());
    shared.set_paused(false);
    let mut resampler = StereoResampler::new(AUDIO_RATE, output.sample_rate());
    let _ = playing.set(Some(Playing {
        shared: Arc::clone(&shared),
        rate: output.sample_rate(),
    }));
    let mut waiting: Vec<f32> = Vec::new();
    loop {
        match samples.recv_timeout(Duration::from_millis(if waiting.is_empty() {
            100
        } else {
            5
        })) {
            Ok(more) => resampler.process(&more, &mut waiting),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
        }
        shared.set_volume(volume.get());
        let sent = output.push(&waiting);
        waiting.drain(..sent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_takes_as_long_as_sound() {
        let mut clock = SilentClock::default();
        assert!(clock.played(48_000) < 24_000);
        std::thread::sleep(Duration::from_millis(30));
        let played = clock.played(48_000);
        assert!((1_000..24_000).contains(&played), "{played}");
        assert_eq!(clock.played(100), 100);
        // After a pause it goes on from there.
        assert!(clock.played(48_000) < 24_000);
    }
}
