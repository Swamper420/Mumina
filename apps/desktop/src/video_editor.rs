//! The video editor's window: a player for the part that stays, the choices, and what they come
//! to. The conversion starts when it closes and runs on the attachment (`staged::convert`).

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use mumina_client_core::video_edit::{self, EditableVideo};
use mumina_client_core::{Fidelity, MediaPlayerCommand, Plan, Size, VideoPlan, Wish};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use tokio::sync::mpsc;

use crate::VideoEditState;
use crate::app::MainPresenter;
use crate::chat::format_bytes;
use crate::media_pump::{MediaPump, ms_f32, ms_u64};
use crate::staged::{self, Edit};

mod cutting;

use crate::editors::History;
use cutting::Choice;

const STRIP: usize = 12;
/// Often enough to stop at the end of the part that stays.
const POLL: Duration = Duration::from_millis(40);
const MB: u64 = 1_000_000;

pub struct Session {
    id: u64,
    video: Rc<EditableVideo>,
    /// `None`: as it is.
    sizes: Vec<Option<u16>>,
    limit: Option<u64>,
    history: History<Choice>,
    pump: Option<MediaPump>,
    /// The player was sent here and may still say where it was before.
    sought: Option<(u64, Instant)>,
    strip_stop: Arc<AtomicBool>,
    _poll: slint::Timer,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.strip_stop.store(true, Ordering::Relaxed);
    }
}

pub fn install(app: &Rc<MainPresenter>) {
    let state = app.ui.global::<VideoEditState>();
    let a = Rc::clone(app);
    state.on_play_pause(move || play_pause(&a));
    let a = Rc::clone(app);
    state.on_seek(move |ms| {
        control(&a, MediaPlayerCommand::Pause);
        seek(&a, ms_u64(ms));
    });
    let a = Rc::clone(app);
    state.on_changed(move || show(&a));
    let a = Rc::clone(app);
    state.on_done(move || done(&a));
    let a = Rc::clone(app);
    state.on_discard(move || close(&a));
    let a = Rc::clone(app);
    state.on_cancel(move || {
        let changed = {
            let st = a.model.st.borrow();
            let state = a.ui.global::<VideoEditState>();
            st.media
                .video_editor
                .as_ref()
                .is_some_and(|s| s.history.is_changed_to(&Choice::read(&state)))
        };
        if changed {
            a.ui.global::<VideoEditState>().set_confirm_open(true);
        } else {
            close(&a);
        }
    });
    cutting::install(app);
}

