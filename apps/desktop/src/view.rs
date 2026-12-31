//! Snapshot and telemetry -> `Store` mapping (connection pill, channel tree, voice dock,
//! Live Stats). Feature modules hook in for their own parts of the snapshot.

use std::collections::BTreeSet;
use std::rc::Rc;

use mumina_client_core::ConnectionState;
use mumina_client_core::{
    ClientSnapshot, HotkeyBackendStatus, PeerView, VoiceActivationMode, VoiceTelemetry,
};
use slint::{ModelRc, SharedString, VecModel};

use crate::app::MainPresenter;
use crate::{
    BadgeKind, ChannelDialogState, EditHistoryState, MenuState, ModerationState, ShareDialogState,
    TreeRow,
};
use slint::ComponentHandle;

/// Map a dBFS level onto a 0..1 meter fill (-70 dBFS = empty).
pub fn meter_level(db: f32) -> f32 {
    ((db + 70.0) / 70.0).clamp(0.0, 1.0)
}

pub fn is_connected(snap: &ClientSnapshot) -> bool {
    matches!(snap.connection, ConnectionState::Connected { .. })
}

pub fn apply_snapshot(app: &Rc<MainPresenter>, snap: ClientSnapshot) {
    let (was_connected, had_snapshot) = {
        let st = app.model.st.borrow();
        (
            st.snap.as_deref().is_some_and(is_connected),
            st.snap.is_some(),
        )
    };
    let connected = is_connected(&snap);
    if app.model.st.borrow().snap.as_ref().is_some_and(|prev| {
        prev.current_channel_id != snap.current_channel_id
            || prev.settings.ptt_hotkey != snap.settings.ptt_hotkey
            || prev.settings.linux_hotkey_mode != snap.settings.linux_hotkey_mode
            || prev.settings.voice_mode != snap.settings.voice_mode
    }) {
        crate::window::release_ptt(app);
    }
    let prev_level = app
        .model
        .st
        .borrow()
        .snap
        .as_ref()
        .map(|s| s.settings.log_level.clone());
    if prev_level.is_some_and(|l| l != snap.settings.log_level) {
        crate::logging::reload(&app.model.log_reload, &snap.settings.log_level);
    }
    #[cfg(target_os = "android")]
    crate::android::on_snapshot(&snap);
    let snap = Rc::new(snap);
    app.model.st.borrow_mut().snap = Some(Rc::clone(&snap));
    app.model.chat.conversation_mut().snap = Some(Rc::clone(&snap));

    let store = app.store();
    store.set_ready(true);
    store.set_connected(connected);
    let reconnecting = matches!(snap.connection, ConnectionState::Connecting { .. })
        && (was_connected || store.get_reconnecting());
    store.set_reconnecting(reconnecting);
    let (status, tip) = status_text(&snap, reconnecting);
    store.set_status_text(status.into());
    store.set_status_tip(tip.into());
    store.set_window_subtitle(
        match (&snap.connection, &snap.server_name) {
            (ConnectionState::Connected { .. }, Some(name)) if !name.is_empty() => name.clone(),
            (ConnectionState::Connected { server, .. }, _) => server.clone(),
            _ => String::new(),
        }
        .into(),
    );
    store.set_online_count(i32::try_from(snap.peers.len()).unwrap_or(i32::MAX));
    store.set_is_admin(snap.is_admin());
    store.set_can_manage_channels(snap.can_manage_channels());
    store.set_server_muted(
        snap.peers
            .iter()
            .any(|p| Some(p.session_id) == snap.session_id && p.server_muted),
    );

    if was_connected && !connected {
        on_disconnected(app);
    }

    store.set_self_muted(snap.self_muted);
    store.set_self_deafened(snap.self_deafened);
    store.set_bots_muted(snap.bots_muted);
    store.set_echo_cancellation(snap.settings.echo_cancellation);
    store.set_loopback_active(snap.loopback_active);
    store.set_audio_error(snap.audio_error.clone().unwrap_or_default().into());
    store.set_local_sharing(snap.local_screen_sharing.is_some());
    store.set_local_preview(snap.local_video_preview);
    store.set_share_notice(snap.screen_share_notice.clone().unwrap_or_default().into());
    crate::share::on_snapshot(app, &snap);
    store.set_show_telemetry(
        snap.settings.show_telemetry_overlay && (connected || snap.loopback_active),
    );
    let (mode, mode_tip) = voice_mode_text(&snap);
    store.set_voice_mode_text(mode.into());
    store.set_voice_mode_tip(mode_tip.into());
    store.set_push_to_talk(snap.settings.voice_mode == VoiceActivationMode::PushToTalk);
    store.set_hotkey_warning(hotkey_warning(&snap).into());

    let current = snap.current_channel_id;
    store.set_current_channel(current.map_or(-1, i32::from));
    store.set_current_channel_name(
        current
            .and_then(|id| snap.channels.iter().find(|c| c.id == id))
            .map(|c| c.name.clone())
            .unwrap_or_default()
            .into(),
    );
    store.set_server_requires_update(snap.server_requires_update);
    store.set_server_update_text(
        "This server runs a newer Mumina protocol. Update Mumina to reconnect."
            .to_string()
            .into(),
    );

    crate::chat::on_snapshot(&app.model.chat, &snap, was_connected);
    rebuild_tree(app);
    crate::video::sync(app, &snap);
    crate::stats::refresh(app);
    crate::media::sync_party(app, &snap);
    crate::settings_ui::on_snapshot(&app.model.settings, &snap);
    crate::connect::on_snapshot(app, &snap);
    crate::account::on_snapshot(&app.model.account, &snap);
    crate::server::on_snapshot(&app.model.server, &snap);
    crate::files::on_snapshot(&app.model.files, &snap);
    crate::music::on_snapshot(&app.model.music, &snap);
    #[cfg(feature = "arcade")]
    crate::arcade::on_snapshot(&app.model.arcade, &snap);
    if !had_snapshot {
        crate::updater::on_first_snapshot(app, &snap);
    }
    if snap.server_requires_update && !app.model.st.borrow().update.checked_for_server {
        app.model.st.borrow_mut().update.checked_for_server = true;
        crate::updater::check(app, false);
    }
}

