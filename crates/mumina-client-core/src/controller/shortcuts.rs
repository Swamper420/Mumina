//! One listener per distinct key. The voice ticker samples global edges, while
//! focused presses enter only for backends that couldn't register a shortcut.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{ClientController, ClientSnapshot, ControllerEvent, ControllerState, SoundCue};
use crate::hotkeys::{HotkeyBackend, HotkeyBackendStatus, create_hotkey_backend};
use crate::{ClientError, ClientSettings};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct Actions {
    mute: bool,
    deafen: bool,
    bots: bool,
}

impl Actions {
    fn for_key(settings: &ClientSettings, key: &str) -> Self {
        Self {
            mute: settings.mute_hotkey == key,
            deafen: settings.deafen_hotkey == key,
            bots: settings.mute_bots_hotkey == key,
        }
    }

    fn toggle(&mut self, other: Self) {
        self.mute ^= other.mute;
        self.deafen ^= other.deafen;
        self.bots ^= other.bots;
    }
}

struct Binding {
    key: String,
    actions: Actions,
    backend: Box<dyn HotkeyBackend>,
    down: AtomicBool,
}

#[derive(Default)]
pub(super) struct Shortcuts(Vec<Binding>);

impl Shortcuts {
    pub fn new(s: &ClientSettings) -> Self {
        let mut keys = Self::default();
        for key in [&s.mute_hotkey, &s.deafen_hotkey, &s.mute_bots_hotkey] {
            if key.is_empty() || keys.0.iter().any(|b| b.key == *key) {
                continue;
            }
            let flag = Arc::new(AtomicBool::new(false));
            #[cfg(target_os = "linux")]
            let backend = if s.linux_hotkey_mode == crate::LinuxHotkeyMode::WaylandPortal {
                crate::hotkeys::voice_shortcut(key, flag)
            } else {
                create_hotkey_backend(s.linux_hotkey_mode, key, flag)
            };
            #[cfg(not(target_os = "linux"))]
            let backend = create_hotkey_backend(s.linux_hotkey_mode, key, flag);
            keys.0.push(Binding {
                key: key.clone(),
                actions: Actions::for_key(s, key),
                backend,
                // A captured key can still be down during a rebind.
                down: AtomicBool::new(true),
            });
        }
        keys
    }

    pub fn status(&self) -> Vec<String> {
        self.0
            .iter()
            .map(|b| match b.backend.status() {
                HotkeyBackendStatus::Active { backend } => format!("{} · {backend}", b.key),
                _ => format!("{} · window only", b.key),
            })
            .collect()
    }

    pub fn poll(&self, blocked: bool, typing: bool) -> Actions {
        let mut actions = Actions::default();
        for b in &self.0 {
            let pressed = b.backend.is_pressed();
            let was_down = b.down.swap(pressed, Ordering::Relaxed);
            if pressed && !was_down && !blocked && !(typing && printable(&b.key)) {
                actions.toggle(b.actions);
            }
        }
        actions
    }
}

fn printable(key: &str) -> bool {
    key.starts_with("Key") || key.starts_with("Digit") || matches!(key, "Space" | "Backquote")
}

impl ControllerState {
    pub(super) fn sender_muted(&self, id: u16, individual: bool) -> bool {
        individual || (self.voice.bots_muted && self.social.bot_sessions.contains(&id))
    }

    pub(super) fn apply_shortcut(&mut self, actions: Actions) {
        if actions.mute || actions.deafen {
            let deafen = self.voice.self_deafened ^ actions.deafen;
            let mute = deafen || (self.voice.self_muted ^ actions.mute);
            self.set_local_voice(mute, deafen);
            self.voice.mute_untold = true;
        }
        if actions.bots {
            self.voice.bots_muted = !self.voice.bots_muted;
            if let Some(audio) = &self.voice.audio {
                for &id in &self.social.bot_sessions {
                    let individual = self.social.peer_overrides.get(&id).is_some_and(|p| p.muted);
                    audio.set_sender_muted(id, self.sender_muted(id, individual));
                }
            }
            if !actions.mute && !actions.deafen {
                self.play_cue(if self.voice.bots_muted {
                    SoundCue::Mute
                } else {
                    SoundCue::Unmute
                });
            }
        }
    }

    pub(super) fn set_local_voice(&mut self, muted: bool, deafened: bool) {
        let voice = &mut self.voice;
        let cue = if deafened != voice.self_deafened {
            Some(if deafened {
                SoundCue::Deafen
            } else {
                SoundCue::Undeafen
            })
        } else if muted != voice.self_muted {
            Some(if muted {
                SoundCue::Mute
            } else {
                SoundCue::Unmute
            })
        } else {
            None
        };
        voice.self_muted = muted;
        voice.self_deafened = deafened;
        self.screen.video_hub.audio.set_deafened(deafened);
        if let Some(audio) = &voice.audio {
            audio.set_muted(muted);
            audio.set_deafened(deafened);
        }
        if let Some(cue) = cue {
            self.play_cue(cue);
        }
    }
}

