//! Non-blocking sound cue router shared between `ClientController` and the desktop UI thread.
//!
//! Finds the sound of a cue (the user's own, a sound pack's or a bundled one) and routes it into
//! the active `AudioEngine` playback stream when voice or loopback is running, and otherwise
//! into a persistent, idle-auto-closing `CuePlayer`, so button clicks and lobby cues play
//! instantaneously with zero Tokio/UI blocking.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::thread;

use mumina_audio::{AudioCueHandle, CuePlayer, CueSound, PackClip, SoundBank, SoundCue};

use crate::settings::ClientSettings;

pub(crate) struct CueRouter {
    enabled: AtomicBool,
    /// Whether the app window has focus (set by the UI); game sound effects stay quiet without it.
    window_focused: AtomicBool,
    /// Whether the Chickens page is open (set by the UI); coop events are only heard there.
    coop_page_open: AtomicBool,
    classic: AtomicBool,
    /// Loudness of each cue in percent, 0 when the user switched it off.
    levels: [AtomicU16; SoundCue::COUNT],
    output_volume_pct: AtomicU16,
    output_device_id: RwLock<Option<String>>,
    active_audio: Mutex<Option<AudioCueHandle>>,
    player: CuePlayer,
    bank: SoundBank,
    /// The active sound pack, with the cues the user put back to the bundled sound.
    pack: Mutex<ActivePack>,
    /// See `AudioEngineConfig::capture_holds`.
    pub(crate) capture_holds: Arc<AtomicU32>,
}

#[derive(Default)]
struct ActivePack {
    clips: Vec<PackClip>,
    bundled: Vec<SoundCue>,
}

impl CueRouter {
    /// `sound_dir` holds the user's own sound files.
    pub(crate) fn new(settings: &ClientSettings, sound_dir: Option<PathBuf>) -> Self {
        let router = Self {
            enabled: AtomicBool::new(true),
            window_focused: AtomicBool::new(true),
            coop_page_open: AtomicBool::new(false),
            classic: AtomicBool::new(false),
            levels: [const { AtomicU16::new(100) }; SoundCue::COUNT],
            output_volume_pct: AtomicU16::new(100),
            output_device_id: RwLock::new(None),
            active_audio: Mutex::new(None),
            player: CuePlayer::new(),
            bank: SoundBank::new(sound_dir),
            pack: Mutex::default(),
            capture_holds: Arc::default(),
        };
        router.sync_settings(settings);
        router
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
        let mut bundled = Vec::new();
        for cue in SoundCue::ALL {
            let pref = settings.sound_pref(cue);
            let level = if pref.enabled { pref.volume_pct } else { 0 };
            self.levels[cue as usize].store(level, Ordering::Relaxed);
            if pref.bundled {
                bundled.push(cue);
            }
        }
        let mut pack = self.pack.lock().unwrap_or_else(PoisonError::into_inner);
        if pack.bundled != bundled {
            pack.bundled = bundled;
            self.apply_pack(&pack);
        }
    }

    /// Play the sounds of this pack from now on (none: no pack).
    pub(crate) fn set_pack(&self, clips: Vec<PackClip>) {
        let mut pack = self.pack.lock().unwrap_or_else(PoisonError::into_inner);
        if pack.clips != clips {
            pack.clips = clips;
            self.apply_pack(&pack);
        }
    }

    fn apply_pack(&self, pack: &ActivePack) {
        let clips = pack.clips.iter();
        self.bank.set_pack(
            clips
                .filter(|c| !pack.bundled.contains(&c.cue))
                .cloned()
                .collect(),
        );
    }

    /// Whether the active pack has a sound for `cue`, used or not.
    pub(crate) fn pack_has(&self, cue: SoundCue) -> bool {
        let pack = self.pack.lock().unwrap_or_else(PoisonError::into_inner);
        pack.clips.iter().any(|c| c.cue == cue)
    }

    pub(crate) fn bank(&self) -> &SoundBank {
        &self.bank
    }

    pub(crate) fn set_audio_handle(&self, handle: Option<AudioCueHandle>) {
        if let Ok(mut guard) = self.active_audio.lock() {
            *guard = handle;
        }
    }

    /// Loudness of `cue` (1 is normal), or `None` when it is off or all cues are.
    pub(crate) fn level(&self, cue: SoundCue) -> Option<f32> {
        let pct = self.levels[cue as usize].load(Ordering::Relaxed);
        (self.enabled.load(Ordering::Relaxed) && pct > 0).then(|| f32::from(pct) / 100.0)
    }

    /// The sound of `cue` at `gain`. May decode it.
    fn sound(&self, cue: SoundCue, gain: f32) -> CueSound {
        let mut sound = self.bank.sound(cue, self.classic.load(Ordering::Relaxed));
        sound.gain *= gain;
        sound
    }

    /// Play `cue` immediately without blocking. Respects `ClientSettings::sound_cues` and the
    /// cue's own switch and volume.
    pub(crate) fn play(self: &Arc<Self>, cue: SoundCue) {
        self.play_scaled(cue, 1.0);
    }

    /// [`Self::play`], but quieter or louder.
    pub(crate) fn play_scaled(self: &Arc<Self>, cue: SoundCue, gain: f32) {
        if let Some(level) = self.level(cue)
            && gain > 0.0
        {
            self.play_at(cue, level * gain);
        }
    }

    /// Let the user hear `cue`, even when it is switched off.
    pub(crate) fn preview(self: &Arc<Self>, cue: SoundCue) {
        let pct = self.levels[cue as usize].load(Ordering::Relaxed);
        let level = if pct == 0 {
            1.0
        } else {
            f32::from(pct) / 100.0
        };
        self.play_at(cue, level);
    }

