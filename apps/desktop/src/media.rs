//! Native attachment player and the watch-party panel. Both draw frames from a core
//! `MediaPlayerHub` player (FFmpeg decode, `cpal` audio as the master clock).

use std::rc::Rc;
use std::time::Duration;

use mumina_client_core::{
    AttachmentMetaDto, ClientError, ClientSnapshot, DecodeTarget, MediaPlayerCommand,
    MediaPlayerInfo, MediaPlayerStatus, WatchPartyAction,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::MainPresenter;
use crate::media_pump::{MediaPump, ms_f32, ms_u64, seek_relative_pos, time_text};
use crate::{MediaState, PartyQueueRow, PartyState};

/// Wait this long after the volume slider stops before writing `settings.toml`.
const VOLUME_SAVE_DELAY: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct MediaUi {
    pub pending: Vec<crate::staged::Pending>,
    /// Send was pressed while a video was still being converted.
    pub send_when_ready: bool,
    pub photo_editor: Option<crate::photo_editor::Session>,
    /// Colours and sizes from the last photo.
    pub photo_styles: Option<mumina_photo::Styles>,
    pub video_editor: Option<crate::video_editor::Session>,
    pub lightbox_media: Option<String>,
    pub share: crate::share::ShareUi,
    player: Option<MediaPump>,
    player_media: Option<String>,
    party: Option<MediaPump>,
    /// Media id of the party we last joined automatically (leaving keeps us out of it).
    party_auto_joined: Option<u32>,
    party_joining: bool,
    /// Left the party with its close button: its next queued clips don't auto-join either.
    party_opted_out: bool,
    party_volume_save: Option<slint::Timer>,
}

pub fn install(app: &Rc<MainPresenter>) {
    let m = app.ui.global::<MediaState>();
    let a = Rc::clone(app);
    m.on_play_pause(move || {
        let st = a.model.st.borrow();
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
        let id = a
            .model
            .st
            .borrow()
            .media
            .player
            .as_ref()
            .map(|p| p.player_id);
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
        let id = a
            .model
            .st
            .borrow()
            .media
            .player
            .as_ref()
            .map(|p| p.player_id);
        let Some(id) = id else { return };
        let m = a.ui.global::<MediaState>();
        let next = seek_relative_pos(m.get_player_position(), m.get_player_duration(), delta_ms);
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
        let id = a
            .model
            .st
            .borrow()
            .media
            .player
            .as_ref()
            .map(|p| p.player_id);
        if let Some(id) = id {
            control(&a, id, MediaPlayerCommand::SetVolume { volume: v / 100.0 });
        }
    });
    let a = Rc::clone(app);
    m.on_close_player(move || close_player(&a));
    let a = Rc::clone(app);
    m.on_party_from_player(move || {
        let media = a.model.st.borrow().media.player_media.clone();
        close_player(&a);
        if let Some(media) = media {
            let ctrl = a.ctrl();
            a.spawn_try(async move { ctrl.watch_together(media).await });
        }
    });

    let p = app.ui.global::<PartyState>();
    let a = Rc::clone(app);
    p.on_join(move || {
        a.model.st.borrow_mut().media.party_auto_joined = None;
        a.model.st.borrow_mut().media.party_opted_out = false;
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
        let id = a
            .model
            .st
            .borrow()
            .media
            .party
            .as_ref()
            .map(|p| p.player_id);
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
fn save_party_volume_later(app: &Rc<MainPresenter>) {
    let timer = slint::Timer::default();
    let weak = Rc::downgrade(app);
    timer.start(slint::TimerMode::SingleShot, VOLUME_SAVE_DELAY, move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        app.model.st.borrow_mut().media.party_volume_save = None;
        let pct = volume_pct(app.ui.global::<PartyState>().get_volume());
        let ctrl = app.ctrl();
        app.spawn_try(async move { ctrl.set_watch_party_volume(pct).await });
    });
    app.model.st.borrow_mut().media.party_volume_save = Some(timer);
}

fn volume_pct(v: f32) -> u8 {
    // Slider range 0-100.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pct = v.round().clamp(0.0, 100.0) as u8;
    pct
}

fn control(app: &MainPresenter, id: u32, cmd: MediaPlayerCommand) {
    if let Err(e) = app.ctrl.media_player_control(id, cmd) {
        app.error(format!("Player: {e}"));
    }
}

/// Start pulling frames of `player_id` into `on_frame`, and polling its status into `on_status`.
fn start_pump(
    app: &Rc<MainPresenter>,
    player_id: u32,
    party: bool,
    on_frame: fn(&MainPresenter, slint::Image),
    on_status: fn(&MainPresenter, &MediaPlayerStatus),
) -> MediaPump {
    let weak_size = Rc::downgrade(app);
    let weak_f = Rc::downgrade(app);
    let weak_s = Rc::downgrade(app);
    MediaPump::start(
        app,
        player_id,
        app.main_viewers(),
        move || {
            let Some(app) = weak_size.upgrade() else {
                return (0, 0);
            };
            if party {
                let p = app.ui.global::<PartyState>();
                (p.get_video_width(), p.get_video_height())
            } else {
                let m = app.ui.global::<MediaState>();
                (m.get_video_width(), m.get_video_height())
            }
        },
        move |img| {
            if let Some(app) = weak_f.upgrade() {
                on_frame(&app, img);
            }
        },
        move |status| {
            if let Some(app) = weak_s.upgrade() {
                on_status(&app, status);
            }
        },
    )
}

pub fn open_player(app: &Rc<MainPresenter>, att: &AttachmentMetaDto) {
    let ctrl = app.ctrl();
    let id = att.media_id.clone();
    let can_party = app
        .snapshot()
        .is_some_and(|s| s.current_channel_id.is_some());
    play(
        app,
        &att.filename,
        &att.mime_type,
        can_party,
        move |t| async move {
            ctrl.open_media_player(&id, t.max_width, t.max_height, t.format, true)
                .await
        },
    );
    app.model.st.borrow_mut().media.player_media = Some(att.media_id.clone());
}

/// Play a file that is about to be sent.
pub fn open_staged(app: &Rc<MainPresenter>, file: crate::staged::Upload) {
    let ctrl = app.ctrl();
    let (name, mime) = (file.name.clone(), file.mime.clone());
    play(app, &name, &mime, false, move |t| async move {
        // `file` is held until the player has opened it: an edited video goes with its last copy.
        let path = file.source.path().map(std::path::Path::to_owned);
        let path = path.ok_or_else(|| ClientError::MediaError("it is not a file".into()))?;
        ctrl.open_local_media_player(path, t.max_width, t.max_height, t.format, true)
            .await
    });
}

fn play<F>(
    app: &Rc<MainPresenter>,
    name: &str,
    mime: &str,
    can_party: bool,
    open: impl FnOnce(DecodeTarget) -> F,
) where
    F: Future<Output = Result<MediaPlayerInfo, ClientError>> + Send + 'static,
{
    close_player(app);
    let m = app.ui.global::<MediaState>();
    m.set_player_title(name.into());
    m.set_player_error(SharedString::new());
    m.set_player_loading(true);
    m.set_player_has_frame(false);
    m.set_player_has_video(mime.starts_with("video/"));
    m.set_player_frame(slint::Image::default());
    m.set_player_playing(false);
    m.set_player_position(0.0);
    m.set_player_duration(0.0);
    m.set_player_time(SharedString::new());
    m.set_player_can_party(can_party);
    m.set_player_open(true);
    let volume = m.get_player_volume();
    let target = crate::media_pump::target(
        app.model.viewers.route(),
        (m.get_video_width(), m.get_video_height()),
    );
    app.spawn(open(target), move |app, res| {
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
                let pump = start_pump(app, info.player_id, false, player_frame, player_status);
                app.model.st.borrow_mut().media.player = Some(pump);
            }
            Err(e) => m.set_player_error(format!("Cannot play this file: {e}").into()),
        }
    });
}

fn player_frame(app: &MainPresenter, image: slint::Image) {
    let m = app.ui.global::<MediaState>();
    m.set_player_has_frame(image.size().width > 0);
    m.set_player_frame(image);
}

fn player_status(app: &MainPresenter, s: &MediaPlayerStatus) {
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

fn close_player(app: &MainPresenter) {
    let pump = {
        let mut st = app.model.st.borrow_mut();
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
pub fn close_all(app: &MainPresenter) {
    close_player(app);
    if let Some(p) = app.model.st.borrow_mut().media.party.take() {
        p.stop();
    }
}

fn party_action(app: &Rc<MainPresenter>, action: WatchPartyAction) {
    let ctrl = app.ctrl();
    app.spawn_try(async move { ctrl.watch_party_control(action).await });
}

fn join_party(app: &Rc<MainPresenter>) {
    if app.model.st.borrow().media.party_joining {
        return;
    }
    app.model.st.borrow_mut().media.party_joining = true;
    let p = app.ui.global::<PartyState>();
    p.set_error(SharedString::new());
    let target = crate::media_pump::target(
        app.model.viewers.route(),
        (p.get_video_width(), p.get_video_height()),
    );
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            ctrl.join_watch_party(target.max_width, target.max_height, target.format)
                .await
        },
        |app, res| {
            app.model.st.borrow_mut().media.party_joining = false;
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
                    let old = app.model.st.borrow_mut().media.party.take();
                    if let Some(old) = old {
                        if old.player_id == info.player_id {
                            app.model.st.borrow_mut().media.party = Some(old);
                            return;
                        }
                        old.stop();
                    }
                    let pump = start_pump(app, info.player_id, true, party_frame, party_status);
                    app.model.st.borrow_mut().media.party = Some(pump);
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

fn leave_party(app: &Rc<MainPresenter>) {
    app.model.st.borrow_mut().media.party_opted_out = true;
    if let Some(p) = app.model.st.borrow_mut().media.party.take() {
        p.stop();
    }
    let p = app.ui.global::<PartyState>();
    p.set_joined(false);
    p.set_has_frame(false);
    p.set_frame(slint::Image::default());
    let ctrl = app.ctrl();
    app.spawn(async move { ctrl.leave_watch_party().await }, |_, ()| {});
}

fn party_frame(app: &MainPresenter, image: slint::Image) {
    let p = app.ui.global::<PartyState>();
    p.set_has_frame(image.size().width > 0);
    p.set_frame(image);
}

fn party_status(app: &MainPresenter, s: &MediaPlayerStatus) {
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
pub fn sync_party(app: &Rc<MainPresenter>, snap: &ClientSnapshot) {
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
            app.model.st.borrow_mut().media.party_opted_out = false;
            app.model.st.borrow_mut().media.party_auto_joined = None;
            if let Some(pump) = app.model.st.borrow_mut().media.party.take() {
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
    if !joined || app.model.st.borrow().media.party.is_none() {
        p.set_position(ms_f32(party.position_ms));
        p.set_time(time_text(party.position_ms, party.duration_ms).into());
    }
    let auto = {
        let st = app.model.st.borrow();
        st.media.party_auto_joined != Some(party.entry_id)
    };
    let opted_out = app.model.st.borrow().media.party_opted_out;
    if app.model.st.borrow().media.party_joining {
        return;
    }
    if auto && !joined {
        p.set_duration(ms_f32(party.duration_ms.unwrap_or_default()));
        p.set_has_frame(false);
        p.set_joined(false);
        if let Some(old) = app.model.st.borrow_mut().media.party.take() {
            old.stop();
        }
    }
    if auto && !joined && !opted_out {
        app.model.st.borrow_mut().media.party_auto_joined = Some(party.entry_id);
        join_party(app);
    } else if auto {
        app.model.st.borrow_mut().media.party_auto_joined = Some(party.entry_id);
    }
}

#[cfg(test)]
mod tests {
    use crate::ui_util::format_clock;

    #[test]
    fn clock() {
        assert_eq!(format_clock(0), "0:00");
        assert_eq!(format_clock(61_500), "1:01");
        assert_eq!(format_clock(3_661_000), "1:01:01");
    }
}