fn on_disconnected(app: &Rc<MainPresenter>) {
    app.ui.global::<MenuState>().set_kind(0);
    app.ui.global::<ChannelDialogState>().set_mode(0);
    app.ui.global::<EditHistoryState>().set_open(false);
    app.ui.global::<ModerationState>().set_open(false);
    app.ui.global::<ShareDialogState>().set_open(false);
    let store = app.store();
    store.set_mobile_pane(0);
    store.set_stage_expanded(false);
    crate::share::set_fullscreen(app, false);
    store.set_search_open(false);
    store.set_search_query(SharedString::new());
    app.model.st.borrow_mut().speaking.clear();
}

fn status_text(snap: &ClientSnapshot, reconnecting: bool) -> (String, String) {
    match &snap.connection {
        ConnectionState::Disconnected => (
            "Disconnected".into(),
            "Not connected. Click to connect to a server.".into(),
        ),
        ConnectionState::Connecting { server } => {
            let verb = if reconnecting {
                "Reconnecting"
            } else {
                "Connecting"
            };
            (
                format!("{verb} to {server}..."),
                format!("{verb} to {server} over QUIC (TLS 1.3)"),
            )
        }
        ConnectionState::Connected { server, rtt_ms } => {
            let name = snap
                .server_name
                .clone()
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| server.clone());
            let mut tip = format!("Server: {server}\nRound-trip time: {rtt_ms} ms");
            if let Some(sid) = snap.session_id {
                tip.push_str(&format!("\nSession #{sid}"));
            }
            if let Some(account) = &snap.account {
                tip.push_str(&format!("\nSigned in as @{}", account.username));
            }
            (format!("{name} ({rtt_ms} ms)"), tip)
        }
    }
}

fn voice_mode_text(snap: &ClientSnapshot) -> (String, String) {
    match snap.settings.voice_mode {
        // Android: the on-screen "Hold to talk" button (a keyboard key works too).
        VoiceActivationMode::PushToTalk if cfg!(target_os = "android") => (
            "PTT".into(),
            "Push-to-talk: hold the Hold to talk button to transmit. Tap to change.".into(),
        ),
        VoiceActivationMode::PushToTalk => (
            format!("PTT {}", snap.settings.ptt_hotkey),
            format!(
                "Push-to-talk: hold {} to transmit. Click to change.",
                snap.settings.ptt_hotkey
            ),
        ),
        VoiceActivationMode::VoiceActivity => (
            "VAD".into(),
            format!(
                "Voice activity: transmits above {:.0} dBFS. Click to change.",
                snap.settings.vad_open_threshold_db
            ),
        ),
    }
}

