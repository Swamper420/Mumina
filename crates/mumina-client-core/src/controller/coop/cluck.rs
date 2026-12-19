//! Recording and playing clucks. Device start-up and Opus decoding run on short-lived OS
//! threads so the UI thread that calls these never waits on the audio stack.
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use mumina_audio::{ClipRecorder, decode_clip, encode_clip};
use mumina_protocol::coop::{cluck_packets, encode_cluck};

use crate::ClientError;
use crate::controller::ClientController;

/// The longest cluck; recording stops there on its own.
pub const CLUCK_MAX: Duration = Duration::from_secs(2);
const SILENCE_DB: f32 = -100.0;

enum Mic {
    Starting,
    Recording(ClipRecorder),
    Failed(String),
}

/// A cluck being recorded from the configured input device. Dropping it cancels.
pub struct CluckRecording {
    mic: Arc<Mutex<Mic>>,
    starter: Option<JoinHandle<()>>,
}

impl ClientController {
    /// Start recording a cluck (at most [`CLUCK_MAX`]) from the configured input device.
    ///
    /// Returns at once; the microphone opens in the background, and a device failure shows up
    /// in [`CluckRecording::error`] and [`CluckRecording::finish`].
    pub fn record_cluck(&self) -> Result<CluckRecording, ClientError> {
        let mic = Arc::new(Mutex::new(Mic::Starting));
        let slot = Arc::clone(&mic);
        let state = Arc::clone(&self.state);
        let starter = thread::Builder::new()
            .name("mumina-cluck-mic".to_string())
            .spawn(move || {
                let device = state
                    .blocking_read()
                    .engine
                    .settings()
                    .input_device_id
                    .clone();
                let next = match ClipRecorder::start(device.as_deref(), CLUCK_MAX) {
                    Ok(recorder) => Mic::Recording(recorder),
                    Err(e) => Mic::Failed(format!("Couldn't open the microphone: {e}")),
                };
                // If the recording was dropped meanwhile, this was the last reference and the
                // recorder stops right here.
                *lock(&slot) = next;
            })?;
        Ok(CluckRecording {
            mic,
            starter: Some(starter),
        })
    }

    /// Decode and play a cluck (`encode_cluck` bytes) on the configured output, through the
    /// voice engine when it runs. Silent while deafened. Never blocks: decoding runs on its own
    /// thread (100 Opus packets can take several milliseconds).
    pub fn play_cluck(&self, data: &[u8]) {
        if cluck_packets(data).is_none_or(|p| p.is_empty()) {
            return;
        }
        let data = data.to_vec();
        let state = Arc::clone(&self.state);
        let router = Arc::clone(&self.cue_router);
        let spawned = thread::Builder::new()
            .name("mumina-cluck-play".to_string())
            .spawn(move || {
                let Some(packets) = cluck_packets(&data) else {
                    return;
                };
                let pcm = match decode_clip(&packets) {
                    Ok(pcm) if !pcm.is_empty() => pcm,
                    Ok(_) => return,
                    Err(e) => {
                        tracing::debug!("undecodable cluck: {e}");
                        return;
                    }
                };
                if !state.blocking_read().self_deafened {
                    router.play_pcm(pcm.into());
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("could not start cluck playback: {e}");
        }
    }
}

impl CluckRecording {
    /// Live input level in dBFS (−100 before the microphone is open).
    #[must_use]
    pub fn level_db(&self) -> f32 {
        match &*lock(&self.mic) {
            Mic::Recording(recorder) => recorder.level_db(),
            _ => SILENCE_DB,
        }
    }

    /// Audio recorded so far; stops growing at [`CLUCK_MAX`].
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        match &*lock(&self.mic) {
            Mic::Recording(recorder) => recorder.elapsed(),
            _ => Duration::ZERO,
        }
    }

    /// Why the microphone could not be opened, if it failed.
    #[must_use]
    pub fn error(&self) -> Option<String> {
        match &*lock(&self.mic) {
            Mic::Failed(e) => Some(e.clone()),
            _ => None,
        }
    }

    /// Stop and encode the cluck (`encode_cluck` bytes for `CoopRequest::SetCluck`).
    ///
    /// Silence is trimmed; an all-silent take is an error. Takes up to a few tens of
    /// milliseconds (Opus encoding), so call it off the UI thread.
    pub fn finish(mut self) -> Result<Vec<u8>, ClientError> {
        if let Some(starter) = self.starter.take() {
            let _ = starter.join();
        }
        let mic = std::mem::replace(&mut *lock(&self.mic), Mic::Starting);
        let recorder = match mic {
            Mic::Recording(recorder) => recorder,
            Mic::Failed(e) => return Err(ClientError::Coop(e)),
            Mic::Starting => return Err(ClientError::Coop("The microphone never opened.".into())),
        };
        let packets = encode_clip(&recorder.finish())?;
        if packets.is_empty() {
            return Err(ClientError::Coop(
                "Nothing was heard. Try clucking a little louder!".into(),
            ));
        }
        Ok(encode_cluck(&packets))
    }
}

impl Drop for CluckRecording {
    /// Stopping a recorder joins its thread; do that off the (UI) thread dropping this.
    fn drop(&mut self) {
        if let Mic::Recording(recorder) = std::mem::replace(&mut *lock(&self.mic), Mic::Starting) {
            let _ = thread::Builder::new()
                .name("mumina-cluck-stop".to_string())
                .spawn(move || drop(recorder));
        }
    }
}

fn lock(mic: &Mutex<Mic>) -> MutexGuard<'_, Mic> {
    mic.lock().unwrap_or_else(PoisonError::into_inner)
}
