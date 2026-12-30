//! Signed desktop self-update. Reads `latest.json` from GitHub Releases, downloads this
//! platform's bundle, verifies its Minisign signature with `mumina-update`'s release key, and only
//! then disconnects cleanly and swaps the AppImage (Linux) or runs the NSIS installer (Windows).

mod notes;

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use mumina_client_core::ClientSnapshot;
use mumina_update::release::{DEFAULT_REPO, Http};
use mumina_update::{ReleaseSource, Verifier};
use semver::Version;
use serde::Deserialize;
use slint::ComponentHandle;
use tokio::sync::watch;

use crate::UpdateState;
use crate::app::MainPresenter;
use crate::chat::format_bytes;

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    platforms: std::collections::BTreeMap<String, PlatformAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct PlatformAsset {
    signature: String,
    url: String,
}

/// A newer release with an asset for this platform.
#[derive(Debug, Clone)]
pub struct Release {
    version: Version,
    notes: Option<String>,
    asset: Option<PlatformAsset>,
}

#[derive(Default)]
pub struct UpdaterUi {
    pub checked_for_server: bool,
    release: Option<Release>,
    installing: bool,
}

#[derive(Clone, Copy)]
enum InstallProgress {
    Downloading { written: u64, total: Option<u64> },
    Verifying,
    Installing,
}

impl InstallProgress {
    fn show(self, state: &UpdateState<'_>) {
        let (fraction, status) = match self {
            Self::Downloading { written, total } => {
                if let Some(total) = total.filter(|&total| total > 0) {
                    // The byte count is capped by the downloader, and the percentage is at most 100.
                    let percent = u8::try_from(written.min(total) * 100 / total).unwrap_or(100);
                    (
                        f32::from(percent) / 100.0,
                        format!("Downloading update… {percent}%"),
                    )
                } else {
                    (
                        0.0,
                        format!("Downloading update… {}", format_bytes(written)),
                    )
                }
            }
            Self::Verifying => (1.0, "Verifying update signature…".into()),
            Self::Installing => (1.0, "Installing update and restarting…".into()),
        };
        state.set_progress(fraction);
        state.set_status(status.into());
    }
}

fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_else(|_| Version::new(0, 0, 0))
}

/// `latest.json` platform key of this build.
fn platform_key() -> Option<&'static str> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux-x86_64")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("linux-aarch64")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("windows-x86_64")
    } else if cfg!(all(target_os = "android", target_arch = "aarch64")) {
        Some("android-aarch64")
    } else {
        None
    }
}

fn parse_release(json: &str) -> Result<Option<Release>, String> {
    let manifest: Manifest =
        serde_json::from_str(json).map_err(|e| format!("invalid release manifest: {e}"))?;
    let raw = manifest.version.trim();
    let version = Version::parse(raw.strip_prefix('v').unwrap_or(raw))
        .map_err(|e| format!("invalid release version '{raw}': {e}"))?;
    if version <= current_version() {
        return Ok(None);
    }
    let asset = platform_key().and_then(|k| manifest.platforms.get(k).cloned());
    Ok(Some(Release {
        version,
        notes: manifest.notes,
        asset,
    }))
}

async fn fetch_release() -> Result<Option<Release>, String> {
    let http = Http::new().map_err(|e| e.to_string())?;
    let source = ReleaseSource::github(DEFAULT_REPO);
    let json = http
        .get_text(&source.manifest_url(), MAX_MANIFEST_BYTES)
        .await
        .map_err(|e| e.to_string())?;
    parse_release(&json)
}

pub fn install(app: &Rc<MainPresenter>) {
    let u = app.ui.global::<UpdateState>();
    notes::load(app);
    u.set_version(env!("CARGO_PKG_VERSION").into());
    u.set_status("Not checked yet".into());
    let a = Rc::clone(app);
    u.on_check(move || check(&a, true));
    let a = Rc::clone(app);
    u.on_install(move || install_update(&a));
    let a = Rc::clone(app);
    app.store().on_install_update(move || install_update(&a));
}

pub fn on_first_snapshot(app: &Rc<MainPresenter>, snap: &ClientSnapshot) {
    if snap.settings.auto_check_updates {
        check(app, false);
    }
}

