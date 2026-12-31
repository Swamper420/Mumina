//! Focused-key fallback and key capture for voice controls.
use mumina_client_core::{VoiceActivationMode, normalize_keybind};
use slint::ComponentHandle;
use std::rc::Rc;

use crate::app::{MainPresenter, UiContext};
use crate::{ChannelDialogState, ConnectState, EditHistoryState, SettingsState, ShareDialogState};

#[derive(Default)]
pub struct KeyState {
    ptt_down: bool,
}

pub(super) fn install(app: &Rc<MainPresenter>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_shortcut_context(move |blocked, typing| a.ctrl.shortcut_context(blocked, typing));
    let a = Rc::clone(app);
    store.on_key_event(move |text, pressed, repeat, typing| {
        key_event(&a, &text, pressed, repeat, typing);
        // Never swallow keys: PTT keys still type into focused text fields.
        false
    });
    let a = Rc::clone(app);
    store.on_mouse_button(move |button, pressed| {
        let name = if button == 4 { "Mouse4" } else { "Mouse5" };
        let ss = a.ui.global::<SettingsState>();
        if pressed && ss.get_capturing_hotkey() {
            crate::settings_ui::set_hotkey(&a.model.settings, name);
            return;
        }
        voice_key(&a, name, pressed);
    });
    let a = Rc::clone(app);
    store.on_talk(move |pressed| {
        if pressed {
            if in_ptt_channel(&a) && !a.model.st.borrow().keys.ptt_down {
                a.model.st.borrow_mut().keys.ptt_down = true;
                a.ctrl.set_manual_ptt_now(true);
            }
        } else {
            release_ptt(&a);
        }
    });
}

/// Keys that type text in a focused field (these never trigger PTT while typing).
fn is_printable(name: &str) -> bool {
    name.starts_with("Key") || name.starts_with("Digit") || name == "Space" || name == "Backquote"
}

fn key_event(app: &Rc<MainPresenter>, text: &str, pressed: bool, repeat: bool, typing: bool) {
    if repeat {
        return;
    }
    let Some(name) = crate::settings_ui::key_name(text) else {
        return;
    };
    if pressed && typing && is_printable(&name) {
        return;
    }
    voice_key(app, &name, pressed);
}

pub(crate) fn matches_action(app: &UiContext, name: &str) -> bool {
    app.current().is_some_and(|s| {
        let settings = &s.settings;
        settings.mute_hotkey == name
            || settings.deafen_hotkey == name
            || settings.mute_bots_hotkey == name
    })
}

fn voice_key(app: &Rc<MainPresenter>, name: &str, pressed: bool) {
    if pressed
        && app.store().get_connected()
        && !app.ui.global::<SettingsState>().get_open()
        && matches_action(app, name)
    {
        let ctrl = app.ctrl();
        let key = name.to_owned();
        app.rt
            .spawn(async move { ctrl.press_voice_shortcut(&key).await });
    }
    ptt(app, name, pressed);
}

fn ptt(app: &Rc<MainPresenter>, name: &str, pressed: bool) {
    let down = app.model.st.borrow().keys.ptt_down;
    if !pressed {
        if down && matches_hotkey(app, name) {
            release_ptt(app);
        }
        return;
    }
    if down || !ptt_allowed(app) || !matches_hotkey(app, name) {
        return;
    }
    app.model.st.borrow_mut().keys.ptt_down = true;
    app.ctrl.set_manual_ptt_now(true);
}

pub(crate) fn release_ptt(app: &Rc<MainPresenter>) {
    let was = std::mem::take(&mut app.model.st.borrow_mut().keys.ptt_down);
    if was {
        app.ctrl.set_manual_ptt_now(false);
    }
}

/// The voice key or a shortcut of the voice chat. Editors leave these alone.
pub(crate) fn belongs_to_voice(app: &UiContext, text: &str) -> bool {
    crate::settings_ui::key_name(text)
        .is_some_and(|name| matches_hotkey(app, &name) || matches_action(app, &name))
}

pub(crate) fn matches_hotkey(app: &UiContext, name: &str) -> bool {
    app.current()
        .is_some_and(|snap| normalize_keybind(&snap.settings.ptt_hotkey).as_deref() == Some(name))
}

// An explicit press on the touch dock also works while a dialog is open.
fn in_ptt_channel(app: &MainPresenter) -> bool {
    app.model.st.borrow().snap.as_ref().is_some_and(|s| {
        crate::view::is_connected(s)
            && s.current_channel_id.is_some()
            && s.settings.voice_mode == VoiceActivationMode::PushToTalk
    })
}

fn ptt_allowed(app: &MainPresenter) -> bool {
    in_ptt_channel(app)
        && !app.ui.global::<ConnectState>().get_open()
        && !app.ui.global::<SettingsState>().get_open()
        && !app.ui.global::<ShareDialogState>().get_open()
        && !app.ui.global::<EditHistoryState>().get_open()
        && app.ui.global::<ChannelDialogState>().get_mode() == 0
}
