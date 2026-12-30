//! The Share Screen dialog's side of the controller: intents in, [`ShareSetup`] out through
//! `ControllerEvent::ShareSetupChanged`. The state itself is in [`super::share_desk`].

use std::sync::Arc;
use std::time::Duration;

use mumina_video::{CaptureConfig, ScreenSourceKind, VideoError, open_screen_capturer};
use tokio::sync::RwLock;

use super::screen_share::{ShareStart, encoder_choice};
use super::share_audio::ShareAudioRequest;
use super::share_desk::{KnownUpload, NetPath, Ready, ShareDesk};
use super::{ClientController, ClientSnapshot, ControllerState};
use crate::share::quality::share_cap_bps;
use crate::share::setup::{SourceState, TestFailure};
use crate::share::{Quality, ShareSetup, device, upload_test};
use crate::video::ShareBudget;
use crate::{ClientError, ClientSession};

/// How often the open dialog looks at the network, the server's limit and the clock.
const LOOK_EVERY: Duration = Duration::from_secs(1);

impl ClientController {
    /// The dialog opened. Reuses a valid result of an earlier upload test or starts one.
    pub async fn open_share_setup(&self, sound: bool) -> ShareSetup {
        let preferred = self.settings().await.screen_share_quality();
        let opening = self.share_desk.open(sound, preferred);
        let unknown = self.look_at_network().await;
        let state = Arc::clone(&self.state);
        let desk = Arc::clone(&self.share_desk);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(LOOK_EVERY).await;
                if !desk.is_open(opening) {
                    break;
                }
                look_at_network(&state, &desk).await;
            }
        });
        if unknown {
            self.start_share_test().await;
        }
        self.share_desk.view()
    }

    /// The dialog closed. Cancels a running test and lets go of the source.
    pub async fn close_share_setup(&self) {
        self.share_desk.close();
    }

    pub async fn share_setup(&self) -> ShareSetup {
        self.share_desk.view()
    }

    /// Choose what to share. Checks it at once, except for sources that open a picker.
    pub async fn set_share_source(&self, source_id: Option<String>) {
        let turn = self
            .share_desk
            .begin_source(source_id.clone(), SourceState::Checking);
        let Some(source) = self.find_source(source_id).await else {
            let gone = "This source is not there any more.".to_string();
            self.share_desk.source_checked(turn, Err(gone));
            return;
        };
        match source.kind {
            ScreenSourceKind::Portal => {
                self.share_desk
                    .set_source_state(turn, SourceState::NeedsPicking);
            }
            // Cameras start without the setup.
            ScreenSourceKind::Camera => self.share_desk.set_source_state(turn, SourceState::None),
            ScreenSourceKind::Monitor | ScreenSourceKind::Synthetic => {
                self.check_source(turn, Some(source.id), false).await;
            }
        }
    }

    /// Open the desktop's picker for a source in `SourceState::NeedsPicking`. The picked source
    /// stays authorised until the share starts or the dialog closes.
    pub async fn pick_share_source(&self) {
        if let Some((turn, id)) = self.share_desk.begin_pick() {
            self.check_source(turn, id, true).await;
        }
    }

    async fn check_source(&self, turn: u64, id: Option<String>, picker: bool) {
        let encoder = encoder_choice(&self.settings().await);
        let desk = Arc::clone(&self.share_desk);
        // Not awaited: a picker stays open as long as the user likes.
        tokio::task::spawn_blocking(move || match device::check(id, &encoder) {
            Ok(checked) => desk.source_checked(turn, Ok(checked)),
            Err(VideoError::Cancelled) if picker => {
                desk.set_source_state(turn, SourceState::NeedsPicking);
            }
            Err(err) => desk.source_checked(turn, Err(source_problem(&err))),
        });
    }

    pub async fn set_share_setup_sound(&self, sound: bool) {
        self.share_desk.set_sound(sound);
    }

    pub async fn select_share_quality(&self, quality: Quality) {
        self.share_desk.select(quality);
    }

    /// Test the connection (again).
    pub async fn start_share_test(&self) {
        if self.state.read().await.screen.local_share.is_some() {
            // Both would measure and disturb each other.
            self.share_desk.refuse_test(TestFailure::Sharing);
            return;
        }
        self.look_at_network().await;
        let Ok(session) = self.require_session().await else {
            return;
        };
        let Some((turn, path)) = self.share_desk.begin_test() else {
            return;
        };
        let desk = Arc::clone(&self.share_desk);
        let task = tokio::spawn(async move {
            let limit = session.capabilities().max_screen_share_bitrate_kbps;
            let result = upload_test::run(&session, limit.map(enough_for), |progress| {
                desk.test_progress(turn, progress.pct, progress.reached_kbps);
            })
            .await;
            let ended = move || desk.end_test(turn, &path, result);
            let _ = tokio::task::spawn_blocking(ended).await;
        });
        self.share_desk.attach_test(turn, task);
    }

    /// Stop a running test. A result from before stays valid.
    pub async fn cancel_share_test(&self) {
        self.share_desk.cancel_test();
    }

    /// Start the share that was set up, after checking once more that everything still holds.
    pub async fn start_prepared_share(
        &self,
        audio: ShareAudioRequest,
    ) -> Result<ClientSnapshot, ClientError> {
        self.look_at_network().await;
        let session = self.require_session().await?;
        let ready = self
            .share_desk
            .take_ready(audio.enabled)
            .map_err(ClientError::InvalidInput)?;
        let source = ready.checked.id.clone();
        let started = self.start_ready(&session, ready, audio).await;
        if started.is_ok() {
            self.share_desk.close();
        } else {
            // The capture is used up. Get the dialog back to where it was.
            self.set_share_source(source).await;
        }
        started
    }

    async fn start_ready(
        &self,
        session: &Arc<ClientSession>,
        ready: Ready,
        audio: ShareAudioRequest,
    ) -> Result<ClientSnapshot, ClientError> {
        let Ready {
            quality,
            upload,
            checked,
        } = ready;
        if let Err(err) = self
            .edit_settings(|settings| settings.set_screen_share_quality(quality))
            .await
        {
            tracing::warn!(error = %err, "could not remember the quality of the screen share");
        }
        self.remember_share_audio_choice(&audio).await;

        let capturer = match checked.capturer {
            Some(open) => open,
            None => {
                let (max_width, max_height) = quality.resolution.size();
                let config = CaptureConfig {
                    max_width,
                    max_height,
                    fps: quality.fps,
                    allow_gpu: true,
                };
                tokio::task::spawn_blocking(move || {
                    open_screen_capturer(checked.id.as_deref(), &config)
                })
                .await
                .map_err(|e| {
                    ClientError::InvalidInput(format!("screen capture init panicked: {e}"))
                })?
                .map_err(|e| ClientError::Video(e.into()))?
            }
        };
        let (sound, notice) = self.open_share_audio_for(&audio).await;
        let limit = session.capabilities().max_screen_share_bitrate_kbps;
        self.start_share(ShareStart {
            capturer,
            audio: sound,
            name: None,
            notice,
            budget: ShareBudget {
                quality,
                cap_bps: share_cap_bps(upload.measured.upload_bps, limit),
            },
            upload: Some(upload),
        })
        .await
    }

    async fn look_at_network(&self) -> bool {
        look_at_network(&self.state, &self.share_desk).await
    }

    /// The result that holds for `session`, if there is one.
    pub(super) async fn known_upload(&self, session: &Arc<ClientSession>) -> Option<KnownUpload> {
        let session = Arc::clone(session);
        let desk = Arc::clone(&self.share_desk);
        tokio::task::spawn_blocking(move || desk.known(&NetPath::of(&session)))
            .await
            .ok()
            .flatten()
    }
}

