//! Settings dialog: draft load/save, live status lines, mic self-test, models, identity
//! export/import, bookmarks, and diagnostics. VAD calibration lives in `settings_ui/calibration.rs`.

use std::rc::Rc;

use mumina_audio::{AudioDeviceInventory, DenoiserStatus};
use mumina_client_core::{
    ClientSettings, ClientSnapshot, HotkeyBackendStatus, ModelAutoInstallState, ServerBookmark,
    VideoCodecStatus, VoiceTelemetry, normalize_keybind,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::App;
use crate::settings_map::{DPDFNET_MODELS, RESOLUTIONS, device_labels, from_data, to_data};
use crate::view::meter_level;
use crate::{ModelRow, SettingsState};

mod calibration;

#[derive(Default)]
pub struct SettingsUi {
    base: Option<ClientSettings>,
    devices: AudioDeviceInventory,
    calib: calibration::Calibration,
}

pub fn install(app: &Rc<App>) {
    let a = Rc::clone(app);
    app.store().on_open_settings(move |tab| open(&a, &tab));
    let ss = app.ui.global::<SettingsState>();
    let a = Rc::clone(app);
    ss.on_save(move || save(&a));
    let a = Rc::clone(app);
    ss.on_refresh_devices(move || {
        let ctrl = a.ctrl();
        a.spawn(async move { ctrl.refresh_devices().await }, |app, inv| {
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
                Ok(snap) => crate::view::apply_snapshot(app, snap),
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
                Ok(snap) => crate::view::apply_snapshot(app, snap),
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
                        crate::view::apply_snapshot(app, snap);
                        app.notice("Identity key imported. Servers will see your new fingerprint.");
                    }
                    Err(e) => settings_error(app, format!("Import failed: {e}")),
                }
            },
        );
    });
    let a = Rc::clone(app);
    ss.on_forget_password(move |id| {
        edit_bookmarks(&a, move |bms| {
            if let Some(b) = bms.iter_mut().find(|b| b.id == id.as_str()) {
                b.saved_password = None;
            }
        });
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
                            "Saved {} ({}). Passwords and keys are redacted.",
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
    let a = Rc::clone(app);
    ss.on_hotkey_captured(move |text| {
        if let Some(key) = key_name(&text) {
            set_hotkey(&a, &key);
        }
    });
    let a = Rc::clone(app);
    ss.on_copy_text(move |text| a.ui.invoke_copy_to_clipboard(text));
}

/// Set the draft push-to-talk key (from the key capture or a mouse side button).
pub fn set_hotkey(app: &App, raw: &str) {
    let ss = app.ui.global::<SettingsState>();
    if let Some(key) = normalize_keybind(raw) {
        let mut d = ss.get_draft();
        d.ptt_hotkey = key.into();
        ss.set_draft(d);
        ss.set_capturing_hotkey(false);
    } else {
        ss.set_error(format!("'{raw}' cannot be used as a push-to-talk key.").into());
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

fn busy(app: &App, on: bool) {
    app.ui.global::<SettingsState>().set_busy(on);
}

fn settings_error(app: &App, msg: String) {
    let ss = app.ui.global::<SettingsState>();
    if ss.get_open() {
        ss.set_error(msg.into());
    } else {
        app.error(msg);
    }
}

fn open(app: &Rc<App>, tab: &str) {
    let ss = app.ui.global::<SettingsState>();
    ss.set_tab(if tab.is_empty() { "general" } else { tab }.into());
    ss.set_error(SharedString::new());
    ss.set_diagnostics_result(SharedString::new());
    ss.set_identity_export(SharedString::new());
    ss.set_capturing_hotkey(false);
    ss.set_calib_phase(0);
    ss.set_calib_text(SharedString::new());
    ss.set_resolutions(strings(
        RESOLUTIONS.iter().map(|(_, _, l)| (*l).to_string()),
    ));
    ss.set_dpdfnet_models(strings(
        DPDFNET_MODELS.iter().map(|(_, l)| (*l).to_string()),
    ));
    ss.set_codec_status("Probing FFmpeg encoders...".into());
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let settings = ctrl.settings().await;
            let devices = ctrl.refresh_devices().await;
            let log_dir = ctrl.log_dir_path().await;
            (settings, devices, log_dir)
        },
        |app, (settings, devices, log_dir)| {
            let ss = app.ui.global::<SettingsState>();
            ss.set_log_dir(log_dir.into());
            ss.set_draft(to_data(&settings, &devices));
            {
                let mut st = app.st.borrow_mut();
                st.settings.base = Some(settings);
            }
            set_devices(app, devices);
            ss.set_open(true);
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

fn set_devices(app: &App, devices: AudioDeviceInventory) {
    let ss = app.ui.global::<SettingsState>();
    // Keep the selected devices across a refresh by id.
    let draft = ss.get_draft();
    let (input_id, output_id) = {
        let st = app.st.borrow();
        let old = &st.settings.devices;
        let pick = |list: &[mumina_audio::AudioDeviceInfo], i: i32| {
            usize::try_from(i)
                .ok()
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| list.get(i))
                .map(|d| d.id.clone())
        };
        (
            pick(&old.inputs, draft.input_device),
            pick(&old.outputs, draft.output_device),
        )
    };
    let find = |list: &[mumina_audio::AudioDeviceInfo], id: &Option<String>| {
        id.as_ref()
            .and_then(|id| list.iter().position(|d| &d.id == id))
            .and_then(|i| i32::try_from(i + 1).ok())
    };
    let mut d = draft;
    if let Some(i) = find(&devices.inputs, &input_id) {
        d.input_device = i;
    }
    if let Some(i) = find(&devices.outputs, &output_id) {
        d.output_device = i;
    }
    ss.set_input_devices(strings(device_labels(&devices.inputs)));
    ss.set_output_devices(strings(device_labels(&devices.outputs)));
    ss.set_draft(d);
    app.st.borrow_mut().settings.devices = devices;
}

fn strings(items: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    let v: Vec<SharedString> = items.into_iter().map(SharedString::from).collect();
    ModelRc::new(VecModel::from(v))
}

fn save(app: &Rc<App>) {
    let ss = app.ui.global::<SettingsState>();
    let next = {
        let st = app.st.borrow();
        let Some(base) = st.settings.base.as_ref() else {
            return;
        };
        from_data(&ss.get_draft(), base, &st.settings.devices)
    };
    busy(app, true);
    ss.set_error(SharedString::new());
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.update_settings(next).await },
        |app, res| {
            busy(app, false);
            match res {
                Ok(snap) => {
                    crate::logging::reload(&app.log_reload, &snap.settings.log_level);
                    app.st.borrow_mut().settings.base = Some(snap.settings.clone());
                    calibration::stop(app, 0);
                    app.ui.global::<SettingsState>().set_open(false);
                    crate::view::apply_snapshot(app, snap);
                }
                Err(e) => settings_error(app, format!("Could not save settings: {e}")),
            }
        },
    );
}

/// Change saved bookmarks immediately (outside the draft) and keep the draft base in step.
fn edit_bookmarks(app: &Rc<App>, edit: impl FnOnce(&mut Vec<ServerBookmark>) + Send + 'static) {
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let mut s = ctrl.settings().await;
            edit(&mut s.bookmarks);
            ctrl.update_settings(s).await
        },
        |app, res| match res {
            Ok(snap) => {
                if let Some(base) = app.st.borrow_mut().settings.base.as_mut() {
                    base.bookmarks = snap.settings.bookmarks.clone();
                }
                crate::view::apply_snapshot(app, snap);
            }
            Err(e) => settings_error(app, e.to_string()),
        },
    );
}

