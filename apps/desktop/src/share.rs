//! Screen-share intents: the Share Screen dialog (a thin view of the setup in the core), and the
//! stage controls (preview, watch, per-presenter sound, spotlight, fullscreen).

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mumina_client_core::{
    ClientController, ClientSnapshot, Quality, ScreenSource, ScreenSourceKind, ShareAudioMode,
    ShareAudioOptions, ShareAudioRequest, ShareSetup, TestState,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::MainPresenter;
use crate::{ShareDialogState, ShareSource, ShareTest};

pub mod dialog;

/// What the open dialog offers, and what it knows about it.
#[derive(Default)]
pub struct ShareUi {
    sources: Vec<ScreenSource>,
    /// Ids behind the "Sound from" combo (index 0 = all except Mumina).
    apps: Vec<Option<String>>,
    setup: ShareSetup,
    /// Counts openings of the dialog.
    opening: Arc<AtomicU64>,
    /// The end of a share that the user has read about.
    dismissed: String,
}

pub fn install(app: &Rc<MainPresenter>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_open_share_dialog(move || open_dialog(&a, false));
    let a = Rc::clone(app);
    store.on_retest_share(move || {
        dismiss_error(&a);
        open_dialog(&a, true);
    });
    let a = Rc::clone(app);
    store.on_dismiss_share_error(move || dismiss_error(&a));
    install_dialog(app);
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

/// What our own share does, and why it ended.
pub fn on_snapshot(app: &MainPresenter, snap: &ClientSnapshot) {
    let store = app.store();
    let status = snap.local_share_status.as_ref();
    let format = status.map(|s| format!("{} x {} at {} fps", s.width, s.height, s.fps));
    store.set_local_share_format(format.unwrap_or_default().into());
    let reduced = status.and_then(|s| s.reduced).map(|by| by.message());
    store.set_local_share_reduced(reduced.unwrap_or_default().into());

    let error = snap.screen_share_error.as_deref().unwrap_or_default();
    let mut st = app.model.st.borrow_mut();
    let dismissed = &mut st.media.share.dismissed;
    if error.is_empty() {
        // The same may happen to the next share.
        dismissed.clear();
    }
    let shown = if error == dismissed { "" } else { error };
    store.set_share_error(shown.into());
}

fn dismiss_error(app: &MainPresenter) {
    let store = app.store();
    app.model.st.borrow_mut().media.share.dismissed = store.get_share_error().into();
    store.set_share_error(SharedString::new());
}

fn install_dialog(app: &Rc<MainPresenter>) {
    let sd = app.ui.global::<ShareDialogState>();
    let a = Rc::clone(app);
    sd.on_closed(move || closed(&a));
    let a = Rc::clone(app);
    sd.on_refresh(move || load_sources(&a));
    let a = Rc::clone(app);
    sd.on_select_source(move |i| select_source(&a, i));
    let a = Rc::clone(app);
    sd.on_source_pressed(move || {
        let sd = a.ui.global::<ShareDialogState>();
        if source_kind(&a) == Some(ScreenSourceKind::Portal) {
            setup_call(&a, async |ctrl| ctrl.pick_share_source().await);
        } else {
            select_source(&a, sd.get_source_index());
        }
    });
    let a = Rc::clone(app);
    sd.on_test_pressed(move || {
        let sd = a.ui.global::<ShareDialogState>();
        if sd.get_test() == ShareTest::Running {
            setup_call(&a, async |ctrl| ctrl.cancel_share_test().await);
        } else {
            setup_call(&a, async |ctrl| ctrl.start_share_test().await);
        }
    });
    let a = Rc::clone(app);
    sd.on_select_resolution(move |i| {
        let setup = setup(&a);
        let resolution = at(&setup.resolutions(), i);
        select_quality(&a, resolution.and_then(|r| dialog::quality_at(&setup, r)));
    });
    let a = Rc::clone(app);
    sd.on_select_frame_rate(move |i| {
        let setup = setup(&a);
        let quality = setup.selected.and_then(|now| {
            let fps = at(&setup.frame_rates(now.resolution), i)?;
            Some(Quality::new(now.resolution, fps))
        });
        select_quality(&a, quality);
    });
    let a = Rc::clone(app);
    sd.on_set_sound(move |_| sync_sound(&a));
    let a = Rc::clone(app);
    sd.on_start(move || start(&a));
}

fn at<T: Copy>(list: &[T], i: i32) -> Option<T> {
    usize::try_from(i).ok().and_then(|i| list.get(i)).copied()
}

fn setup(app: &MainPresenter) -> ShareSetup {
    app.model.st.borrow().media.share.setup.clone()
}

fn source_kind(app: &MainPresenter) -> Option<ScreenSourceKind> {
    chosen(app).map(|source| source.kind)
}

fn chosen(app: &MainPresenter) -> Option<ScreenSource> {
    let i = app.ui.global::<ShareDialogState>().get_source_index();
    let st = app.model.st.borrow();
    let sources = &st.media.share.sources;
    usize::try_from(i)
        .ok()
        .and_then(|i| sources.get(i))
        .cloned()
}

/// The core has news about the open dialog.
pub fn on_setup(app: &MainPresenter, setup: ShareSetup) {
    dialog::View::of(&setup, source_kind(app)).show(&app.ui);
    app.model.st.borrow_mut().media.share.setup = setup;
}

/// Tell the core what the user did, and show what came of it. The core only reports changes, so a
/// refused choice would stay on the screen otherwise.
fn setup_call<F>(app: &Rc<MainPresenter>, call: impl FnOnce(Arc<ClientController>) -> F)
where
    F: Future<Output = ()> + Send + 'static,
{
    let ctrl = app.ctrl();
    let call = call(app.ctrl());
    app.spawn(
        async move {
            call.await;
            ctrl.share_setup().await
        },
        |app, setup| on_setup(app, setup),
    );
}

fn select_quality(app: &Rc<MainPresenter>, quality: Option<Quality>) {
    if let Some(quality) = quality {
        setup_call(app, async move |ctrl| {
            ctrl.select_share_quality(quality).await
        });
    }
}

/// `retest`: an earlier result is not to be trusted.
fn open_dialog(app: &Rc<MainPresenter>, retest: bool) {
    let sd = app.ui.global::<ShareDialogState>();
    let sound = app
        .current()
        .is_some_and(|snap| snap.settings.screen_share_audio);
    app.model
        .st
        .borrow()
        .media
        .share
        .opening
        .fetch_add(1, Ordering::AcqRel);
    sd.set_error(SharedString::new());
    sd.set_busy(false);
    sd.set_share_audio(sound);
    sd.set_sources(ModelRc::default());
    sd.set_source_index(-1);
    on_setup(app, ShareSetup::default());
    sd.set_open(true);
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let setup = ctrl.open_share_setup(sound).await;
            if retest && !matches!(setup.test, TestState::Running { .. }) {
                ctrl.start_share_test().await;
            }
            ctrl.share_setup().await
        },
        |app, setup| {
            on_setup(app, setup);
            load_sources(app);
        },
    );
}

