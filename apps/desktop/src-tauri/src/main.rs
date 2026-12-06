//! Thin Tauri v2 desktop bridge for Mumina.
//!
//! Boundary invariant: ZERO networking, audio DSP, or cryptography logic lives here.
//! All business logic delegates to `mumina-client-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;

use mumina_audio::{AudioDeviceInventory, list_audio_devices};
use mumina_client_core::{ClientBootstrapState, ClientEngine, ClientSettings};
use tauri::State;

struct AppState {
    engine: Mutex<ClientEngine>,
}

#[tauri::command]
fn get_bootstrap_state(state: State<'_, AppState>) -> Result<ClientBootstrapState, String> {
    let engine = state
        .engine
        .lock()
        .map_err(|_| "client engine lock poisoned".to_string())?;
    Ok(engine.bootstrap_state())
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<ClientSettings, String> {
    let engine = state
        .engine
        .lock()
        .map_err(|_| "client engine lock poisoned".to_string())?;
    Ok(engine.settings().clone())
}

#[tauri::command]
fn update_settings(
    state: State<'_, AppState>,
    settings: ClientSettings,
) -> Result<ClientSettings, String> {
    let mut engine = state
        .engine
        .lock()
        .map_err(|_| "client engine lock poisoned".to_string())?;
    engine.update_settings(settings).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_devices() -> AudioDeviceInventory {
    list_audio_devices()
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let engine = ClientEngine::open_default().expect("failed to initialize Mumina client engine");

    tauri::Builder::default()
        .manage(AppState {
            engine: Mutex::new(engine),
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            get_settings,
            update_settings,
            list_devices
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mumina desktop application");
}