/// Open the staged video `id`, with what was chosen before. `smaller`: start with a size that
/// fits the server and saves room.
pub fn open(app: &Rc<MainPresenter>, id: u64, smaller: bool) {
    let found = staged::with(app, id, |p| {
        let (file, edit) = p.unedited();
        let chosen = match edit {
            Some(&Edit::Video { wish, compatible }) => Some((wish, compatible)),
            _ => None,
        };
        Some((p.video()?, file.name.clone(), chosen))
    });
    let Some((video, name, chosen)) = found.flatten() else {
        return;
    };
    close(app);
    let limit = app.snapshot().and_then(|s| s.max_upload_bytes);
    let mut sizes = Vec::new();
    if video.source.can_keep_video() {
        sizes.push(None);
    }
    if video.codec.is_some() {
        sizes.extend(video.sizes().into_iter().map(Some));
    }
    let state = app.ui.global::<VideoEditState>();
    let duration = video.source.duration_ms;
    state.set_name(name.into());
    state.set_error(SharedString::new());
    state.set_loading(true);
    state.set_has_frame(false);
    state.set_frame(slint::Image::default());
    state.set_playing(false);
    state.set_position(0.0);
    state.set_duration(ms_f32(duration));
    state.set_least(ms_f32(duration.min(500)));
    state.set_strip(ModelRc::new(VecModel::from(vec![
        slint::Image::default();
        STRIP
    ])));
    state.set_has_sound(video.source.audio_codec.is_some());
    state.set_can_choose_codec(video.codec == Some(mumina_client_core::VideoFormat::Hevc));
    let labels = size_labels(&sizes, &video);
    state.set_sizes(ModelRc::new(VecModel::from(labels)));
    let (wish, compatible) = chosen.unwrap_or((first_choice(&video, limit, smaller), false));
    fill_in(&state, &wish, compatible, &sizes, duration);
    if !matches!(wish.size, Size::Under(_)) {
        let mb = limit.map_or(u64::MAX, |l| l / MB).min(100);
        let half = (video.source.bytes / 2 / MB).max(1);
        state.set_limit_mb(half.min(mb).to_string().into());
    }
    state.set_confirm_open(false);
    state.set_keys_open(false);
    state.set_can_undo(false);
    state.set_can_redo(false);
    state.set_open(true);

    let poll = slint::Timer::default();
    let weak = Rc::downgrade(app);
    poll.start(slint::TimerMode::Repeated, POLL, move || {
        if let Some(app) = weak.upgrade() {
            watch(&app);
        }
    });
    let strip_stop = Arc::new(AtomicBool::new(false));
    app.model.st.borrow_mut().media.video_editor = Some(Session {
        id,
        video: Rc::clone(&video),
        sizes,
        limit,
        history: History::new(Choice::read(&state)),
        pump: None,
        sought: None,
        strip_stop: Arc::clone(&strip_stop),
        _poll: poll,
    });
    show(app);
    start_player(app, id, &video, wish.start_ms);
    start_strip(app, id, &video, strip_stop);
}

/// What the editor starts with: the video as it is, or when it should get smaller, a size that
/// looks the same on most screens.
fn first_choice(video: &EditableVideo, limit: Option<u64>, smaller: bool) -> Wish {
    let mut wish = Wish::default();
    if video.codec.is_none() || (!smaller && video.source.can_keep_video()) {
        return wish;
    }
    let lines = video.sizes().into_iter().find(|&l| l <= 1080);
    wish.size = lines.map_or(Size::Original, Size::Lines);
    let fits = |wish: &Wish| {
        let plan = video.plan(wish, false);
        limit.is_none_or(|max| plan.is_ok_and(|p| p.bytes <= max))
    };
    if let Some(max) = limit.filter(|_| !fits(&wish)) {
        wish.size = Size::Under(max / MB * MB);
    }
    wish
}

fn size_labels(sizes: &[Option<u16>], video: &EditableVideo) -> Vec<SharedString> {
    let mut labels: Vec<SharedString> = sizes
        .iter()
        .map(|size| match size {
            None => "Original (only cut)".into(),
            Some(2160) => "4K".into(),
            Some(lines) => format!("{lines}p").into(),
        })
        .collect();
    if video.codec.is_some() {
        labels.push("Fit under...".into());
    }
    labels
}

fn fill_in(
    state: &VideoEditState,
    wish: &Wish,
    compatible: bool,
    sizes: &[Option<u16>],
    duration: u64,
) {
    let index = match wish.size {
        Size::Original => sizes.iter().position(Option::is_none),
        Size::Lines(lines) => sizes.iter().position(|&s| s == Some(lines)),
        Size::Under(bytes) => {
            state.set_limit_mb((bytes / MB).to_string().into());
            Some(sizes.len())
        }
    };
    state.set_size_index(index.and_then(|i| i32::try_from(i).ok()).unwrap_or(0));
    state.set_quality(match wish.fidelity {
        Fidelity::Best => 0,
        Fidelity::Balanced => 1,
        Fidelity::Small => 2,
    });
    state.set_sound(wish.sound);
    state.set_compatible(compatible);
    state.set_start(ms_f32(wish.start_ms));
    state.set_end(ms_f32(wish.end_ms.unwrap_or(duration)));
}