/// However it happened.
fn closed(app: &Rc<MainPresenter>) {
    let opening = Arc::clone(&app.model.st.borrow().media.share.opening);
    let this = opening.load(Ordering::Acquire);
    let ctrl = app.ctrl();
    app.rt.spawn(async move {
        // It may be open again already.
        if opening.load(Ordering::Acquire) == this {
            ctrl.close_share_setup().await;
        }
    });
}

fn source_row(s: &ScreenSource) -> ShareSource {
    let detail = match s.kind {
        ScreenSourceKind::Camera => "Camera".into(),
        ScreenSourceKind::Portal if s.id == "android:screen" => "Android screen picker".into(),
        ScreenSourceKind::Portal => "Your desktop asks which one".to_string(),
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

fn select_source(app: &Rc<MainPresenter>, i: i32) {
    let sd = app.ui.global::<ShareDialogState>();
    sd.set_source_index(i);
    sd.set_error(SharedString::new());
    let Some(source) = chosen(app) else { return };
    setup_call(app, async move |ctrl| {
        ctrl.set_share_source(Some(source.id)).await;
    });
}

#[cfg(target_os = "android")]
pub(crate) fn projection_stopped(app: &Rc<MainPresenter>) {
    let sd = app.ui.global::<ShareDialogState>();
    if sd.get_open() && source_kind(app) == Some(ScreenSourceKind::Portal) {
        select_source(app, sd.get_source_index());
    }
}

fn load_sources(app: &Rc<MainPresenter>) {
    let sd = app.ui.global::<ShareDialogState>();
    if !sd.get_open() || sd.get_loading() {
        return;
    }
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
            if !sd.get_open() {
                return;
            }
            show_audio(app, audio, &saved_app);
            sync_sound(app);
            show_sources(app, sources);
        },
    );
}