pub fn check(app: &Rc<MainPresenter>, manual: bool) {
    let u = app.ui.global::<UpdateState>();
    if u.get_checking() || u.get_installing() {
        return;
    }
    u.set_checking(true);
    u.set_status("Checking GitHub Releases...".into());
    app.spawn(fetch_release(), move |app, res| {
        let u = app.ui.global::<UpdateState>();
        u.set_checking(false);
        match res {
            Ok(Some(release)) => {
                u.set_status(format!("v{} is available", release.version).into());
                app.model.st.borrow_mut().update.release = Some(release);
            }
            Ok(None) => {
                u.set_status("Up to date".into());
                app.model.st.borrow_mut().update.release = None;
            }
            Err(e) => {
                tracing::info!("update check failed: {e}");
                u.set_status(format!("Check failed: {e}").into());
                if manual {
                    app.error(format!("Update check failed: {e}"));
                }
            }
        }
        sync_state(app);
    });
}

/// Mirror the updater state into the banner and Settings -> General.
pub fn sync_state(app: &MainPresenter) {
    let (release, installing) = {
        let st = app.model.st.borrow();
        (st.update.release.clone(), st.update.installing)
    };
    let u = app.ui.global::<UpdateState>();
    let store = app.store();
    store.set_update_installing(installing);
    u.set_installing(installing);
    match release {
        Some(r) => {
            u.set_available(true);
            u.set_available_version(r.version.to_string().into());
            store.set_update_available(true);
            let mut text = format!("Mumina v{} is available.", r.version);
            if let Some(notes) = r.notes.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                let first = notes.lines().next().unwrap_or_default();
                text.push_str(&format!(" {first}"));
            }
            store.set_update_text(text.into());
        }
        None => {
            u.set_available(false);
            store.set_update_available(false);
        }
    }
}

fn set_installing(app: &MainPresenter, on: bool, status: &str) {
    app.model.st.borrow_mut().update.installing = on;
    let u = app.ui.global::<UpdateState>();
    u.set_progress(0.0);
    u.set_status(status.into());
    sync_state(app);
}

fn install_update(app: &Rc<MainPresenter>) {
    let release = app.model.st.borrow().update.release.clone();
    let Some(release) = release else { return };
    if app.model.st.borrow().update.installing || app.ui.global::<UpdateState>().get_checking() {
        return;
    }
    let Some(asset) = release.asset.clone() else {
        app.error(format!(
            "v{} has no signed build for this platform yet. Download it from GitHub Releases.",
            release.version
        ));
        return;
    };
    let target = match install_target() {
        Ok(t) => t,
        Err(e) => {
            app.error(e);
            return;
        }
    };
    set_installing(app, true, "Downloading update…");
    let (progress_tx, mut progress_rx) = watch::channel(InstallProgress::Downloading {
        written: 0,
        total: None,
    });
    let weak = app.ui.as_weak();
    let progress_task = slint::spawn_local(async move {
        while progress_rx.changed().await.is_ok() {
            let progress = *progress_rx.borrow_and_update();
            if let Some(ui) = weak.upgrade() {
                progress.show(&ui.global::<UpdateState>());
            }
        }
    });
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let file = download_verified(&asset, &target, &progress_tx).await?;
            progress_tx.send_replace(InstallProgress::Installing);
            // Verified: only now leave voice cleanly. Android keeps running until the user
            // confirms the system installer, which then restarts the app itself.
            if !matches!(target, Target::Apk(_)) {
                let _ = tokio::time::timeout(Duration::from_millis(300), ctrl.disconnect()).await;
            }
            let android = matches!(target, Target::Apk(_));
            let dir = ctrl.config_dir().await;
            tokio::task::spawn_blocking(move || {
                notes::save(&dir, &release.version, release.notes.as_deref());
                apply(&file, &target)
            })
            .await
            .map_err(|e| e.to_string())??;
            Ok::<bool, String>(android)
        },
        move |app, res| {
            if let Ok(task) = progress_task {
                task.abort();
            }
            match res {
                Ok(true) => {
                    set_installing(app, false, "Confirm the update in the Android installer")
                }
                Ok(false) => {
                    let _ = slint::quit_event_loop();
                }
                Err(e) => {
                    set_installing(app, false, "Update failed");
                    app.error(format!("Update failed: {e}"));
                }
            }
        },
    );
}

/// Where the update goes on this platform.
#[derive(Debug, Clone)]
enum Target {
    /// Replace the running AppImage in place.
    AppImage(PathBuf),
    /// Run the NSIS installer from a temporary folder.
    Installer(PathBuf),
    /// Hand the APK (in the app cache) to the Android package installer.
    Apk(PathBuf),
}

