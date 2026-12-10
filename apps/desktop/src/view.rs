//! Snapshot and telemetry -> `Store` mapping (connection pill, channel tree, voice dock,
//! telemetry strip). Feature modules hook in for their own parts of the snapshot.

use std::collections::BTreeSet;
use std::rc::Rc;

use mumina_client_core::ConnectionState;
use mumina_client_core::{
    ClientSnapshot, HotkeyBackendStatus, PeerView, VoiceActivationMode, VoiceTelemetry,
};
use slint::{ModelRc, SharedString, VecModel};

use crate::app::App;
use crate::{ChannelDialogState, MenuState, ShareDialogState, TreeRow};
use slint::ComponentHandle;

/// Map a dBFS level onto a 0..1 meter fill (-70 dBFS = empty).
pub fn meter_level(db: f32) -> f32 {
    ((db + 70.0) / 70.0).clamp(0.0, 1.0)
}

pub fn is_connected(snap: &ClientSnapshot) -> bool {
    matches!(snap.connection, ConnectionState::Connected { .. })
}

pub fn apply_snapshot(app: &Rc<App>, snap: ClientSnapshot) {
    let (was_connected, had_snapshot) = {
        let st = app.st.borrow();
        (
            st.snap.as_ref().is_some_and(is_connected),
            st.snap.is_some(),
        )
    };
    let connected = is_connected(&snap);
    let prev_level = app
        .st
        .borrow()
        .snap
        .as_ref()
        .map(|s| s.settings.log_level.clone());
    if prev_level.is_some_and(|l| l != snap.settings.log_level) {
        crate::logging::reload(&app.log_reload, &snap.settings.log_level);
    }
    app.st.borrow_mut().snap = Some(snap.clone());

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

    if was_connected && !connected {
        on_disconnected(app);
    }

    store.set_self_muted(snap.self_muted);
    store.set_self_deafened(snap.self_deafened);
    store.set_loopback_active(snap.loopback_active);
    store.set_audio_error(snap.audio_error.clone().unwrap_or_default().into());
    store.set_local_sharing(snap.local_screen_sharing.is_some());
    store.set_local_preview(snap.local_video_preview);
    store.set_share_notice(snap.screen_share_notice.clone().unwrap_or_default().into());
    store.set_share_error(snap.screen_share_error.clone().unwrap_or_default().into());
    store.set_show_telemetry(
        snap.settings.show_telemetry_overlay && (connected || snap.loopback_active),
    );
    let (mode, mode_tip) = voice_mode_text(&snap);
    store.set_voice_mode_text(mode.into());
    store.set_voice_mode_tip(mode_tip.into());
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

    crate::chat::on_snapshot(app, &snap, was_connected);
    rebuild_tree(app);
    crate::video::sync(app, &snap);
    crate::media::sync_party(app, &snap);
    crate::settings_ui::on_snapshot(app, &snap);
    crate::connect::on_snapshot(app, &snap);
    crate::draw::on_snapshot(app, &snap);
    if !had_snapshot {
        crate::updater::on_first_snapshot(app, &snap);
    }
    if snap.server_requires_update && !app.st.borrow().update.checked_for_server {
        app.st.borrow_mut().update.checked_for_server = true;
        crate::updater::check(app, false);
    }
}

fn on_disconnected(app: &Rc<App>) {
    app.ui.global::<MenuState>().set_kind(0);
    app.ui.global::<ChannelDialogState>().set_mode(0);
    app.ui.global::<ShareDialogState>().set_open(false);
    let store = app.store();
    store.set_stage_expanded(false);
    store.set_search_open(false);
    store.set_search_query(SharedString::new());
    app.st.borrow_mut().speaking.clear();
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
            tip.push_str(&format!(
                "\nYour fingerprint: {}",
                snap.identity_fingerprint
            ));
            (format!("{name} ({rtt_ms} ms)"), tip)
        }
    }
}

