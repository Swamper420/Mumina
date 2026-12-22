//! Non-blocking sound cue router shared between `ClientController` and the desktop UI thread.
//!
//! Routes cues into the active `AudioEngine` playback stream when voice or loopback is running,
//! and otherwise into a persistent, idle-auto-closing `CuePlayer` so button clicks and lobby
//! cues play instantaneously with zero Tokio/UI blocking.

use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use mumina_audio::cues::CueRequest;
use mumina_audio::{AudioCueHandle, CuePlayer, SoundCue};

use crate::settings::ClientSettings;

pub(crate) struct CueRouter {
    enabled: AtomicBool,
    /// Whether the app window has focus (set by the UI); game sound effects stay quiet without it.
    window_focused: AtomicBool,
    /// Whether the Chickens page is open (set by the UI); coop events are only heard there.
    coop_page_open: AtomicBool,
    classic: AtomicBool,
    output_volume_pct: AtomicU16,
    output_device_id: RwLock<Option<String>>,
    active_audio: Mutex<Option<AudioCueHandle>>,
    player: CuePlayer,
}

impl CueRouter {
    pub(crate) fn new(settings: &ClientSettings) -> Self {
        Self {
            enabled: AtomicBool::new(settings.sound_cues),
            window_focused: AtomicBool::new(true),
            coop_page_open: AtomicBool::new(false),
            classic: AtomicBool::new(settings.classic_sounds),
            output_volume_pct: AtomicU16::new(settings.output_volume_pct),
            output_device_id: RwLock::new(settings.output_device_id.clone()),
            active_audio: Mutex::new(None),
            player: CuePlayer::new(),
        }
    }

    pub(crate) fn sync_settings(&self, settings: &ClientSettings) {
        self.classic
            .store(settings.classic_sounds, Ordering::Relaxed);
        self.enabled.store(settings.sound_cues, Ordering::Relaxed);
        self.output_volume_pct
            .store(settings.output_volume_pct, Ordering::Relaxed);
        if let Ok(mut guard) = self.output_device_id.write() {
            *guard = settings.output_device_id.clone();
        }
    }

    pub(crate) fn set_audio_handle(&self, handle: Option<AudioCueHandle>) {
        if let Ok(mut guard) = self.active_audio.lock() {
            *guard = handle;
        }
    }

    fn request(&self, cue: SoundCue) -> Option<CueRequest> {
        self.enabled.load(Ordering::Relaxed).then(|| CueRequest {
            cue,
            classic: self.classic.load(Ordering::Relaxed),
        })
    }

    /// Play `cue` immediately without blocking. Respects `ClientSettings::sound_cues`.
    pub(crate) fn play(&self, cue: SoundCue) {
        let Some(cue) = self.request(cue) else { return };
        if let Ok(mut guard) = self.active_audio.lock()
            && let Some(handle) = guard.as_ref()
        {
            if handle.play_cue(cue) {
                return;
            }
            // Active engine stopped; drop stale handle and fall through to standalone player.
            *guard = None;
        }
        let device_id = self.output_device_id.read().ok().and_then(|g| g.clone());
        let volume_pct = self.output_volume_pct.load(Ordering::Relaxed);
        self.player.play(device_id, volume_pct, cue);
    }

    /// Play decoded 48 kHz mono PCM (a chicken's cluck) the way cues play, without blocking.
    /// User content, so `ClientSettings::sound_cues` does not apply; callers check deafen.
    pub(crate) fn play_pcm(&self, pcm: Arc<[f32]>) {
        if let Ok(mut guard) = self.active_audio.lock()
            && let Some(handle) = guard.as_ref()
        {
            if handle.play_pcm(Arc::clone(&pcm)) {
                return;
            }
            *guard = None;
        }
        let device_id = self.output_device_id.read().ok().and_then(|g| g.clone());
        let volume_pct = self.output_volume_pct.load(Ordering::Relaxed);
        self.player.play_pcm(device_id, volume_pct, pcm);
    }

    /// Whether game sound effects (chicken sounds) should play: they follow
    /// `ClientSettings::sound_cues` and only play while the app window has focus.
    pub(crate) fn sfx_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed) && self.window_focused.load(Ordering::Relaxed)
    }

    /// The UI reports whether the app window has focus.
    pub(crate) fn set_window_focused(&self, focused: bool) {
        self.window_focused.store(focused, Ordering::Relaxed);
    }

    /// Whether coop events (battles, hatching, challenges...) should be heard: like
    /// [`Self::sfx_enabled`], and only while the Chickens page is open.
    pub(crate) fn coop_events_enabled(&self) -> bool {
        self.sfx_enabled() && self.coop_page_open.load(Ordering::Relaxed)
    }

    /// The UI reports whether the Chickens page is open.
    pub(crate) fn set_coop_page_open(&self, open: bool) {
        self.coop_page_open.store(open, Ordering::Relaxed);
    }

    /// Play synthesised game sound effects (48 kHz mono PCM) without blocking.
    /// Unlike [`Self::play_pcm`], this respects `ClientSettings::sound_cues` and window focus;
    /// callers check
    /// deafen.
    pub(crate) fn play_sfx_pcm(&self, pcm: Arc<[f32]>) {
        if self.sfx_enabled() {
            self.play_pcm(pcm);
        }
    }

    /// Play `cue` synchronously on a temporary output stream until finished (e.g. app shutdown).
    /// Respects `ClientSettings::sound_cues`.
    pub(crate) fn play_blocking(&self, cue: SoundCue) {
        let Some(cue) = self.request(cue) else { return };
        let device_id = self.output_device_id.read().ok().and_then(|g| g.clone());
        let volume_pct = self.output_volume_pct.load(Ordering::Relaxed);
        mumina_audio::play_cue_oneshot(device_id.as_deref(), volume_pct, cue);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chicken_sfx_only_play_while_the_window_has_focus() {
        let router = CueRouter::new(&ClientSettings::default());
        assert!(router.sfx_enabled(), "focused by default");
        router.set_window_focused(false);
        assert!(!router.sfx_enabled(), "silent in the background");
        router.set_window_focused(true);
        assert!(router.sfx_enabled());
    }

    #[test]
    fn coop_events_are_only_heard_on_the_open_chickens_page() {
        let router = CueRouter::new(&ClientSettings::default());
        assert!(!router.coop_events_enabled(), "silent by default");
        router.set_coop_page_open(true);
        assert!(router.coop_events_enabled());
        router.set_window_focused(false);
        assert!(!router.coop_events_enabled(), "silent in the background");
        router.set_window_focused(true);
        router.set_coop_page_open(false);
        assert!(!router.coop_events_enabled(), "silent once the page closes");
        assert!(router.sfx_enabled(), "my own clicks still sound");
    }

    #[test]
    fn router_syncs_sound_cues_flag_and_ignores_when_disabled() {
        let mut settings = ClientSettings {
            sound_cues: false,
            ..ClientSettings::default()
        };
        let router = CueRouter::new(&settings);
        assert!(!router.sfx_enabled());
        // Should be a clean no-op without spawning a thread when disabled.
        router.play(SoundCue::UiClick);

        settings.sound_cues = true;
        settings.classic_sounds = true;
        settings.output_volume_pct = 85;
        router.sync_settings(&settings);
        assert!(router.sfx_enabled());
        assert!(router.request(SoundCue::AppClose).unwrap().classic);
        assert_eq!(router.output_volume_pct.load(Ordering::Relaxed), 85);
    }
}
