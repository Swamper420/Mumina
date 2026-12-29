//! In-window media player (video theater overlay + docked audio bar) and image viewer for the
//! Files window. Playback stays inside the Files window and streams chunks directly from the
//! server without loading multi-gigabyte files into RAM.

use std::rc::Rc;

use mumina_client_core::{MediaPlayerCommand, MediaPlayerStatus, SharedFileView};
use slint::SharedString;

use super::{FilesUi, view};
use crate::app::FilesPresenter;
use crate::media_pump::{MediaPump, ms_f32, ms_u64, seek_relative_pos, time_text};
use crate::pixels::{self, FULL_IMAGE_H, FULL_IMAGE_W};
use crate::ui_util::format_bytes;

const MAX_VIEWER_IMAGE_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Default)]
pub struct ViewerState {
    pub pump: Option<MediaPump>,
    pub player_media: Option<String>,
    pub player_seq: u64,
    pub viewer_media: Option<String>,
    pub viewer_seq: u64,
}

fn file_subtitle(ui: &FilesUi, file: &SharedFileView) -> String {
    format!(
        "{} · {} · #{}",
        format_bytes(file.byte_len),
        file.uploader_nickname,
        ui.channel_name(file.channel_id)
    )
}

/// Find neighboring files of the same media family in the currently visible filtered list.
fn neighbors(
    ui: &FilesUi,
    id: &str,
    pred: impl Fn(i32) -> bool,
) -> (Option<String>, Option<String>) {
    let l = ui.local.borrow();
    let Some(view_data) = &l.view else {
        return (None, None);
    };
    let matching: Vec<&str> = l
        .shown
        .iter()
        .filter(|candidate| {
            view_data
                .files
                .iter()
                .find(|f| f.media_id == **candidate)
                .is_some_and(|f| pred(view::kind_of(&f.mime_type, &f.filename)))
        })
        .map(String::as_str)
        .collect();
    let Some(idx) = matching.iter().position(|m| *m == id) else {
        return (None, None);
    };
    let prev = idx
        .checked_sub(1)
        .and_then(|i| matching.get(i))
        .map(|s| (*s).to_string());
    let next = matching.get(idx + 1).map(|s| (*s).to_string());
    (prev, next)
}

/// Open an image right inside the Files window's full-window viewer.
pub fn open_image(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, file: &SharedFileView) {
    if file.byte_len > MAX_VIEWER_IMAGE_BYTES {
        super::actions::save_by_id(app, ui, &file.media_id);
        return;
    }
    // Pause any active video overlay so the image viewer takes center stage cleanly.
    if ui.state().get_player_open() && ui.state().get_player_is_video() {
        close_media(app, ui);
    }

    let seq = {
        let mut l = ui.local.borrow_mut();
        l.viewer.viewer_seq = l.viewer.viewer_seq.wrapping_add(1);
        l.viewer.viewer_media = Some(file.media_id.clone());
        l.viewer.viewer_seq
    };
    let (prev, next) = neighbors(ui, &file.media_id, |k| k == view::IMAGE);

    let fs = ui.state();
    ui.choose(app, &file.media_id, false, false);
    ui.record(&file.media_id);
    fs.set_viewer_id(file.media_id.clone().into());
    fs.set_viewer_title(file.filename.clone().into());
    fs.set_viewer_subtitle(file_subtitle(ui, file).into());
    fs.set_viewer_in_chat(file.message_id.is_some());
    fs.set_viewer_has_prev(prev.is_some());
    fs.set_viewer_has_next(next.is_some());
    fs.set_viewer_error(SharedString::new());
    fs.set_viewer_loading(true);
    fs.set_viewer_image(slint::Image::default());
    fs.set_viewer_open(true);
    ui.render_details();

    let ctrl = app.ctrl();
    let media_id = file.media_id.clone();
    let me = Rc::clone(ui);
    app.spawn(
        async move {
            let media = ctrl
                .download_media_bytes(&media_id)
                .await
                .map_err(|e| e.to_string())?;
            tokio::task::spawn_blocking(move || {
                pixels::decode_image(&media.bytes, FULL_IMAGE_W, FULL_IMAGE_H)
            })
            .await
            .map_err(|e| e.to_string())?
        },
        move |_, res| {
            if me.local.borrow().viewer.viewer_seq != seq {
                return;
            }
            let fs = me.state();
            fs.set_viewer_loading(false);
            match res {
                Ok(buf) => fs.set_viewer_image(slint::Image::from_rgba8(buf)),
                Err(e) => fs.set_viewer_error(format!("Could not open image: {e}").into()),
            }
        },
    );
}

