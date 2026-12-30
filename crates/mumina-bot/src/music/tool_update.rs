//! The bot's own copy of `yt-dlp`.
//!
//! A bot cannot replace a `yt-dlp` that the system installed, so it downloads the official
//! standalone program into its data folder and uses that one instead. The download must match the
//! checksum list of the same release and must start before it takes over; the copy before it is
//! kept in case the new one stops working. It runs with the bot's own rights, like any `yt-dlp`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

const RELEASES: &str = "https://github.com/yt-dlp/yt-dlp/releases";
const SUMS: &str = "SHA2-256SUMS";
const NAME: &str = "yt-dlp";
/// The programs are about 40 MB.
const MAX_PROGRAM_BYTES: u64 = 200 * 1024 * 1024;
const MAX_TEXT_BYTES: u64 = 256 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
/// The standalone program unpacks itself at every start.
const START_TIMEOUT: Duration = Duration::from_secs(60);

/// Installs releases of `yt-dlp` into one folder.
#[derive(Debug, Clone)]
pub struct ToolUpdater {
    dir: PathBuf,
    releases: String,
    http: reqwest::Client,
}

impl ToolUpdater {
    #[must_use]
    pub fn new(data_dir: &Path) -> Self {
        Self::from_releases(data_dir, RELEASES)
    }

    /// Like [`Self::new`] for a mirror of the releases.
    #[must_use]
    pub fn from_releases(data_dir: &Path, releases: &str) -> Self {
        mumina_session::install_tls_crypto_provider();
        Self {
            dir: data_dir.join("yt-dlp"),
            releases: releases.trim_end_matches('/').to_owned(),
            http: reqwest::Client::builder()
                .connect_timeout(REQUEST_TIMEOUT)
                .build()
                .unwrap_or_default(),
        }
    }

    /// The bot's own copy, if it has one.
    #[must_use]
    pub fn installed(&self) -> Option<PathBuf> {
        let path = self.dir.join(NAME);
        path.is_file().then_some(path)
    }

    /// The version of the newest release ("2026.12.12"): `<releases>/latest` leads to
    /// `<releases>/tag/<version>`.
    pub async fn latest(&self) -> Result<String, String> {
        let response = self
            .http
            .get(format!("{}/latest", self.releases))
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| failed(&e))?;
        response
            .url()
            .path_segments()
            .and_then(|mut parts| parts.next_back())
            .filter(|v| is_version(v))
            .map(str::to_owned)
            .ok_or_else(|| "The newest yt-dlp release could not be found.".to_owned())
    }

    /// Download `version`, check it, and use it from now on.
    pub async fn install(&self, version: &str) -> Result<PathBuf, String> {
        if !is_version(version) {
            return Err("That is not a yt-dlp version.".into());
        }
        let asset =
            asset_name().ok_or("yt-dlp has no download for this kind of computer.".to_owned())?;
        let base = format!("{}/download/{version}", self.releases);
        let sums = self.text(&format!("{base}/{SUMS}")).await?;
        let wanted = checksum_of(&sums, asset)
            .ok_or("The release has no checksum for this computer's yt-dlp.".to_owned())?;

        tokio::fs::create_dir_all(&self.dir)
            .await
            .map_err(|e| failed(&e))?;
        let staged = self.dir.join(format!("{NAME}.new"));
        let result = self
            .fetch_checked(&format!("{base}/{asset}"), &staged, &wanted)
            .await;
        let result = match result {
            Ok(()) => self.take_over(&staged, version).await,
            Err(err) => Err(err),
        };
        if result.is_err() {
            let _ = tokio::fs::remove_file(&staged).await;
        }
        result
    }

    /// Go back to the copy before the last update, when there is one.
    pub fn roll_back(&self) -> Option<PathBuf> {
        let current = self.dir.join(NAME);
        fs::rename(self.dir.join(format!("{NAME}.old")), &current).ok()?;
        Some(current)
    }

    async fn take_over(&self, staged: &Path, version: &str) -> Result<PathBuf, String> {
        make_executable(staged).map_err(|e| failed(&e))?;
        let started = version_of(staged).await?;
        if started != version {
            return Err(format!(
                "The download says it is yt-dlp {started}, not {version}."
            ));
        }
        let current = self.dir.join(NAME);
        if current.is_file() {
            fs::rename(&current, self.dir.join(format!("{NAME}.old"))).map_err(|e| failed(&e))?;
        }
        fs::rename(staged, &current).map_err(|e| failed(&e))?;
        Ok(current)
    }

    async fn fetch_checked(&self, url: &str, to: &Path, wanted: &str) -> Result<(), String> {
        let download = async {
            let mut response = self
                .http
                .get(url)
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
                .map_err(|e| failed(&e))?;
            let mut file = tokio::fs::File::create(to).await.map_err(|e| failed(&e))?;
            let mut hash = Sha256::new();
            let mut total = 0_u64;
            while let Some(chunk) = response.chunk().await.map_err(|e| failed(&e))? {
                total += chunk.len() as u64;
                if total > MAX_PROGRAM_BYTES {
                    return Err("The yt-dlp download is far too large.".to_owned());
                }
                hash.update(&chunk);
                file.write_all(&chunk).await.map_err(|e| failed(&e))?;
            }
            file.sync_all().await.map_err(|e| failed(&e))?;
            if hex::encode(hash.finalize()) == wanted {
                Ok(())
            } else {
                Err("The yt-dlp download is damaged: its checksum is wrong.".to_owned())
            }
        };
        tokio::time::timeout(DOWNLOAD_TIMEOUT, download)
            .await
            .map_err(|_| "The yt-dlp download took too long.".to_owned())?
    }

    async fn text(&self, url: &str) -> Result<String, String> {
        let mut response = self
            .http
            .get(url)
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| failed(&e))?;
        let mut text = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| failed(&e))? {
            text.extend_from_slice(&chunk);
            if text.len() as u64 > MAX_TEXT_BYTES {
                return Err("The answer from the yt-dlp releases is too large.".into());
            }
        }
        String::from_utf8(text).map_err(|e| failed(&e))
    }
}

