//! Screen-share viewers: one puller task per watched presenter (and the local preview) feeds the
//! newest RGBA picture to the UI thread through a `watch` channel, so slow frames are skipped.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::{
    ClientController, ClientSnapshot, DecodedPixelFormat, ScreenShareInfo, VideoCodec, VideoPull,
    VideoPullMode,
};
use slint::{Model, ModelRc, VecModel};
use tokio::sync::watch;

use crate::ShareTile;
use crate::app::App;
use crate::pixels::{JpegCompositor, Rgba, rgba_from_bytes};

/// Decode bound for remote screens (keeps 1440p/4K shares cheap to draw).
const MAX_W: u16 = 1920;
const MAX_H: u16 = 1080;

struct Viewer {
    task: tokio::task::JoinHandle<()>,
    frame: Option<slint::Image>,
}

#[derive(Default)]
pub struct VideoUi {
    viewers: HashMap<u16, Viewer>,
    tiles: Option<Rc<VecModel<ShareTile>>>,
}

impl VideoUi {
    pub fn stop_all(&mut self) {
        for (_, v) in self.viewers.drain() {
            v.task.abort();
        }
    }
}

/// Start/stop viewers and rebuild the tile list for the snapshot.
pub fn sync(app: &Rc<App>, snap: &ClientSnapshot) {
    let connected = crate::view::is_connected(snap);
    let own = snap.session_id;
    let mut wanted: Vec<(u16, bool)> = Vec::new();
    if connected {
        if snap.local_video_preview
            && snap.local_screen_sharing.is_some()
            && let Some(own) = own
        {
            wanted.push((own, true));
        }
        for sid in &snap.watching_session_ids {
            if snap
                .active_screen_shares
                .iter()
                .any(|s| s.session_id == *sid)
            {
                wanted.push((*sid, false));
            }
        }
    }

    let to_start: Vec<u16> = {
        let mut st = app.st.borrow_mut();
        let video = &mut st.video;
        video.viewers.retain(|sid, v| {
            let keep = wanted.iter().any(|(w, _)| w == sid);
            if !keep {
                v.task.abort();
            }
            keep
        });
        wanted
            .iter()
            .map(|(sid, _)| *sid)
            .filter(|sid| !video.viewers.contains_key(sid))
            .collect()
    };
    for sid in to_start {
        start_viewer(app, sid);
    }

    let tiles: Vec<ShareTile> = wanted
        .iter()
        .map(|(sid, local)| {
            let info = if *local {
                snap.local_screen_sharing.as_ref()
            } else {
                snap.active_screen_shares
                    .iter()
                    .find(|s| s.session_id == *sid)
            };
            let peer = snap.peers.iter().find(|p| p.session_id == *sid);
            let name = peer.map_or_else(|| format!("Session {sid}"), |p| p.nickname.clone());
            let frame = app
                .st
                .borrow()
                .video
                .viewers
                .get(sid)
                .and_then(|v| v.frame.clone());
            ShareTile {
                session_id: i32::from(*sid),
                title: if *local {
                    format!(
                        "Your screen (preview) - {}",
                        info.map_or("", |i| &i.source_name)
                    )
                } else {
                    format!("{name} - {}", info.map_or("", |i| &i.source_name))
                }
                .into(),
                detail: info.map(detail).unwrap_or_default().into(),
                has_frame: frame.is_some(),
                frame: frame.unwrap_or_default(),
                local: *local,
                audio_volume: peer.map_or(100, |p| i32::from(p.screen_share_volume_pct)),
                audio_muted: peer.is_some_and(|p| p.screen_share_muted),
            }
        })
        .collect();
    let model = Rc::new(VecModel::from(tiles));
    app.store().set_shares(ModelRc::from(Rc::clone(&model)));
    app.st.borrow_mut().video.tiles = Some(model);
}

fn detail(i: &ScreenShareInfo) -> String {
    let codec = match i.codec {
        VideoCodec::H264 => "H.264",
        VideoCodec::Jpeg | VideoCodec::JpegTiles => "JPEG",
        VideoCodec::Opus => "Opus",
    };
    let mut s = format!("{codec} {}x{} @ {} fps", i.width, i.height, i.fps);
    if !i.encoder_name.is_empty() {
        s.push_str(&format!(" - {}", i.encoder_name));
    }
    s.push_str(&format!(" - {} watching", i.watcher_count));
    s
}

fn start_viewer(app: &Rc<App>, sid: u16) {
    let (tx, mut rx) = watch::channel::<Option<Rgba>>(None);
    let task = app.rt.spawn(pull_loop(app.ctrl(), sid, tx));
    app.st
        .borrow_mut()
        .video
        .viewers
        .insert(sid, Viewer { task, frame: None });
    let weak = Rc::downgrade(app);
    let spawned = slint::spawn_local(async move {
        while rx.changed().await.is_ok() {
            let buf = rx.borrow_and_update().clone();
            let Some(app) = weak.upgrade() else { break };
            let Some(buf) = buf else { continue };
            show_frame(&app, sid, slint::Image::from_rgba8(buf));
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("could not start the video view for {sid}: {e}");
    }
}

fn show_frame(app: &App, sid: u16, image: slint::Image) {
    let model = {
        let mut st = app.st.borrow_mut();
        let Some(v) = st.video.viewers.get_mut(&sid) else {
            return;
        };
        v.frame = Some(image.clone());
        st.video.tiles.clone()
    };
    let Some(model) = model else { return };
    for i in 0..model.row_count() {
        if let Some(mut tile) = model.row_data(i)
            && tile.session_id == i32::from(sid)
        {
            tile.frame = image;
            tile.has_frame = true;
            model.set_row_data(i, tile);
            break;
        }
    }
}

async fn pull_loop(ctrl: Arc<ClientController>, sid: u16, tx: watch::Sender<Option<Rgba>>) {
    let mode = VideoPullMode::Decoded {
        format: DecodedPixelFormat::Rgba,
        max_width: MAX_W,
        max_height: MAX_H,
    };
    let mut after = 0u64;
    let mut jpeg = JpegCompositor::default();
    loop {
        match ctrl
            .pull_video(sid, mode, after, Duration::from_millis(500))
            .await
        {
            VideoPull::Decoded(frame) => {
                after = frame.counter;
                let p = &frame.picture;
                if p.format != DecodedPixelFormat::Rgba {
                    continue;
                }
                let picture = Arc::clone(&frame);
                let buf = tokio::task::spawn_blocking(move || {
                    let p = &picture.picture;
                    rgba_from_bytes(&p.data, u32::from(p.width), u32::from(p.height))
                })
                .await
                .ok()
                .flatten();
                if buf.is_some() && tx.send(buf).is_err() {
                    return;
                }
            }
            VideoPull::Encoded(frames) => {
                let (changed, back) = tokio::task::spawn_blocking(move || {
                    let mut changed = false;
                    for f in &frames {
                        changed |= jpeg.apply(f);
                    }
                    (changed.then(|| jpeg.snapshot()).flatten(), jpeg)
                })
                .await
                .unwrap_or_else(|_| (None, JpegCompositor::default()));
                jpeg = back;
                if changed.is_some() && tx.send(changed).is_err() {
                    return;
                }
            }
            VideoPull::Empty => {
                if tx.is_closed() {
                    return;
                }
            }
            VideoPull::Gone => {
                // The sink opens a moment after the watch request; retry until stopped.
                if tx.is_closed() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
    }
}
