//! Native attachment player and the watch-party panel. Both draw frames from a core
//! `MediaPlayerHub` player (FFmpeg decode, `cpal` audio as the master clock).

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::{
    AttachmentMetaDto, ClientController, ClientSnapshot, DecodedPixelFormat, MediaFramePull,
    MediaPlayerCommand, MediaPlayerStatus, WatchPartyAction,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use tokio::sync::watch;

use crate::app::App;
use crate::pixels::{Rgba, rgba_from_bytes};
use crate::{MediaState, PartyQueueRow, PartyState};

const PLAYER_W: u16 = 1280;
const PLAYER_H: u16 = 720;
/// Wait this long after the volume slider stops before writing `settings.toml`.
const VOLUME_SAVE_DELAY: Duration = Duration::from_millis(400);

/// A running frame + status pump for one core player.
struct Pump {
    player_id: u32,
    task: tokio::task::JoinHandle<()>,
    _status: slint::Timer,
}

impl Pump {
    fn stop(self) {
        self.task.abort();
    }
}

#[derive(Default)]
pub struct MediaUi {
    pub pending: Option<crate::attach::Pending>,
    pub lightbox_media: Option<String>,
    pub share: crate::share::ShareChoices,
    player: Option<Pump>,
    player_media: Option<String>,
    party: Option<Pump>,
    /// Media id of the party we last joined automatically (leaving keeps us out of it).
    party_auto_joined: Option<u32>,
    party_joining: bool,
    /// Left the party with its close button: its next queued clips don't auto-join either.
    party_opted_out: bool,
    party_volume_save: Option<slint::Timer>,
}

pub fn install(app: &Rc<App>) {
    let m = app.ui.global::<MediaState>();
    let a = Rc::clone(app);
    m.on_play_pause(move || {
        let st = a.st.borrow();
        let Some(id) = st.media.player.as_ref().map(|p| p.player_id) else {
            return;
        };
        drop(st);
        let playing = a.ui.global::<MediaState>().get_player_playing();
        let cmd = if playing {
            MediaPlayerCommand::Pause
        } else {
            MediaPlayerCommand::Play
        };
        control(&a, id, cmd);
    });
    let a = Rc::clone(app);
    m.on_seek(move |ms| {
        let id = a.st.borrow().media.player.as_ref().map(|p| p.player_id);
        if let Some(id) = id {
            control(
                &a,
                id,
                MediaPlayerCommand::Seek {
                    position_ms: ms_u64(ms),
                },
            );
        }
    });
    let a = Rc::clone(app);
    m.on_seek_relative(move |delta_ms| {
        let id = a.st.borrow().media.player.as_ref().map(|p| p.player_id);
        let Some(id) = id else { return };
        let m = a.ui.global::<MediaState>();
        let duration = m.get_player_duration();
        let next = if duration > 0.0 {
            (m.get_player_position() + delta_ms).clamp(0.0, duration)
        } else {
            (m.get_player_position() + delta_ms).max(0.0)
        };
        m.set_player_position(next);
        control(
            &a,
            id,
            MediaPlayerCommand::Seek {
                position_ms: ms_u64(next),
            },
        );
    });
    let a = Rc::clone(app);
    m.on_set_volume(move |v| {
        a.ui.global::<MediaState>().set_player_volume(v);
        let id = a.st.borrow().media.player.as_ref().map(|p| p.player_id);
        if let Some(id) = id {
            control(&a, id, MediaPlayerCommand::SetVolume { volume: v / 100.0 });
        }
    });
    let a = Rc::clone(app);
    m.on_close_player(move || close_player(&a));
    let a = Rc::clone(app);
    m.on_party_from_player(move || {
        let media = a.st.borrow().media.player_media.clone();
        close_player(&a);
        if let Some(media) = media {
            let ctrl = a.ctrl();
            a.spawn_try(async move { ctrl.watch_together(media).await });
        }
    });

    let p = app.ui.global::<PartyState>();
    let a = Rc::clone(app);
    p.on_join(move || {
        a.st.borrow_mut().media.party_auto_joined = None;
        a.st.borrow_mut().media.party_opted_out = false;
        join_party(&a);
    });
    let a = Rc::clone(app);
    p.on_leave(move || leave_party(&a));
    let a = Rc::clone(app);
    p.on_play_pause(move || {
        let action = if a.ui.global::<PartyState>().get_playing() {
            WatchPartyAction::Pause
        } else {
            WatchPartyAction::Play
        };
        party_action(&a, action);
    });
    let a = Rc::clone(app);
    p.on_seek(move |ms| {
        party_action(
            &a,
            WatchPartyAction::Seek {
                position_ms: ms_u64(ms),
            },
        );
    });
    let a = Rc::clone(app);
    p.on_stop(move || {
        let ctrl = a.ctrl();
        a.spawn_try(async move { ctrl.stop_watch_party().await });
    });
    let a = Rc::clone(app);
    p.on_set_volume(move |v| {
        a.ui.global::<PartyState>().set_volume(v);
        let id = a.st.borrow().media.party.as_ref().map(|p| p.player_id);
        if let Some(id) = id {
            control(&a, id, MediaPlayerCommand::SetVolume { volume: v / 100.0 });
        }
        save_party_volume_later(&a);
    });
    let a = Rc::clone(app);
    p.on_skip(move || {
        let ctrl = a.ctrl();
        a.spawn_try(async move { ctrl.skip_watch_party_clip().await });
    });
    let a = Rc::clone(app);
    p.on_move_queued(move |id, to| {
        let ctrl = a.ctrl();
        a.spawn_try(async move {
            ctrl.edit_party_queue(mumina_protocol::WatchPartyQueueRequest::Move {
                entry_id: id as u32,
                to: to.max(0) as u16,
            })
            .await
        });
    });
    let a = Rc::clone(app);
    p.on_play_queued(move |id| {
        let ctrl = a.ctrl();
        a.spawn_try(async move {
            ctrl.edit_party_queue(mumina_protocol::WatchPartyQueueRequest::PlayNow {
                entry_id: id as u32,
            })
            .await
        });
    });
    let a = Rc::clone(app);
    p.on_clear_queue(move |id| {
        let ctrl = a.ctrl();
        a.spawn_try(async move {
            ctrl.edit_party_queue(mumina_protocol::WatchPartyQueueRequest::Clear {
                entry_id: id as u32,
            })
            .await
        });
    });
    let a = Rc::clone(app);
    p.on_remove_queued(move |id| {
        let ctrl = a.ctrl();
        let media_id = id as u32;
        a.spawn_try(async move { ctrl.remove_from_watch_party_queue(media_id).await });
    });
}

/// Remember the slider's volume once it rests (`settings.toml` is rewritten on every save).
fn save_party_volume_later(app: &Rc<App>) {
    let timer = slint::Timer::default();
    let weak = Rc::downgrade(app);
    timer.start(slint::TimerMode::SingleShot, VOLUME_SAVE_DELAY, move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        app.st.borrow_mut().media.party_volume_save = None;
        let pct = volume_pct(app.ui.global::<PartyState>().get_volume());
        let ctrl = app.ctrl();
        app.spawn_try(async move { ctrl.set_watch_party_volume(pct).await });
    });
    app.st.borrow_mut().media.party_volume_save = Some(timer);
}

