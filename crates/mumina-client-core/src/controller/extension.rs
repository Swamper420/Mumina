//! Hooks for features that live outside this crate (the games): the running session, what
//! happens to it, and the app's cue player. Nothing in here knows what they are used for, and
//! nothing runs for them unless somebody asks.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use mumina_audio::{CueSound, CueSynth, SoundCue, SoundOrigin};
use tokio::sync::mpsc;

use super::cues::CueRouter;
use super::{ClientController, ControllerEvent};
use crate::session::ClientSession;
use crate::settings::ClientSettings;

/// What happens to the server session, in order.
#[derive(Clone)]
pub enum SessionSignal {
    /// A session has started; its other signals follow this one.
    Connected {
        session: Arc<ClientSession>,
        /// The client came back on its own after losing the server.
        reconnected: bool,
    },
    /// The session is over: we disconnected, or the server went away.
    Ended,
}

/// Everybody who asked for [`ClientController::session_signals`].
#[derive(Default)]
pub(super) struct SessionSignals(Mutex<Vec<mpsc::UnboundedSender<SessionSignal>>>);

impl SessionSignals {
    fn subscribe(&self) -> mpsc::UnboundedReceiver<SessionSignal> {
        let (tx, rx) = mpsc::unbounded_channel();
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(tx);
        rx
    }

    pub(super) fn send(&self, signal: &SessionSignal) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|tx| tx.send(signal.clone()).is_ok());
    }
}

static CUE_SYNTH: OnceLock<CueSynth> = OnceLock::new();

/// Render the cues without a bundled sound file (the chickens) with `synth`, in every
/// controller of this process. Only the first call counts; until then those cues are silent
/// unless the user or a sound pack has a sound for them.
pub fn install_cue_synth(synth: CueSynth) {
    let _ = CUE_SYNTH.set(synth);
}

/// The installed synth's sound of `cue`, or silence.
pub(super) fn installed_synth(cue: SoundCue) -> Vec<f32> {
    CUE_SYNTH.get().map_or_else(Vec::new, |synth| synth(cue))
}

/// The app's cue player. A cheap clone; nothing here blocks unless it says so.
#[derive(Clone)]
pub struct Cues(Arc<CueRouter>);

impl Cues {
    /// A player of its own, apart from any controller (`sound_dir`: the user's own files).
    #[must_use]
    pub fn standalone(settings: &ClientSettings, sound_dir: Option<PathBuf>) -> Self {
        Self(Arc::new(CueRouter::new(settings, sound_dir)))
    }

    /// `ClientSettings::sound_cues`.
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.0.enabled()
    }

    /// Loudness of `cue` (1 is normal), or `None` when it is off or all cues are.
    #[must_use]
    pub fn level(&self, cue: SoundCue) -> Option<f32> {
        self.0.level(cue)
    }

    /// Play `cue` the way the user set it.
    pub fn play(&self, cue: SoundCue) {
        self.0.play(cue);
    }

    /// [`Self::play`], but quieter or louder.
    pub fn play_scaled(&self, cue: SoundCue, gain: f32) {
        self.0.play_scaled(cue, gain);
    }

    /// Play finished 48 kHz PCM the way cues play. Only the output volume applies.
    pub fn play_pcm(&self, sound: CueSound) {
        self.0.play_sound(sound);
    }

    /// Whether `cue` is the bundled sound, a sound pack's or the user's own.
    #[must_use]
    pub fn origin(&self, cue: SoundCue) -> SoundOrigin {
        self.0.bank().origin(cue)
    }

    /// The audio of `cue`. The first use decodes it: not for the UI thread.
    #[must_use]
    pub fn sound(&self, cue: SoundCue) -> CueSound {
        self.0.bank().sound(cue, false)
    }
}

impl ClientController {
    /// Hear about every session from now on (see [`Self::active_session`] for one that already
    /// runs). Signals wait in memory until they are read, so keep reading or drop the receiver.
    pub fn session_signals(&self) -> mpsc::UnboundedReceiver<SessionSignal> {
        self.signals.subscribe()
    }

    /// The running session, if there is one ([`Self::active_session_and_pubkey`] explains a
    /// missing one). [`ClientSession::open_stream`] opens a stream on it.
    pub async fn active_session(&self) -> Option<Arc<ClientSession>> {
        self.state.read().await.session.clone()
    }

    /// Whether we are deafened: what others do makes no sound then.
    pub async fn is_deafened(&self) -> bool {
        self.state.read().await.voice.self_deafened
    }

    /// [`Self::is_deafened`] for plain OS threads. Panics inside an async context.
    #[must_use]
    pub fn is_deafened_blocking(&self) -> bool {
        self.state.blocking_read().voice.self_deafened
    }

    /// Where the client keeps its settings and other local files.
    pub async fn config_dir(&self) -> PathBuf {
        self.state.read().await.engine.config_dir().to_path_buf()
    }

    /// The app's cue player.
    #[must_use]
    pub fn cues(&self) -> Cues {
        Cues(Arc::clone(&self.cue_router))
    }

    /// Play a cue for what somebody else did: silent while deafened.
    pub async fn announce_cue(&self, cue: SoundCue) {
        self.state.read().await.announce(cue);
    }

    /// Send `ControllerEvent::StateChanged` again, for subscribers that show more than this
    /// crate's own state.
    pub async fn publish_state(&self) {
        let snap = self.snapshot().await;
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signals_reach_everybody_still_listening() {
        let signals = SessionSignals::default();
        signals.send(&SessionSignal::Ended);
        let mut kept = signals.subscribe();
        drop(signals.subscribe());
        signals.send(&SessionSignal::Ended);
        assert!(matches!(kept.try_recv(), Ok(SessionSignal::Ended)));
        assert!(kept.try_recv().is_err(), "nothing from before subscribing");
        assert_eq!(
            signals.0.lock().unwrap().len(),
            1,
            "the dropped one is gone"
        );
    }

    #[test]
    fn chicken_cues_are_silent_without_a_synth() {
        // Nothing in this crate installs one, as on Android.
        let cues = Cues::standalone(&ClientSettings::default(), None);
        assert!(cues.sound(SoundCue::ChickenHatch).pcm.is_empty());
        assert!(!cues.sound(SoundCue::Mute).pcm.is_empty());
    }
}
