//! Thin typed wrapper around `tauri-plugin-updater` for signed desktop client updates.
//!
//! Downloads and Minisign signature verification happen before touching any active voice
//! session; only once verified bytes are ready do we gracefully disconnect QUIC, install,
//! and restart the application.

use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::ClientController;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex as AsyncMutex;
use tracing::{info, warn};

/// Typed outcome of checking GitHub Releases for a newer signed client build.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum UpdateCheckResult {
    UpToDate {
        current_version: String,
    },
    Available {
        current_version: String,
        version: String,
        notes: Option<String>,
        published_at: Option<String>,
    },
    Unconfigured {
        current_version: String,
        reason: String,
    },
}

/// Download progress payload emitted on `mumina://update-progress`.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateDownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

/// Holds the latest discovered update so `install_update` can install without re-fetching metadata.
#[derive(Default)]
pub struct UpdaterState {
    pending: AsyncMutex<Option<Update>>,
}

/// Read the configured Minisign public key from `tauri.conf.json` (`plugins.updater.pubkey`).
/// Returns `None` when empty so dev/unsigned builds report `Unconfigured` explicitly.
pub fn configured_pubkey(app: &AppHandle) -> Option<String> {
    let raw = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())?
        .trim();
    if raw.is_empty() {
        None
    } else {
        Some(raw.to_string())
    }
}

pub async fn check_for_update(
    app: &AppHandle,
    updater_state: &UpdaterState,
) -> Result<UpdateCheckResult, String> {
    let current_version = app.package_info().version.to_string();
    if configured_pubkey(app).is_none() {
        return Ok(UpdateCheckResult::Unconfigured {
            current_version,
            reason: "Auto-updates are not signed in this build (no updater public key configured)."
                .to_string(),
        });
    }

    let updater = app
        .updater()
        .map_err(|e| format!("failed to initialize updater: {e}"))?;
    match updater
        .check()
        .await
        .map_err(|e| format!("update check failed: {e}"))?
    {
        Some(update) => {
            let version = update.version.clone();
            let notes = update
                .body
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let published_at = update.date.map(|d| d.to_string());
            info!(
                current = %current_version,
                next = %version,
                "signed client update available"
            );
            *updater_state.pending.lock().await = Some(update);
            Ok(UpdateCheckResult::Available {
                current_version,
                version,
                notes,
                published_at,
            })
        }
        None => {
            *updater_state.pending.lock().await = None;
            Ok(UpdateCheckResult::UpToDate { current_version })
        }
    }
}

pub async fn install_update(
    app: &AppHandle,
    updater_state: &UpdaterState,
    controller: &Arc<ClientController>,
) -> Result<(), String> {
    if configured_pubkey(app).is_none() {
        return Err(
            "Auto-updates are not signed in this build (no updater public key configured)."
                .to_string(),
        );
    }

    let update = {
        let cached = updater_state.pending.lock().await.take();
        match cached {
            Some(u) => u,
            None => app
                .updater()
                .map_err(|e| format!("failed to initialize updater: {e}"))?
                .check()
                .await
                .map_err(|e| format!("update check failed: {e}"))?
                .ok_or_else(|| "Mumina is already up to date.".to_string())?,
        }
    };

    let version = update.version.clone();
    info!(version = %version, "downloading signed client update");

    let progress_app = app.clone();
    let mut downloaded_bytes: u64 = 0;
    let bytes = update
        .download(
            move |chunk_len, total_bytes| {
                downloaded_bytes = downloaded_bytes.saturating_add(chunk_len as u64);
                let _ = progress_app.emit(
                    "mumina://update-progress",
                    UpdateDownloadProgress {
                        downloaded_bytes,
                        total_bytes,
                    },
                );
            },
            || {},
        )
        .await
        .map_err(|e| {
            warn!(version = %version, error = %e, "client update download or signature verification failed");
            format!("update download failed: {e}")
        })?;

    info!(
        version = %version,
        bytes = bytes.len(),
        "update downloaded and signature verified; disconnecting session before install"
    );
    let _ = tokio::time::timeout(Duration::from_millis(300), controller.disconnect()).await;

    update
        .install(&bytes)
        .map_err(|e| format!("failed to install update: {e}"))?;

    info!(version = %version, "update installed; restarting Mumina");
    app.restart();
}