fn volume_pct(v: f32) -> u8 {
    // Slider range 0-100.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pct = v.round().clamp(0.0, 100.0) as u8;
    pct
}

fn ms_u64(ms: f32) -> u64 {
    // Saturating float -> int conversion of a slider position.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let v = ms.max(0.0) as u64;
    v
}

#[allow(clippy::cast_precision_loss)] // Millisecond positions fit f32 for display.
fn ms_f32(ms: u64) -> f32 {
    ms as f32
}

fn control(app: &App, id: u32, cmd: MediaPlayerCommand) {
    if let Err(e) = app.ctrl.media_player_control(id, cmd) {
        app.error(format!("Player: {e}"));
    }
}

pub fn format_clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn time_text(position: u64, duration: Option<u64>) -> String {
    match duration {
        Some(d) => format!("{} / {}", format_clock(position), format_clock(d)),
        None => format_clock(position),
    }
}

/// Start pulling frames of `player_id` into `on_frame`, and polling its status into `on_status`.
fn start_pump(
    app: &Rc<App>,
    player_id: u32,
    on_frame: fn(&App, slint::Image),
    on_status: fn(&App, &MediaPlayerStatus),
) -> Pump {
    let (tx, mut rx) = watch::channel::<Option<Rgba>>(None);
    let task = app.rt.spawn(frame_loop(app.ctrl(), player_id, tx));
    let weak = Rc::downgrade(app);
    let spawned = slint::spawn_local(async move {
        while rx.changed().await.is_ok() {
            let buf = rx.borrow_and_update().clone();
            let (Some(app), Some(buf)) = (weak.upgrade(), buf) else {
                continue;
            };
            on_frame(&app, slint::Image::from_rgba8(buf));
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("could not start the player view: {e}");
    }
    let timer = slint::Timer::default();
    let weak = Rc::downgrade(app);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            if let Some(app) = weak.upgrade()
                && let Ok(status) = app.ctrl.media_player_status(player_id)
            {
                on_status(&app, &status);
            }
        },
    );
    Pump {
        player_id,
        task,
        _status: timer,
    }
}