fn show_sources(app: &Rc<MainPresenter>, sources: Vec<ScreenSource>) {
    let sd = app.ui.global::<ShareDialogState>();
    let before = chosen(app).map(|source| source.id);
    let kept = sources.iter().position(|s| Some(&s.id) == before.as_ref());
    let primary = sources.iter().position(|s| s.is_primary).unwrap_or(0);
    let rows: Vec<ShareSource> = sources.iter().map(source_row).collect();
    let none = sources.is_empty();
    app.model.st.borrow_mut().media.share.sources = sources;
    sd.set_sources(ModelRc::new(VecModel::from(rows)));
    if none {
        sd.set_source_index(-1);
        sd.set_error("No video sources found. Check camera access and refresh.".into());
    } else if kept.is_some() {
        // Goes on as it is: picked, checked and ready.
        sd.set_source_index(dialog::index(kept));
    } else {
        select_source(app, dialog::index(Some(primary)));
    }
}

fn show_audio(app: &MainPresenter, audio: ShareAudioOptions, saved_app: &str) {
    let sd = app.ui.global::<ShareDialogState>();
    // Chosen since the dialog opened, or else for the last share.
    let now = audio_app(app).unwrap_or_else(|| saved_app.to_string());
    let picker = audio.support.mode == ShareAudioMode::SystemOrApplication;
    let mut ids = vec![picker.then(String::new)];
    let mut labels = vec![SharedString::from("All sound (except Mumina)")];
    for a in audio.apps {
        ids.push(Some(a.id));
        labels.push(a.name.into());
    }
    let selected = ids.iter().position(|id| id.as_deref() == Some(&*now));
    if !picker {
        labels.clear();
    }
    sd.set_audio_apps(ModelRc::new(VecModel::from(labels)));
    sd.set_audio_app_index(dialog::index(selected.or(Some(0))));
    sd.set_audio_supported(audio.support.available);
    let reason = audio.support.reason.unwrap_or_else(|| {
        if cfg!(target_os = "android") {
            "Mumina is excluded. Some apps block sound capture.".into()
        } else {
            String::new()
        }
    });
    sd.set_audio_note(reason.into());
    app.model.st.borrow_mut().media.share.apps = ids;
}

fn audio_app(app: &MainPresenter) -> Option<String> {
    let i = app.ui.global::<ShareDialogState>().get_audio_app_index();
    let st = app.model.st.borrow();
    let apps = &st.media.share.apps;
    usize::try_from(i).ok().and_then(|i| apps.get(i).cloned())?
}

fn wants_sound(app: &MainPresenter) -> bool {
    let sd = app.ui.global::<ShareDialogState>();
    sd.get_share_audio() && sd.get_audio_supported()
}

/// Sound takes a part of the upload.
fn sync_sound(app: &Rc<MainPresenter>) {
    let sound = wants_sound(app);
    setup_call(app, async move |ctrl| {
        ctrl.set_share_setup_sound(sound).await
    });
}

fn start(app: &Rc<MainPresenter>) {
    let sd = app.ui.global::<ShareDialogState>();
    let Some(source) = chosen(app) else { return };
    if !sd.get_start_enabled() {
        return;
    }
    let camera = source.kind == ScreenSourceKind::Camera;
    let audio = ShareAudioRequest {
        enabled: !camera && wants_sound(app),
        app_id: audio_app(app),
    };
    sd.set_busy(true);
    sd.set_error(SharedString::new());
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            if camera {
                // It would compete with the camera.
                ctrl.cancel_share_test().await;
                ctrl.start_screen_share(Some(source.id), audio).await
            } else {
                ctrl.start_prepared_share(audio).await
            }
        },
        |app, started| {
            let sd = app.ui.global::<ShareDialogState>();
            sd.set_busy(false);
            match started {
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
    fn portal_sources_explain_the_system_picker() {
        let row = source_row(&ScreenSource {
            id: "portal".into(),
            name: "Desktop Portal".into(),
            width: 0,
            height: 0,
            is_primary: false,
            kind: ScreenSourceKind::Portal,
            refresh_hz: None,
        });
        assert_eq!(row.kind, 1);
        assert_eq!(row.detail.as_str(), "Your desktop asks which one");
    }
}
