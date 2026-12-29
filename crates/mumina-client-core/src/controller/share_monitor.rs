//! Looks after a running share: announces format changes, notices another network or another
//! limit of the server, and cleans up when the share ends on its own.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use mumina_protocol::ScreenShareInfo;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;
use tracing::{info, warn};

use super::screen_share::request_share;
use super::share_desk::{KnownUpload, NetPath, ShareDesk};
use super::{ClientController, ControllerEvent, ControllerState};
use crate::ClientSession;
use crate::share::quality::share_cap_bps;
use crate::video::{ShareControl, SharePipeline};

/// How often the way to the server is looked at.
const LOOK_EVERY: Duration = Duration::from_secs(3);
/// Interfaces come and go for a moment when a network changes.
const SETTLE: Duration = Duration::from_secs(1);

impl ClientController {
    pub(super) fn spawn_share_monitor(
        &self,
        pipeline: &mut SharePipeline,
        mut info: ScreenShareInfo,
        session: &Arc<ClientSession>,
        upload: Option<KnownUpload>,
    ) -> JoinHandle<()> {
        let mut format_rx = pipeline.format_rx.take();
        let ended_rx = pipeline.ended_rx.take();
        let control = Arc::clone(&pipeline.control);
        let state = Arc::clone(&self.state);
        let events_tx = self.events_tx.clone();
        let session = Arc::clone(session);
        let mut network = upload.map(|upload| Network {
            cap_bps: share_cap_bps(
                upload.measured.upload_bps,
                session.capabilities().max_screen_share_bitrate_kbps,
            ),
            upload,
            desk: Arc::clone(&self.share_desk),
            session: Arc::clone(&session),
            control: Arc::clone(&control),
        });
        tokio::spawn(async move {
            let ended = async {
                match ended_rx {
                    Some(rx) => drop(rx.await),
                    None => std::future::pending().await,
                }
            };
            tokio::pin!(ended);
            let mut look = tokio::time::interval(LOOK_EVERY);
            look.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                let update = async {
                    match format_rx.as_mut() {
                        Some(rx) => rx.recv().await,
                        None => std::future::pending().await,
                    }
                };
                tokio::select! {
                    () = &mut ended => break,
                    maybe = update => {
                        let Some(format) = maybe else {
                            format_rx = None;
                            continue;
                        };
                        info.width = format.width;
                        info.height = format.height;
                        info.fps = format.fps;
                        info.format_rev = format.format_rev;
                        info.bitrate_kbps = format.bitrate_kbps;
                        info.codec_profile = format.codec_profile;
                        info.encoder_name = control.encoder_info().encoder_name;
                        let _ = request_share(&state, &session, &info).await;
                        let snap = {
                            let mut guard = state.write().await;
                            if let Some(local) = guard.screen.local_share.as_mut()
                                && local.info.generation == info.generation
                            {
                                local.info = info.clone();
                            }
                            guard.build_snapshot().await
                        };
                        let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    _ = look.tick(), if network.is_some() => {
                        if let Some(network) = network.as_mut() {
                            network.look().await;
                        }
                    }
                }
            }

            // Capture ended (e.g. the user closed the Wayland portal), the network changed, or
            // the connection is gone.
            let (ours, snap) = {
                let mut guard = state.write().await;
                let why = control
                    .take_failure()
                    .unwrap_or_else(|| "the capture source ended".to_string());
                warn!(reason = %why, "screen share ended on its own");
                let ours = guard.end_share_from_monitor(info.generation, &why);
                (ours, guard.build_snapshot().await)
            };
            // A newer share must not be stopped by the end of this one.
            if ours {
                let _ = session.stop_screen_share().await;
            }
            let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
        })
    }
}

impl ControllerState {
    fn end_share_from_monitor(&mut self, generation: u32, why: &str) -> bool {
        let ours = |share: &mut super::ActiveLocalShare| share.info.generation == generation;
        let Some(local) = self.screen.local_share.take_if(ours) else {
            return false;
        };
        local.finish_from_monitor();
        self.screen.local_video_preview = false;
        self.screen.screen_share_error = Some(format!("Screen sharing stopped: {why}"));
        true
    }
}

/// The network that the budget was measured on.
struct Network {
    upload: KnownUpload,
    cap_bps: u64,
    desk: Arc<ShareDesk>,
    session: Arc<ClientSession>,
    control: Arc<ShareControl>,
}

impl Network {
    async fn now(&self) -> Option<NetPath> {
        let session = Arc::clone(&self.session);
        tokio::task::spawn_blocking(move || NetPath::of(&session))
            .await
            .ok()
    }

    async fn look(&mut self) {
        let Some(now) = self.now().await else { return };
        if now.is_same(&self.upload.path) {
            self.apply_cap();
            return;
        }
        // The old number says nothing about this network, so not one more byte.
        info!("the network changed, the screen share pauses");
        self.control.paused.store(true, Ordering::Release);
        tokio::time::sleep(SETTLE).await;
        let Some(now) = self.now().await else { return };
        if !now.is_same(&self.upload.path) {
            let desk = Arc::clone(&self.desk);
            let known = tokio::task::spawn_blocking(move || desk.known(&now)).await;
            let Some(known) = known.ok().flatten() else {
                self.control
                    .fail("the network changed. Test the connection again to go on");
                return;
            };
            self.upload = known;
            self.apply_cap();
        }
        self.control.force_keyframe.store(true, Ordering::Release);
        self.control.paused.store(false, Ordering::Release);
    }

    /// The admin may have changed the server's limit, too.
    fn apply_cap(&mut self) {
        let limit = self.session.capabilities().max_screen_share_bitrate_kbps;
        let cap_bps = share_cap_bps(self.upload.measured.upload_bps, limit);
        if cap_bps != self.cap_bps {
            self.cap_bps = cap_bps;
            self.control.set_cap(cap_bps);
        }
    }
}