async fn frame_loop(ctrl: Arc<ClientController>, id: u32, tx: watch::Sender<Option<Rgba>>) {
    let mut after = 0u64;
    loop {
        let c = Arc::clone(&ctrl);
        let pulled = tokio::task::spawn_blocking(move || {
            match c.pull_media_frame(id, after, Duration::from_millis(500)) {
                MediaFramePull::Frame(f) if f.format == DecodedPixelFormat::Rgba => {
                    let buf = rgba_from_bytes(&f.data, u32::from(f.width), u32::from(f.height));
                    Some((f.counter, buf))
                }
                MediaFramePull::Frame(f) => Some((f.counter, None)),
                MediaFramePull::Empty => Some((after, None)),
                MediaFramePull::Gone => None,
            }
        })
        .await
        .ok()
        .flatten();
        let Some((counter, buf)) = pulled else { return };
        after = counter;
        if buf.is_some() && tx.send(buf).is_err() {
            return;
        }
        if tx.is_closed() {
            return;
        }
    }
}

pub fn open_player(app: &Rc<App>, att: &AttachmentMetaDto) {
    close_player(app);
    let m = app.ui.global::<MediaState>();
    m.set_player_title(att.filename.clone().into());
    m.set_player_error(SharedString::new());
    m.set_player_loading(true);
    m.set_player_has_frame(false);
    m.set_player_has_video(att.mime_type.starts_with("video/"));
    m.set_player_frame(slint::Image::default());
    m.set_player_playing(false);
    m.set_player_position(0.0);
    m.set_player_duration(0.0);
    m.set_player_time(SharedString::new());
    m.set_player_can_party(
        app.snapshot()
            .is_some_and(|s| s.current_channel_id.is_some()),
    );
    m.set_player_open(true);
    app.st.borrow_mut().media.player_media = Some(att.media_id.clone());
    let ctrl = app.ctrl();
    let media_id = att.media_id.clone();
    let volume = m.get_player_volume();
    app.spawn(
        async move {
            ctrl.open_media_player(
                &media_id,
                PLAYER_W,
                PLAYER_H,
                DecodedPixelFormat::Rgba,
                true,
            )
            .await
        },
        move |app, res| {
            let m = app.ui.global::<MediaState>();
            m.set_player_loading(false);
            match res {
                Ok(info) => {
                    if !m.get_player_open() {
                        app.ctrl.close_media_player(info.player_id);
                        return;
                    }
                    m.set_player_has_video(info.has_video);
                    if let Some(d) = info.duration_ms {
                        m.set_player_duration(ms_f32(d));
                    }
                    if let Some(e) = info.audio_error {
                        m.set_player_error(format!("Audio unavailable: {e}").into());
                    }
                    let _ = app.ctrl.media_player_control(
                        info.player_id,
                        MediaPlayerCommand::SetVolume {
                            volume: volume / 100.0,
                        },
                    );
                    let pump = start_pump(app, info.player_id, player_frame, player_status);
                    app.st.borrow_mut().media.player = Some(pump);
                }
                Err(e) => m.set_player_error(format!("Cannot play this file: {e}").into()),
            }
        },
    );
}