fn hotkey_warning(snap: &ClientSnapshot) -> String {
    // Android has no global hotkeys by design: the on-screen talk button replaces them.
    if snap.settings.voice_mode != VoiceActivationMode::PushToTalk || cfg!(target_os = "android") {
        return String::new();
    }
    match &snap.hotkey_status {
        HotkeyBackendStatus::Active { .. } => String::new(),
        HotkeyBackendStatus::FallbackWindowFocus { reason } => format!(
            "Global push-to-talk is unavailable ({reason}); {} works only while Mumina is focused.",
            snap.settings.ptt_hotkey
        ),
        HotkeyBackendStatus::Unavailable { reason } => {
            format!("Push-to-talk hotkey unavailable: {reason}")
        }
    }
}

/// Rebuild the channel/peer tree from the stored snapshot and UI selection state.
pub fn rebuild_tree(app: &MainPresenter) {
    let st = app.model.st.borrow();
    let Some(snap) = st.snap.as_ref() else {
        return;
    };
    let conversation = app.model.chat.conversation();
    let rows = if is_connected(snap) {
        tree_rows(snap, &st.speaking, &conversation.chat)
    } else {
        Vec::new()
    };
    let selected = conversation.chat.selected;
    drop(conversation);
    drop(st);
    let store = app.store();
    store.set_tree(ModelRc::new(VecModel::from(rows)));
    store.set_selected_channel(selected.map_or(-1, i32::from));
}

fn tree_rows(
    snap: &ClientSnapshot,
    speaking: &BTreeSet<u16>,
    chat: &crate::chat::ChatState,
) -> Vec<TreeRow> {
    let own = snap.session_id;
    let mut rows = Vec::new();
    for ch in &snap.channels {
        let members: Vec<&PeerView> = snap
            .peers
            .iter()
            .filter(|p| p.channel_id == Some(ch.id))
            .collect();
        let party = snap
            .watch_parties
            .iter()
            .find(|p| p.channel_id == ch.id)
            .map(|p| format!("{} ({})", p.media.filename, p.host_nickname))
            .unwrap_or_default();
        rows.push(TreeRow {
            kind: 0,
            channel_id: i32::from(ch.id),
            name: ch.name.clone().into(),
            description: ch.description.clone().into(),
            joined: snap.current_channel_id == Some(ch.id),
            selected: chat.selected == Some(ch.id),
            count: i32::try_from(members.len()).unwrap_or(0),
            unread: i32::try_from(chat.unread_for(ch.id)).unwrap_or(i32::MAX),
            unread_mentions: i32::try_from(chat.unread_mentions_for(ch.id)).unwrap_or(i32::MAX),
            party: party.into(),
            ..TreeRow::default()
        });
        for p in members {
            rows.push(peer_row(snap, p, own, speaking, chat));
        }
    }
    let lobby: Vec<&PeerView> = snap
        .peers
        .iter()
        .filter(|p| p.channel_id.is_none())
        .collect();
    if !lobby.is_empty() {
        rows.push(TreeRow {
            kind: 2,
            channel_id: -1,
            name: "In Lobby".into(),
            count: i32::try_from(lobby.len()).unwrap_or(0),
            ..TreeRow::default()
        });
        for p in lobby {
            rows.push(peer_row(snap, p, own, speaking, chat));
        }
    }
    rows
}

/// The device of `p`, when its account is online on more than one.
fn device_of<'a>(peers: &[PeerView], p: &'a PeerView) -> Option<&'a str> {
    let several = peers.iter().filter(|o| o.pubkey == p.pubkey).count() > 1;
    (several && !p.device_label.is_empty()).then_some(p.device_label.as_str())
}

/// Who `p` is, as in the member list: "Terry", or "Terry · Linux PC".
pub fn peer_name(snap: &ClientSnapshot, p: &PeerView) -> String {
    match device_of(&snap.peers, p) {
        Some(device) => format!("{} · {device}", p.nickname),
        None => p.nickname.clone(),
    }
}

/// What `p` is, and how they are right now, for the menu that a click on them opens. The member
/// list has the same emblems without words.
pub fn badges(p: &PeerView, bots_muted: bool) -> (Vec<BadgeKind>, Vec<BadgeKind>) {
    let pick = |all: &[(bool, BadgeKind)]| {
        all.iter()
            .filter_map(|(on, kind)| on.then_some(*kind))
            .collect()
    };
    let roles = pick(&[
        (p.is_superuser, BadgeKind::Superuser),
        (p.is_admin && !p.is_superuser, BadgeKind::Admin),
        (p.is_bot, BadgeKind::Bot),
        (
            p.local_muted || (p.is_bot && bots_muted),
            BadgeKind::Silenced,
        ),
    ]);
    let states = pick(&[
        (p.server_muted, BadgeKind::Muted),
        (p.self_muted, BadgeKind::MicOff),
        (p.self_deafened, BadgeKind::Deafened),
    ]);
    (roles, states)
}

