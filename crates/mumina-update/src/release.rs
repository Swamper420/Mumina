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
const JSON_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
const MAX_REDIRECTS: usize = 10;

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
    pub fn manifest_sig_url(&self) -> String {
        format!("{}/latest/download/latest.json.sig", self.base)
    }

    #[must_use]
    pub fn asset_url(&self, version: &Version, asset: &str) -> String {
        format!("{}/download/v{version}/{asset}", self.base)
    }

    #[must_use]
    pub fn delta_url(&self, patch: &str) -> String {
        format!("{}/download/deltas/{patch}", self.base)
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
    https_only: bool,
}

impl Http {
    pub fn new() -> Result<Self> {
        Self::build(true)
    }

    /// Build a client that also permits plain HTTP (for local loopback tests only).
    #[doc(hidden)]
    pub fn for_loopback_test() -> Result<Self> {
        Self::build(false)
    }

    fn build(https_only: bool) -> Result<Self> {
        // Justification: `ring` matches the rest of the workspace (no NASM/Perl toolchain).
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let redirect = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS {
                return attempt.error("too many redirects");
            }
            let target = attempt.url();
            if https_only && target.scheme() != "https" {
                return attempt.error("redirect to non-HTTPS URL refused");
            }
            if !matches!(target.scheme(), "https" | "http") {
                return attempt.error("redirect to unsupported URL scheme refused");
            }
            let origin_host = attempt.previous().first().and_then(|u| u.host_str());
            if !is_allowed_redirect_host(origin_host, target.host_str()) {
                return attempt.error("redirect to untrusted host refused");
            }
            attempt.follow()
        });
        let builder = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .timeout(DOWNLOAD_TIMEOUT)
            .https_only(https_only)
            .redirect(redirect)
            .user_agent(concat!("mumina-update/", env!("CARGO_PKG_VERSION")));
        #[cfg(target_os = "android")]
        let builder = builder.tls_certs_only(android_system_roots());
        let client = builder
            .build()
            .map_err(|e| UpdateError::Http(format!("HTTP client init failed: {e}")))?;
        Ok(Self { client, https_only })
    }

    /// Verify that `url` uses an allowed scheme (HTTPS in production) and has a host.
    pub fn validate_url(&self, url: &str) -> Result<()> {
        let parsed =
            reqwest::Url::parse(url).map_err(|e| UpdateError::Http(format!("{url}: {e}")))?;
        if self.https_only && parsed.scheme() != "https" {
            return Err(UpdateError::Http(format!("{url}: HTTPS is required")));
        }
        if !matches!(parsed.scheme(), "https" | "http") {
            return Err(UpdateError::Http(format!(
                "{url}: unsupported URL scheme '{}'",
                parsed.scheme()
            )));
        }
        if parsed.host_str().is_none_or(str::is_empty) {
            return Err(UpdateError::Http(format!("{url}: missing host")));
        }
        Ok(())
    }

    async fn get(&self, url: &str, timeout: Duration) -> Result<reqwest::Response> {
        self.validate_url(url)?;
        self.client
            .get(url)
            .timeout(timeout)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| UpdateError::Http(format!("{url}: {e}")))
    }

    /// Fetch a small text file (manifest, signature).
    pub async fn get_text(&self, url: &str, max_bytes: u64) -> Result<String> {
        let mut resp = self.get(url, JSON_TIMEOUT).await?;
        if let Some(len) = resp.content_length()
            && len > max_bytes
        {
            return Err(UpdateError::Http(format!(
                "{url}: larger than {max_bytes} bytes"
            )));
        }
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
        self.download_with_progress(url, dest, |_, _| {}).await
    }

    /// Report bytes written after each chunk, with the response length when known.
    pub async fn download_with_progress(
        &self,
        url: &str,
        dest: &Path,
        mut progress: impl FnMut(u64, Option<u64>),
    ) -> Result<u64> {
        let mut resp = self.get(url, DOWNLOAD_TIMEOUT).await?;
        let content_length = resp.content_length();
        if let Some(len) = content_length
            && len > MAX_BUNDLE_BYTES
        {
            return Err(UpdateError::Http(format!(
                "{url}: larger than {MAX_BUNDLE_BYTES} bytes"
            )));
        }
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
            progress(total, content_length);
        }
        file.sync_all()
            .await
            .map_err(|e| UpdateError::io(dest, e))?;
        Ok(total)
    }
}

fn is_allowed_redirect_host(origin: Option<&str>, target: Option<&str>) -> bool {
    let (Some(origin), Some(target)) = (origin, target) else {
        return false;
    };
    let origin = origin.to_ascii_lowercase();
    let target = target.to_ascii_lowercase();
    if origin == target {
        return true;
    }
    let is_github = origin == "github.com" || origin.ends_with(".github.com");
    is_github
        && (target == "github.com"
            || target.ends_with(".github.com")
            || target.ends_with(".githubusercontent.com"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio::net::TcpListener;
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn download_reports_bytes_before_the_response_finishes() {
        let http = Http::for_loopback_test().unwrap();
        let dest =
            std::env::temp_dir().join(format!("mumina-update-progress-{}", std::process::id()));
        for content_length in [Some(8), None] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/bundle", listener.local_addr().unwrap());
            let (observed, wait_for_progress) = oneshot::channel();
            let server = tokio::spawn(async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(stream.read_u8().await.unwrap());
                }
                let response: &[u8] = if content_length.is_some() {
                    b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\n"
                } else {
                    b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n"
                };
                stream.write_all(response).await.unwrap();
                stream.write_all(b"abcd").await.unwrap();
                wait_for_progress.await.unwrap();
                stream.write_all(b"efgh").await.unwrap();
            });
            let mut observed = Some(observed);
            let mut received = 0;
            let result = tokio::time::timeout(
                Duration::from_secs(5),
                http.download_with_progress(&url, &dest, |written, total| {
                    assert_eq!(total, content_length);
                    assert!(written > received);
                    received = written;
                    if written == 4 {
                        observed.take().unwrap().send(()).unwrap();
                    }
                }),
            )
            .await;
            let contents = tokio::fs::read(&dest).await;
            let _ = tokio::fs::remove_file(&dest).await;
            assert_eq!(result.unwrap().unwrap(), 8);
            assert_eq!(received, 8);
            assert_eq!(contents.unwrap(), b"abcdefgh");
            server.await.unwrap();
        }
    }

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
