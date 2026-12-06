//! Thin Tauri v2 desktop bridge for Mumina.
//!
//! Boundary invariant: ZERO networking, audio DSP, or cryptography logic lives here.
//! All business logic delegates to `mumina-client-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use mumina_audio::AudioDeviceInventory;
use mumina_client_core::{
    ClientController, ClientSettings, ClientSnapshot, ConnectRequest, ConnectResult,
    ControllerEvent, ModelInstallStatus, ParsedInviteUri,
    parse_invite_uri as core_parse_invite_uri,
};
use tauri::{Emitter, State};
use tokio::sync::broadcast::error::RecvError;

struct AppState {
    controller: Arc<ClientController>,
}

#[tauri::command]
async fn get_state(state: State<'_, AppState>) -> Result<ClientSnapshot, String> {
    Ok(state.controller.snapshot().await)
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<ClientSettings, String> {
    Ok(state.controller.settings().await)
}

#[tauri::command]
async fn update_settings(
    state: State<'_, AppState>,
    settings: ClientSettings,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .update_settings(settings)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_devices(state: State<'_, AppState>) -> Result<AudioDeviceInventory, String> {
    Ok(state.controller.refresh_devices().await)
}

#[tauri::command]
async fn connect_server(
    state: State<'_, AppState>,
    request: ConnectRequest,
) -> Result<ConnectResult, String> {
    state
        .controller
        .connect(request)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn disconnect_server(state: State<'_, AppState>) -> Result<ClientSnapshot, String> {
    Ok(state.controller.disconnect().await)
}

#[tauri::command]
async fn join_channel(
    state: State<'_, AppState>,
    channel_id: Option<u16>,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .join_channel(channel_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_mute(state: State<'_, AppState>, muted: bool) -> Result<ClientSnapshot, String> {
    state
        .controller
        .set_mute(muted)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_deafen(state: State<'_, AppState>, deafened: bool) -> Result<ClientSnapshot, String> {
    state
        .controller
        .set_deafen(deafened)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_peer_volume(
    state: State<'_, AppState>,
    session_id: u16,
    volume_pct: u16,
    local_muted: bool,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .set_peer_volume(session_id, volume_pct, local_muted)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_manual_ptt(state: State<'_, AppState>, pressed: bool) -> Result<(), String> {
    state.controller.set_manual_ptt(pressed).await;
    Ok(())
}

#[tauri::command]
fn parse_invite_uri(uri: String) -> Result<ParsedInviteUri, String> {
    core_parse_invite_uri(&uri).map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_models(state: State<'_, AppState>) -> Result<Vec<ModelInstallStatus>, String> {
    Ok(state.controller.list_models().await)
}

#[tauri::command]
async fn download_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .download_model(model_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .delete_model(model_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_loopback_test(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .set_loopback_test(enabled)
        .await
        .map_err(|e| e.to_string())
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let controller =
        Arc::new(ClientController::open_default().expect("failed to initialize Mumina client"));
    let event_controller = Arc::clone(&controller);

    tauri::Builder::default()
        .manage(AppState { controller })
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let mut rx = event_controller.subscribe_events();
            tauri::async_runtime::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(ControllerEvent::StateChanged(snapshot)) => {
                            let _ = app_handle.emit("mumina://state", &*snapshot);
                        }
                        Ok(ControllerEvent::VoiceTelemetry(telemetry)) => {
                            let _ = app_handle.emit("mumina://telemetry", &telemetry);
                        }
                        Err(RecvError::Lagged(_)) => continue,
                        Err(RecvError::Closed) => break,
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_settings,
            update_settings,
            list_devices,
            connect_server,
            disconnect_server,
            join_channel,
            set_mute,
            set_deafen,
            set_peer_volume,
            set_manual_ptt,
            parse_invite_uri,
            list_models,
            download_model,
            delete_model,
            set_loopback_test
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mumina desktop application");
}