/// What is chosen right now. `None` while the number of MB makes no sense.
fn wish(state: &VideoEditState, sizes: &[Option<u16>], duration: u64) -> Option<Wish> {
    let index = usize::try_from(state.get_size_index()).unwrap_or(0);
    let size = match sizes.get(index) {
        Some(None) => Size::Original,
        Some(&Some(lines)) => Size::Lines(lines),
        None => {
            let mb: u32 = state.get_limit_mb().trim().parse().ok()?;
            (mb > 0).then(|| video_edit::under_mb(mb))?
        }
    };
    let end = ms_u64(state.get_end());
    Some(Wish {
        size,
        fidelity: match state.get_quality() {
            0 => Fidelity::Best,
            2 => Fidelity::Small,
            _ => Fidelity::Balanced,
        },
        sound: state.get_sound(),
        start_ms: ms_u64(state.get_start()),
        // Floats don't hit the last millisecond.
        end_ms: (end + 10 < duration).then_some(end),
    })
}

/// Nothing to do: the file goes out as it is.
fn is_original(wish: &Wish, has_sound: bool) -> bool {
    wish.size == Size::Original
        && wish.start_ms == 0
        && wish.end_ms.is_none()
        && (wish.sound || !has_sound)
}

/// Say what the choices come to.
fn show(app: &MainPresenter) {
    let state = app.ui.global::<VideoEditState>();
    let st = app.model.st.borrow();
    let Some(s) = st.media.video_editor.as_ref() else {
        return;
    };
    let source = &s.video.source;
    let wish = wish(&state, &s.sizes, source.duration_ms);
    let index = usize::try_from(state.get_size_index()).unwrap_or(0);
    state.set_limited(index >= s.sizes.len());
    state.set_converts(s.sizes.get(index) != Some(&None));
    let (start, end) = (ms_u64(state.get_start()), ms_u64(state.get_end()));
    state.set_time_text(
        format!(
            "{} – {}  ({} stays)",
            clock(start),
            clock(end),
            clock(end.saturating_sub(start))
        )
        .into(),
    );
    state.set_start_text(format!("from {}", clock(start)).into());
    state.set_end_text(format!("to {}", clock(end)).into());
    state.set_length_text(format!("{} stays", clock(end.saturating_sub(start))).into());
    show_position(&state);
    state.set_size_notes(size_notes(s, wish.as_ref(), state.get_compatible()));
    let plan = match &wish {
        None => Err("Type how many MB the file may have.".to_owned()),
        Some(wish) => s
            .video
            .plan(wish, state.get_compatible())
            .map_err(|e| e.to_string()),
    };
    let (plan, problem) = match plan {
        Ok(plan) => (Some(plan), String::new()),
        Err(e) => (None, e),
    };
    state.set_problem(problem.into());
    let (estimate, note) = match (&plan, &wish) {
        (Some(plan), Some(wish)) => describe(
            &s.video,
            plan,
            is_original(wish, state.get_has_sound()),
            s.limit,
        ),
        _ => Default::default(),
    };
    state.set_estimate(estimate.into());
    state.set_note(note.into());
}

fn show_position(state: &VideoEditState) {
    state.set_position_text(clock(ms_u64(state.get_position())).into());
}

/// What each size comes to with everything else as it is chosen.
fn size_notes(s: &Session, wish: Option<&Wish>, compatible: bool) -> ModelRc<SharedString> {
    let base = wish.cloned().unwrap_or_default();
    let note = |size: &Option<u16>| {
        let wish = Wish {
            size: size.map_or(Size::Original, Size::Lines),
            ..base
        };
        s.video.plan(&wish, compatible).map_or_else(
            |_| SharedString::new(),
            |p| format!("~{}", format_bytes(p.bytes)).into(),
        )
    };
    let mut notes: Vec<SharedString> = s.sizes.iter().map(note).collect();
    if s.video.codec.is_some() {
        notes.push("you choose".into());
    }
    ModelRc::new(VecModel::from(notes))
}

