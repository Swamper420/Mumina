//! Voice, channel, context-menu and screen-share intents raised by the main window.

use std::rc::Rc;

use mumina_client_core::{ScreenSource, ShareAudioRequest};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::App;
use crate::{ChannelDialogState, MenuState, ShareDialogState};

/// Screen sources and audio apps offered by the open share dialog.
#[derive(Default)]
pub struct ShareChoices {
    sources: Vec<ScreenSource>,
    /// App ids behind the "Audio from" combo (index 0 = everything except Mumina).
    apps: Vec<Option<String>>,
}

pub fn install(app: &Rc<App>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_toggle_telemetry(move || {
        let ctrl = a.ctrl();
        a.spawn_snapshot(async move {
            let mut s = ctrl.settings().await;
            s.show_telemetry_overlay = !s.show_telemetry_overlay;
            ctrl.update_settings(s).await
        });
    });
    let a = Rc::clone(app);
    store.on_join_channel(move |id| {
        let Ok(id) = u16::try_from(id) else { return };
        crate::chat::select_channel(&a, id);
        let ctrl = a.ctrl();
        a.spawn_snapshot(async move { ctrl.join_channel(Some(id)).await });
    });
    let a = Rc::clone(app);
    store.on_leave_voice(move || {
        let ctrl = a.ctrl();
        a.spawn_snapshot(async move { ctrl.join_channel(None).await });
    });
    let a = Rc::clone(app);
    store.on_toggle_mute(move || {
        let muted = !a.store().get_self_muted();
        let ctrl = a.ctrl();
        a.spawn_snapshot(async move { ctrl.set_mute(muted).await });
    });
    let a = Rc::clone(app);
    store.on_toggle_deafen(move || {
        let deafened = !a.store().get_self_deafened();
        let ctrl = a.ctrl();
        a.spawn_snapshot(async move { ctrl.set_deafen(deafened).await });
    });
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
            |app, snap| {
                crate::view::apply_snapshot(app, snap);
            },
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
    store.on_copy_text(move |text| a.ui.invoke_copy_to_clipboard(text));
    let a = Rc::clone(app);
    store.on_open_peer_menu(move |sid, x, y| open_peer_menu(&a, sid, x, y));
    let a = Rc::clone(app);
    store.on_open_channel_menu(move |ch, x, y| open_channel_menu(&a, ch, x, y));
    let a = Rc::clone(app);
    store.on_open_channel_dialog(move |mode, ch| open_channel_dialog(&a, mode, ch));
    let a = Rc::clone(app);
    store.on_open_game(move |ch| {
        if let Ok(ch) = u16::try_from(ch) {
            crate::draw::open_game(&a, ch);
        }
    });
    let a = Rc::clone(app);
    store.on_create_game(move || {
        let ch = a.st.borrow().chat.selected;
        if let Some(ch) = ch {
            crate::draw::open_game(&a, ch);
        }
    });

    let a = Rc::clone(app);
    app.ui
        .global::<MenuState>()
        .on_set_volume(move |volume, muted| {
            let m = a.ui.global::<MenuState>();
            let Ok(sid) = u16::try_from(m.get_session_id()) else {
                return;
            };
            m.set_volume(volume);
            m.set_local_muted(muted);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Clamped first.
            let pct = volume.round().clamp(0.0, 1000.0) as u16;
            let ctrl = a.ctrl();
            a.spawn_snapshot(async move { ctrl.set_peer_volume(sid, pct, muted).await });
        });

    let a = Rc::clone(app);
    app.ui
        .global::<ChannelDialogState>()
        .on_submit(move || submit_channel_dialog(&a));

    let a = Rc::clone(app);
    store.on_open_share_dialog(move || open_share_dialog(&a));
    let sd = app.ui.global::<ShareDialogState>();
    let a = Rc::clone(app);
    sd.on_refresh(move || load_share_sources(&a));
    let a = Rc::clone(app);
    sd.on_start(move || start_share(&a));
}

fn open_peer_menu(app: &Rc<App>, sid: i32, x: f32, y: f32) {
    let Some(snap) = app.snapshot() else { return };
    let Some(peer) = snap.peers.iter().find(|p| i32::from(p.session_id) == sid) else {
        return;
    };
    let m = app.ui.global::<MenuState>();
    m.set_session_id(sid);
    m.set_title(peer.nickname.clone().into());
    m.set_is_self(snap.session_id == Some(peer.session_id));
    m.set_volume(f32::from(peer.local_volume_pct));
    m.set_local_muted(peer.local_muted);
    m.set_sharing(peer.screen_sharing);
    m.set_watching(snap.watching_session_ids.contains(&peer.session_id));
    m.set_fingerprint(peer.pubkey_fingerprint.clone().into());
    m.set_x(x);
    m.set_y(y);
    m.set_kind(1);
}

fn open_channel_menu(app: &Rc<App>, ch: i32, x: f32, y: f32) {
    let Some(snap) = app.snapshot() else { return };
    let m = app.ui.global::<MenuState>();
    m.set_x(x);
    m.set_y(y);
    if let Some(channel) = snap.channels.iter().find(|c| i32::from(c.id) == ch) {
        m.set_channel_id(ch);
        m.set_title(channel.name.clone().into());
        m.set_channel_joined(snap.current_channel_id == Some(channel.id));
        m.set_channel_default(channel.is_default);
        m.set_kind(2);
    } else {
        m.set_channel_id(-1);
        m.set_kind(3);
    }
}

