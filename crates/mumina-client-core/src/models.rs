//! DPDFNet model storage, download, and SHA-256 verification manager.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mumina_audio::{ModelManifestEntry, default_model_manifest, find_model, verify_model_sha256};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::ClientError;

/// Installation and verification state of a manifest-tracked DPDFNet model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInstallStatus {
    pub id: String,
    pub description: String,
    pub filename: String,
    pub sample_rate_hz: u32,
    pub installed: bool,
    pub verified: bool,
    pub file_path: String,
    pub size_bytes: Option<u64>,
    pub expected_size_bytes: u64,
    pub sha256: Option<String>,
}

/// Manages DPDFNet model files under `<config_dir>/models/`.
#[derive(Debug, Clone)]
pub struct ModelManager {
    models_dir: PathBuf,
}

impl ModelManager {
    #[must_use]
    pub fn new(config_dir: &Path) -> Self {
        Self {
            models_dir: config_dir.join("models"),
        }
    }

    #[must_use]
    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    /// Resolve expected local file path and optional expected SHA-256 for a model ID.
    #[must_use]
    pub fn resolve_model(&self, model_id: &str) -> (PathBuf, Option<String>) {
        if let Some(entry) = find_model(model_id) {
            (self.models_dir.join(&entry.filename), entry.sha256.clone())
        } else {
            (self.models_dir.join(format!("{model_id}.onnx")), None)
        }
    }

    /// Inspect all models in `models/manifest.json` against disk and verify SHA-256 checksums.
    #[must_use]
    pub fn list_models(&self) -> Vec<ModelInstallStatus> {
        default_model_manifest()
            .models
            .iter()
            .map(|entry| self.status_for_entry(entry))
            .collect()
    }

    /// Inspect a single manifest entry.
    #[must_use]
    pub fn status_for_entry(&self, entry: &ModelManifestEntry) -> ModelInstallStatus {
        let path = self.models_dir.join(&entry.filename);
        let meta = fs::metadata(&path).ok().filter(|m| m.is_file());
        let installed = meta.is_some();
        let size_bytes = meta.map(|m| m.len());
        let verified = match (installed, entry.sha256.as_deref()) {
            (true, Some(expected)) => verify_model_sha256(&path, expected).unwrap_or(false),
            _ => false,
        };

        ModelInstallStatus {
            id: entry.id.clone(),
            description: entry.description.clone(),
            filename: entry.filename.clone(),
            sample_rate_hz: entry.sample_rate_hz,
            installed,
            verified,
            file_path: path.display().to_string(),
            size_bytes,
            expected_size_bytes: entry.size_bytes,
            sha256: entry.sha256.clone(),
        }
    }

    /// Download a model listed in `models/manifest.json`, verify its SHA-256, and atomically install it.
    pub async fn download_model(&self, model_id: &str) -> Result<ModelInstallStatus, ClientError> {
        let entry = find_model(model_id)
            .ok_or_else(|| ClientError::InvalidInput(format!("unknown model '{model_id}'")))?;

        // Justification: `ring` builds cleanly on Linux & Windows without requiring NASM/Perl
        // toolchains for `aws-lc-rs`, matching `mumina-net`.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        tokio::fs::create_dir_all(&self.models_dir).await?;
        let dest = self.models_dir.join(&entry.filename);
        let tmp_dest = self.models_dir.join(format!("{}.part", entry.filename));

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(300))
            .user_agent(concat!("Mumina/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| ClientError::InvalidInput(format!("HTTP client init failed: {e}")))?;

        let mut resp = client
            .get(&entry.download_url)
            .send()
            .await
            .map_err(|e| ClientError::InvalidInput(format!("download request failed: {e}")))?
            .error_for_status()
            .map_err(|e| ClientError::InvalidInput(format!("download HTTP error: {e}")))?;

        let mut file = tokio::fs::File::create(&tmp_dest).await?;
        let mut hasher = Sha256::new();
        let mut total_bytes: u64 = 0;

        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| ClientError::InvalidInput(format!("download stream error: {e}")))?
        {
            file.write_all(&chunk).await?;
            hasher.update(&chunk);
            total_bytes += chunk.len() as u64;
        }
        file.flush().await?;
        drop(file);

        let actual_sha = hex::encode(hasher.finalize());
        if let Some(expected_sha) = entry.sha256.as_deref()
            && !actual_sha.eq_ignore_ascii_case(expected_sha.trim())
        {
            let _ = tokio::fs::remove_file(&tmp_dest).await;
            return Err(ClientError::InvalidInput(format!(
                "SHA-256 mismatch for {}: expected {expected_sha}, got {actual_sha}",
                entry.id
            )));
        }

        if entry.size_bytes > 0 && total_bytes != entry.size_bytes {
            let _ = tokio::fs::remove_file(&tmp_dest).await;
            return Err(ClientError::InvalidInput(format!(
                "size mismatch for {}: expected {} bytes, got {total_bytes}",
                entry.id, entry.size_bytes
            )));
        }

        if dest.exists() {
            let _ = tokio::fs::remove_file(&dest).await;
        }
        tokio::fs::rename(&tmp_dest, &dest).await?;

        Ok(self.status_for_entry(entry))
    }

    /// Delete an installed model file from disk.
    pub fn delete_model(&self, model_id: &str) -> Result<ModelInstallStatus, ClientError> {
        let entry = find_model(model_id)
            .ok_or_else(|| ClientError::InvalidInput(format!("unknown model '{model_id}'")))?;
        let dest = self.models_dir.join(&entry.filename);
        if dest.is_file() {
            fs::remove_file(&dest)?;
        }
        Ok(self.status_for_entry(entry))
    }
}