fn voice_mode_text(snap: &ClientSnapshot) -> (String, String) {
    match snap.settings.voice_mode {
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
    if snap.settings.voice_mode != VoiceActivationMode::PushToTalk {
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
pub fn rebuild_tree(app: &App) {
    let st = app.st.borrow();
    let Some(snap) = st.snap.as_ref() else {
        return;
    };
    let rows = if is_connected(snap) {
        tree_rows(snap, &st.speaking, &st.chat)
    } else {
        Vec::new()
    };
    let selected = st.chat.selected;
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
            party: party.into(),
            game: snap.draw_games.iter().any(|g| g.channel_id == ch.id),
            ..TreeRow::default()
        });
        for p in members {
            rows.push(peer_row(snap, p, own, speaking));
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
            rows.push(peer_row(snap, p, own, speaking));
        }
    }
    rows
}

fn peer_row(
    snap: &ClientSnapshot,
    p: &PeerView,
    own: Option<u16>,
    speaking: &BTreeSet<u16>,
) -> TreeRow {
    let is_self = own == Some(p.session_id);
    TreeRow {
        kind: 1,
        channel_id: p.channel_id.map_or(-1, i32::from),
        name: p.nickname.clone().into(),
        session_id: i32::from(p.session_id),
        is_self,
        speaking: p.speaking || speaking.contains(&p.session_id),
        in_voice: p.channel_id.is_some(),
        self_muted: p.self_muted,
        self_deafened: p.self_deafened,
        server_muted: p.server_muted,
        is_admin: p.is_admin,
        is_bot: p.is_bot,
        local_muted: p.local_muted,
        local_volume: i32::from(p.local_volume_pct),
        sharing: p.screen_sharing,
        watching: snap.watching_session_ids.contains(&p.session_id),
        fingerprint: p.pubkey_fingerprint.clone().into(),
        ..TreeRow::default()
    }
}

pub fn apply_telemetry(app: &Rc<App>, t: VoiceTelemetry) {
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
    let changed = app.st.borrow().speaking != speaking;
    let (local_sharing, watching) = {
        let st = app.st.borrow();
        st.snap.as_ref().map_or((false, false), |s| {
            (
                s.local_screen_sharing.is_some(),
                !s.watching_session_ids.is_empty(),
            )
        })
    };
    store.set_telemetry_text(telemetry_text(&t, local_sharing || watching, local_sharing).into());
    crate::settings_ui::on_telemetry(app, &t);
    {
        let mut st = app.st.borrow_mut();
        st.speaking = speaking;
        st.telemetry = Some(t);
    }
    if changed {
        rebuild_tree(app);
    }
}

fn telemetry_text(t: &VoiceTelemetry, video: bool, sharing: bool) -> String {
    let rtt = t
        .rtt_ms
        .map_or_else(|| "-".to_string(), |r| format!("{r} ms"));
    let mut s = format!(
        "RTT {rtt}  |  Jitter {:.1} ms  |  Loss {:.1}%  |  TX/RX {:.1}/{:.1} kbps  |  Talkers {}  |  DPDFNet {:.2} ms (RTF {:.2})  |  Mic {:.1}/{:.1} dB  |  PLC/Late {}/{}",
        t.jitter_ms,
        t.packet_loss_pct,
        t.tx_kbps,
        t.rx_kbps,
        t.active_talkers,
        t.denoiser_inference_ms,
        t.denoiser_inference_ms / 10.0,
        t.input_level_db,
        t.input_peak_db,
        t.plc_frames,
        t.late_dropped,
    );
    if video || t.video_tx_kbps > 0.0 || t.video_rx_kbps > 0.0 {
        s.push_str(&format!(
            "  |  Video {:.0}/{:.0} kbps ({:.1} fps",
            t.video_tx_kbps, t.video_rx_kbps, t.video_fps
        ));
        if sharing {
            s.push_str(&format!(
                ", enc {:.1} ms, target {} kbps",
                t.video_encode_ms, t.video_target_kbps
            ));
        }
        if t.video_dropped_frames > 0 {
            s.push_str(&format!(", {} dropped", t.video_dropped_frames));
        }
        s.push(')');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::meter_level;

    #[test]
    fn meter_maps_db_range() {
        assert!((meter_level(-70.0)).abs() < f32::EPSILON);
        assert!((meter_level(0.0) - 1.0).abs() < f32::EPSILON);
        assert!((meter_level(-35.0) - 0.5).abs() < 1e-6);
        assert!((meter_level(-120.0)).abs() < f32::EPSILON);
    }
}