impl ClientController {
    /// Suppress global shortcuts during key capture and printable keys while typing.
    pub fn shortcut_context(&self, blocked: bool, typing: bool) {
        self.shortcuts_blocked.store(blocked, Ordering::Release);
        self.shortcuts_typing.store(typing, Ordering::Release);
    }

    /// The caller filters OS key repeats and text input before submitting an edge.
    pub async fn press_voice_shortcut(&self, key: &str) {
        let mut state = self.state.write().await;
        if state.session.is_none()
            || self.shortcuts_blocked.load(Ordering::Acquire)
            || (self.shortcuts_typing.load(Ordering::Acquire) && printable(key))
        {
            return;
        }
        let Some(binding) = state.voice.shortcuts.0.iter().find(|b| b.key == key) else {
            return;
        };
        if matches!(binding.backend.status(), HotkeyBackendStatus::Active { .. }) {
            return;
        }
        let actions = binding.actions;
        state.apply_shortcut(actions);
        let snap = state.build_snapshot().await;
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
    }

    /// Toggle a local playback filter. Individual peer preferences remain untouched.
    pub async fn toggle_mute_bots(&self) -> Result<ClientSnapshot, ClientError> {
        let mut state = self.state.write().await;
        if state.session.is_none() {
            return Err(ClientError::NotConnected);
        }
        state.apply_shortcut(Actions {
            bots: true,
            ..Actions::default()
        });
        let snap = state.build_snapshot().await;
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap.clone())));
        Ok(snap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkeys::{HotkeyBackendStatus, ManualHotkeyBackend};

    #[test]
    fn one_press_per_edge_and_no_deferred_toggles_after_capture_or_typing() {
        let pressed = Arc::new(AtomicBool::new(false));
        let actions = Actions {
            mute: true,
            bots: true,
            deafen: false,
        };
        let keys = Shortcuts(vec![Binding {
            key: "KeyM".into(),
            backend: Box::new(ManualHotkeyBackend::new(
                "KeyM",
                pressed.clone(),
                HotkeyBackendStatus::Active {
                    backend: "test".into(),
                },
            )),
            actions,
            down: AtomicBool::new(false),
        }]);
        for (blocked, typing) in [(true, false), (false, true), (false, false)] {
            pressed.store(true, Ordering::Relaxed);
            let expected = if blocked || typing {
                Actions::default()
            } else {
                actions
            };
            assert_eq!(keys.poll(blocked, typing), expected);
            assert_eq!(keys.poll(false, false), Actions::default());
            pressed.store(false, Ordering::Relaxed);
            assert_eq!(keys.poll(false, false), Actions::default());
        }
    }

    #[tokio::test]
    async fn bot_mute_is_independent_of_individual_mutes_and_survives_new_bots() {
        let dir = std::env::temp_dir().join(format!("mumina-shortcuts-{}", std::process::id()));
        let ctrl = ClientController::open_in_dir(&dir).unwrap();
        ctrl.edit_settings(|s| {
            s.sound_cues = false;
            s.linux_hotkey_mode = crate::LinuxHotkeyMode::X11;
            s.mute_hotkey = "f8".into();
            s.deafen_hotkey = "F8".into();
            s.mute_bots_hotkey = "mouse4".into();
        })
        .await
        .unwrap();
        let mut state = ctrl.state.write().await;
        assert_eq!(state.voice.shortcuts.0.len(), 2);
        let both = Actions::for_key(state.engine.settings(), "F8");
        let bots = Actions::for_key(state.engine.settings(), "Mouse4");
        state.social.bot_sessions.insert(2);
        state.apply_shortcut(bots);
        assert!(state.sender_muted(2, false));
        assert!(!state.sender_muted(1, false));
        assert!(!state.voice.self_muted && !state.voice.self_deafened);
        state.social.bot_sessions.insert(3);
        assert!(state.sender_muted(3, false));
        state.apply_shortcut(both);
        assert!(state.voice.self_muted && state.voice.self_deafened);
        state.apply_shortcut(both);
        assert!(!state.voice.self_muted && !state.voice.self_deafened);
        assert!(state.voice.bots_muted);
        state.apply_shortcut(bots);
        assert!(!state.sender_muted(2, false));
        assert!(state.sender_muted(3, true));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