fn install_target() -> Result<Target, String> {
    if cfg!(target_os = "android") {
        let dir = std::env::temp_dir().join("mumina-update");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        return Ok(Target::Apk(dir));
    }
    if cfg!(target_os = "windows") {
        let dir = std::env::temp_dir().join("mumina-update");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        return Ok(Target::Installer(dir));
    }
    match std::env::var_os("APPIMAGE") {
        Some(p) if !p.is_empty() => Ok(Target::AppImage(PathBuf::from(p))),
        _ => Err(
            "Automatic updates are only available for the AppImage build. Install the new version from GitHub Releases."
                .into(),
        ),
    }
}

fn asset_file_name(url: &str) -> Result<String, String> {
    url.rsplit('/')
        .next()
        .map(|n| n.split(['?', '#']).next().unwrap_or(n).to_string())
        .filter(|n| !n.is_empty() && !n.contains(['\\', '/']) && n != ".." && n != ".")
        .ok_or_else(|| format!("bad update URL: {url}"))
}

async fn download_verified(
    asset: &PlatformAsset,
    target: &Target,
    progress: &watch::Sender<InstallProgress>,
) -> Result<PathBuf, String> {
    let name = asset_file_name(&asset.url)?;
    let dest = match target {
        // Same folder, so the final rename is atomic.
        Target::AppImage(current) => {
            let dir = current.parent().unwrap_or_else(|| Path::new("."));
            dir.join(format!(".{name}.download"))
        }
        Target::Installer(dir) | Target::Apk(dir) => dir.join(&name),
    };
    let http = Http::new().map_err(|e| e.to_string())?;
    http.download_with_progress(&asset.url, &dest, |written, total| {
        progress.send_replace(InstallProgress::Downloading { written, total });
    })
    .await
    .map_err(|e| e.to_string())?;
    progress.send_replace(InstallProgress::Verifying);
    let verifier = Verifier::release().map_err(|e| e.to_string())?;
    let sig = asset.signature.clone();
    let check = dest.clone();
    let verified = tokio::task::spawn_blocking(move || verifier.verify_file(&check, &sig, &name))
        .await
        .map_err(|e| e.to_string())?;
    if let Err(e) = verified {
        let _ = std::fs::remove_file(&dest);
        return Err(format!("signature check failed: {e}"));
    }
    Ok(dest)
}

/// Install the verified file and start the new version.
fn apply(file: &Path, target: &Target) -> Result<(), String> {
    match target {
        Target::AppImage(current) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| e.to_string())?;
            }
            std::fs::rename(file, current)
                .map_err(|e| format!("cannot replace the AppImage: {e}"))?;
            std::process::Command::new(current)
                .spawn()
                .map_err(|e| format!("cannot restart Mumina: {e}"))?;
        }
        Target::Installer(_) => {
            // `/UPDATE` makes the installer start Mumina again when it finishes.
            std::process::Command::new(file)
                .args(["/S", "/UPDATE"])
                .spawn()
                .map_err(|e| format!("cannot start the installer: {e}"))?;
        }
        Target::Apk(_) => {
            #[cfg(target_os = "android")]
            crate::android::install_apk(file)
                .map_err(|e| format!("cannot open the installer: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parsing() {
        let json = r#"{"version":"v999.0.0","notes":"Big release","platforms":{
            "linux-x86_64":{"signature":"sig","url":"https://example.org/x/Mumina_999.0.0_amd64.AppImage"},
            "windows-x86_64":{"signature":"sig","url":"https://example.org/x/Mumina_999.0.0_x64-setup.exe"}}}"#;
        let r = parse_release(json).unwrap().expect("newer");
        assert_eq!(r.version, Version::new(999, 0, 0));
        assert_eq!(r.notes.as_deref(), Some("Big release"));
        if platform_key().is_some_and(|k| k != "linux-aarch64") {
            assert!(r.asset.is_some());
        }
        let old = r#"{"version":"0.0.1","platforms":{}}"#;
        assert!(parse_release(old).unwrap().is_none());
        assert!(parse_release("{").is_err());
    }

    #[test]
    fn asset_names() {
        assert_eq!(
            asset_file_name("https://h/x/Mumina_1.0.0_amd64.AppImage?x=1").unwrap(),
            "Mumina_1.0.0_amd64.AppImage"
        );
        assert!(asset_file_name("https://h/x/").is_err());
    }
}
