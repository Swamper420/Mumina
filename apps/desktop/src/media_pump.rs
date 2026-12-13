//! Shared media player frame/status pump and transport helpers used by the chat attachment
//! player, Watch Party, and the Files window's in-window video/audio player.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::{ClientController, DecodedPixelFormat, MediaFramePull, MediaPlayerStatus};
use tokio::sync::watch;

use crate::app::App;
use crate::pixels::{Rgba, rgba_from_bytes};
use crate::ui_util::format_clock;

/// Live media player frame/status pump. Aborts the pull task when stopped.
pub struct MediaPump {
    pub player_id: u32,
    task: tokio::task::JoinHandle<()>,
    _status: slint::Timer,
}

impl MediaPump {
    pub fn stop(self) {
        self.task.abort();
    }

    /// Start pumping decoded RGBA frames and 250 ms status snapshots for `player_id`.
    pub fn start<F, S>(app: &Rc<App>, player_id: u32, on_frame: F, mut on_status: S) -> Self
    where
        F: FnMut(slint::Image) + 'static,
        S: FnMut(&MediaPlayerStatus) + 'static,
    {
        let (tx, rx) = watch::channel::<Option<Rgba>>(None);
        let task = app.rt.spawn(frame_loop(app.ctrl(), player_id, tx));
        spawn_rgba_watch(rx, on_frame);

        let timer = slint::Timer::default();
        let weak_app = Rc::downgrade(app);
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(250),
            move || {
                if let Some(app) = weak_app.upgrade()
                    && let Ok(status) = app.ctrl.media_player_status(player_id)
                {
                    on_status(&status);
                }
            },
        );

        Self {
            player_id,
            task,
            _status: timer,
        }
    }
}

/// Forward latest RGBA frames from a `watch` channel onto the Slint UI thread as `slint::Image`.
pub fn spawn_rgba_watch<F>(mut rx: watch::Receiver<Option<Rgba>>, mut on_frame: F)
where
    F: FnMut(slint::Image) + 'static,
{
    let spawned = slint::spawn_local(async move {
        while rx.changed().await.is_ok() {
            let buf = rx.borrow_and_update().clone();
            if let Some(buf) = buf {
                on_frame(slint::Image::from_rgba8(buf));
            }
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("could not start RGBA frame watch: {e}");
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