    fn play_at(self: &Arc<Self>, cue: SoundCue, gain: f32) {
        if self.bank.is_loaded(cue) {
            self.play_sound(self.sound(cue, gain));
            return;
        }
        // The first use of a sound reads and decodes it: not on the UI or a Tokio thread.
        let router = Arc::clone(self);
        let spawned = thread::Builder::new()
            .name("mumina-cue-load".to_string())
            .spawn(move || router.play_sound(router.sound(cue, gain)));
        if let Err(e) = spawned {
            tracing::warn!("could not load a sound: {e}");
        }
    }

    /// Play finished 48 kHz PCM the way cues play, without blocking. No setting but the output
    /// volume applies here.
    pub(crate) fn play_sound(&self, sound: CueSound) {
        if let Ok(mut guard) = self.active_audio.lock()
            && let Some(handle) = guard.as_ref()
        {
            if handle.play_cue(sound.clone()) {
                return;
            }
            // Active engine stopped; drop stale handle and fall through to standalone player.
            *guard = None;
        }
        let device_id = self.output_device_id.read().ok().and_then(|g| g.clone());
        let volume_pct = self.output_volume_pct.load(Ordering::Relaxed);
        self.player.play(device_id, volume_pct, sound);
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

    /// Whether coop events (battles, hatching, level-ups...) should be heard: like
    /// [`Self::sfx_enabled`], and only while the Chickens page is open.
    pub(crate) fn coop_events_enabled(&self) -> bool {
        self.sfx_enabled() && self.coop_page_open.load(Ordering::Relaxed)
    }

    /// The UI reports whether the Chickens page is open.
    pub(crate) fn set_coop_page_open(&self, open: bool) {
        self.coop_page_open.store(open, Ordering::Relaxed);
    }

    /// Play `cue` synchronously on a temporary output stream until finished (e.g. app shutdown).
    /// Respects the same settings as [`Self::play`].
    pub(crate) fn play_blocking(&self, cue: SoundCue) {
        let Some(level) = self.level(cue) else { return };
        let device_id = self.output_device_id.read().ok().and_then(|g| g.clone());
        let volume_pct = self.output_volume_pct.load(Ordering::Relaxed);
        mumina_audio::play_cue_oneshot(device_id.as_deref(), volume_pct, self.sound(cue, level));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SoundPref;
    use mumina_audio::{SoundClip, SoundOrigin};

    #[test]
    fn chicken_sfx_only_play_while_the_window_has_focus() {
        let router = CueRouter::new(&ClientSettings::default(), None);
        assert!(router.sfx_enabled(), "focused by default");
        router.set_window_focused(false);
        assert!(!router.sfx_enabled(), "silent in the background");
        router.set_window_focused(true);
        assert!(router.sfx_enabled());
    }

    #[test]
    fn coop_events_are_only_heard_on_the_open_chickens_page() {
        let router = CueRouter::new(&ClientSettings::default(), None);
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
        let router = Arc::new(CueRouter::new(&settings, None));
        assert!(!router.sfx_enabled());
        // Should be a clean no-op without spawning a thread when disabled.
        router.play(SoundCue::UiClick);

        settings.sound_cues = true;
        settings.classic_sounds = true;
        settings.output_volume_pct = 85;
        router.sync_settings(&settings);
        assert!(router.sfx_enabled());
        assert!(router.classic.load(Ordering::Relaxed));
        assert_eq!(router.output_volume_pct.load(Ordering::Relaxed), 85);
    }

    #[test]
    fn every_cue_has_its_own_switch_and_volume() {
        let mut settings = ClientSettings::default();
        settings.set_sound_pref(
            SoundCue::PeerJoined,
            SoundPref {
                volume_pct: 50,
                ..SoundPref::of(SoundCue::PeerJoined)
            },
        );
        settings.set_sound_pref(
            SoundCue::PeerLeft,
            SoundPref {
                enabled: false,
                ..SoundPref::of(SoundCue::PeerLeft)
            },
        );
        let router = CueRouter::new(&settings, None);
        assert_eq!(router.level(SoundCue::PeerJoined), Some(0.5));
        assert_eq!(router.level(SoundCue::PeerLeft), None);
        assert_eq!(router.level(SoundCue::Connect), Some(1.0));
        assert_eq!(
            router.level(SoundCue::MessageReceived),
            None,
            "every message sounding is too much by default"
        );
        settings.sound_cues = false;
        router.sync_settings(&settings);
        assert_eq!(router.level(SoundCue::PeerJoined), None);
    }

    #[test]
    fn a_cue_can_go_back_to_the_bundled_sound_under_a_pack() {
        let tone: Vec<f32> = (0..9_600).map(|i| (i as f32 * 0.05).sin()).collect();
        let ogg_opus: Arc<[u8]> = SoundClip::from_mono(&tone)
            .unwrap()
            .encode()
            .unwrap()
            .into();
        let clips = [SoundCue::Mute, SoundCue::Unmute].map(|cue| PackClip {
            cue,
            take: None,
            ogg_opus: Arc::clone(&ogg_opus),
        });
        let mut settings = ClientSettings::default();
        let router = CueRouter::new(&settings, None);
        router.set_pack(clips.to_vec());
        assert_eq!(router.bank().origin(SoundCue::Mute), SoundOrigin::Pack);
        settings.set_sound_pref(
            SoundCue::Mute,
            SoundPref {
                bundled: true,
                ..SoundPref::of(SoundCue::Mute)
            },
        );
        router.sync_settings(&settings);
        assert_eq!(router.bank().origin(SoundCue::Mute), SoundOrigin::Bundled);
        assert_eq!(router.bank().origin(SoundCue::Unmute), SoundOrigin::Pack);
        assert!(router.pack_has(SoundCue::Mute));
    }
}
