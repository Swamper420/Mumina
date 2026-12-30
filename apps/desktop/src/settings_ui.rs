//! Settings dialog: draft load/save, live status lines, mic self-test, models, identity
//! export/import, bookmarks, and diagnostics. VAD calibration lives in `settings_ui/calibration.rs`.

use std::rc::Rc;

use mumina_client_core::{
    AudioDeviceInventory, ClientController, ClientSnapshot, DenoiserStatus, HotkeyBackendStatus,
    ModelAutoInstallState, ServerBookmark, VideoCodecStatus, VoiceTelemetry, normalize_keybind,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::SettingsPresenter;
use crate::settings_map::{DPDFNET_MODELS, device_labels, to_data, with_chosen};
use crate::view::meter_level;
use crate::{ModelRow, SettingsState};

mod autosave;
pub(crate) use autosave::quit;
mod calibration;
pub(crate) mod sound_packs;
mod sounds;

#[derive(Default)]
pub struct SettingsUi {
    save: autosave::AutoSave,
    devices: AudioDeviceInventory,
    calib: calibration::Calibration,
    sounds: sounds::SoundsUi,
}

pub fn install(app: &Rc<SettingsPresenter>) {
    let a = Rc::clone(app);
    app.store().on_open_settings(move |tab| open(&a, &tab));
    let ss = app.ui.global::<SettingsState>();
    let a = Rc::clone(app);
    ss.on_edited(move || autosave::schedule(&a));
    let a = Rc::clone(app);
    ss.on_close_settings(move || {
        sounds::close(&a);
        autosave::close(&a);
    });
    let a = Rc::clone(app);
    ss.on_refresh_devices(move || {
        let ctrl = a.ctrl();
        a.spawn(async move { refreshed_devices(&ctrl).await }, |app, inv| {
            set_devices(app, inv);
        });
    });
    let a = Rc::clone(app);
    ss.on_toggle_loopback(move |on| {
        let ctrl = a.ctrl();
        a.spawn_snapshot(async move { ctrl.set_mic_test(on, true).await });
    });
    let a = Rc::clone(app);
    ss.on_download_model(move |id| {
        let ctrl = a.ctrl();
        let id = id.to_string();
        busy(&a, true);
        a.spawn(async move { ctrl.download_model(id).await }, |app, res| {
            busy(app, false);
            match res {
                Ok(snap) => app.apply_snapshot(snap),
                Err(e) => settings_error(app, format!("Model download failed: {e}")),
            }
        });
    });
    let a = Rc::clone(app);
    ss.on_delete_model(move |id| {
        let ctrl = a.ctrl();
        let id = id.to_string();
        a.spawn(
            async move { ctrl.delete_model(id).await },
            |app, res| match res {
                Ok(snap) => app.apply_snapshot(snap),
                Err(e) => settings_error(app, e.to_string()),
            },
        );
    });
    let a = Rc::clone(app);
    ss.on_export_identity(move || {
        let ctrl = a.ctrl();
        a.spawn(
            async move { ctrl.export_identity_key().await },
            |app, key| {
                app.ui
                    .global::<SettingsState>()
                    .set_identity_export(key.into());
            },
        );
    });
    let a = Rc::clone(app);
    ss.on_import_identity(move || {
        let ss = a.ui.global::<SettingsState>();
        let raw = ss.get_identity_import().trim().to_string();
        if raw.is_empty() {
            return;
        }
        let ctrl = a.ctrl();
        a.spawn(
            async move { ctrl.import_identity_key(raw).await },
            |app, res| {
                let ss = app.ui.global::<SettingsState>();
                match res {
                    Ok(snap) => {
                        ss.set_identity_import(SharedString::new());
                        ss.set_identity_export(SharedString::new());
                        ss.set_error(SharedString::new());
                        app.apply_snapshot(snap);
                        app.notice("Identity key imported. This device now signs in with it.");
                    }
                    Err(e) => settings_error(app, format!("Import failed: {e}")),
                }
            },
        );
    });
    let a = Rc::clone(app);
    ss.on_revoke_pin(move |id| {
        edit_bookmarks(&a, move |bms| {
            if let Some(b) = bms.iter_mut().find(|b| b.id == id.as_str()) {
                b.pinned_fingerprint = None;
            }
        });
    });
    let a = Rc::clone(app);
    ss.on_remove_bookmark(move |id| {
        edit_bookmarks(&a, move |bms| bms.retain(|b| b.id != id.as_str()));
    });
    let a = Rc::clone(app);
    ss.on_add_bookmark(move || add_bookmark(&a));
    let a = Rc::clone(app);
    ss.on_open_log_folder(move || {
        let ctrl = a.ctrl();
        a.spawn_try(async move {
            let dir = std::path::PathBuf::from(ctrl.log_dir_path().await);
            tokio::task::spawn_blocking(move || open_folder(&dir))
                .await
                .map_err(|e| e.to_string())?
        });
    });
    let a = Rc::clone(app);
    ss.on_export_diagnostics(move || {
        busy(&a, true);
        let ctrl = a.ctrl();
        a.spawn(
            async move { ctrl.export_diagnostic_bundle().await },
            |app, res| {
                busy(app, false);
                let ss = app.ui.global::<SettingsState>();
                match res {
                    Ok(info) => ss.set_diagnostics_result(
                        format!(
                            "Saved {} ({}). Keys are redacted.",
                            info.path,
                            crate::chat::format_bytes(info.byte_len)
                        )
                        .into(),
                    ),
                    Err(e) => settings_error(app, format!("Export failed: {e}")),
                }
            },
        );
    });
    calibration::install(app);
    sounds::install(app);
    sound_packs::install(app);
    let a = Rc::clone(app);
    ss.on_hotkey_captured(move |text| {
        if let Some(key) = key_name(&text) {
            set_hotkey(&a, &key);
        }
    });
    let a = Rc::clone(app);
    ss.on_copy_text(move |text| crate::clipboard::copy_text(&a, text));
}

/// Set the selected draft key (from the key capture or a mouse side button).
pub fn set_hotkey(app: &SettingsPresenter, raw: &str) {
    let ss = app.ui.global::<SettingsState>();
    if let Some(key) = normalize_keybind(raw) {
        let mut d = ss.get_draft();
        match ss.get_capture_action() {
            1 => d.mute_hotkey = key.into(),
            2 => d.deafen_hotkey = key.into(),
            3 => d.mute_bots_hotkey = key.into(),
            _ => d.ptt_hotkey = key.into(),
        }
        ss.set_draft(d);
        ss.set_capturing_hotkey(false);
    } else {
        ss.set_error(format!("'{raw}' cannot be used as a shortcut.").into());
    }
}

/// Map a Slint key event text onto a keybind name `normalize_keybind` understands.
pub fn key_name(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let name = match c {
        '\u{0010}' => "ShiftLeft".to_string(),
        '\u{0015}' => "ShiftRight".to_string(),
        '\u{0011}' => "ControlLeft".to_string(),
        '\u{0016}' => "ControlRight".to_string(),
        '\u{0012}' => "AltLeft".to_string(),
        '\u{0013}' => "AltRight".to_string(),
        '\u{0014}' => "CapsLock".to_string(),
        ' ' => "Space".to_string(),
        '`' | '~' => "Backquote".to_string(),
        '\u{F704}'..='\u{F70F}' => format!("F{}", u32::from(c) - 0xF704 + 1),
        c if c.is_ascii_alphanumeric() => c.to_ascii_uppercase().to_string(),
        _ => return None,
    };
    normalize_keybind(&name)
}

fn busy(app: &SettingsPresenter, on: bool) {
    app.ui.global::<SettingsState>().set_busy(on);
}

fn settings_error(app: &SettingsPresenter, msg: String) {
    let ss = app.ui.global::<SettingsState>();
    if ss.get_open() {
        app.sound(mumina_client_core::SoundCue::Fail);
        ss.set_error(msg.into());
    } else {
        app.error(msg);
    }
}

fn open(app: &Rc<SettingsPresenter>, tab: &str) {
    let ss = app.ui.global::<SettingsState>();
    ss.set_tab(if tab.is_empty() { "general" } else { tab }.into());
    ss.set_error(SharedString::new());
    ss.set_diagnostics_result(SharedString::new());
    ss.set_identity_export(SharedString::new());
    ss.set_capturing_hotkey(false);
    app.account_open(true);
    ss.set_calib_phase(0);
    ss.set_calib_text(SharedString::new());
    ss.set_dpdfnet_models(strings(
        DPDFNET_MODELS.iter().map(|(_, l)| (*l).to_string()),
    ));
    ss.set_codec_status("Probing FFmpeg encoders...".into());
    sounds::load(app);
    // Open with the devices already known, then refresh them: enumeration can be slow.
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let settings = ctrl.settings().await;
            let devices = with_chosen(ctrl.devices().await, &settings);
            let log_dir = ctrl.log_dir_path().await;
            (settings, devices, log_dir)
        },
        |app, (settings, devices, log_dir)| {
            let ss = app.ui.global::<SettingsState>();
            ss.set_log_dir(log_dir.into());
            let draft = to_data(&settings, &devices);
            set_devices(app, devices);
            app.model.borrow_mut().save = autosave::AutoSave::new(draft.clone());
            ss.set_draft(draft);
            ss.set_open(true);
            let ctrl = app.ctrl();
            app.spawn(
                async move { refreshed_devices(&ctrl).await },
                |app, devices| {
                    if app.ui.global::<SettingsState>().get_open() {
                        set_devices(app, devices);
                    }
                },
            );
        },
    );
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.video_codec_status().await },
        |app, status| {
            app.ui
                .global::<SettingsState>()
                .set_codec_status(codec_text(&status).into());
        },
    );
}