fn add_bookmark(app: &Rc<App>) {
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
            saved_password: None,
        });
    });
}

fn open_folder(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    let cmd = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(not(target_os = "windows"))]
    let cmd = std::process::Command::new("xdg-open").arg(dir).spawn();
    cmd.map(|_| ())
        .map_err(|e| format!("failed to open the log folder: {e}"))
}

fn codec_text(s: &VideoCodecStatus) -> String {
    let mut out = if !s.runtime.compiled {
        "FFmpeg shim not compiled into this build (JPEG tiles only).".to_string()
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
pub fn on_snapshot(app: &Rc<App>, snap: &ClientSnapshot) {
    let ss = app.ui.global::<SettingsState>();
    ss.set_identity_fingerprint(snap.identity_fingerprint.clone().into());
    ss.set_loopback_active(snap.loopback_active);
    ss.set_loopback_playback(snap.loopback_playback);
    ss.set_mic_test_locked(snap.current_channel_id.is_some());
    ss.set_audio_error(snap.audio_error.clone().unwrap_or_default().into());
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
    ss.set_hotkey_status(
        match &snap.hotkey_status {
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
    crate::updater::sync_state(app);
}

/// Mic meters and calibration sampling.
pub fn on_telemetry(app: &Rc<App>, t: &VoiceTelemetry) {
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
