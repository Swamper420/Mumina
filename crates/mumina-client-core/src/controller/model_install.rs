//! DPDFNet model installation for `ClientController`: manual downloads plus the opt-in
//! background auto-installer (installer-bundled weights first, then a verified download).

use std::path::PathBuf;
use std::sync::Arc;

use mumina_audio::find_model;
use tokio::sync::{RwLock, broadcast};
use tracing::{info, warn};

use super::{
    ClientController, ClientSnapshot, ControllerEvent, ControllerState, ModelAutoInstallState,
    ModelInstallSource,
};
use crate::ClientError;
use crate::settings::{ClientSettings, DenoiserBackend};

type SharedState = Arc<RwLock<ControllerState>>;

impl ClientController {
    pub async fn download_model(&self, model_id: String) -> Result<ClientSnapshot, ClientError> {
        let manager = {
            let guard = self.state.read().await;
            guard.engine.model_manager()
        };
        manager.download_model(&model_id).await?;
        Ok(after_model_installed(&self.state, &self.events_tx, &model_id).await)
    }

    /// Opt in to automatic installation of the selected DPDFNet model. Only the desktop host
    /// calls this, so headless tests never touch the network. `bundled_models_dir` points at
    /// weights shipped with the installer and is tried before downloading.
    pub async fn enable_model_auto_install(&self, bundled_models_dir: Option<PathBuf>) {
        {
            let mut guard = self.state.write().await;
            guard.model.bundled_models_dir = bundled_models_dir;
            guard.model.model_auto_install_enabled = true;
        }
        run_model_auto_install(Arc::clone(&self.state), self.events_tx.clone()).await;
    }

    /// Background re-check after a settings change that could require a different model.
    pub(super) fn spawn_model_auto_install(&self) {
        let state = Arc::clone(&self.state);
        let events_tx = self.events_tx.clone();
        tokio::spawn(run_model_auto_install(state, events_tx));
    }
}

/// Whether a settings change may require installing a (different) model.
pub(super) fn model_settings_changed(prev: &ClientSettings, next: &ClientSettings) -> bool {
    prev.dpdfnet_model != next.dpdfnet_model
        || prev.noise_suppression_enabled != next.noise_suppression_enabled
        || prev.denoiser_backend != next.denoiser_backend
        || (!prev.auto_install_models && next.auto_install_models)
}

fn wants_dpdfnet(settings: &ClientSettings) -> bool {
    settings.noise_suppression_enabled && settings.denoiser_backend == DenoiserBackend::DpdfNet
}

async fn set_install_state(
    state: &SharedState,
    events_tx: &broadcast::Sender<ControllerEvent>,
    next: ModelAutoInstallState,
) {
    let snap = {
        let mut guard = state.write().await;
        let current = guard.engine.settings();
        guard.model.model_auto_install = match &next {
            ModelAutoInstallState::Failed { model_id, .. }
                if !wants_dpdfnet(current) || *model_id != current.dpdfnet_model =>
            {
                ModelAutoInstallState::Idle
            }
            _ => next,
        };
        guard.build_snapshot().await
    };
    let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
}

async fn run_model_auto_install(state: SharedState, events_tx: broadcast::Sender<ControllerEvent>) {
    // A settings change during an install cannot start a second installer.
    // Once the first finishes, pick up the newest selection even on failure.
    loop {
        let settings = state.read().await.engine.settings().clone();
        install_selected(&state, &events_tx, &settings).await;
        let guard = state.read().await;
        if !model_settings_changed(&settings, guard.engine.settings()) {
            break;
        }
    }
}

