//! A short take from the configured microphone, for clucks and custom sounds.
//!
//! The device opens on its own OS thread so the UI thread never waits on the audio stack. While
//! a take runs, the voice engine sends nothing: what is recorded here isn't meant for the call.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use mumina_audio::ClipRecorder;

use super::ClientController;
use crate::ClientError;

const SILENCE_DB: f32 = -100.0;

enum Mic {
    Starting,
    Recording(ClipRecorder),
    Failed(String),
}

/// Keeps the voice engine from sending, until dropped.
struct Hold(Arc<AtomicU32>);

impl Hold {
    fn new(holds: &Arc<AtomicU32>) -> Self {
        holds.fetch_add(1, Ordering::AcqRel);
        Self(Arc::clone(holds))
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// A take being recorded. Dropping it cancels.
pub(super) struct MicTake {
    mic: Arc<Mutex<Mic>>,
    starter: Option<JoinHandle<()>>,
    _hold: Hold,
}

impl ClientController {
    /// Record at most `max` from the configured input device.
    ///
    /// Returns at once; a device that doesn't open shows up in [`MicTake::error`] and
    /// [`MicTake::finish`].
    pub(super) fn record_mic(&self, max: Duration) -> Result<MicTake, ClientError> {
        let hold = Hold::new(&self.cue_router.capture_holds);
        let mic = Arc::new(Mutex::new(Mic::Starting));
        let slot = Arc::clone(&mic);
        let state = Arc::clone(&self.state);
        let starter = thread::Builder::new()
            .name("mumina-mic-take".to_string())
            .spawn(move || {
                let device = state
                    .blocking_read()
                    .engine
                    .settings()
                    .input_device_id
                    .clone();
                let next = match ClipRecorder::start(device.as_deref(), max) {
                    Ok(recorder) => Mic::Recording(recorder),
                    Err(e) => Mic::Failed(format!("Couldn't open the microphone: {e}")),
                };
                // If the take was dropped meanwhile, this was the last reference and the
                // recorder stops right here.
                *lock(&slot) = next;
            })?;
        Ok(MicTake {
            mic,
            starter: Some(starter),
            _hold: hold,
        })
    }
}

impl MicTake {
    /// Live input level in dBFS (−100 before the microphone is open).
    pub(super) fn level_db(&self) -> f32 {
        match &*lock(&self.mic) {
            Mic::Recording(recorder) => recorder.level_db(),
            _ => SILENCE_DB,
        }
    }

    /// Audio recorded so far; stops growing at the longest take.
    pub(super) fn elapsed(&self) -> Duration {
        match &*lock(&self.mic) {
            Mic::Recording(recorder) => recorder.elapsed(),
            _ => Duration::ZERO,
        }
    }

    /// Why the microphone could not be opened, if it failed.
    pub(super) fn error(&self) -> Option<String> {
        match &*lock(&self.mic) {
            Mic::Failed(e) => Some(e.clone()),
            _ => None,
        }
    }

    /// Stop, and return the 48 kHz mono audio. Joins audio threads; not for the UI thread.
    pub(super) fn finish(mut self) -> Result<Vec<f32>, String> {
        if let Some(starter) = self.starter.take() {
            let _ = starter.join();
        }
        let mic = std::mem::replace(&mut *lock(&self.mic), Mic::Starting);
        match mic {
            Mic::Recording(recorder) => Ok(recorder.finish()),
            Mic::Failed(e) => Err(e),
            Mic::Starting => Err("The microphone never opened.".into()),
        }
    }
}

impl Drop for MicTake {
    /// Stopping a recorder joins its thread; do that off the (UI) thread dropping this.
    fn drop(&mut self) {
        if let Mic::Recording(recorder) = std::mem::replace(&mut *lock(&self.mic), Mic::Starting) {
            let _ = thread::Builder::new()
                .name("mumina-mic-stop".to_string())
                .spawn(move || drop(recorder));
        }
    }
}

fn lock(mic: &Mutex<Mic>) -> MutexGuard<'_, Mic> {
    mic.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call_hears_nothing_until_every_take_is_over() {
        let holds = Arc::new(AtomicU32::new(0));
        let first = Hold::new(&holds);
        let second = Hold::new(&holds);
        drop(first);
        assert_eq!(holds.load(Ordering::Acquire), 1);
        drop(second);
        assert_eq!(holds.load(Ordering::Acquire), 0);
    }
}
