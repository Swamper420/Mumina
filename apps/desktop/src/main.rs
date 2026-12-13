//! Native Slint desktop client for Mumina.
//!
//! Boundary invariant: ZERO networking, audio DSP, or cryptography logic lives here. Every
//! feature is implemented in `mumina-client-core`; this crate maps its typed state onto the
//! Slint view model (`ui/*.slint`) and forwards user intents back to the `ClientController`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use mumina_desktop_ui::*;

mod app;
mod attach;
mod chat;
mod clipboard;
#[cfg(target_os = "linux")]
mod clipboard_wayland;
mod connect;
mod draw;
mod draw_input;
mod draw_mask;
mod draw_select;
mod draw_surface;
mod files;
mod fuzzy;
mod intents;
mod links;
mod logging;
mod media;
mod media_pump;
mod music;
mod notify;
mod pages;
mod pixels;
mod settings_map;
mod settings_ui;
mod share;
mod sound;
mod stats;
mod thumbs;
mod ui_util;
mod updater;
mod video;
mod view;
mod window;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::ClientController;

/// Directories that may hold bundled resources: next to the executable (Windows installer,
/// portable builds) and `../lib/Mumina` (Linux AppImage / packages).
pub fn resource_dirs() -> Vec<PathBuf> {
    let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    else {
        return Vec::new();
    };
    if cfg!(target_os = "linux") {
        vec![exe_dir.join("../lib/Mumina"), exe_dir]
    } else {
        vec![exe_dir]
    }
}

fn main() {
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
    let app = app::App::new(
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
    controller.play_cue_now(mumina_client_core::SoundCue::AppStartup);
    if let Err(e) = slint::run_event_loop() {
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