/// Tell the desk how the server is reached now. `true` when that way needs a test.
async fn look_at_network(state: &RwLock<ControllerState>, desk: &Arc<ShareDesk>) -> bool {
    let session = state.read().await.session.clone();
    let desk = Arc::clone(desk);
    tokio::task::spawn_blocking(move || {
        let session = session.filter(|session| !session.is_closed());
        let limit = session
            .as_ref()
            .and_then(|session| session.capabilities().max_screen_share_bitrate_kbps);
        desk.set_path(session.as_ref().map(NetPath::of), limit)
    })
    .await
    .unwrap_or(true)
}

/// Upload that makes full use of the server's limit, with a little to spare.
fn enough_for(limit_kbps: u32) -> u64 {
    u64::from(limit_kbps) * 1_000 * 5 / 3 * 11 / 10
}

fn source_problem(err: &VideoError) -> String {
    let device = if cfg!(target_os = "android") {
        "phone"
    } else {
        "computer"
    };
    match err {
        VideoError::CodecUnavailable(detail) => format!(
            "This {device} has no H.264 video encoder that works, so it cannot share its screen \
             ({detail})."
        ),
        VideoError::EncodeFailed(detail) => {
            format!("The video encoder of this {device} does not work ({detail}).")
        }
        other => other.to_string(),
    }
}
