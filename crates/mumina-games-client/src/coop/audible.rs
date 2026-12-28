//! When game sounds may be heard.
use std::sync::atomic::{AtomicBool, Ordering};

use mumina_client_core::Cues;

/// What the UI reports about its windows.
pub(crate) struct Audible {
    /// Whether the app window has focus; game sounds stay quiet without it.
    window_focused: AtomicBool,
    /// Whether the Chickens page is open; coop events are only heard there.
    page_open: AtomicBool,
}

impl Default for Audible {
    fn default() -> Self {
        Self {
            window_focused: AtomicBool::new(true),
            page_open: AtomicBool::new(false),
        }
    }
}

impl Audible {
    pub(super) fn set_window_focused(&self, focused: bool) {
        self.window_focused.store(focused, Ordering::Relaxed);
    }

    pub(super) fn set_page_open(&self, open: bool) {
        self.page_open.store(open, Ordering::Relaxed);
    }

    /// Whether chicken sounds should play: they follow `ClientSettings::sound_cues` and only
    /// play while the app window has focus.
    pub(super) fn sfx(&self, cues: &Cues) -> bool {
        cues.enabled() && self.window_focused.load(Ordering::Relaxed)
    }

    /// Whether coop events (battles, hatching, level-ups...) should be heard: like
    /// [`Self::sfx`], and only while the Chickens page is open.
    pub(super) fn coop_events(&self, cues: &Cues) -> bool {
        self.sfx(cues) && self.page_open.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_client_core::ClientSettings;

    #[test]
    fn chicken_sfx_only_play_while_the_window_has_focus() {
        let cues = Cues::standalone(&ClientSettings::default(), None);
        let audible = Audible::default();
        assert!(audible.sfx(&cues), "focused by default");
        audible.set_window_focused(false);
        assert!(!audible.sfx(&cues), "silent in the background");
        audible.set_window_focused(true);
        assert!(audible.sfx(&cues));
        let muted = ClientSettings {
            sound_cues: false,
            ..ClientSettings::default()
        };
        assert!(!audible.sfx(&Cues::standalone(&muted, None)));
    }

    #[test]
    fn coop_events_are_only_heard_on_the_open_chickens_page() {
        let cues = Cues::standalone(&ClientSettings::default(), None);
        let audible = Audible::default();
        assert!(!audible.coop_events(&cues), "silent by default");
        audible.set_page_open(true);
        assert!(audible.coop_events(&cues));
        audible.set_window_focused(false);
        assert!(!audible.coop_events(&cues), "silent in the background");
        audible.set_window_focused(true);
        audible.set_page_open(false);
        assert!(!audible.coop_events(&cues), "silent once the page closes");
        assert!(audible.sfx(&cues), "my own clicks still sound");
    }
}