/// The expected size, and what is good to know.
fn describe(
    video: &EditableVideo,
    plan: &Plan,
    unchanged: bool,
    limit: Option<u64>,
) -> (String, String) {
    let before = format_bytes(video.source.bytes);
    let mut notes = Vec::new();
    let mut size = if unchanged {
        format!("{before}, sent as it is")
    } else {
        format!("About {}, now {before}", format_bytes(plan.bytes))
    };
    if let VideoPlan::Encode { width, height, .. } = plan.video {
        size += &format!("  ·  {width} × {height}");
        if video.hdr {
            notes.push("HDR colours become normal ones.");
        }
        if plan.bytes >= video.source.bytes {
            notes.push("It would not get smaller like this.");
        }
    }
    if !video_edit::cuts_exactly(plan) {
        notes.push("Without converting, a video can only start at certain pictures, so it may begin a little earlier. Choose a size to cut exactly.");
    }
    let sent = if unchanged {
        video.source.bytes
    } else {
        plan.bytes
    };
    let mut note = notes.join(" ");
    if let Some(max) = limit.filter(|&max| sent > max) {
        let too_large = format!("This server takes files up to {}.", format_bytes(max));
        note = [too_large, note].join(" ").trim().to_owned();
    }
    (size, note)
}

/// Minutes, seconds and tenths.
fn clock(ms: u64) -> String {
    let tenths = (ms + 50) / 100;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

fn current(app: &MainPresenter, id: u64) -> bool {
    let st = app.model.st.borrow();
    st.media.video_editor.as_ref().is_some_and(|s| s.id == id)
}

fn start_player(app: &Rc<MainPresenter>, id: u64, video: &EditableVideo, start: u64) {
    let state = app.ui.global::<VideoEditState>();
    let size = (state.get_view_width(), state.get_view_height());
    let target = crate::media_pump::target(app.model.viewers.route(), size);
    let ctrl = app.ctrl();
    let path = video.path.clone();
    app.spawn(
        async move {
            ctrl.open_local_media_player(
                path,
                target.max_width,
                target.max_height,
                target.format,
                false,
            )
            .await
        },
        move |app, result| {
            let state = app.ui.global::<VideoEditState>();
            let info = match result {
                Ok(info) if current(app, id) => info,
                Ok(info) => return app.ctrl.close_media_player(info.player_id),
                Err(e) => {
                    if current(app, id) {
                        // Cutting works without seeing it.
                        state.set_loading(false);
                        state.set_error(format!("No preview: {e}").into());
                    }
                    return;
                }
            };
            state.set_loading(false);
            let weak = Rc::downgrade(app);
            let sized = Rc::downgrade(app);
            let pump = MediaPump::start(
                app,
                info.player_id,
                app.main_viewers(),
                move || {
                    sized.upgrade().map_or((0, 0), |app| {
                        let state = app.ui.global::<VideoEditState>();
                        (state.get_view_width(), state.get_view_height())
                    })
                },
                move |image| {
                    if let Some(app) = weak.upgrade() {
                        let state = app.ui.global::<VideoEditState>();
                        state.set_has_frame(image.size().width > 0);
                        state.set_frame(image);
                    }
                },
                |_| {},
            );
            if let Some(s) = &mut app.model.st.borrow_mut().media.video_editor {
                s.pump = Some(pump);
            }
            if start > 0 {
                seek(app, start);
            }
        },
    );
}

fn start_strip(app: &Rc<MainPresenter>, id: u64, video: &EditableVideo, stop: Arc<AtomicBool>) {
    let path = video.path.clone();
    let (tx, mut pictures) = mpsc::unbounded_channel();
    app.rt.spawn_blocking(move || {
        let result = video_edit::video_strip(&path, STRIP, (240, 160), |i, w, h, rgba| {
            let picture = crate::pixels::rgba_from_bytes(&rgba, w.into(), h.into());
            !stop.load(Ordering::Relaxed) && tx.send((i, picture)).is_ok()
        });
        if let Err(e) = result {
            tracing::debug!("no pictures for the timeline: {e}");
        }
    });
    let weak = Rc::downgrade(app);
    let _ = slint::spawn_local(async move {
        while let Some((i, picture)) = pictures.recv().await {
            let Some(app) = weak.upgrade().filter(|app| current(app, id)) else {
                return;
            };
            if let Some(picture) = picture {
                let strip = app.ui.global::<VideoEditState>().get_strip();
                strip.set_row_data(i, slint::Image::from_rgba8(picture));
            }
        }
    });
}

fn control(app: &MainPresenter, command: MediaPlayerCommand) {
    let st = app.model.st.borrow();
    let pump = st.media.video_editor.as_ref().and_then(|s| s.pump.as_ref());
    if let Some(id) = pump.map(|p| p.player_id) {
        let _ = app.ctrl.media_player_control(id, command);
        let playing = matches!(command, MediaPlayerCommand::Play);
        if playing || matches!(command, MediaPlayerCommand::Pause) {
            app.ui.global::<VideoEditState>().set_playing(playing);
        }
    }
}

fn seek(app: &MainPresenter, to: u64) {
    let state = app.ui.global::<VideoEditState>();
    state.set_position(ms_f32(to));
    show_position(&state);
    if let Some(s) = &mut app.model.st.borrow_mut().media.video_editor {
        s.sought = Some((to, Instant::now()));
    }
    control(app, MediaPlayerCommand::Seek { position_ms: to });
}

fn play_pause(app: &MainPresenter) {
    let state = app.ui.global::<VideoEditState>();
    if state.get_playing() {
        control(app, MediaPlayerCommand::Pause);
        return;
    }
    let at = state.get_position();
    if at < state.get_start() - 50.0 || at > state.get_end() - 100.0 {
        seek(app, ms_u64(state.get_start()));
    }
    let volume = if state.get_sound() { 1.0 } else { 0.0 };
    control(app, MediaPlayerCommand::SetVolume { volume });
    control(app, MediaPlayerCommand::Play);
}

/// Follow the player, and stop it where the part that stays ends.
fn watch(app: &MainPresenter) {
    let state = app.ui.global::<VideoEditState>();
    if !state.get_playing() {
        return;
    }
    let status = {
        let mut st = app.model.st.borrow_mut();
        let Some(s) = &mut st.media.video_editor else {
            return;
        };
        let Some(status) = s
            .pump
            .as_ref()
            .and_then(|p| app.ctrl.media_player_status(p.player_id).ok())
        else {
            return;
        };
        if let Some((to, when)) = s.sought {
            let there = status.position_ms.abs_diff(to) < 400 && !status.ended;
            if !there && when.elapsed() < Duration::from_secs(2) {
                return;
            }
            s.sought = None;
        }
        status
    };
    if status.ended || ms_f32(status.position_ms) >= state.get_end() {
        control(app, MediaPlayerCommand::Pause);
        seek(app, ms_u64(state.get_start()));
    } else {
        state.set_position(ms_f32(status.position_ms));
        show_position(&state);
    }
}

fn done(app: &Rc<MainPresenter>) {
    let state = app.ui.global::<VideoEditState>();
    let chosen = {
        let st = app.model.st.borrow();
        let s = st.media.video_editor.as_ref();
        s.and_then(|s| Some((s.id, wish(&state, &s.sizes, s.video.source.duration_ms)?)))
    };
    let Some((id, wish)) = chosen else { return };
    let compatible = state.get_compatible();
    let unchanged = is_original(&wish, state.get_has_sound());
    close(app);
    if unchanged {
        staged::revert(app, id);
    } else {
        staged::convert(app, id, wish, compatible);
    }
}

pub fn close(app: &MainPresenter) {
    let session = app.model.st.borrow_mut().media.video_editor.take();
    if let Some(pump) = session.and_then(|mut s| s.pump.take()) {
        app.ctrl.close_media_player(pump.player_id);
        pump.stop();
    }
    let state = app.ui.global::<VideoEditState>();
    state.invoke_set_typing(false);
    state.set_confirm_open(false);
    state.set_open(false);
    state.set_frame(slint::Image::default());
    state.set_strip(ModelRc::default());
}

#[cfg(test)]
mod tests;