pub fn close_image(ui: &FilesUi) {
    {
        let mut l = ui.local.borrow_mut();
        l.viewer.viewer_seq = l.viewer.viewer_seq.wrapping_add(1);
        l.viewer.viewer_media = None;
    }
    let fs = ui.state();
    fs.set_viewer_open(false);
    fs.set_viewer_loading(false);
    fs.set_viewer_image(slint::Image::default());
    fs.set_viewer_error(SharedString::new());
}

pub fn step_image(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, delta: i32) {
    let current = ui.local.borrow().viewer.viewer_media.clone();
    let Some(id) = current else { return };
    let (prev, next) = neighbors(ui, &id, |k| k == view::IMAGE);
    let target = if delta < 0 { prev } else { next };
    if let Some(target_id) = target
        && let Some(file) = ui.file(&target_id)
    {
        open_image(app, ui, &file);
    }
}

/// Play a video or audio file right inside the Files window using streaming chunked playback.
pub fn open_media(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, file: &SharedFileView) {
    close_image(ui);
    close_media(app, ui);

    let is_video = view::kind_of(&file.mime_type, &file.filename) == view::VIDEO;
    let seq = {
        let mut l = ui.local.borrow_mut();
        l.viewer.player_seq = l.viewer.player_seq.wrapping_add(1);
        l.viewer.player_media = Some(file.media_id.clone());
        l.viewer.player_seq
    };
    let (prev, next) = neighbors(ui, &file.media_id, |k| {
        if is_video {
            k == view::VIDEO
        } else {
            k == view::AUDIO
        }
    });

    let fs = ui.state();
    ui.choose(app, &file.media_id, false, false);
    ui.record(&file.media_id);
    fs.set_player_id(file.media_id.clone().into());
    fs.set_player_title(file.filename.clone().into());
    fs.set_player_subtitle(file_subtitle(ui, file).into());
    fs.set_player_is_video(is_video);
    fs.set_player_in_chat(file.message_id.is_some());
    fs.set_player_has_prev(prev.is_some());
    fs.set_player_has_next(next.is_some());
    fs.set_player_error(SharedString::new());
    fs.set_player_loading(true);
    fs.set_player_has_frame(false);
    fs.set_player_frame(slint::Image::default());
    fs.set_player_playing(false);
    fs.set_player_position(0.0);
    fs.set_player_duration(0.0);
    fs.set_player_time(SharedString::new());
    fs.set_player_open(true);
    ui.render_details();

    let ctrl = app.ctrl();
    let media_id = file.media_id.clone();
    let volume = fs.get_player_volume();
    let target = crate::media_pump::target(
        ui.viewers(app).route(),
        (fs.get_video_width(), fs.get_video_height()),
    );
    let me = Rc::clone(ui);
    app.spawn(
        async move {
            ctrl.open_media_player(
                &media_id,
                target.max_width,
                target.max_height,
                target.format,
                true,
            )
            .await
        },
        move |app, res| {
            if me.local.borrow().viewer.player_seq != seq || !me.state().get_player_open() {
                if let Ok(info) = res {
                    app.ctrl.close_media_player(info.player_id);
                }
                return;
            }
            let fs = me.state();
            fs.set_player_loading(false);
            match res {
                Ok(info) => {
                    fs.set_player_is_video(info.has_video);
                    if let Some(d) = info.duration_ms {
                        fs.set_player_duration(ms_f32(d));
                    }
                    if let Some(e) = info.audio_error {
                        fs.set_player_error(format!("Audio unavailable: {e}").into());
                    }
                    let _ = app.ctrl.media_player_control(
                        info.player_id,
                        MediaPlayerCommand::SetVolume {
                            volume: volume / 100.0,
                        },
                    );
                    let pump = start_pump(app, &me, info.player_id);
                    me.local.borrow_mut().viewer.pump = Some(pump);
                }
                Err(e) => fs.set_player_error(format!("Cannot play this file: {e}").into()),
            }
        },
    );
}

pub fn close_media(app: &FilesPresenter, ui: &FilesUi) {
    let pump = {
        let mut l = ui.local.borrow_mut();
        l.viewer.player_seq = l.viewer.player_seq.wrapping_add(1);
        l.viewer.player_media = None;
        l.viewer.pump.take()
    };
    if let Some(p) = pump {
        app.ctrl.close_media_player(p.player_id);
        p.stop();
    }
    let fs = ui.state();
    fs.set_player_open(false);
    fs.set_player_loading(false);
    fs.set_player_playing(false);
    fs.set_player_has_frame(false);
    fs.set_player_frame(slint::Image::default());
    fs.set_player_error(SharedString::new());
}

pub fn close_all(app: &FilesPresenter, ui: &FilesUi) {
    close_image(ui);
    close_media(app, ui);
}

