//! Embedded DPDFNet model manifest and SHA-256 verification helpers.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::AudioError;

const MANIFEST_JSON: &str = include_str!("../../../models/manifest.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelManifestEntry {
    pub id: String,
    pub description: String,
    pub filename: String,
    pub sample_rate_hz: u32,
    pub hop_samples: usize,
    pub source_repo: String,
    pub download_url: String,
    pub preferred_runtime: String,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelManifest {
    pub schema_version: u32,
    pub note: String,
    pub models: Vec<ModelManifestEntry>,
}

static MANIFEST: OnceLock<ModelManifest> = OnceLock::new();

/// Return the embedded model manifest compiled from `models/manifest.json`.
#[must_use]
pub fn default_model_manifest() -> &'static ModelManifest {
    MANIFEST.get_or_init(|| {
        serde_json::from_str(MANIFEST_JSON)
            .expect("embedded models/manifest.json must be valid JSON")
    })
}

/// Look up a model entry by its manifest `id`.
#[must_use]
pub fn find_model(id: &str) -> Option<&'static ModelManifestEntry> {
    default_model_manifest().models.iter().find(|m| m.id == id)
}

/// Compute lowercase hex SHA-256 digest of a file on disk using buffered I/O.
pub fn compute_file_sha256(path: &Path) -> Result<String, AudioError> {
    let file = File::open(path)
        .map_err(|e| AudioError::Denoiser(format!("open model {}: {e}", path.display())))?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buf)
            .map_err(|e| AudioError::Denoiser(format!("read model {}: {e}", path.display())))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Verify that `path` exists and matches `expected_sha256` (case-insensitive hex).
pub fn verify_model_sha256(path: &Path, expected_sha256: &str) -> Result<bool, AudioError> {
    if !path.is_file() {
        return Ok(false);
    }
    let actual = compute_file_sha256(path)?;
    Ok(actual.eq_ignore_ascii_case(expected_sha256.trim()))
}