/// Whether Deno, the JavaScript runtime `yt-dlp` uses unless told otherwise, is installed.
pub async fn has_js_runtime() -> bool {
    let run = tokio::process::Command::new("deno")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .status();
    matches!(
        tokio::time::timeout(Duration::from_secs(10), run).await,
        Ok(Ok(status)) if status.success()
    )
}

async fn version_of(program: &Path) -> Result<String, String> {
    let run = tokio::process::Command::new(program)
        .args(["--ignore-config", "--version"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(START_TIMEOUT, run)
        .await
        .map_err(|_| "The new yt-dlp does not start.".to_owned())?
        .map_err(|e| format!("The new yt-dlp does not start: {e}"))?;
    if !output.status.success() {
        return Err("The new yt-dlp does not start.".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn failed(err: &dyn std::fmt::Display) -> String {
    format!("yt-dlp could not be updated: {err}")
}

/// The release file for this computer.
fn asset_name() -> Option<&'static str> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    match (std::env::consts::ARCH, cfg!(target_env = "musl")) {
        ("x86_64", false) => Some("yt-dlp_linux"),
        ("aarch64", false) => Some("yt-dlp_linux_aarch64"),
        ("x86_64", true) => Some("yt-dlp_musllinux"),
        ("aarch64", true) => Some("yt-dlp_musllinux_aarch64"),
        _ => None,
    }
}

/// Versions are dates ("2026.12.12", sometimes with a fourth number) and become part of an
/// address.
fn is_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    (3..=4).contains(&parts.len())
        && parts
            .iter()
            .all(|p| (1..=6).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether release `new` is later than `current`, which may be a nightly build with a time.
pub(super) fn is_newer(new: &str, current: &str) -> bool {
    let numbers = |v: &str| -> Vec<u64> {
        v.trim()
            .split('.')
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    numbers(new) > numbers(current)
}

/// The checksum of `asset` in a list of `<sha256>  <name>` lines.
fn checksum_of(sums: &str, asset: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (sum, name) = line.split_once(char::is_whitespace)?;
        let is_sum = sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit());
        (is_sum && name.trim_start().trim_start_matches('*') == asset)
            .then(|| sum.to_ascii_lowercase())
    })
}

#[cfg(unix)]
fn make_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)] // Only Unix has something to do here.
fn make_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dates_are_versions() {
        assert!(is_version("2026.12.12"));
        assert!(is_version("2026.12.12.1"));
        for odd in ["", "latest", "2026.12", "../../x", "2026.12.12/..", "1..2"] {
            assert!(!is_version(odd), "{odd}");
        }
    }

    #[test]
    fn later_dates_are_newer() {
        assert!(is_newer("2026.12.12", "2026.09.30"));
        assert!(is_newer("2027.01.05", "2026.12.12.232959"));
        assert!(!is_newer("2026.12.12", "2026.12.12"));
        assert!(!is_newer("2026.12.12", "2026.12.12.232959"), "a nightly");
    }

    #[test]
    fn the_checksum_is_the_one_of_exactly_this_file() {
        let sum = |c: &str| c.repeat(64);
        let list = format!(
            "{}  yt-dlp\n{}  yt-dlp_linux.zip\n{} *yt-dlp_linux\nxyz  yt-dlp_macos\n",
            sum("a"),
            sum("b"),
            sum("C")
        );
        assert_eq!(checksum_of(&list, "yt-dlp_linux"), Some(sum("c")));
        assert_eq!(checksum_of(&list, "yt-dlp"), Some(sum("a")));
        assert_eq!(checksum_of(&list, "yt-dlp_macos"), None);
        assert_eq!(checksum_of(&list, "yt-dlp_linux_aarch64"), None);
    }
}