fn peer_row(
    snap: &ClientSnapshot,
    p: &PeerView,
    own: Option<u16>,
    speaking: &BTreeSet<u16>,
    chat: &crate::chat::ChatState,
) -> TreeRow {
    let is_self = own == Some(p.session_id);
    TreeRow {
        kind: 1,
        channel_id: p.channel_id.map_or(-1, i32::from),
        name: p.nickname.clone().into(),
        username: p.username.clone().into(),
        device: device_of(&snap.peers, p).unwrap_or_default().into(),
        avatar: chat
            .avatars
            .get(&p.pubkey_fingerprint)
            .cloned()
            .unwrap_or_default(),
        session_id: i32::from(p.session_id),
        is_self,
        speaking: p.speaking || speaking.contains(&p.session_id),
        in_voice: p.channel_id.is_some(),
        self_muted: p.self_muted,
        self_deafened: p.self_deafened,
        server_muted: p.server_muted,
        is_admin: p.is_admin,
        is_superuser: p.is_superuser,
        is_bot: p.is_bot,
        local_muted: p.local_muted,
        local_volume: i32::from(p.local_volume_pct),
        sharing: p.screen_sharing,
        watching: snap.watching_session_ids.contains(&p.session_id),
        ..TreeRow::default()
    }
}

pub fn apply_telemetry(app: &Rc<MainPresenter>, t: VoiceTelemetry) {
    let store = app.store();
    store.set_local_speaking(t.local_speaking);
    store.set_input_level(meter_level(t.input_level_db));
    store.set_input_tip(
        format!(
            "Microphone: {:.1} dBFS (peak {:.1} dBFS){}",
            t.input_level_db,
            t.input_peak_db,
            if t.local_speaking {
                " - transmitting"
            } else {
                ""
            }
        )
        .into(),
    );
    let speaking: BTreeSet<u16> = t.speaking_session_ids.iter().copied().collect();
    let changed = app.model.st.borrow().speaking != speaking;
    crate::settings_ui::on_telemetry(&app.model.settings, &t);
    crate::video::on_telemetry(app, &t.video_streams);
    {
        let mut st = app.model.st.borrow_mut();
        st.speaking = speaking;
        st.telemetry = Some(t);
    }
    crate::stats::refresh(app);
    if changed {
        rebuild_tree(app);
    }
}

#[cfg(test)]
mod tests {
    use super::{device_of, meter_level};
    use mumina_client_core::PeerView;

    fn peer(account: u8, session_id: u16, device: &str) -> PeerView {
        PeerView {
            pubkey: [account; 32],
            session_id,
            pubkey_fingerprint: String::new(),
            username: "terry".into(),
            nickname: "Terry".into(),
            device_label: device.into(),
            channel_id: None,
            self_muted: false,
            self_deafened: false,
            server_muted: false,
            is_admin: false,
            is_superuser: false,
            speaking: false,
            local_volume_pct: 100,
            local_muted: false,
            screen_share_volume_pct: 100,
            screen_share_muted: false,
            screen_sharing: false,
            is_bot: false,
        }
    }

    #[test]
    fn the_device_shows_only_when_an_account_is_online_twice() {
        let mut peers = vec![peer(1, 1, "Linux PC"), peer(2, 2, "Pixel 9")];
        assert_eq!(device_of(&peers, &peers[0]), None);
        peers.push(peer(1, 3, "iPhone"));
        assert_eq!(device_of(&peers, &peers[0]), Some("Linux PC"));
        assert_eq!(device_of(&peers, &peers[1]), None);
        assert_eq!(device_of(&peers, &peers[2]), Some("iPhone"));
        peers[2].device_label.clear();
        assert_eq!(device_of(&peers, &peers[2]), None);
    }

    #[test]
    fn meter_maps_db_range() {
        assert!((meter_level(-70.0)).abs() < f32::EPSILON);
        assert!((meter_level(0.0) - 1.0).abs() < f32::EPSILON);
        assert!((meter_level(-35.0) - 0.5).abs() < 1e-6);
        assert!((meter_level(-120.0)).abs() < f32::EPSILON);
    }
}
