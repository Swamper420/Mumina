//! Screen-share intents: the Share Screen dialog (sources, quality presets, sound) and the stage
//! controls (preview, watch, per-presenter sound, spotlight, fullscreen).

use std::rc::Rc;

use mumina_client_core::{
    ClientSettings, CodecPreference, ScreenSource, ScreenSourceKind, ShareAudioMode,
    ShareAudioRequest,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::MainPresenter;
use crate::{ShareDialogState, ShareSource};

/// Resolution presets offered by the dialog: (max width, max height), in `SegmentedButtons` order.
const RESOLUTIONS: [(u16, u16); 4] = [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)];
/// Frame-rate presets offered by the dialog.
const FRAME_RATES: [u8; 3] = [15, 30, 60];

/// Screen sources and audio apps offered by the open share dialog.
#[derive(Default)]
pub struct ShareChoices {
    sources: Vec<ScreenSource>,
    /// MainPresenter ids behind the "Sound from" combo (index 0 = no app selected).
    apps: Vec<Option<String>>,
}

pub fn install(app: &Rc<MainPresenter>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_open_share_dialog(move || open_dialog(&a));
    let sd = app.ui.global::<ShareDialogState>();
    let a = Rc::clone(app);
    sd.on_refresh(move || load_sources(&a));
    let a = Rc::clone(app);
    sd.on_start(move || start(&a));

    let a = Rc::clone(app);
    store.on_stop_share(move || {
        let ctrl = a.ctrl();
        a.spawn_snapshot(async move { ctrl.stop_screen_share().await });
    });
    let a = Rc::clone(app);
    store.on_toggle_local_preview(move || {
        let on = !a.store().get_local_preview();
        let ctrl = a.ctrl();
        a.spawn(
            async move { ctrl.set_local_video_preview(on).await },
            crate::view::apply_snapshot,
        );
    });
    let a = Rc::clone(app);
    store.on_watch(move |sid, on| {
        let Ok(sid) = u16::try_from(sid) else { return };
        let ctrl = a.ctrl();
        a.spawn_snapshot(async move { ctrl.watch_screen_share(sid, on).await });
    });
    let a = Rc::clone(app);
    store.on_set_share_audio(move |sid, volume, muted| {
        let (Ok(sid), Ok(volume)) = (u16::try_from(sid), u16::try_from(volume.max(0))) else {
            return;
        };
        let ctrl = a.ctrl();
        a.spawn(
            async move { ctrl.set_screen_share_volume(sid, volume, muted).await },
            crate::view::apply_snapshot,
        );
    });
    let a = Rc::clone(app);
    store.on_request_keyframe(move |sid| {
        if let Ok(sid) = u16::try_from(sid) {
            a.ctrl.request_video_keyframe(sid);
        }
    });
    let a = Rc::clone(app);
    store.on_focus_share(move |sid| crate::video::set_focus(&a, u16::try_from(sid).ok()));
    let a = Rc::clone(app);
    store.on_set_share_fullscreen(move |on| set_fullscreen(&a, on));
}

/// Enter or leave the window-filling screen-share view (also the native fullscreen state).
pub fn set_fullscreen(app: &MainPresenter, on: bool) {
    let store = app.store();
    if store.get_share_fullscreen() == on {
        return;
    }
    store.set_share_fullscreen(on);
    crate::window::set_fullscreen(&app.ui, on);
}

fn open_dialog(app: &Rc<MainPresenter>) {
    let sd = app.ui.global::<ShareDialogState>();
    sd.set_error(SharedString::new());
    sd.set_busy(false);
    if let Some(snap) = app.snapshot() {
        let s = &snap.settings;
        sd.set_share_audio(s.screen_share_audio);
        let res = RESOLUTIONS
            .iter()
            .position(|&r| r == (s.screen_share_max_width, s.screen_share_max_height));
        let fps = FRAME_RATES.iter().position(|&f| f == s.screen_share_fps);
        sd.set_resolution_index(res.map_or(-1, index));
        sd.set_fps_index(fps.map_or(-1, index));
        sd.set_custom_quality(
            format!(
                "{}x{} @ {} fps",
                s.screen_share_max_width, s.screen_share_max_height, s.screen_share_fps
            )
            .into(),
        );
        sd.set_codec_text(codec_text(s).into());
    }
    sd.set_open(true);
    load_sources(app);
}

fn codec_text(s: &ClientSettings) -> String {
    match s.screen_share_codec {
        CodecPreference::H264 => format!(
            "Sent as H.264 at up to {} kbps{}, using a hardware encoder when one is available.",
            s.screen_share_bitrate_kbps,
            if s.screen_share_adaptive_bitrate {
                " (lowered automatically on slow connections)"
            } else {
                ""
            }
        ),
        CodecPreference::Jpeg => "Sent as JPEG tiles (only changed parts of the screen).".into(),
    }
}

fn index(i: usize) -> i32 {
    i32::try_from(i).unwrap_or(-1)
}

fn source_row(s: &ScreenSource) -> ShareSource {
    let detail = match s.kind {
        ScreenSourceKind::Camera => "Camera".into(),
        ScreenSourceKind::Portal => "Pick a screen or window".to_string(),
        _ if s.width > 0 && s.height > 0 => format!("{} x {}", s.width, s.height),
        _ => String::new(),
    };
    ShareSource {
        name: s.name.clone().into(),
        detail: detail.into(),
        kind: match s.kind {
            ScreenSourceKind::Monitor => 0,
            ScreenSourceKind::Portal => 1,
            ScreenSourceKind::Synthetic => 2,
            ScreenSourceKind::Camera => 3,
        },
        primary: s.is_primary,
    }
}

