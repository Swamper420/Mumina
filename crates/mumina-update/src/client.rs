//! Finding, downloading and verifying an update of the desktop or Android client.
//!
//! `latest.json` names one signed file per platform, and optionally signed patches from recent
//! releases (`mumina-delta`). With a patch for the installed version, only that is downloaded.
//! Whatever goes wrong with a patch, the full file is downloaded instead.

mod swap;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mumina_delta::{Release, patch_file_name};
use semver::Version;
use serde::Deserialize;

use crate::release::{Http, ReleaseSource};
use crate::{Result, UpdateError, Verifier};

pub use swap::{remove_retired, swap_program};

#[derive(Debug, Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    platforms: std::collections::BTreeMap<String, Asset>,
}

/// The full download for one platform.
#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    signature: String,
    url: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    deltas: Vec<Delta>,
}

/// A patch that turns the installed `from` release into the new one.
#[derive(Debug, Clone, Deserialize)]
struct Delta {
    from: String,
    signature: String,
    url: String,
    size: u64,
}

/// A newer release than the installed one.
#[derive(Debug, Clone)]
pub struct ClientRelease {
    pub version: Version,
    pub notes: Option<String>,
    current: Version,
    platform: Option<&'static str>,
    asset: Option<Asset>,
    source: Option<ReleaseSource>,
}

/// Where the parts of an update go.
#[derive(Debug, Clone)]
pub struct Place {
    /// The installed file that patches apply to, if there is one.
    pub installed: Option<PathBuf>,
    /// Folder for downloads. For an AppImage it is the one it runs from.
    pub downloads: PathBuf,
    /// Put before the names of downloaded files, such as `.` to hide them.
    pub prefix: &'static str,
    /// What a patch produces.
    pub patched: Patched,
}

#[derive(Debug, Clone)]
pub enum Patched {
    /// The same file as the full download (AppImage, APK).
    Asset,
    /// The program that the full download would install, written to this path.
    Program(PathBuf),
}

/// A verified update, ready to install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prepared {
    /// The signed file for this platform, downloaded or patched.
    Asset(PathBuf),
    /// The new program, to be swapped with the installed one.
    Program(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Downloading { written: u64, total: Option<u64> },
    Patching,
    Verifying,
}

/// Read `latest.json`. `None` when `current` is the latest version.
pub fn parse_manifest(
    json: &str,
    current: &Version,
    platform: Option<&'static str>,
) -> Result<Option<ClientRelease>> {
    let mut manifest: Manifest =
        serde_json::from_str(json).map_err(|e| UpdateError::Manifest(e.to_string()))?;
    let raw = manifest.version.trim();
    let version = Version::parse(raw.strip_prefix('v').unwrap_or(raw))
        .map_err(|e| UpdateError::Manifest(format!("version '{raw}': {e}")))?;
    if version <= *current {
        return Ok(None);
    }
    Ok(Some(ClientRelease {
        asset: platform.and_then(|key| manifest.platforms.remove(key)),
        version,
        notes: manifest.notes,
        current: current.clone(),
        platform,
        source: None,
    }))
}

impl ClientRelease {
    /// Derive asset and delta download URLs from `source` instead of trusting manifest URLs.
    #[must_use]
    pub fn with_source(mut self, source: ReleaseSource) -> Self {
        self.source = Some(source);
        self
    }

    /// Whether there is a signed file for this platform.
    #[must_use]
    pub fn is_installable(&self) -> bool {
        self.asset.is_some()
    }

    /// Bytes to download, assuming a patch applies if there is one.
    #[must_use]
    pub fn download_size(&self) -> Option<u64> {
        let full = self.asset.as_ref()?.size;
        self.delta().map(|(delta, _)| delta.size).or(full)
    }

    /// The patch for the installed version.
    fn delta(&self) -> Option<(&Delta, Release)> {
        let from = self.current.to_string();
        let delta = self
            .asset
            .as_ref()?
            .deltas
            .iter()
            .find(|d| d.from == from)?;
        Some((
            delta,
            Release {
                platform: self.platform?.to_owned(),
                from,
                to: self.version.to_string(),
            },
        ))
    }

    fn asset(&self) -> Result<&Asset> {
        self.asset
            .as_ref()
            .ok_or_else(|| UpdateError::Manifest("no signed build for this platform".into()))
    }

    /// Name of the full download. It has to carry the release's version and platform suffix:
    /// the signature covers the name, so an older or wrong-platform signed file cannot be passed
    /// off as this release.
    fn asset_name(&self) -> Result<String> {
        let url = &self.asset()?.url;
        let name = url.rsplit('/').next().unwrap_or_default();
        let name = name.split(['?', '#']).next().unwrap_or_default();
        if !name.starts_with(&format!("Mumina_{}_", self.version)) || name.contains('\\') {
            return Err(UpdateError::Manifest(format!(
                "{url} is not a file of v{}",
                self.version
            )));
        }
        let expected_suffix = match self.platform {
            Some("linux-x86_64") => Some("_amd64.AppImage"),
            Some("windows-x86_64") => Some("_x64-setup.exe"),
            Some("android-aarch64") => Some("_android.apk"),
            _ => None,
        };
        if let Some(suffix) = expected_suffix
            && !name.ends_with(suffix)
        {
            return Err(UpdateError::Manifest(format!(
                "{url} does not match expected platform suffix {suffix}"
            )));
        }
        Ok(name.to_owned())
    }

