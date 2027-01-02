//! Signed desktop self-update. Reads `latest.json` from GitHub Releases, gets this platform's
//! bundle (as a small patch to the installed one where possible, see `mumina_update::client`),
//! verifies it with `mumina-update`'s release key, and only then disconnects cleanly and installs
//! it (see [`install`]).

mod install;
mod notes;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::ClientSnapshot;
use mumina_update::client::{ClientRelease, Prepared, Progress, parse_manifest};
use mumina_update::release::{DEFAULT_REPO, Http};
use mumina_update::{ReleaseSource, Verifier};
use semver::Version;
use slint::ComponentHandle;
use tokio::sync::watch;

use self::install::Target;
use crate::UpdateState;
use crate::app::MainPresenter;
use crate::chat::format_bytes;

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

#[derive(Default)]
pub struct UpdaterUi {
    pub checked_for_server: bool,
    release: Option<ClientRelease>,
    installing: bool,
}

#[derive(Clone, Copy)]
enum InstallProgress {
    Preparing(Progress),
    Installing,
}

impl InstallProgress {
    fn show(self, state: &UpdateState<'_>) {
        let (fraction, status) = match self {
            Self::Preparing(Progress::Downloading { written, total }) => {
                if let Some(total) = total.filter(|&total| total > 0) {
                    // The byte count is capped by the downloader, and the percentage is at most 100.
                    let percent = u8::try_from(written.min(total) * 100 / total).unwrap_or(100);
                    (
                        f32::from(percent) / 100.0,
                        format!("Downloading update… {percent}% of {}", format_bytes(total)),
                    )
                } else {
                    (
                        0.0,
                        format!("Downloading update… {}", format_bytes(written)),
                    )
                }
            }
            Self::Preparing(Progress::Patching) => (1.0, "Applying update…".into()),
            Self::Preparing(Progress::Verifying) => (1.0, "Verifying update signature…".into()),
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

async fn fetch_release() -> Result<Option<ClientRelease>, String> {
    let http = Http::new().map_err(|e| e.to_string())?;
    let source = ReleaseSource::github(DEFAULT_REPO);
    let json = http
        .get_text(&source.manifest_url(), MAX_MANIFEST_BYTES)
        .await
        .map_err(|e| e.to_string())?;
    let Some(release) =
        parse_manifest(&json, &current_version(), platform_key()).map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let sig = http
        .get_text(
            &source.manifest_sig_url(),
            mumina_update::signature::MAX_SIGNATURE_BYTES,
        )
        .await
        .map_err(|e| e.to_string())?;
    Verifier::release()
        .and_then(|v| v.verify_bytes(json.as_bytes(), &sig, "latest.json"))
        .map_err(|e| e.to_string())?;
    Ok(Some(release.with_source(source)))
}

pub fn install(app: &Rc<MainPresenter>) {
    install::clean_up();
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
                let mut status = format!("v{} is available", release.version);
                if let Some(size) = release.download_size() {
                    status.push_str(&format!(" ({})", format_bytes(size)));
                }
                u.set_status(status.into());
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
    if !release.is_installable() {
        app.error(format!(
            "v{} has no signed build for this platform yet. Download it from GitHub Releases.",
            release.version
        ));
        return;
    }
    let target = match Target::find() {
        Ok(t) => t,
        Err(e) => {
            app.error(e);
            return;
        }
    };
    set_installing(app, true, "Downloading update…");
    let (progress_tx, mut progress_rx) =
        watch::channel(InstallProgress::Preparing(Progress::Downloading {
            written: 0,
            total: None,
        }));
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
            let http = Http::new().map_err(|e| e.to_string())?;
            let verifier = Arc::new(Verifier::release().map_err(|e| e.to_string())?);
            let place = target.place();
            let show = |p| {
                progress_tx.send_replace(InstallProgress::Preparing(p));
            };
            let prepared = release
                .prepare(&http, &verifier, &place, show)
                .await
                .map_err(|e| e.to_string())?;
            progress_tx.send_replace(InstallProgress::Installing);
            // Verified: only now leave voice cleanly. Android keeps running until the user
            // confirms the system installer, which then restarts the app itself.
            let android = matches!(target, Target::Apk { .. });
            if !android {
                let _ = tokio::time::timeout(Duration::from_millis(300), ctrl.disconnect()).await;
            }
            let dir = ctrl.config_dir().await;
            let (version, notes) = (release.version.clone(), release.notes.clone());
            tokio::task::spawn_blocking(move || notes::save(&dir, &version, notes.as_deref()))
                .await
                .map_err(|e| e.to_string())?;
            let version = release.version.to_string();
            let swapped = matches!(prepared, Prepared::Program(_));
            if let Err(e) = apply(prepared, &target, &version).await {
                if !swapped {
                    return Err(e);
                }
                tracing::warn!("cannot swap the program, running the installer instead: {e}");
                let installer = release
                    .download(&http, &verifier, &place, show)
                    .await
                    .map_err(|e| e.to_string())?;
                progress_tx.send_replace(InstallProgress::Installing);
                apply(installer, &target, &version).await?;
            }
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

async fn apply(prepared: Prepared, target: &Target, version: &str) -> Result<(), String> {
    let (target, version) = (target.clone(), version.to_owned());
    tokio::task::spawn_blocking(move || install::apply(&prepared, &target, &version))
        .await
        .map_err(|e| e.to_string())?
}
