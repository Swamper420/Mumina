//! Finding and downloading the latest release.
//!
//! The version comes from the release's `latest.json` (the desktop updater manifest), fetched
//! through GitHub's `releases/latest/download/` redirect, which skips pre-releases and needs no
//! API token. Assets are then fetched from `releases/download/v<version>/`.

use std::path::Path;
use std::time::Duration;

use semver::Version;
use tokio::io::AsyncWriteExt;

use crate::{Result, UpdateError};

/// Default GitHub repository that publishes releases.
pub const DEFAULT_REPO: &str = "Swamper420/Mumina";

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
/// Largest accepted bundle tarball.
pub const MAX_BUNDLE_BYTES: u64 = 1024 * 1024 * 1024;

/// Where releases are downloaded from.
#[derive(Debug, Clone)]
pub struct ReleaseSource {
    /// Base URL such as `https://github.com/<owner>/<repo>/releases`, without a trailing slash.
    base: String,
}

impl ReleaseSource {
    #[must_use]
    pub fn github(repo: &str) -> Self {
        Self::from_base_url(&format!("https://github.com/{repo}/releases"))
    }

    /// A mirror laid out like GitHub releases (`latest/download/…`, `download/v<ver>/…`).
    #[must_use]
    pub fn from_base_url(base: &str) -> Self {
        Self {
            base: base.trim_end_matches('/').to_owned(),
        }
    }

    #[must_use]
    pub fn manifest_url(&self) -> String {
        format!("{}/latest/download/latest.json", self.base)
    }

    #[must_use]
    pub fn asset_url(&self, version: &Version, asset: &str) -> String {
        format!("{}/download/v{version}/{asset}", self.base)
    }
}

/// Read the `version` field of a `latest.json` manifest.
pub fn parse_manifest_version(json: &str) -> Result<Version> {
    #[derive(serde::Deserialize)]
    struct Manifest {
        version: String,
    }
    let manifest: Manifest =
        serde_json::from_str(json).map_err(|e| UpdateError::Manifest(e.to_string()))?;
    let raw = manifest.version.trim();
    Version::parse(raw.strip_prefix('v').unwrap_or(raw))
        .map_err(|e| UpdateError::Manifest(format!("bad version '{raw}': {e}")))
}

/// Small HTTPS client for the manifest and assets.
pub struct Http {
    client: reqwest::Client,
}

impl Http {
    pub fn new() -> Result<Self> {
        // Justification: `ring` matches the rest of the workspace (no NASM/Perl toolchain).
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .user_agent(concat!("mumina-update/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| UpdateError::Http(format!("HTTP client init failed: {e}")))?;
        Ok(Self { client })
    }

    async fn get(&self, url: &str) -> Result<reqwest::Response> {
        self.client
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| UpdateError::Http(format!("{url}: {e}")))
    }

    /// Fetch a small text file (manifest, signature).
    pub async fn get_text(&self, url: &str, max_bytes: u64) -> Result<String> {
        let mut resp = self.get(url).await?;
        let mut body = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| UpdateError::Http(format!("{url}: {e}")))?
        {
            body.extend_from_slice(&chunk);
            if body.len() as u64 > max_bytes {
                return Err(UpdateError::Http(format!(
                    "{url}: larger than {max_bytes} bytes"
                )));
            }
        }
        String::from_utf8(body).map_err(|_| UpdateError::Http(format!("{url}: not UTF-8 text")))
    }

    /// The latest release version.
    pub async fn latest_version(&self, source: &ReleaseSource) -> Result<Version> {
        let json = self
            .get_text(&source.manifest_url(), MAX_MANIFEST_BYTES)
            .await?;
        parse_manifest_version(&json)
    }

    /// Stream `url` into a new file at `dest`.
    pub async fn download(&self, url: &str, dest: &Path) -> Result<u64> {
        let mut resp = self.get(url).await?;
        let mut file = tokio::fs::File::create(dest)
            .await
            .map_err(|e| UpdateError::io(dest, e))?;
        let mut total: u64 = 0;
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| UpdateError::Http(format!("{url}: {e}")))?
        {
            total += chunk.len() as u64;
            if total > MAX_BUNDLE_BYTES {
                return Err(UpdateError::Http(format!(
                    "{url}: larger than {MAX_BUNDLE_BYTES} bytes"
                )));
            }
            file.write_all(&chunk)
                .await
                .map_err(|e| UpdateError::io(dest, e))?;
        }
        file.sync_all()
            .await
            .map_err(|e| UpdateError::io(dest, e))?;
        Ok(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_version_and_urls() {
        let v = parse_manifest_version(r#"{"version":"0.5.1","notes":"x","platforms":{}}"#)
            .expect("parse");
        assert_eq!(v, Version::new(0, 5, 1));
        assert_eq!(
            parse_manifest_version(r#"{"version":"v1.2.3"}"#).expect("v prefix"),
            Version::new(1, 2, 3)
        );
        assert!(parse_manifest_version(r#"{"version":"latest"}"#).is_err());
        assert!(parse_manifest_version("not json").is_err());

        let src = ReleaseSource::github("owner/repo");
        assert_eq!(
            src.manifest_url(),
            "https://github.com/owner/repo/releases/latest/download/latest.json"
        );
        assert_eq!(
            src.asset_url(&v, "mumina-bot-linux-x86_64.tar.gz"),
            "https://github.com/owner/repo/releases/download/v0.5.1/mumina-bot-linux-x86_64.tar.gz"
        );
        assert_eq!(
            ReleaseSource::from_base_url("http://mirror/rel/").manifest_url(),
            "http://mirror/rel/latest/download/latest.json"
        );
    }
}
