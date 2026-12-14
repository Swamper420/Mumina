//! Screen-share sound in the controller: what the Share Screen dialog can offer, opening the
//! capture for a new share (a failure never blocks the picture), and per-presenter volume.

use mumina_audio::{
    ShareAudioApp, ShareAudioCapture, ShareAudioMode, ShareAudioSource, ShareAudioSupport,
    list_share_audio_apps, open_share_audio, share_audio_support,
};
use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::SessionId;
use serde::{Deserialize, Serialize};
use tracing::warn;

use super::{ClientController, ClientSnapshot, ControllerEvent};

/// Sound to share along with the screen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareAudioRequest {
    pub enabled: bool,
    /// Linux: the application to share sound from (an id from [`ShareAudioOptions::apps`]).
    #[serde(default)]
    pub app_id: Option<String>,
}

/// What the Share Screen dialog offers for sound on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareAudioOptions {
    pub support: ShareAudioSupport,
    /// Applications currently playing sound (Linux); empty in whole-system mode.
    pub apps: Vec<ShareAudioApp>,
}

/// An opened share-audio source, or why the share goes ahead without sound.
pub(super) type OpenedShareAudio = (Option<Box<dyn ShareAudioCapture>>, Option<String>);

impl ClientController {
    /// Platform support plus, on Linux, the applications that are playing sound right now.
    pub async fn share_audio_options(&self) -> ShareAudioOptions {
        tokio::task::spawn_blocking(|| {
            let support = share_audio_support();
            let apps = if support.available && support.mode == ShareAudioMode::Application {
                list_share_audio_apps()
            } else {
                Vec::new()
            };
            ShareAudioOptions { support, apps }
        })
        .await
        .unwrap_or_else(|e| ShareAudioOptions {
            support: ShareAudioSupport {
                mode: ShareAudioMode::SystemExceptSelf,
                available: false,
                reason: Some(format!("audio probe panicked: {e}")),
            },
            apps: Vec::new(),
        })
    }

    /// Playback volume (0–200 %) and mute for one watched presenter's sound, persisted by
    /// the presenter's Ed25519 fingerprint across reconnects and restarts.
    pub async fn set_screen_share_volume(
        &self,
        presenter: SessionId,
        volume_pct: u16,
        muted: bool,
    ) -> ClientSnapshot {
        let clamped_pct = volume_pct.min(200);
        let peer_fp = {
            let session = self.state.read().await.session.clone();
            if let Some(sess) = session {
                sess.peers()
                    .await
                    .into_iter()
                    .find(|p| p.session_id == presenter)
                    .map(|p| format_pubkey_fingerprint(&p.pubkey))
            } else {
                None
            }
        };

        let snapshot = {
            let mut guard = self.state.write().await;
            self.video_hub
                .audio
                .set_level(presenter, clamped_pct, muted);
            let mut pref = guard
                .peer_overrides
                .get(&presenter)
                .copied()
                .or_else(|| {
                    peer_fp
                        .as_deref()
                        .and_then(|fp| guard.engine.settings().peer_preferences.get(fp).copied())
                })
                .unwrap_or_default();
            pref.screen_share_volume_pct = clamped_pct;
            pref.screen_share_muted = muted;
            if pref.is_default() {
                guard.peer_overrides.remove(&presenter);
            } else {
                guard.peer_overrides.insert(presenter, pref);
            }
            if let Some(fp) = peer_fp {
                let mut next = guard.engine.settings().clone();
                if pref.is_default() {
                    next.peer_preferences.remove(&fp);
                } else {
                    next.peer_preferences.insert(fp, pref);
                }
                if let Err(err) = guard.engine.update_settings(next) {
                    warn!(error = %err, "failed to persist screen-share audio preference");
                }
            }
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        snapshot
    }

    /// `(volume %, muted)` for one presenter's sound.
    #[must_use]
    pub fn screen_share_volume(&self, presenter: SessionId) -> (u16, bool) {
        self.video_hub.audio.level(presenter)
    }

    /// Open the sound source for a share that is about to start. Never fails the share: when
    /// sound is unavailable the second value says why, for the share notice.
    pub(super) async fn open_share_audio_for(&self, req: &ShareAudioRequest) -> OpenedShareAudio {
        if !req.enabled {
            return (None, None);
        }
        let req = req.clone();
        let opened = tokio::task::spawn_blocking(move || {
            let support = share_audio_support();
            if !support.available {
                return Err(support
                    .reason
                    .unwrap_or_else(|| "not supported here".into()));
            }
            let source = match support.mode {
                ShareAudioMode::SystemExceptSelf => ShareAudioSource::SystemExceptSelf,
                ShareAudioMode::Application => {
                    match req.app_id.filter(|id| !id.trim().is_empty()) {
                        Some(id) => ShareAudioSource::Application { id },
                        None => return Err("no application was chosen to share sound from".into()),
                    }
                }
            };
            open_share_audio(&source).map_err(|e| e.to_string())
        })
        .await
        .unwrap_or_else(|e| Err(format!("audio capture init panicked: {e}")));
        match opened {
            Ok(capture) => (Some(capture), None),
            Err(reason) => {
                warn!(%reason, "screen share continues without sound");
                (None, Some(format!("Sharing without sound: {reason}")))
            }
        }
    }

    /// Remember the dialog's sound choice so the next share starts the same way.
    pub(super) async fn remember_share_audio_choice(&self, req: &ShareAudioRequest) {
        let app = req.app_id.as_deref().filter(|a| !a.trim().is_empty());
        if let Err(err) = self
            .edit_settings(|settings| {
                settings.screen_share_audio = req.enabled;
                if let Some(app) = app {
                    settings.screen_share_audio_app = app.to_string();
                }
            })
            .await
        {
            warn!(error = %err, "could not save the screen-share sound choice");
        }
    }
}