    /// Get the update by patching the installed file, or by [`Self::download`] if that is not
    /// possible.
    pub async fn prepare(
        &self,
        http: &Http,
        verifier: &Arc<Verifier>,
        place: &Place,
        progress: impl Fn(Progress),
    ) -> Result<Prepared> {
        if let (Some((delta, release)), Some(installed)) = (self.delta(), &place.installed) {
            match self
                .patch(http, verifier, place, installed, delta, release, &progress)
                .await
            {
                Ok(prepared) => return Ok(prepared),
                Err(e) => tracing::warn!("cannot patch, downloading the full update: {e}"),
            }
        }
        self.download(http, verifier, place, progress).await
    }

    /// Get the full file.
    pub async fn download(
        &self,
        http: &Http,
        verifier: &Arc<Verifier>,
        place: &Place,
        progress: impl Fn(Progress),
    ) -> Result<Prepared> {
        let asset = self.asset()?;
        let name = self.asset_name()?;
        let url = match &self.source {
            Some(source) => source.asset_url(&self.version, &name),
            None => asset.url.clone(),
        };
        let file = place.download_path(&name);
        let result = async {
            http.validate_url(&url)?;
            http.download_with_progress(&url, &file, |written, total| {
                progress(Progress::Downloading { written, total });
            })
            .await?;
            progress(Progress::Verifying);
            verify(verifier, &file, &asset.signature, name).await
        }
        .await;
        if result.is_err() {
            let _ = std::fs::remove_file(&file);
        }
        result.map(|()| Prepared::Asset(file))
    }

    #[allow(clippy::too_many_arguments)] // Justification: only `prepare` calls it.
    async fn patch(
        &self,
        http: &Http,
        verifier: &Arc<Verifier>,
        place: &Place,
        installed: &Path,
        delta: &Delta,
        release: Release,
        progress: &impl Fn(Progress),
    ) -> Result<Prepared> {
        let asset = self.asset()?;
        let asset_name = self.asset_name()?;
        let patch_name = patch_file_name(&release);
        let url = match &self.source {
            Some(source) => source.delta_url(&patch_name),
            None => delta.url.clone(),
        };
        let patch = place.download_path(&patch_name);
        let out = match &place.patched {
            Patched::Asset => place.download_path(&asset_name),
            Patched::Program(path) => path.clone(),
        };
        let result = async {
            http.validate_url(&url)?;
            if delta.size == 0 || delta.size > crate::release::MAX_BUNDLE_BYTES {
                return Err(UpdateError::Manifest(format!(
                    "delta size {} is out of bounds",
                    delta.size
                )));
            }
            let written = http
                .download_with_progress(&url, &patch, |written, total| {
                    progress(Progress::Downloading { written, total });
                })
                .await?;
            if written != delta.size {
                return Err(UpdateError::Bundle(format!(
                    "delta size mismatch: downloaded {written} bytes, manifest declared {}",
                    delta.size
                )));
            }
            // Nothing in the patch is read before its signature is checked.
            verify(verifier, &patch, &delta.signature, patch_name).await?;
            progress(Progress::Patching);
            let (patch, old, new) = (patch.clone(), installed.to_owned(), out.clone());
            blocking(move || {
                mumina_delta::apply(&patch, &old, &new, &release)
                    .map_err(|e| UpdateError::Bundle(e.to_string()))
            })
            .await?;
            match &place.patched {
                Patched::Asset => {
                    progress(Progress::Verifying);
                    verify(verifier, &out, &asset.signature, asset_name).await?;
                    Ok(Prepared::Asset(out.clone()))
                }
                // The signed patch names the program's SHA-256, which `apply` has checked.
                Patched::Program(_) => Ok(Prepared::Program(out.clone())),
            }
        }
        .await;
        let _ = std::fs::remove_file(&patch);
        if result.is_err() {
            let _ = std::fs::remove_file(&out);
        }
        result
    }
}

impl Place {
    fn download_path(&self, name: &str) -> PathBuf {
        self.downloads.join(format!("{}{name}", self.prefix))
    }
}

async fn verify(
    verifier: &Arc<Verifier>,
    file: &Path,
    signature: &str,
    name: String,
) -> Result<()> {
    let (verifier, file, signature) = (Arc::clone(verifier), file.to_owned(), signature.to_owned());
    blocking(move || verifier.verify_file(&file, &signature, &name)).await
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| UpdateError::Failed(e.to_string()))?
}