async fn refreshed_devices(ctrl: &ClientController) -> AudioDeviceInventory {
    let devices = ctrl.refresh_devices().await;
    with_chosen(devices, &ctrl.settings().await)
}

fn set_devices(app: &SettingsPresenter, devices: AudioDeviceInventory) {
    let ss = app.ui.global::<SettingsState>();
    // Keep the selected devices across a refresh by id.
    let mut d = ss.get_draft();
    {
        let mut st = app.model.borrow_mut();
        let settings = &mut *st;
        crate::settings_map::remap_devices(&mut d, &settings.devices, &devices);
        crate::settings_map::remap_devices(&mut settings.save.applied, &settings.devices, &devices);
    }
    ss.set_input_devices(strings(device_labels(&devices.inputs)));
    ss.set_output_devices(strings(device_labels(&devices.outputs)));
    ss.set_draft(d);
    app.model.borrow_mut().devices = devices;
}

fn strings(items: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    let v: Vec<SharedString> = items.into_iter().map(SharedString::from).collect();
    ModelRc::new(VecModel::from(v))
}

fn edit_bookmarks(
    app: &Rc<SettingsPresenter>,
    edit: impl FnOnce(&mut Vec<ServerBookmark>) + Send + 'static,
) {
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.edit_settings(move |s| edit(&mut s.bookmarks)).await },
        |app, res| match res {
            Ok(snap) => app.apply_snapshot(snap),
            Err(e) => settings_error(app, e.to_string()),
        },
    );
}