fn open_channel_dialog(app: &Rc<App>, mode: i32, ch: i32) {
    let d = app.ui.global::<ChannelDialogState>();
    d.set_error(SharedString::new());
    d.set_channel_id(ch);
    let channel = app
        .snapshot()
        .and_then(|s| s.channels.into_iter().find(|c| i32::from(c.id) == ch));
    match (mode, channel) {
        (1, _) => {
            d.set_name(SharedString::new());
            d.set_description(SharedString::new());
        }
        (_, Some(c)) => {
            d.set_name(c.name.into());
            d.set_description(c.description.into());
        }
        _ => return,
    }
    d.set_mode(mode);
}

fn submit_channel_dialog(app: &Rc<App>) {
    let d = app.ui.global::<ChannelDialogState>();
    let mode = d.get_mode();
    let name = d.get_name().trim().to_string();
    let description = d.get_description().trim().to_string();
    let ch = u16::try_from(d.get_channel_id()).ok();
    if mode != 3 && name.is_empty() {
        d.set_error("Enter a channel name.".into());
        return;
    }
    d.set_busy(true);
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            match (mode, ch) {
                (1, _) => ctrl.create_channel(name, description).await,
                (2, Some(id)) => ctrl.update_channel(id, name, description).await,
                (3, Some(id)) => ctrl.delete_channel(id).await,
                _ => Ok(()),
            }
        },
        |app, res| {
            let d = app.ui.global::<ChannelDialogState>();
            d.set_busy(false);
            match res {
                Ok(()) => d.set_mode(0),
                Err(e) => d.set_error(e.to_string().into()),
            }
        },
    );
}

fn open_share_dialog(app: &Rc<App>) {
    let sd = app.ui.global::<ShareDialogState>();
    sd.set_error(SharedString::new());
    sd.set_busy(false);
    if let Some(snap) = app.snapshot() {
        let s = &snap.settings;
        sd.set_share_audio(s.screen_share_audio);
        sd.set_codec_text(
            format!(
                "{} up to {}x{} @ {} fps{}. Change in Settings.",
                match s.screen_share_codec {
                    mumina_client_core::CodecPreference::H264 => "H.264",
                    mumina_client_core::CodecPreference::Jpeg => "JPEG tiles",
                },
                s.screen_share_max_width,
                s.screen_share_max_height,
                s.screen_share_fps,
                if s.screen_share_codec == mumina_client_core::CodecPreference::H264 {
                    format!(", {} kbps", s.screen_share_bitrate_kbps)
                } else {
                    String::new()
                }
            )
            .into(),
        );
    }
    sd.set_open(true);
    load_share_sources(app);
}

fn load_share_sources(app: &Rc<App>) {
    let sd = app.ui.global::<ShareDialogState>();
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
            let labels: Vec<SharedString> = sources
                .iter()
                .map(|s| {
                    let mut l = s.name.clone();
                    if s.width > 0 && s.height > 0 {
                        l.push_str(&format!(" ({}x{})", s.width, s.height));
                    }
                    if s.is_primary {
                        l.push_str(" - primary");
                    }
                    l.into()
                })
                .collect();
            let primary = sources.iter().position(|s| s.is_primary).unwrap_or(0);
            sd.set_sources(ModelRc::new(VecModel::from(labels)));
            sd.set_source_index(i32::try_from(primary).unwrap_or(0));
            if sources.is_empty() {
                sd.set_error("No screens or windows are available to share.".into());
            }

            let mut app_ids = vec![None];
            let mut app_labels = vec![SharedString::from("Everything except Mumina")];
            for a in &audio.apps {
                app_ids.push(Some(a.id.clone()));
                app_labels.push(a.name.clone().into());
            }
            let selected = app_ids
                .iter()
                .position(|id| id.as_deref() == Some(saved_app.as_str()))
                .unwrap_or(0);
            sd.set_audio_apps(ModelRc::new(VecModel::from(app_labels)));
            sd.set_audio_app_index(i32::try_from(selected).unwrap_or(0));
            sd.set_audio_supported(audio.support.available);
            sd.set_audio_note(audio.support.reason.unwrap_or_default().into());
            app.st.borrow_mut().media.share = ShareChoices {
                sources,
                apps: app_ids,
            };
        },
    );
}

fn start_share(app: &Rc<App>) {
    let sd = app.ui.global::<ShareDialogState>();
    let (source, app_id) = {
        let st = app.st.borrow();
        let choices = &st.media.share;
        (
            usize::try_from(sd.get_source_index())
                .ok()
                .and_then(|i| choices.sources.get(i))
                .map(|s| s.id.clone()),
            usize::try_from(sd.get_audio_app_index())
                .ok()
                .and_then(|i| choices.apps.get(i).cloned())
                .flatten(),
        )
    };
    let audio = ShareAudioRequest {
        enabled: sd.get_share_audio() && sd.get_audio_supported(),
        app_id,
    };
    sd.set_busy(true);
    sd.set_error(SharedString::new());
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.start_screen_share(source, audio).await },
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
