//! Voice, channel and context-menu intents raised by the main window (screen share: `share.rs`).

use std::rc::Rc;

use slint::{ComponentHandle, SharedString};

use crate::app::App;
use crate::{ChannelDialogState, MenuState};

pub fn install(app: &Rc<App>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_toggle_telemetry(move || {
        let ctrl = a.ctrl();
        a.spawn_snapshot(async move {
            ctrl.edit_settings(|s| s.show_telemetry_overlay = !s.show_telemetry_overlay)
                .await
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
    store.on_copy_text(move |text| a.ui.invoke_copy_to_clipboard(text));
    let a = Rc::clone(app);
    store.on_open_link(move |url| crate::links::open(&a, &url));
    let a = Rc::clone(app);
    store.on_open_peer_menu(move |sid, x, y| open_peer_menu(&a, sid, x, y));
    let a = Rc::clone(app);
    store.on_open_channel_menu(move |ch, x, y| open_channel_menu(&a, ch, x, y));
    let a = Rc::clone(app);
    store.on_open_channel_dialog(move |mode, ch| open_channel_dialog(&a, mode, ch));
    let a = Rc::clone(app);
    store.on_reorder_channel(move |ch, delta| reorder_channel(&a, ch, delta));
    let a = Rc::clone(app);
    store.on_server_mute_peer(move |sid, muted| {
        let Ok(sid) = u16::try_from(sid) else { return };
        let ctrl = a.ctrl();
        a.spawn_try(async move { ctrl.server_mute_peer(sid, muted).await });
    });
    let a = Rc::clone(app);
    store.on_move_peer(move |sid, ch| {
        let Ok(sid) = u16::try_from(sid) else { return };
        let target = if ch < 0 { None } else { u16::try_from(ch).ok() };
        let ctrl = a.ctrl();
        a.spawn_try(async move { ctrl.move_peer(sid, target).await });
    });
    let a = Rc::clone(app);
    store.on_kick_peer(move |sid| {
        let Ok(sid) = u16::try_from(sid) else { return };
        let ctrl = a.ctrl();
        a.spawn_try(async move { ctrl.kick_peer(sid, None).await });
    });
    let a = Rc::clone(app);
    store.on_browse_games(move || crate::draw::show_window(&a));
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
    m.set_server_muted(peer.server_muted);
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
    if let Some((idx, channel)) = snap
        .channels
        .iter()
        .enumerate()
        .find(|(_, c)| i32::from(c.id) == ch)
    {
        m.set_channel_id(ch);
        m.set_title(channel.name.clone().into());
        m.set_channel_joined(snap.current_channel_id == Some(channel.id));
        m.set_channel_default(channel.is_default);
        m.set_can_move_up(idx > 0);
        m.set_can_move_down(idx + 1 < snap.channels.len());
        m.set_kind(2);
    } else {
        m.set_channel_id(-1);
        m.set_kind(3);
    }
}

fn reorder_channel(app: &Rc<App>, ch: i32, delta: i32) {
    let Ok(ch_id) = u16::try_from(ch) else { return };
    let Some(snap) = app.snapshot() else { return };
    let mut ids: Vec<u16> = snap.channels.iter().map(|c| c.id).collect();
    let Some(pos) = ids.iter().position(|&id| id == ch_id) else {
        return;
    };
    let next = if delta < 0 {
        pos.checked_sub(1)
    } else if pos + 1 < ids.len() {
        Some(pos + 1)
    } else {
        None
    };
    let Some(next) = next else { return };
    ids.swap(pos, next);
    let ctrl = app.ctrl();
    app.spawn_try(async move { ctrl.reorder_channels(ids).await });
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