async fn install_selected(
    state: &SharedState,
    events_tx: &broadcast::Sender<ControllerEvent>,
    settings: &ClientSettings,
) {
    let (manager, bundled_dir) = {
        let guard = state.read().await;
        if !guard.model.model_auto_install_enabled
            || matches!(
                guard.model.model_auto_install,
                ModelAutoInstallState::Installing { .. }
            )
        {
            return;
        }
        (
            guard.engine.model_manager(),
            guard.model.bundled_models_dir.clone(),
        )
    };
    if !wants_dpdfnet(settings) {
        return;
    }
    let model_id = settings.dpdfnet_model.clone();
    let Some(entry) = find_model(&model_id) else {
        return;
    };

    // SHA-256 of ~10 MB weights + filesystem probes: keep off the async workers.
    let probe_manager = manager.clone();
    let probe_id = model_id.clone();
    let probe_file = entry.filename.clone();
    let (verified, bundled_path) = tokio::task::spawn_blocking(move || {
        let bundled = bundled_dir
            .map(|dir| dir.join(&probe_file))
            .filter(|p| p.is_file());
        (probe_manager.is_verified(&probe_id), bundled)
    })
    .await
    .unwrap_or((false, None));

    if verified {
        return;
    }
    let source = match (&bundled_path, settings.auto_install_models) {
        (Some(_), _) => ModelInstallSource::Bundled,
        (None, true) => ModelInstallSource::Download,
        (None, false) => return,
    };

    {
        let mut guard = state.write().await;
        if model_settings_changed(settings, guard.engine.settings())
            || settings.auto_install_models != guard.engine.settings().auto_install_models
            || matches!(
                guard.model.model_auto_install,
                ModelAutoInstallState::Installing { .. }
            )
        {
            return; // another run won the race
        }
        guard.model.model_auto_install = ModelAutoInstallState::Installing {
            model_id: model_id.clone(),
            source,
            expected_size_bytes: entry.size_bytes,
        };
        let snap = guard.build_snapshot().await;
        let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
    }

    let mut result: Result<(), ClientError> = Err(ClientError::InvalidInput(
        "no model install source available".to_string(),
    ));
    if let Some(path) = bundled_path {
        let copy_manager = manager.clone();
        let copy_id = model_id.clone();
        result = tokio::task::spawn_blocking(move || {
            copy_manager.install_from_file(&copy_id, &path).map(|_| ())
        })
        .await
        .unwrap_or_else(|e| {
            Err(ClientError::InvalidInput(format!(
                "install task failed: {e}"
            )))
        });
        if let Err(err) = &result {
            warn!(model = %model_id, error = %err, "bundled DPDFNet model rejected");
        }
    }
    let still_selected = {
        let guard = state.read().await;
        let current = guard.engine.settings();
        current.auto_install_models && wants_dpdfnet(current) && current.dpdfnet_model == model_id
    };
    if result.is_err() && settings.auto_install_models && still_selected {
        set_install_state(
            state,
            events_tx,
            ModelAutoInstallState::Installing {
                model_id: model_id.clone(),
                source: ModelInstallSource::Download,
                expected_size_bytes: entry.size_bytes,
            },
        )
        .await;
        result = manager.download_model(&model_id).await.map(|_| ());
    }

    match result {
        Ok(()) => {
            info!(model = %model_id, ?source, "DPDFNet model installed automatically");
            after_model_installed(state, events_tx, &model_id).await;
        }
        Err(err) => {
            warn!(model = %model_id, error = %err, "automatic DPDFNet model install failed");
            set_install_state(
                state,
                events_tx,
                ModelAutoInstallState::Failed {
                    model_id,
                    reason: err.to_string(),
                },
            )
            .await;
        }
    }
}

/// Refresh model inventory, clear install status, and restart audio if the newly installed
/// model is the active one so DPDFNet takes effect immediately.
async fn after_model_installed(
    state: &SharedState,
    events_tx: &broadcast::Sender<ControllerEvent>,
    model_id: &str,
) -> ClientSnapshot {
    let manager = {
        let guard = state.read().await;
        guard.engine.model_manager()
    };
    let models = tokio::task::spawn_blocking(move || manager.list_models())
        .await
        .unwrap_or_default();

    let snapshot = {
        let mut guard = state.write().await;
        guard.model.models = models;
        let clears_status = match &guard.model.model_auto_install {
            ModelAutoInstallState::Idle => false,
            ModelAutoInstallState::Installing { model_id: m, .. }
            | ModelAutoInstallState::Failed { model_id: m, .. } => m == model_id,
        };
        if clears_status {
            guard.model.model_auto_install = ModelAutoInstallState::Idle;
        }
        let settings = guard.engine.settings();
        if settings.dpdfnet_model == model_id && wants_dpdfnet(settings) {
            if guard.voice.current_channel_id.is_some()
                && let Some(session) = guard.session.clone()
            {
                ClientController::start_audio_locked(&mut guard, session);
            } else if guard.voice.loopback_active {
                guard.stop_audio();
                ClientController::start_loopback_with(state, events_tx, &mut guard);
            }
        }
        guard.build_snapshot().await
    };
    let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
    snapshot
}