fn player_frame(app: &App, image: slint::Image) {
    let m = app.ui.global::<MediaState>();
    m.set_player_frame(image);
    m.set_player_has_frame(true);
}

fn player_status(app: &App, s: &MediaPlayerStatus) {
    let m = app.ui.global::<MediaState>();
    m.set_player_playing(s.playing && !s.ended);
    m.set_player_position(ms_f32(s.position_ms));
    if let Some(d) = s.duration_ms {
        m.set_player_duration(ms_f32(d));
    }
    m.set_player_time(time_text(s.position_ms, s.duration_ms).into());
    if let Some(e) = s.error.as_ref().or(s.audio_error.as_ref()) {
        m.set_player_error(e.clone().into());
    }
}

fn close_player(app: &App) {
    let pump = {
        let mut st = app.st.borrow_mut();
        st.media.player_media = None;
        st.media.player.take()
    };
    if let Some(p) = pump {
        app.ctrl.close_media_player(p.player_id);
        p.stop();
    }
    let m = app.ui.global::<MediaState>();
    m.set_player_open(false);
    m.set_player_frame(slint::Image::default());
    m.set_player_has_frame(false);
}

/// Close the player and leave any party (app shutdown).
pub fn close_all(app: &App) {
    close_player(app);
    if let Some(p) = app.st.borrow_mut().media.party.take() {
        p.stop();
    }
}

fn party_action(app: &Rc<App>, action: WatchPartyAction) {
    let ctrl = app.ctrl();
    app.spawn_try(async move { ctrl.watch_party_control(action).await });
}

fn join_party(app: &Rc<App>) {
    if app.st.borrow().media.party_joining {
        return;
    }
    app.st.borrow_mut().media.party_joining = true;
    let p = app.ui.global::<PartyState>();
    p.set_error(SharedString::new());
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            ctrl.join_watch_party(PLAYER_W, PLAYER_H, DecodedPixelFormat::Rgba)
                .await
        },
        |app, res| {
            app.st.borrow_mut().media.party_joining = false;
            let p = app.ui.global::<PartyState>();
            match res {
                Ok(info) => {
                    let _ = app.ctrl.media_player_control(
                        info.player_id,
                        MediaPlayerCommand::SetVolume {
                            volume: p.get_volume() / 100.0,
                        },
                    );
                    p.set_has_video(info.has_video);
                    let old = app.st.borrow_mut().media.party.take();
                    if let Some(old) = old {
                        if old.player_id == info.player_id {
                            app.st.borrow_mut().media.party = Some(old);
                            return;
                        }
                        old.stop();
                    }
                    let pump = start_pump(app, info.player_id, party_frame, party_status);
                    app.st.borrow_mut().media.party = Some(pump);
                    p.set_joined(true);
                }
                Err(e) => {
                    p.set_error(format!("Cannot join: {e}").into());
                    if let Some(snap) = app.snapshot() {
                        sync_party(app, &snap);
                    }
                }
            }
        },
    );
}

fn leave_party(app: &Rc<App>) {
    app.st.borrow_mut().media.party_opted_out = true;
    if let Some(p) = app.st.borrow_mut().media.party.take() {
        p.stop();
    }
    let p = app.ui.global::<PartyState>();
    p.set_joined(false);
    p.set_has_frame(false);
    p.set_frame(slint::Image::default());
    let ctrl = app.ctrl();
    app.spawn(async move { ctrl.leave_watch_party().await }, |_, ()| {});
}