fn add_bookmark(app: &Rc<SettingsPresenter>) {
    let ss = app.ui.global::<SettingsState>();
    let host = ss.get_new_bm_host().trim().to_string();
    let label = ss.get_new_bm_label().trim().to_string();
    let Ok(port) = ss.get_new_bm_port().trim().parse::<u16>() else {
        ss.set_error("Port must be a number between 1 and 65535.".into());
        return;
    };
    if host.is_empty() || port == 0 {
        ss.set_error("Enter a host and port for the bookmark.".into());
        return;
    }
    ss.set_new_bm_host(SharedString::new());
    ss.set_new_bm_label(SharedString::new());
    ss.set_new_bm_port("7474".into());
    edit_bookmarks(app, move |bms| {
        let id = format!("bm-{}-{}", host.to_lowercase().replace(':', "-"), port);
        if bms.iter().any(|b| b.id == id) {
            return;
        }
        bms.push(ServerBookmark {
            id,
            label: if label.is_empty() {
                host.clone()
            } else {
                label
            },
            host,
            port,
            pinned_fingerprint: None,
        });
    });
}

fn open_folder(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    crate::ui_util::open_path_in_os(dir).map_err(|e| format!("failed to open the log folder: {e}"))
}

fn codec_text(s: &VideoCodecStatus) -> String {
    let mut out = if !s.runtime.compiled {
        "This build has no video support: screens can be neither shared nor watched.".to_string()
    } else if s.runtime.loaded {
        format!(
            "FFmpeg {} loaded.",
            s.runtime
                .ffmpeg_version
                .as_deref()
                .unwrap_or("(unknown version)")
        )
    } else {
        format!(
            "FFmpeg not loaded: {}",
            s.runtime.error.as_deref().unwrap_or("libraries not found")
        )
    };
    for e in &s.encoders {
        out.push_str(&format!(
            "\n{} {} ({}){}",
            if e.available { "[ok]" } else { "[--]" },
            e.name,
            if e.hardware { "GPU" } else { "CPU" },
            e.error
                .as_deref()
                .filter(|_| !e.available)
                .map(|r| format!(": {r}"))
                .unwrap_or_default()
        ));
    }
    out
}

