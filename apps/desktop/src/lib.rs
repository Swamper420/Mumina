//! Native Slint desktop client for Mumina.
//!
//! Boundary invariant: ZERO networking, audio DSP, or cryptography logic lives here. Every
//! feature is implemented in `mumina-client-core`; this crate maps its typed state onto the
//! Slint view model (`ui/*.slint`) and forwards user intents back to the `ClientController`.
//!
//! The games live behind the `games` feature: `arcade` and the modules it opens, with their own
//! Slint crate (`games-ui/`) and client (`mumina-games-client`).

use mumina_desktop_ui::*;

mod account;
#[cfg(target_os = "android")]
pub mod android;
mod app;
#[cfg(feature = "games")]
mod arcade;
mod attach;
mod chat;
mod clipboard;
#[cfg(target_os = "linux")]
mod clipboard_wayland;
mod connect;
#[cfg(feature = "games")]
mod coop;
mod dialogs;
#[cfg(feature = "games")]
mod draw;
mod editors;
mod files;
#[cfg(test)]
mod fit;
mod fonts;
mod fuzzy;
mod intents;
mod links;
mod logging;
mod media;
mod media_pump;
mod moderation;
mod music;
mod notify;
mod pages;
mod photo_editor;
mod pixels;
#[cfg(feature = "games")]
mod racing;
mod server;
mod settings_map;
mod settings_ui;
mod share;
mod sound;
mod staged;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod startup;
mod stats;
mod thumb_cache;
mod thumbs;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod tray;
mod ui_util;
mod updater;
mod video;
mod video_editor;
mod video_gl;
mod view;
mod window;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::ClientController;

/// Directories that may hold bundled resources: next to the executable (Windows installer,
/// portable builds) and `../lib/Mumina` (Linux AppImage / packages). On Android, the APK's
/// assets copied out by the activity.
#[cfg(target_os = "android")]
pub fn resource_dirs() -> Vec<PathBuf> {
    android::resource_dirs()
}

/// Directories that may hold bundled resources: next to the executable (Windows installer,
/// portable builds) and `../lib/Mumina` (Linux AppImage / packages).
#[cfg(not(target_os = "android"))]
pub fn resource_dirs() -> Vec<PathBuf> {
    let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
    else {
        return Vec::new();
    };
    if cfg!(target_os = "linux") {
        vec![exe_dir.join("../lib/Mumina"), exe_dir]
    } else {
        vec![exe_dir]
    }
}

/// Run the client until its window closes (desktop entry point; `src/main.rs`).
pub fn run() {
    run_client();
}

/// Android entry point, called from `android_main` in `apps/android` on the activity's main
/// thread. Points the app data directories at the app's private storage, installs Slint's
/// native-activity backend, then runs the same client as the desktop.
#[cfg(target_os = "android")]
pub fn run_android(app: slint::android::AndroidApp) {
    android::init(&app);
    if let Err(e) = slint::android::init(app) {
        eprintln!("failed to start the Android UI backend: {e}");
        return;
    }
    run_client();
    // The activity was destroyed (swiped away from Recents) and the client has disconnected.
    // Exit rather than leave the process to the voice service (START_NOT_STICKY, so it ends
    // with the process): a new activity could not start a second UI in it.
    std::process::exit(0);
}

fn run_client() {
    mumina_client_core::install_tls_crypto_provider();

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("mumina-rt")
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("failed to start the async runtime: {e}");
            std::process::exit(1);
        }
    };
    // The UI thread can spawn tasks and create timers on this runtime.
    let _rt_guard = runtime.enter();

    let controller = match ClientController::open_default() {
        Ok(c) => Arc::new(c),
        Err(e) => {
            eprintln!("failed to initialize Mumina client: {e}");
            std::process::exit(1);
        }
    };
    let (level, log_dir) = runtime.block_on(async {
        (
            controller.settings().await.log_level,
            controller.log_dir_path().await,
        )
    });
    let log_reload = logging::init(&level, &log_dir);
    logging::install_panic_hook();

    // Release bundles ship SHA-256-pinned DPDFNet weights under `<resources>/models`; otherwise
    // the controller falls back to a verified download (if enabled).
    let dirs = resource_dirs();
    let bundled_models = dirs.iter().map(|d| d.join("models")).find(|d| d.is_dir());
    let ctrl = Arc::clone(&controller);
    runtime.spawn(async move { ctrl.enable_model_auto_install(bundled_models).await });

    // Release bundles ship an LGPL FFmpeg for H.264 and attachment playback; prefer it over any
    // system copy. Loaded lazily on first use.
    let mut ffmpeg_dirs = Vec::new();
    for d in &dirs {
        ffmpeg_dirs.push(d.join("ffmpeg"));
        ffmpeg_dirs.push(d.clone());
    }
    mumina_client_core::set_ffmpeg_search_dirs(ffmpeg_dirs);

    let ui = match AppWindow::new() {
        Ok(ui) => ui,
        Err(e) => {
            tracing::error!("failed to create the main window: {e}");
            std::process::exit(1);
        }
    };
    // Touch layout on Android; `MUMINA_TOUCH_UI=1` previews it on the desktop.
    if cfg!(target_os = "android") || std::env::var_os("MUMINA_TOUCH_UI").is_some_and(|v| v == "1")
    {
        ui.global::<Theme>().set_touch(true);
    }
    let app = app::MainPresenter::new(
        ui.clone_strong(),
        runtime.handle().clone(),
        Arc::clone(&controller),
        log_reload,
    );
    app::install(&app);

    if let Err(e) = ui.show() {
        tracing::error!("failed to show the main window: {e}");
        std::process::exit(1);
    }
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let _tray = {
        startup::install(&app);
        tray::install(&app)
    };
    controller.play_cue_now(mumina_client_core::SoundCue::AppStartup);
    // The last window may be in the tray or backgrounded on Android.
    // Close and Quit explicitly flush settings and stop the event loop.
    let looped = slint::run_event_loop_until_quit();
    if let Err(e) = looped {
        tracing::error!("UI event loop failed: {e}");
    }
    app.shutdown();
    drop(app);
    drop(ui);

    // Flush a graceful QUIC CONNECTION_CLOSE so the server drops us immediately.
    runtime.block_on(async {
        let _ =
            tokio::time::timeout(Duration::from_millis(300), controller.disconnect_silent()).await;
    });
    controller.play_cue_blocking(mumina_client_core::SoundCue::AppClose);
    runtime.shutdown_timeout(Duration::from_secs(1));
}
