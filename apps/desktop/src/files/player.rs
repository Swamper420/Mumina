//! In-window media player (video theater overlay + docked audio bar) and image viewer for the
//! Files window. Playback stays inside the Files window and streams chunks directly from the
//! server without loading multi-gigabyte files into RAM.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::{
    ClientController, DecodedPixelFormat, MediaFramePull, MediaPlayerCommand, MediaPlayerStatus,
    SharedFileView,
};
use slint::SharedString;
use tokio::sync::watch;

use super::{FilesUi, view};
use crate::app::App;
use crate::chat::format_bytes;
use crate::media::format_clock;
use crate::pixels::{self, Rgba, rgba_from_bytes};

const PLAYER_W: u16 = 1280;
const PLAYER_H: u16 = 720;
const FULL_IMAGE_W: u32 = 2560;
const FULL_IMAGE_H: u32 = 1600;
const MAX_VIEWER_IMAGE_BYTES: u64 = 50 * 1024 * 1024;

/// Running frame + status pump for the Files window's active media player.
pub struct FilesPump {
    pub player_id: u32,
    task: tokio::task::JoinHandle<()>,
    _status: slint::Timer,
}

impl FilesPump {
    fn stop(self) {
        self.task.abort();
    }
}

#[derive(Default)]
pub struct ViewerState {
    pub pump: Option<FilesPump>,
    pub player_media: Option<String>,
    pub player_seq: u64,
    pub viewer_media: Option<String>,
    pub viewer_seq: u64,
}

fn ms_u64(ms: f32) -> u64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let v = ms.max(0.0) as u64;
    v
}

#[allow(clippy::cast_precision_loss)]
fn ms_f32(ms: u64) -> f32 {
    ms as f32
}

fn time_text(position: u64, duration: Option<u64>) -> String {
    match duration {
        Some(d) => format!("{} / {}", format_clock(position), format_clock(d)),
        None => format_clock(position),
    }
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
pub fn open_image(app: &Rc<App>, ui: &Rc<FilesUi>, file: &SharedFileView) {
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

pub fn step_image(app: &Rc<App>, ui: &Rc<FilesUi>, delta: i32) {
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
pub fn open_media(app: &Rc<App>, ui: &Rc<FilesUi>, file: &SharedFileView) {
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
    let me = Rc::clone(ui);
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

pub fn close_media(app: &App, ui: &FilesUi) {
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

pub fn close_all(app: &App, ui: &FilesUi) {
    close_image(ui);
    close_media(app, ui);
}

pub fn play_pause(app: &App, ui: &FilesUi) {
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

pub fn seek(app: &App, ui: &FilesUi, ms: f32) {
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

pub fn seek_relative(app: &App, ui: &FilesUi, delta_ms: f32) {
    let fs = ui.state();
    let duration = fs.get_player_duration();
    let next = (fs.get_player_position() + delta_ms).clamp(0.0, duration.max(0.0));
    seek(app, ui, next);
}

pub fn set_volume(app: &App, ui: &FilesUi, volume_pct: f32) {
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

pub fn step_media(app: &Rc<App>, ui: &Rc<FilesUi>, delta: i32) {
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

fn control(app: &App, ui: &FilesUi, id: u32, cmd: MediaPlayerCommand) {
    if let Err(e) = app.ctrl.media_player_control(id, cmd) {
        ui.state().set_player_error(format!("Player: {e}").into());
    }
}

fn start_pump(app: &Rc<App>, ui: &Rc<FilesUi>, player_id: u32) -> FilesPump {
    let (tx, mut rx) = watch::channel::<Option<Rgba>>(None);
    let task = app.rt.spawn(frame_loop(app.ctrl(), player_id, tx));
    let weak_ui = Rc::downgrade(ui);
    let spawned = slint::spawn_local(async move {
        while rx.changed().await.is_ok() {
            let buf = rx.borrow_and_update().clone();
            let (Some(ui), Some(buf)) = (weak_ui.upgrade(), buf) else {
                continue;
            };
            let fs = ui.state();
            fs.set_player_frame(slint::Image::from_rgba8(buf));
            fs.set_player_has_frame(true);
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("could not start Files media player frame loop: {e}");
    }

    let timer = slint::Timer::default();
    let weak_app = Rc::downgrade(app);
    let weak_ui = Rc::downgrade(ui);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            if let (Some(app), Some(ui)) = (weak_app.upgrade(), weak_ui.upgrade())
                && let Ok(status) = app.ctrl.media_player_status(player_id)
            {
                apply_status(&ui, &status);
            }
        },
    );

    FilesPump {
        player_id,
        task,
        _status: timer,
    }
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
