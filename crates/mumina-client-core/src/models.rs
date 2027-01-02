//! DPDFNet model storage, download, and SHA-256 verification manager.

use std::fs;
use std::io::{Read, Write};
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
    /// Unknown model IDs return an empty path and `None`.
    #[must_use]
    pub fn resolve_model(&self, model_id: &str) -> (PathBuf, Option<String>) {
        if let Some(entry) = find_model(model_id) {
            (self.models_dir.join(&entry.filename), entry.sha256.clone())
        } else {
            (PathBuf::new(), None)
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
        let suffix = hex::encode(mumina_crypto::random_bytes::<8>());
        let tmp_dest = self.models_dir.join(format!(
            "{}.{}-{suffix}.part",
            entry.filename,
            std::process::id()
        ));

        let builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(300))
            .user_agent(concat!("Mumina/", env!("CARGO_PKG_VERSION")));
        #[cfg(target_os = "android")]
        let builder = builder.tls_certs_only(android_system_roots());
        let client = builder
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
            let next_total = total_bytes.saturating_add(chunk.len() as u64);
            if entry.size_bytes > 0 && next_total > entry.size_bytes {
                drop(file);
                let _ = tokio::fs::remove_file(&tmp_dest).await;
                return Err(ClientError::InvalidInput(format!(
                    "download exceeded expected size for {}: limit {} bytes",
                    entry.id, entry.size_bytes
                )));
            }
            file.write_all(&chunk).await?;
            hasher.update(&chunk);
            total_bytes = next_total;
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

    /// Whether the manifest entry for `model_id` is installed with a matching SHA-256.
    #[must_use]
    pub fn is_verified(&self, model_id: &str) -> bool {
        find_model(model_id).is_some_and(|entry| self.status_for_entry(entry).verified)
    }

    /// Install a model from a local copy (e.g. weights bundled with the desktop installer),
    /// verifying size and SHA-256 against `models/manifest.json` before atomically moving it
    /// into place. Blocking: call from `spawn_blocking`.
    pub fn install_from_file(
        &self,
        model_id: &str,
        source: &Path,
    ) -> Result<ModelInstallStatus, ClientError> {
        let entry = find_model(model_id)
            .ok_or_else(|| ClientError::InvalidInput(format!("unknown model '{model_id}'")))?;
        let expected_sha = entry.sha256.as_deref().ok_or_else(|| {
            ClientError::InvalidInput(format!("model '{model_id}' has no pinned SHA-256"))
        })?;
        install_verified_copy(
            source,
            &self.models_dir,
            &entry.filename,
            expected_sha,
            entry.size_bytes,
        )?;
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

/// Stream `source` into `<dest_dir>/<filename>.part` while hashing, then rename into place
/// only if the SHA-256 (and, when non-zero, the byte size) match.
fn install_verified_copy(
    source: &Path,
    dest_dir: &Path,
    filename: &str,
    expected_sha256: &str,
    expected_size: u64,
) -> Result<(), ClientError> {
    fs::create_dir_all(dest_dir)?;
    let dest = dest_dir.join(filename);
    let tmp_dest = dest_dir.join(format!("{filename}.part"));

    let mut input = fs::File::open(source)?;
    let mut output = fs::File::create(&tmp_dest)?;
    let mut hasher = Sha256::new();
    let mut total: u64 = 0;
    let mut buf = vec![0_u8; 64 * 1024];
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        output.write_all(&buf[..n])?;
        total += n as u64;
    }
    output.flush()?;
    drop(output);

    let actual = hex::encode(hasher.finalize());
    let mismatch = if !actual.eq_ignore_ascii_case(expected_sha256.trim()) {
        Some(format!(
            "SHA-256 mismatch for {filename}: expected {expected_sha256}, got {actual}"
        ))
    } else if expected_size > 0 && total != expected_size {
        Some(format!(
            "size mismatch for {filename}: expected {expected_size} bytes, got {total}"
        ))
    } else {
        None
    };
    if let Some(reason) = mismatch {
        let _ = fs::remove_file(&tmp_dest);
        return Err(ClientError::InvalidInput(reason));
    }

    if dest.exists() {
        fs::remove_file(&dest)?;
    }
    fs::rename(&tmp_dest, &dest)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mumina-models-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn verified_copy_installs_matching_file() {
        let dir = temp_dir("copy-ok");
        let src = dir.join("source.onnx");
        let payload = b"fake model weights for checksum test";
        fs::write(&src, payload).expect("write source");
        let sha = hex::encode(Sha256::digest(payload));

        let dest_dir = dir.join("models");
        install_verified_copy(&src, &dest_dir, "m.onnx", &sha, payload.len() as u64)
            .expect("install");
        assert_eq!(fs::read(dest_dir.join("m.onnx")).expect("read"), payload);
        assert!(!dest_dir.join("m.onnx.part").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn verified_copy_rejects_checksum_mismatch_without_leaving_files() {
        let dir = temp_dir("copy-bad");
        let src = dir.join("source.onnx");
        fs::write(&src, b"tampered").expect("write source");

        let dest_dir = dir.join("models");
        let err = install_verified_copy(&src, &dest_dir, "m.onnx", &"0".repeat(64), 0)
            .expect_err("must reject");
        assert!(err.to_string().contains("SHA-256 mismatch"));
        assert!(!dest_dir.join("m.onnx").exists());
        assert!(!dest_dir.join("m.onnx.part").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_from_file_rejects_wrong_bundled_weights() {
        let dir = temp_dir("bundle-bad");
        let src = dir.join("dpdfnet2_48khz_hr.onnx");
        fs::write(&src, b"not the real model").expect("write source");
        let manager = ModelManager::new(&dir);
        assert!(
            manager
                .install_from_file("dpdfnet2_48khz_hr", &src)
                .is_err()
        );
        assert!(!manager.is_verified("dpdfnet2_48khz_hr"));
        let _ = fs::remove_dir_all(&dir);
    }
}

/// Android has no `rustls-platform-verifier` set-up without its Java component: trust the
/// system CA store (the same certificates the platform verifier would use) read from disk.
#[cfg(target_os = "android")]
fn android_system_roots() -> Vec<reqwest::Certificate> {
    let mut roots = Vec::new();
    // Android 14+ keeps the updatable store in the Conscrypt APEX; older releases in /system.
    for dir in [
        "/apex/com.android.conscrypt/cacerts",
        "/system/etc/security/cacerts",
    ] {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if let Ok(pem) = std::fs::read(entry.path())
                && let Ok(cert) = reqwest::Certificate::from_pem(&pem)
            {
                roots.push(cert);
            }
        }
        if !roots.is_empty() {
            break;
        }
    }
    roots
}
