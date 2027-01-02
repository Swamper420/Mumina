//! Keep one write in flight. A slider drag can change the draft many times
//! during an audio restart, so always read the newest draft on completion.
use std::{rc::Rc, time::Duration};

use slint::ComponentHandle;

use super::{SettingsPresenter, SettingsState, calibration, normalize_keybind, settings_error};
use crate::{
    SettingsData,
    settings_map::{apply_edits, to_data},
};

const SAVE_ERROR: &str = "Could not save settings";

#[derive(Default)]
pub(super) struct AutoSave {
    pub(super) applied: SettingsData,
    timer: slint::Timer,
    writing: bool,
    closing: bool,
    quitting: bool,
}

impl AutoSave {
    pub(super) fn new(applied: SettingsData) -> Self {
        Self {
            applied,
            ..Self::default()
        }
    }
}

pub(super) fn schedule(app: &Rc<SettingsPresenter>) {
    let ss = app.ui.global::<SettingsState>();
    let st = app.model.borrow();
    let save = &st.save;
    if save.writing || save.timer.running() || ss.get_draft() == save.applied {
        return;
    }
    ss.set_saving(true);
    let weak = Rc::downgrade(app);
    save.timer.start(
        slint::TimerMode::SingleShot,
        Duration::from_millis(60),
        move || {
            if let Some(app) = weak.upgrade() {
                flush(&app);
            }
        },
    );
}

pub(crate) fn quit(app: &Rc<SettingsPresenter>) {
    if app.ui.global::<SettingsState>().get_open() {
        app.model.borrow_mut().save.quitting = true;
        close(app);
    } else {
        let _ = slint::quit_event_loop();
    }
}

pub(super) fn close(app: &Rc<SettingsPresenter>) {
    app.model.borrow_mut().save.closing = true;
    flush(app);
}

fn flush(app: &Rc<SettingsPresenter>) {
    let ss = app.ui.global::<SettingsState>();
    let mut draft = ss.get_draft();
    let (before, devices) = {
        let mut st = app.model.borrow_mut();
        let save = &mut st.save;
        save.timer.stop();
        if save.writing {
            return;
        }
        // A partially typed binding must never disable the last working key
        // or prevent unrelated controls from being saved.
        if draft.ptt_hotkey != save.applied.ptt_hotkey
            && normalize_keybind(&draft.ptt_hotkey).is_none()
        {
            draft.ptt_hotkey = save.applied.ptt_hotkey.clone();
            if save.closing {
                save.closing = false;
                save.quitting = false;
                ss.set_draft(draft.clone());
                ss.set_error("Invalid push-to-talk key. Restored the previous key.".into());
            }
        }
        if draft == save.applied {
            let close = save.closing;
            let quit = save.quitting;
            drop(st);
            ss.set_saving(false);
            if close {
                calibration::stop(app, 0);
                ss.set_identity_export(slint::SharedString::new());
                ss.set_identity_import(slint::SharedString::new());
                ss.set_open(false);
                app.account_open(false);
                if quit {
                    let _ = slint::quit_event_loop();
                }
            }
            return;
        }
        save.writing = true;
        (save.applied.clone(), st.devices.clone())
    };
    ss.set_saving(true);
    let ctrl = app.ctrl();
    let submitted = ss.get_draft();
    let original_devices = devices.clone();
    let after = draft.clone();
    let log_changed = draft.log_level != before.log_level;
    app.spawn(
        async move {
            ctrl.edit_settings(move |current| apply_edits(current, &before, &after, &devices))
                .await
        },
        move |app, result| {
            let ss = app.ui.global::<SettingsState>();
            app.model.borrow_mut().save.writing = false;
            match result {
                Ok(snap) => {
                    if ss.get_error().starts_with(SAVE_ERROR) {
                        ss.set_error(slint::SharedString::new());
                    }
                    if log_changed {
                        app.reload_log(&snap.settings.log_level);
                    }
                    // Reflect clamped values (e.g. linked jitter bounds), but
                    // never overwrite newer input or trim text mid-keystroke.
                    let mut st = app.model.borrow_mut();
                    let devices = &st.devices;
                    crate::settings_map::remap_devices(&mut draft, &original_devices, devices);
                    let mut saved = to_data(&snap.settings, devices);
                    saved.nickname = draft.nickname.clone();
                    saved.device_label = draft.device_label.clone();
                    saved.share_forced_encoder = draft.share_forced_encoder.clone();
                    if ss.get_draft() == draft {
                        ss.set_draft(saved.clone());
                    } else {
                        saved = draft;
                    }
                    st.save.applied = saved;
                    drop(st);
                    flush(app);
                }
                Err(e) => {
                    let mut st = app.model.borrow_mut();
                    let save = &mut st.save;
                    save.closing = false;
                    save.quitting = false;
                    let newer = ss.get_draft() != submitted;
                    if !newer {
                        ss.set_draft(save.applied.clone());
                    }
                    drop(st);
                    ss.set_saving(false);
                    settings_error(app, format!("{SAVE_ERROR}: {e}"));
                    if newer {
                        schedule(app);
                    }
                }
            }
        },
    );
}