/// Live status lines while the dialog is open.
pub fn on_snapshot(app: &Rc<SettingsPresenter>, snap: &ClientSnapshot) {
    let ss = app.ui.global::<SettingsState>();
    ss.set_identity_fingerprint(snap.identity_fingerprint.clone().into());
    ss.set_loopback_active(snap.loopback_active);
    ss.set_loopback_playback(snap.loopback_playback);
    ss.set_mic_test_locked(snap.current_channel_id.is_some());
    ss.set_audio_error(snap.audio_error.clone().unwrap_or_default().into());
    ss.set_audio_notice(snap.audio_notice.clone().unwrap_or_default().into());
    ss.set_denoiser_status(
        match &snap.denoiser_status {
            DenoiserStatus::Bypassed => "Bypassed (raw microphone)".to_string(),
            DenoiserStatus::DpdfNetActive { model } => format!("DPDFNet active ({model})"),
            DenoiserStatus::ModelMissing { expected_path } => {
                format!("Model missing: {expected_path}")
            }
            DenoiserStatus::LoadError { model, reason } => {
                format!("Failed to load {model}: {reason}")
            }
        }
        .into(),
    );
    ss.set_model_install_status(
        match &snap.model_auto_install {
            ModelAutoInstallState::Idle => String::new(),
            ModelAutoInstallState::Installing {
                model_id,
                expected_size_bytes,
                ..
            } => format!(
                "Installing {model_id} ({})...",
                crate::chat::format_bytes(*expected_size_bytes)
            ),
            ModelAutoInstallState::Failed { model_id, reason } => {
                format!("Installing {model_id} failed: {reason}")
            }
        }
        .into(),
    );
    // Android has no global hotkeys: the on-screen Hold to talk button replaces them.
    ss.set_shortcut_status(snap.shortcut_status.join(" · ").into());
    ss.set_hotkey_status(
        match &snap.hotkey_status {
            _ if cfg!(target_os = "android") => String::new(),
            HotkeyBackendStatus::Active { backend } => format!("Global hotkey active ({backend})"),
            HotkeyBackendStatus::FallbackWindowFocus { reason } => {
                format!("Window-focus fallback: {reason}")
            }
            HotkeyBackendStatus::Unavailable { reason } => format!("Unavailable: {reason}"),
        }
        .into(),
    );
    let selected = &snap.settings.dpdfnet_model;
    let rows: Vec<ModelRow> = snap
        .models
        .iter()
        .map(|m| ModelRow {
            id: m.id.clone().into(),
            label: m.description.clone().into(),
            status: if m.installed && m.verified {
                format!(
                    "Installed, verified ({})",
                    crate::chat::format_bytes(m.size_bytes.unwrap_or(m.expected_size_bytes))
                )
            } else if m.installed {
                "Installed, checksum mismatch".to_string()
            } else {
                format!(
                    "Not installed ({})",
                    crate::chat::format_bytes(m.expected_size_bytes)
                )
            }
            .into(),
            installed: m.installed,
            selected: &m.id == selected,
        })
        .collect();
    ss.set_models(ModelRc::new(VecModel::from(rows)));
    let bms: Vec<crate::BookmarkRow> = snap
        .settings
        .bookmarks
        .iter()
        .map(crate::connect::bookmark_row)
        .collect();
    ss.set_bookmarks(ModelRc::new(VecModel::from(bms)));
    app.sync_updater();
}

/// Mic meters and calibration sampling.
pub fn on_telemetry(app: &Rc<SettingsPresenter>, t: &VoiceTelemetry) {
    let ss = app.ui.global::<SettingsState>();
    if !ss.get_open() {
        return;
    }
    ss.set_mic_level(meter_level(t.input_level_db));
    ss.set_mic_pre_level(meter_level(t.pre_denoise_level_db));
    ss.set_mic_hot(t.local_speaking);
    ss.set_mic_text(
        format!(
            "Post-denoise {:.1} dBFS  |  Raw {:.1} dBFS  |  DPDFNet {:.2} ms per 10 ms hop",
            t.input_level_db, t.pre_denoise_level_db, t.denoiser_inference_ms
        )
        .into(),
    );
    calibration::sample(app, t.input_level_db);
}

#[cfg(test)]
mod tests {
    use super::key_name;

    #[test]
    fn slint_keys_map_to_keybinds() {
        assert_eq!(key_name("v").as_deref(), Some("KeyV"));
        assert_eq!(key_name("V").as_deref(), Some("KeyV"));
        assert_eq!(key_name("4").as_deref(), Some("Digit4"));
        assert_eq!(key_name(" ").as_deref(), Some("Space"));
        assert_eq!(key_name("\u{0011}").as_deref(), Some("ControlLeft"));
        assert_eq!(key_name("\u{F704}").as_deref(), Some("F1"));
        assert_eq!(key_name("\u{F70F}").as_deref(), Some("F12"));
        assert_eq!(key_name("`").as_deref(), Some("Backquote"));
        assert!(key_name("\u{001b}").is_none());
    }
}
