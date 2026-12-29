use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::app::UiContext;
use crate::pixels::rgba_from_bytes;
use crate::ui_util::format_clock;
use crate::video::{Newest, Viewers};
use crate::video_gl::{Feed, Route, Shown, Support};
use mumina_client_core::{
    ClientController, DecodeTarget, DecodedPixelFormat, MediaFramePull, MediaPlayerStatus,
};
use tokio::sync::watch;

pub fn target(route: Route, size: (i32, i32)) -> DecodeTarget {
    let side = |n: i32| u16::try_from(n.clamp(16, 7680)).unwrap_or(7680);
    let (w, h) = if size.0 <= 0 || size.1 <= 0 {
        (960, 540)
    } else {
        size
    };
    DecodeTarget {
        max_width: side(w),
        max_height: side(h),
        format: if route == Route::Rgba {
            DecodedPixelFormat::Rgba
        } else {
            DecodedPixelFormat::Nv12
        },
        allow_gpu: route == Route::Surface,
    }
}

#[derive(Clone)]
struct Destination {
    feed: Arc<Feed>,
    support: Arc<Support>,
    newest: Arc<Newest>,
}

impl Destination {
    fn new(viewers: &Viewers, id: u32, display: Rc<dyn Fn(slint::Image)>) -> Self {
        let (feed, support, newest) = viewers.add_media(id, display);
        feed.repeat();
        Self {
            feed,
            support,
            newest,
        }
    }
    fn resize(&self, size: (i32, i32)) {
        if let (Ok(w), Ok(h)) = (u32::try_from(size.0), u32::try_from(size.1)) {
            self.feed.set_tile((w, h));
        }
    }
}

pub struct MediaPump {
    pub player_id: u32,
    viewers: Rc<Viewers>,
    display: Rc<dyn Fn(slint::Image)>,
    destination: watch::Sender<Destination>,
    _status: slint::Timer,
}

impl Drop for MediaPump {
    fn drop(&mut self) {
        self.viewers.remove_media(self.player_id);
    }
}
impl MediaPump {
    pub fn stop(self) {
        drop(self);
    }

    pub fn move_to(&mut self, viewers: Rc<Viewers>) {
        self.viewers.remove_media(self.player_id);
        let dest = Destination::new(&viewers, self.player_id, self.display.clone());
        self.destination.send_replace(dest);
        self.viewers = viewers;
    }

    pub fn start(
        app: &UiContext,
        player_id: u32,
        viewers: Rc<Viewers>,
        size: impl Fn() -> (i32, i32) + 'static,
        on_frame: impl Fn(slint::Image) + 'static,
        mut on_status: impl FnMut(&MediaPlayerStatus) + 'static,
    ) -> Self {
        let display: Rc<dyn Fn(slint::Image)> = Rc::new(on_frame);
        let dest = Destination::new(&viewers, player_id, display.clone());
        dest.resize(size());
        let (destination, rx) = watch::channel(dest);
        let ctrl = app.ctrl();
        app.rt
            .spawn_blocking(move || frame_loop(ctrl, player_id, rx));
        let timer = slint::Timer::default();
        let controller = Arc::downgrade(&app.ctrl);
        let tx = destination.clone();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(250),
            move || {
                tx.borrow().resize(size());
                if let Some(ctrl) = controller.upgrade()
                    && let Ok(status) = ctrl.media_player_status(player_id)
                {
                    on_status(&status);
                }
            },
        );
        Self {
            player_id,
            viewers,
            display,
            destination,
            _status: timer,
        }
    }
}

// One blocking worker per open player. Keep only the last picture to repaint a
// paused movie after a context reset or a move between windows.
fn frame_loop(ctrl: Arc<ClientController>, id: u32, mut destination: watch::Receiver<Destination>) {
    let hub = ctrl.media_player_hub();
    let mut last = None;
    let mut after = 0;
    let mut requested = None;
    while destination.has_changed().is_ok() {
        let dest = destination.borrow_and_update().clone();
        let feed = &dest.feed;
        let repeat = feed.take_repeat();
        let route = feed.route(&dest.support);
        let (w, h) = feed.tile();
        let size = |n| i32::try_from(n).unwrap_or(i32::MAX);
        let next = target(route, (size(w), size(h)));
        if requested != Some(next) {
            hub.set_target(id, next);
            requested = Some(next);
        }
        let wait = if repeat {
            Duration::ZERO
        } else {
            Duration::from_millis(100)
        };
        match hub.pull(id, after, wait) {
            MediaFramePull::Frame(frame) => {
                after = frame.counter;
                last = Some(frame);
            }
            MediaFramePull::Empty if !repeat => continue,
            MediaFramePull::Empty => {}
            MediaFramePull::Gone => break,
        }
        let Some(f) = &last else { continue };
        if feed.is_closed() {
            continue;
        }
        let shown = Shown {
            counter: f.counter,
            width: f.width,
            height: f.height,
        };
        match (&f.surface, f.format) {
            (Some(surface), _) if route == Route::Surface => {
                feed.put_surface(shown, surface.clone())
            }
            (None, DecodedPixelFormat::Nv12) if route != Route::Rgba => {
                if !feed.put_bytes(shown, &f.data) {
                    feed.repeat();
                }
            }
            _ => match f.rgba() {
                Ok(bytes) => {
                    if let Some(buf) = rgba_from_bytes(&bytes, f.width.into(), f.height.into()) {
                        dest.newest.put(shown, buf);
                        feed.wake();
                    }
                }
                Err(e) => tracing::warn!("cannot repaint media frame: {e}"),
            },
        }
    }
}
pub fn ms_u64(ms: f32) -> u64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let v = ms.max(0.0) as u64;
    v
}

#[allow(clippy::cast_precision_loss)]
pub fn ms_f32(ms: u64) -> f32 {
    ms as f32
}

pub fn time_text(position: u64, duration: Option<u64>) -> String {
    match duration {
        Some(d) => format!("{} / {}", format_clock(position), format_clock(d)),
        None => format_clock(position),
    }
}

/// Compute a safe relative seek target, handling streams with unknown (`0`) duration.
pub fn seek_relative_pos(position_ms: f32, duration_ms: f32, delta_ms: f32) -> f32 {
    let target = position_ms + delta_ms;
    if duration_ms > 0.0 {
        target.clamp(0.0, duration_ms)
    } else {
        target.max(0.0)
    }
}
