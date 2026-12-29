//! Watching screen shares: which streams the stage shows, their names and problems, and which one
//! is in the spotlight. The pictures themselves go through [`Viewers`].

use std::rc::Rc;

use mumina_client_core::{ClientSnapshot, VideoStreamTelemetry};
use slint::{ComponentHandle, Model, ModelRc};

use crate::ShareTile;
use crate::app::MainPresenter;

mod pull;
#[cfg(all(test, target_os = "linux"))]
mod tests;
mod viewers;

pub use viewers::Viewers;

#[derive(Default)]
pub struct VideoUi {
    /// Spotlighted presenter (session id); `None` shows every tile in a grid.
    focus: Option<u16>,
    /// Keeps its tile while it is watched anew.
    retrying: Option<u16>,
}

pub fn install(app: &Rc<MainPresenter>) {
    let store = app.store();
    let viewers = &app.model.viewers;
    store.set_shares(ModelRc::from(viewers.tiles()));
    let sized = Rc::clone(viewers);
    store.on_share_tile_sized(move |sid, width, height| {
        if let Ok(sid) = u16::try_from(sid) {
            sized.resized(sid, (pixels(width), pixels(height)));
        }
    });
    let a = Rc::clone(app);
    store.on_retry_watching(move |sid| {
        if let Ok(sid) = u16::try_from(sid) {
            retry(&a, sid);
        }
    });

    viewers.attach(app.ui.window());
    let ui = app.ui.as_weak();
    viewers.listen(move || {
        if let Some(ui) = ui.upgrade() {
            ui.window().request_redraw();
        }
    });
}

fn pixels(length: f32) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // A size on the screen.
    let whole = length.round().max(0.0) as u32;
    whole
}

/// Start/stop viewers and update the tiles for the snapshot.
pub fn sync(app: &Rc<MainPresenter>, snap: &ClientSnapshot) {
    let connected = crate::view::is_connected(snap);
    let retrying = app.model.st.borrow().video.retrying;
    let rows = if connected {
        tiles(snap, retrying)
    } else {
        Vec::new()
    };
    let empty = rows.is_empty();
    app.model.viewers.sync(rows);

    let store = app.store();
    let local = snap.local_screen_sharing.as_ref().filter(|_| connected);
    store.set_local_share_source(local.map_or("", |i| i.source_name.as_str()).into());
    store.set_local_share_watchers(local.map_or(0, |i| i32::from(i.watcher_count)));
    let focus = app.model.st.borrow().video.focus;
    set_focus(app, focus);
    if empty {
        crate::share::set_fullscreen(app, false);
    }
}

/// What the stage shows: our own preview first, then everyone we watch.
fn tiles(snap: &ClientSnapshot, retrying: Option<u16>) -> Vec<ShareTile> {
    let mut rows = Vec::new();
    if snap.local_video_preview
        && let Some(info) = &snap.local_screen_sharing
        && let Some(own) = snap.session_id
    {
        rows.push(ShareTile {
            session_id: i32::from(own),
            name: "You".into(),
            source: info.source_name.as_str().into(),
            local: true,
            has_audio: info.has_audio,
            audio_volume: 100,
            ..ShareTile::default()
        });
    }
    let mut watched = snap.watching_session_ids.clone();
    watched.extend(retrying.filter(|sid| !watched.contains(sid)));
    for sid in watched {
        let Some(info) = snap
            .active_screen_shares
            .iter()
            .find(|s| s.session_id == sid)
        else {
            continue;
        };
        let peer = snap.peers.iter().find(|p| p.session_id == sid);
        let name = peer.map_or_else(
            || format!("Session {sid}"),
            |p| crate::view::peer_name(snap, p),
        );
        rows.push(ShareTile {
            session_id: i32::from(sid),
            name: name.into(),
            source: info.source_name.as_str().into(),
            has_audio: info.has_audio,
            audio_volume: peer.map_or(100, |p| i32::from(p.screen_share_volume_pct)),
            audio_muted: peer.is_some_and(|p| p.screen_share_muted),
            ..ShareTile::default()
        });
    }
    rows
}

/// Spotlight presenter `sid` (or show the grid for `None` / a presenter that is gone).
pub fn set_focus(app: &MainPresenter, sid: Option<u16>) {
    let tiles = app.model.viewers.tiles();
    let index = sid.and_then(|sid| tiles.iter().position(|t| t.session_id == i32::from(sid)));
    let sid = sid.filter(|_| index.is_some());
    app.model.st.borrow_mut().video.focus = sid;
    let store = app.store();
    store.set_share_focus(sid.map_or(-1, i32::from));
    store.set_share_focus_index(index.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1));
}

/// Watch `sid` anew. Its tile stays where it is.
fn retry(app: &Rc<MainPresenter>, sid: u16) {
    app.model.st.borrow_mut().video.retrying = Some(sid);
    app.model.viewers.set_problem(sid, "");
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.retry_watching(sid).await },
        |app, watched| {
            app.model.st.borrow_mut().video.retrying = None;
            match watched {
                Ok(snap) => app.apply_snapshot(snap),
                Err(why) => {
                    app.error(why.to_string());
                    app.refresh();
                }
            }
        },
    );
}

/// Tell why a stream does not play well.
pub fn on_telemetry(app: &MainPresenter, streams: &[VideoStreamTelemetry]) {
    let Some(snap) = app.current() else { return };
    if app.model.st.borrow().video.retrying.is_some() {
        return;
    }
    for stream in streams.iter().filter(|s| !s.local_preview) {
        app.model
            .viewers
            .set_problem(stream.presenter_session_id, &problem(stream, &snap));
    }
}

fn problem(stream: &VideoStreamTelemetry, snap: &ClientSnapshot) -> String {
    let Some(problem) = &stream.problem else {
        return String::new();
    };
    let info = snap
        .active_screen_shares
        .iter()
        .find(|s| s.session_id == stream.presenter_session_id);
    let (height, fps) = info.map_or((stream.height, 0), |i| (i.height, i.fps));
    problem.message(height, fps)
}