pub fn play_pause(app: &FilesPresenter, ui: &FilesUi) {
    let id = ui.local.borrow().viewer.pump.as_ref().map(|p| p.player_id);
    let Some(id) = id else { return };
    let playing = ui.state().get_player_playing();
    let cmd = if playing {
        MediaPlayerCommand::Pause
    } else {
        MediaPlayerCommand::Play
    };
    control(app, ui, id, cmd);
}

pub fn seek(app: &FilesPresenter, ui: &FilesUi, ms: f32) {
    let id = ui.local.borrow().viewer.pump.as_ref().map(|p| p.player_id);
    if let Some(id) = id {
        control(
            app,
            ui,
            id,
            MediaPlayerCommand::Seek {
                position_ms: ms_u64(ms),
            },
        );
    }
}

pub fn seek_relative(app: &FilesPresenter, ui: &FilesUi, delta_ms: f32) {
    let fs = ui.state();
    let next = seek_relative_pos(fs.get_player_position(), fs.get_player_duration(), delta_ms);
    seek(app, ui, next);
}

pub fn set_volume(app: &FilesPresenter, ui: &FilesUi, volume_pct: f32) {
    ui.state().set_player_volume(volume_pct);
    let id = ui.local.borrow().viewer.pump.as_ref().map(|p| p.player_id);
    if let Some(id) = id {
        control(
            app,
            ui,
            id,
            MediaPlayerCommand::SetVolume {
                volume: volume_pct / 100.0,
            },
        );
    }
}

pub fn step_media(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, delta: i32) {
    let current = ui.local.borrow().viewer.player_media.clone();
    let Some(id) = current else { return };
    let is_video = ui.state().get_player_is_video();
    let (prev, next) = neighbors(ui, &id, |k| {
        if is_video {
            k == view::VIDEO
        } else {
            k == view::AUDIO
        }
    });
    let target = if delta < 0 { prev } else { next };
    if let Some(target_id) = target
        && let Some(file) = ui.file(&target_id)
    {
        open_media(app, ui, &file);
    }
}

/// Update prev/next button visibility when filters or file lists change while a viewer is open.
pub fn refresh_nav(ui: &FilesUi) {
    let fs = ui.state();
    if fs.get_viewer_open()
        && let Some(id) = ui.local.borrow().viewer.viewer_media.clone()
    {
        let (prev, next) = neighbors(ui, &id, |k| k == view::IMAGE);
        fs.set_viewer_has_prev(prev.is_some());
        fs.set_viewer_has_next(next.is_some());
        if let Some(f) = ui.file(&id) {
            fs.set_viewer_in_chat(f.message_id.is_some());
        }
    }
    if fs.get_player_open()
        && let Some(id) = ui.local.borrow().viewer.player_media.clone()
    {
        let is_video = fs.get_player_is_video();
        let (prev, next) = neighbors(ui, &id, |k| {
            if is_video {
                k == view::VIDEO
            } else {
                k == view::AUDIO
            }
        });
        fs.set_player_has_prev(prev.is_some());
        fs.set_player_has_next(next.is_some());
        if let Some(f) = ui.file(&id) {
            fs.set_player_in_chat(f.message_id.is_some());
        }
    }
}

fn control(app: &FilesPresenter, ui: &FilesUi, id: u32, cmd: MediaPlayerCommand) {
    if let Err(e) = app.ctrl.media_player_control(id, cmd) {
        ui.state().set_player_error(format!("Player: {e}").into());
    }
}

fn start_pump(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, player_id: u32) -> MediaPump {
    let weak_size = Rc::downgrade(ui);
    let weak_f = Rc::downgrade(ui);
    let weak_s = Rc::downgrade(ui);
    MediaPump::start(
        app,
        player_id,
        ui.viewers(app),
        move || {
            let Some(ui) = weak_size.upgrade() else {
                return (0, 0);
            };
            let fs = ui.state();
            (fs.get_video_width(), fs.get_video_height())
        },
        move |img| {
            if let Some(ui) = weak_f.upgrade() {
                let fs = ui.state();
                fs.set_player_has_frame(img.size().width > 0);
                fs.set_player_frame(img);
            }
        },
        move |status| {
            if let Some(ui) = weak_s.upgrade() {
                apply_status(&ui, status);
            }
        },
    )
}

fn apply_status(ui: &FilesUi, s: &MediaPlayerStatus) {
    let fs = ui.state();
    fs.set_player_playing(s.playing && !s.ended);
    fs.set_player_position(ms_f32(s.position_ms));
    if let Some(d) = s.duration_ms {
        fs.set_player_duration(ms_f32(d));
    }
    fs.set_player_time(time_text(s.position_ms, s.duration_ms).into());
    if let Some(e) = s.error.as_ref().or(s.audio_error.as_ref()) {
        fs.set_player_error(e.clone().into());
    }
}