fn load_sources(app: &Rc<MainPresenter>) {
    let sd = app.ui.global::<ShareDialogState>();
    sd.set_error(SharedString::new());
    sd.set_loading(true);
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let sources = ctrl.list_screen_sources().await;
            let audio = ctrl.share_audio_options().await;
            let saved_app = ctrl.settings().await.screen_share_audio_app;
            (sources, audio, saved_app)
        },
        |app, (sources, audio, saved_app)| {
            let sd = app.ui.global::<ShareDialogState>();
            sd.set_loading(false);
            let rows: Vec<ShareSource> = sources.iter().map(source_row).collect();
            let primary = sources.iter().position(|s| s.is_primary).unwrap_or(0);
            sd.set_sources(ModelRc::new(VecModel::from(rows)));
            sd.set_source_index(index(primary));
            if sources.is_empty() {
                sd.set_error("No video sources found. Check camera access and refresh.".into());
            }

            let mut app_ids = vec![None];
            sd.set_requires_app(audio.support.mode == ShareAudioMode::Application);
            let mut app_labels = vec![SharedString::from("Choose an app…")];
            for a in &audio.apps {
                app_ids.push(Some(a.id.clone()));
                app_labels.push(a.name.clone().into());
            }
            let selected = app_ids
                .iter()
                .position(|id| id.as_deref() == Some(saved_app.as_str()))
                .unwrap_or(0);
            sd.set_audio_apps(ModelRc::new(VecModel::from(app_labels)));
            sd.set_audio_app_index(index(selected));
            sd.set_audio_supported(audio.support.available);
            sd.set_audio_note(audio.support.reason.unwrap_or_default().into());
            app.model.st.borrow_mut().media.share = ShareChoices {
                sources,
                apps: app_ids,
            };
        },
    );
}

/// Apply the dialog's quality presets to `s`; `None` keeps the custom value from Settings.
fn apply_quality(s: &mut ClientSettings, resolution: Option<usize>, fps: Option<usize>) -> bool {
    let before = (
        s.screen_share_max_width,
        s.screen_share_max_height,
        s.screen_share_fps,
    );
    if let Some(&(w, h)) = resolution.and_then(|i| RESOLUTIONS.get(i)) {
        s.screen_share_max_width = w;
        s.screen_share_max_height = h;
    }
    if let Some(&f) = fps.and_then(|i| FRAME_RATES.get(i)) {
        s.screen_share_fps = f;
    }
    before
        != (
            s.screen_share_max_width,
            s.screen_share_max_height,
            s.screen_share_fps,
        )
}

fn start(app: &Rc<MainPresenter>) {
    let sd = app.ui.global::<ShareDialogState>();
    let (source, app_id) = {
        let st = app.model.st.borrow();
        let choices = &st.media.share;
        (
            usize::try_from(sd.get_source_index())
                .ok()
                .and_then(|i| choices.sources.get(i))
                .cloned(),
            usize::try_from(sd.get_audio_app_index())
                .ok()
                .and_then(|i| choices.apps.get(i).cloned())
                .flatten(),
        )
    };
    let Some(source) = source else { return };
    if sd.get_loading() || sd.get_busy() {
        return;
    }
    let camera = source.kind == ScreenSourceKind::Camera;
    let audio = ShareAudioRequest {
        enabled: !camera && sd.get_share_audio() && sd.get_audio_supported(),
        app_id,
    };
    if audio.enabled && sd.get_requires_app() && audio.app_id.is_none() {
        sd.set_error("Choose the app playing sound or turn off Share sound.".into());
        return;
    }
    let resolution = usize::try_from(sd.get_resolution_index()).ok();
    let fps = usize::try_from(sd.get_fps_index()).ok();
    sd.set_busy(true);
    sd.set_error(SharedString::new());
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let mut s = ctrl.settings().await;
            if !camera && apply_quality(&mut s, resolution, fps) {
                ctrl.edit_settings(|latest| {
                    apply_quality(latest, resolution, fps);
                })
                .await?;
            }
            ctrl.start_screen_share(Some(source.id), audio).await
        },
        |app, res| {
            let sd = app.ui.global::<ShareDialogState>();
            sd.set_busy(false);
            match res {
                Ok(snap) => {
                    sd.set_open(false);
                    crate::view::apply_snapshot(app, snap);
                }
                Err(e) => sd.set_error(e.to_string().into()),
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_overwrite_only_what_was_picked() {
        let mut s = ClientSettings {
            screen_share_max_width: 1600,
            screen_share_max_height: 900,
            screen_share_fps: 60,
            ..ClientSettings::default()
        };
        // Custom resolution kept, 60 fps already set: nothing to save.
        assert!(!apply_quality(&mut s, None, Some(2)));
        assert_eq!((s.screen_share_max_width, s.screen_share_fps), (1600, 60));
        assert!(apply_quality(&mut s, Some(2), Some(0)));
        assert_eq!(
            (
                s.screen_share_max_width,
                s.screen_share_max_height,
                s.screen_share_fps
            ),
            (2560, 1440, 15)
        );
    }

    #[test]
    fn portal_sources_explain_the_system_picker() {
        let row = source_row(&ScreenSource {
            id: "portal".into(),
            name: "Desktop Portal".into(),
            width: 0,
            height: 0,
            is_primary: false,
            kind: ScreenSourceKind::Portal,
        });
        assert_eq!(row.kind, 1);
        assert_eq!(row.detail.as_str(), "Pick a screen or window");
    }
}