fn party_frame(app: &App, image: slint::Image) {
    let p = app.ui.global::<PartyState>();
    p.set_frame(image);
    p.set_has_frame(true);
}

fn party_status(app: &App, s: &MediaPlayerStatus) {
    let p = app.ui.global::<PartyState>();
    p.set_position(ms_f32(s.position_ms));
    if let Some(d) = s.duration_ms {
        p.set_duration(ms_f32(d));
    }
    p.set_time(time_text(s.position_ms, s.duration_ms).into());
    if let Some(e) = s.error.as_ref() {
        p.set_error(e.clone().into());
    }
}

/// Show the party of our voice channel (auto-joining each new one once).
pub fn sync_party(app: &Rc<App>, snap: &ClientSnapshot) {
    let p = app.ui.global::<PartyState>();
    let party = crate::view::is_connected(snap)
        .then(|| {
            snap.current_channel_id
                .and_then(|ch| snap.watch_parties.iter().find(|w| w.channel_id == ch))
        })
        .flatten();
    let Some(party) = party else {
        if p.get_active() {
            p.set_active(false);
            p.set_joined(false);
            p.set_has_frame(false);
            p.set_frame(slint::Image::default());
            p.set_queue(ModelRc::default());
            app.st.borrow_mut().media.party_opted_out = false;
            app.st.borrow_mut().media.party_auto_joined = None;
            if let Some(pump) = app.st.borrow_mut().media.party.take() {
                pump.stop();
            }
        }
        return;
    };
    if !p.get_active() {
        // A party appeared: start from the remembered volume.
        p.set_volume(f32::from(snap.settings.watch_party_volume_pct));
    }
    p.set_active(true);
    p.set_queue(ModelRc::new(VecModel::from(
        party
            .queue
            .iter()
            .map(|item| PartyQueueRow {
                entry_id: item.entry_id as i32,
                title: item.media.filename.clone().into(),
                added_by: item.added_by_nickname.clone().into(),
            })
            .collect::<Vec<_>>(),
    )));
    p.set_title(party.media.filename.clone().into());
    p.set_current_entry(party.entry_id as i32);
    let ready = party.viewers.iter().filter(|(_, r)| *r).count();
    p.set_host(
        format!(
            "{} · {ready} ready · {} buffering",
            party.host_nickname,
            party.viewers.len() - ready
        )
        .into(),
    );
    p.set_is_host(snap.session_id == Some(party.host_session_id));
    p.set_playing(party.playing);
    if let Some(d) = party.duration_ms {
        p.set_duration(ms_f32(d));
    }
    let joined = snap
        .watch_party_player
        .as_ref()
        .is_some_and(|w| w.channel_id == party.channel_id && w.entry_id == party.entry_id);
    if !joined || app.st.borrow().media.party.is_none() {
        p.set_position(ms_f32(party.position_ms));
        p.set_time(time_text(party.position_ms, party.duration_ms).into());
    }
    let auto = {
        let st = app.st.borrow();
        st.media.party_auto_joined != Some(party.entry_id)
    };
    let opted_out = app.st.borrow().media.party_opted_out;
    if app.st.borrow().media.party_joining {
        return;
    }
    if auto && !joined {
        p.set_duration(ms_f32(party.duration_ms.unwrap_or_default()));
        p.set_has_frame(false);
        p.set_joined(false);
        if let Some(old) = app.st.borrow_mut().media.party.take() {
            old.stop();
        }
    }
    if auto && !joined && !opted_out {
        app.st.borrow_mut().media.party_auto_joined = Some(party.entry_id);
        join_party(app);
    } else if auto {
        app.st.borrow_mut().media.party_auto_joined = Some(party.entry_id);
    }
}

#[cfg(test)]
mod tests {
    use super::format_clock;

    #[test]
    fn clock() {
        assert_eq!(format_clock(0), "0:00");
        assert_eq!(format_clock(61_500), "1:01");
        assert_eq!(format_clock(3_661_000), "1:01:01");
    }
}
