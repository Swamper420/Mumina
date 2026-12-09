//! Thin Tauri v2 desktop bridge for Mumina.
//!
//! Boundary invariant: ZERO networking, audio DSP, or cryptography logic lives here.
//! All business logic delegates to `mumina-client-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod draw_game;
#[cfg(target_os = "linux")]
mod linux_desktop;
mod updater;
mod video_protocol;

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use mumina_audio::AudioDeviceInventory;
use mumina_client_core::{
    AttachmentMetaDto, ChatHistoryPageView, ClientController, ClientSettings, ClientSnapshot,
    ClipboardAttachment, ConnectRequest, ConnectResult, ControllerEvent, DecodedPixelFormat,
    DiagnosticBundleInfo, LocalFileInspection, MediaCompatibility, MediaPlayerCommand,
    MediaPlayerInfo, MediaPlayerStatus, ModelInstallStatus, ParsedInviteUri, SavedMediaInfo,
    ScreenSource, ShareAudioOptions, ShareAudioRequest, VadCalibrationResult, VideoCodecStatus,
    WatchPartyAction, check_media_compatibility as core_check_media_compatibility,
    parse_invite_uri as core_parse_invite_uri,
    read_clipboard_attachment as core_read_clipboard_attachment,
    suggest_vad_thresholds as core_suggest_vad_thresholds,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::broadcast::error::RecvError;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::reload;
use tracing_subscriber::util::SubscriberInitExt;

#[derive(Debug, Deserialize)]
struct UploadMediaRequest {
    channel_id: u16,
    filename: String,
    mime_type: String,
    data_base64: String,
}

#[derive(Debug, Serialize)]
struct DownloadedMediaDto {
    media_id: String,
    filename: String,
    mime_type: String,
    byte_len: u64,
    data_base64: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum PickFileResult {
    Selected { path: String },
    Cancelled,
    Unavailable,
}

type LogReloadHandle = reload::Handle<EnvFilter, tracing_subscriber::Registry>;

#[derive(Clone)]
struct TeeLogWriter {
    file: Option<Arc<StdMutex<File>>>,
}

struct TeeGuard {
    file: Option<Arc<StdMutex<File>>>,
}

impl Write for TeeGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stderr().write_all(buf);
        if let Some(f) = &self.file
            && let Ok(mut guard) = f.lock()
        {
            let _ = guard.write_all(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stderr().flush();
        if let Some(f) = &self.file
            && let Ok(mut guard) = f.lock()
        {
            let _ = guard.flush();
        }
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for TeeLogWriter {
    type Writer = TeeGuard;

    fn make_writer(&'a self) -> Self::Writer {
        TeeGuard {
            file: self.file.clone(),
        }
    }
}

struct AppState {
    controller: Arc<ClientController>,
    log_reload: LogReloadHandle,
    updater: updater::UpdaterState,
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
    let snapshot = state
        .controller
        .update_settings(settings)
        .await
        .map_err(|e| e.to_string())?;
    let next_filter = EnvFilter::new(&snapshot.settings.log_level);
    let _ = state.log_reload.reload(next_filter);
    Ok(snapshot)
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

/// Abort a `connect_server` call still waiting on the network; it then fails with
/// "connection attempt cancelled".
#[tauri::command]
fn cancel_connect(state: State<'_, AppState>) {
    state.controller.cancel_connect();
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
async fn create_channel(
    state: State<'_, AppState>,
    name: String,
    description: String,
) -> Result<(), String> {
    state
        .controller
        .create_channel(name, description)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_channel(
    state: State<'_, AppState>,
    channel_id: u16,
    name: String,
    description: String,
) -> Result<(), String> {
    state
        .controller
        .update_channel(channel_id, name, description)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_channel(state: State<'_, AppState>, channel_id: u16) -> Result<(), String> {
    state
        .controller
        .delete_channel(channel_id)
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
async fn list_screen_sources(state: State<'_, AppState>) -> Result<Vec<ScreenSource>, String> {
    Ok(state.controller.list_screen_sources().await)
}

#[tauri::command]
async fn start_screen_share(
    state: State<'_, AppState>,
    source_id: Option<String>,
    audio: Option<ShareAudioRequest>,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .start_screen_share(source_id, audio.unwrap_or_default())
        .await
        .map_err(|e| e.to_string())
}

/// Whether sound can be shared here and, on Linux, which apps are playing sound.
#[tauri::command]
async fn get_share_audio_options(state: State<'_, AppState>) -> Result<ShareAudioOptions, String> {
    Ok(state.controller.share_audio_options().await)
}

/// Playback volume (0-200 %) and mute for one watched presenter's shared sound.
#[tauri::command]
async fn set_screen_share_volume(
    state: State<'_, AppState>,
    presenter_session_id: u16,
    volume_pct: u16,
    muted: bool,
) -> Result<ClientSnapshot, String> {
    Ok(state
        .controller
        .set_screen_share_volume(presenter_session_id, volume_pct, muted)
        .await)
}

#[tauri::command]
async fn stop_screen_share(state: State<'_, AppState>) -> Result<ClientSnapshot, String> {
    state
        .controller
        .stop_screen_share()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn watch_screen_share(
    state: State<'_, AppState>,
    presenter_session_id: u16,
    watch: bool,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .watch_screen_share(presenter_session_id, watch)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn request_video_keyframe(state: State<'_, AppState>, presenter_session_id: u16) {
    state
        .controller
        .request_video_keyframe(presenter_session_id);
}

#[tauri::command]
async fn get_video_codec_status(state: State<'_, AppState>) -> Result<VideoCodecStatus, String> {
    Ok(state.controller.video_codec_status().await)
}

#[tauri::command]
async fn set_local_video_preview(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<ClientSnapshot, String> {
    Ok(state.controller.set_local_video_preview(enabled).await)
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

/// `playback = false` runs the mic meters without playing the mic back (VAD calibration).
#[tauri::command]
async fn set_loopback_test(
    state: State<'_, AppState>,
    enabled: bool,
    playback: Option<bool>,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .set_mic_test(enabled, playback.unwrap_or(true))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn suggest_vad_thresholds(
    noise_levels_db: Vec<f32>,
    speech_levels_db: Vec<f32>,
) -> Result<VadCalibrationResult, String> {
    core_suggest_vad_thresholds(&noise_levels_db, &speech_levels_db).map_err(|e| e.to_string())
}

#[tauri::command]
async fn fetch_chat_history(
    state: State<'_, AppState>,
    channel_id: u16,
    before_id: Option<i64>,
    limit: Option<u16>,
) -> Result<ChatHistoryPageView, String> {
    state
        .controller
        .fetch_chat_history(channel_id, before_id, limit.unwrap_or(50))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn send_chat_message(
    state: State<'_, AppState>,
    channel_id: u16,
    body: String,
    attachment_id: Option<String>,
) -> Result<(), String> {
    state
        .controller
        .send_chat_message(channel_id, body, attachment_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn edit_chat_message(
    state: State<'_, AppState>,
    message_id: i64,
    body: String,
) -> Result<(), String> {
    state
        .controller
        .edit_chat_message(message_id, body)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_chat_message(state: State<'_, AppState>, message_id: i64) -> Result<(), String> {
    state
        .controller
        .delete_chat_message(message_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn upload_media(
    state: State<'_, AppState>,
    request: UploadMediaRequest,
) -> Result<AttachmentMetaDto, String> {
    let bytes = BASE64_STANDARD
        .decode(request.data_base64)
        .map_err(|e| format!("invalid base64 payload: {e}"))?;
    state
        .controller
        .upload_media_bytes(
            request.channel_id,
            request.filename,
            request.mime_type,
            bytes,
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn inspect_local_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<LocalFileInspection, String> {
    state
        .controller
        .inspect_local_file(PathBuf::from(path))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn upload_media_file(
    state: State<'_, AppState>,
    channel_id: u16,
    path: String,
    mime_type: Option<String>,
) -> Result<AttachmentMetaDto, String> {
    state
        .controller
        .upload_media_file(channel_id, &PathBuf::from(path), mime_type)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn check_media_compatibility(
    filename: String,
    mime_type: String,
    byte_len: u64,
) -> MediaCompatibility {
    core_check_media_compatibility(&filename, &mime_type, byte_len)
}

#[tauri::command]
async fn read_clipboard_attachment(app: AppHandle) -> Option<ClipboardAttachment> {
    #[cfg(target_os = "linux")]
    {
        if let Some(att) = linux_desktop::read_clipboard_attachment_gtk(&app).await {
            return Some(att);
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = &app;

    tauri::async_runtime::spawn_blocking(core_read_clipboard_attachment)
        .await
        .ok()
        .flatten()
}

#[tauri::command]
async fn pick_attachment_file() -> PickFileResult {
    #[cfg(target_os = "linux")]
    {
        tauri::async_runtime::spawn_blocking(linux_desktop::pick_attachment_file_portal)
            .await
            .unwrap_or(PickFileResult::Unavailable)
    }
    #[cfg(not(target_os = "linux"))]
    {
        PickFileResult::Unavailable
    }
}

#[tauri::command]
async fn download_media(
    state: State<'_, AppState>,
    media_id: String,
) -> Result<DownloadedMediaDto, String> {
    let downloaded = state
        .controller
        .download_media_bytes(&media_id)
        .await
        .map_err(|e| e.to_string())?;
    let data_base64 = BASE64_STANDARD.encode(&downloaded.bytes);
    Ok(DownloadedMediaDto {
        media_id: downloaded.meta.media_id,
        filename: downloaded.meta.filename,
        mime_type: downloaded.meta.mime_type,
        byte_len: downloaded.meta.byte_len,
        data_base64,
    })
}

#[derive(Debug, Serialize)]
struct MediaPlaybackSupportDto {
    available: bool,
    error: Option<String>,
}

/// Whether attachments can be played natively (bundled FFmpeg demux + decode loaded).
#[tauri::command]
async fn get_media_playback_support() -> MediaPlaybackSupportDto {
    let status = tauri::async_runtime::spawn_blocking(mumina_client_core::media_playback_status)
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    MediaPlaybackSupportDto {
        available: status.is_ok(),
        error: status.err(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PictureFormatDto {
    I420,
    Rgba,
}

#[tauri::command]
async fn open_media_player(
    state: State<'_, AppState>,
    media_id: String,
    max_width: u16,
    max_height: u16,
    format: PictureFormatDto,
    autoplay: bool,
) -> Result<MediaPlayerInfo, String> {
    let format = match format {
        PictureFormatDto::I420 => DecodedPixelFormat::I420,
        PictureFormatDto::Rgba => DecodedPixelFormat::Rgba,
    };
    state
        .controller
        .open_media_player(&media_id, max_width, max_height, format, autoplay)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn media_player_control(
    state: State<'_, AppState>,
    player_id: u32,
    command: MediaPlayerCommand,
) -> Result<MediaPlayerStatus, String> {
    state
        .controller
        .media_player_control(player_id, command)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn media_player_status(
    state: State<'_, AppState>,
    player_id: u32,
) -> Result<MediaPlayerStatus, String> {
    state
        .controller
        .media_player_status(player_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn close_media_player(state: State<'_, AppState>, player_id: u32) {
    state.controller.close_media_player(player_id);
}

#[tauri::command]
async fn start_watch_party(state: State<'_, AppState>, media_id: String) -> Result<(), String> {
    state
        .controller
        .start_watch_party(media_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn watch_party_control(
    state: State<'_, AppState>,
    action: WatchPartyAction,
) -> Result<(), String> {
    state
        .controller
        .watch_party_control(action)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stop_watch_party(state: State<'_, AppState>) -> Result<(), String> {
    state
        .controller
        .stop_watch_party()
        .await
        .map_err(|e| e.to_string())
}

/// Open (or return) the local player that follows the current channel's watch party.
#[tauri::command]
async fn join_watch_party(
    state: State<'_, AppState>,
    max_width: u16,
    max_height: u16,
    format: PictureFormatDto,
) -> Result<MediaPlayerInfo, String> {
    let format = match format {
        PictureFormatDto::I420 => DecodedPixelFormat::I420,
        PictureFormatDto::Rgba => DecodedPixelFormat::Rgba,
    };
    state
        .controller
        .join_watch_party(max_width, max_height, format)
        .await
        .map_err(|e| e.to_string())
}

/// Stop following the party locally (it keeps playing for everyone else).
#[tauri::command]
async fn leave_watch_party(state: State<'_, AppState>) -> Result<(), String> {
    state.controller.leave_watch_party().await;
    Ok(())
}

#[tauri::command]
async fn save_media_to_downloads(
    state: State<'_, AppState>,
    media_id: String,
) -> Result<SavedMediaInfo, String> {
    state
        .controller
        .save_media_to_downloads(&media_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn export_identity_key(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state.controller.export_identity_key().await)
}

#[tauri::command]
async fn import_identity_key(
    state: State<'_, AppState>,
    key_material: String,
) -> Result<ClientSnapshot, String> {
    state
        .controller
        .import_identity_key(key_material)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_log_dir(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state.controller.log_dir_path().await)
}

#[tauri::command]
async fn open_log_folder(state: State<'_, AppState>) -> Result<String, String> {
    let dir = state.controller.log_dir_path().await;
    let path = PathBuf::from(&dir);
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        #[cfg(target_os = "linux")]
        let cmd = std::process::Command::new("xdg-open").arg(&path).spawn();
        #[cfg(target_os = "windows")]
        let cmd = std::process::Command::new("explorer").arg(&path).spawn();
        #[cfg(target_os = "macos")]
        let cmd = std::process::Command::new("open").arg(&path).spawn();
        cmd.map_err(|e| format!("failed to open log folder: {e}"))?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(dir)
}

#[tauri::command]
async fn export_diagnostic_bundle(
    state: State<'_, AppState>,
) -> Result<DiagnosticBundleInfo, String> {
    state
        .controller
        .export_diagnostic_bundle()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_for_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<updater::UpdateCheckResult, String> {
    updater::check_for_update(&app, &state.updater).await
}

#[tauri::command]
async fn install_update(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    updater::install_update(&app, &state.updater, &state.controller).await
}

fn open_log_file(log_dir: &str) -> Option<Arc<StdMutex<File>>> {
    let dir = PathBuf::from(log_dir);
    std::fs::create_dir_all(&dir).ok()?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("mumina.log"))
        .ok()?;
    Some(Arc::new(StdMutex::new(file)))
}

fn main() {
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPIMAGE").is_some()
        && (std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty())
            || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland"))
        && std::env::var_os("WEBKIT_DMABUF_RENDERER_FORCE_SHM").is_none()
    {
        // Avoid a bundled WebKit subprocess abort observed during Mesa teardown on Wayland.
        // SAFETY: Runs at startup before Mumina starts any threads or initializes GTK.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("WEBKIT_DMABUF_RENDERER_FORCE_SHM", "1");
        }
    }

    mumina_client_core::install_tls_crypto_provider();
    let controller =
        Arc::new(ClientController::open_default().expect("failed to initialize Mumina client"));
    let (initial_level, log_dir) = tauri::async_runtime::block_on(async {
        let settings = controller.settings().await;
        let dir = controller.log_dir_path().await;
        (settings.log_level, dir)
    });

    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&initial_level));
    let (filter_layer, log_reload) = reload::Layer::new(env_filter);
    let writer = TeeLogWriter {
        file: open_log_file(&log_dir),
    };
    tracing_subscriber::registry()
        .with(filter_layer)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(writer)
                .with_ansi(false),
        )
        .init();

    let event_controller = Arc::clone(&controller);
    let install_controller = Arc::clone(&controller);
    let exit_controller = Arc::clone(&controller);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            controller,
            log_reload,
            updater: updater::UpdaterState::default(),
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let ctrl = Arc::clone(&window.state::<AppState>().controller);
                if window.label() == draw_game::DRAW_GAME_WINDOW {
                    // Closing the game window leaves the game; the connection stays up.
                    tauri::async_runtime::spawn(async move { ctrl.leave_draw_game().await });
                    return;
                }
                draw_game::destroy_draw_game_window(window.app_handle());
                tauri::async_runtime::block_on(async move {
                    let _ = tokio::time::timeout(
                        std::time::Duration::from_millis(300),
                        ctrl.disconnect(),
                    )
                    .await;
                });
            }
        })
        .setup(move |app| {
            // Release bundles ship SHA-256-pinned DPDFNet weights under `<resources>/models`;
            // otherwise the controller falls back to a verified download (if enabled).
            let bundled_models_dir = app.path().resource_dir().ok().map(|d| d.join("models"));
            tauri::async_runtime::spawn(async move {
                install_controller
                    .enable_model_auto_install(bundled_models_dir)
                    .await;
            });

            // Release bundles ship an LGPL FFmpeg (avcodec/avutil/swscale) for hardware H.264
            // encode/decode; prefer it over any system copy. Loaded lazily on first use.
            let mut ffmpeg_dirs = Vec::new();
            if let Ok(res) = app.path().resource_dir() {
                ffmpeg_dirs.push(res.join("ffmpeg"));
                ffmpeg_dirs.push(res);
            }
            if let Some(exe_dir) = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
            {
                ffmpeg_dirs.push(exe_dir);
            }
            mumina_client_core::set_ffmpeg_search_dirs(ffmpeg_dirs);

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
                        Ok(ControllerEvent::ChatMessage(msg)) => {
                            let _ = app_handle.emit("mumina://chat-message", &msg);
                        }
                        Ok(ControllerEvent::ChatMessageUpdated(msg)) => {
                            let _ = app_handle.emit("mumina://chat-updated", &msg);
                        }
                        Ok(ControllerEvent::ChatMessageDeleted(ev)) => {
                            let _ = app_handle.emit("mumina://chat-deleted", &ev);
                        }
                        Ok(ControllerEvent::ChatError { message }) => {
                            let _ = app_handle.emit("mumina://chat-error", &message);
                        }
                        Ok(ControllerEvent::DrawGame(event)) => {
                            let _ = app_handle.emit_to(
                                draw_game::DRAW_GAME_WINDOW,
                                draw_game::DRAW_GAME_EVENT,
                                &event,
                            );
                        }
                        Err(RecvError::Lagged(_)) => {
                            // Missed strokes would desync the game canvas: make it refetch.
                            let _ = app_handle.emit_to(
                                draw_game::DRAW_GAME_WINDOW,
                                draw_game::DRAW_GAME_RESYNC_EVENT,
                                (),
                            );
                        }
                        Err(RecvError::Closed) => break,
                    }
                }
            });
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol(video_protocol::SCHEME, video_protocol::handle)
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_settings,
            update_settings,
            list_devices,
            connect_server,
            cancel_connect,
            disconnect_server,
            join_channel,
            create_channel,
            update_channel,
            delete_channel,
            set_mute,
            set_deafen,
            set_peer_volume,
            set_manual_ptt,
            list_screen_sources,
            start_screen_share,
            get_share_audio_options,
            set_screen_share_volume,
            stop_screen_share,
            watch_screen_share,
            request_video_keyframe,
            get_video_codec_status,
            set_local_video_preview,
            parse_invite_uri,
            list_models,
            download_model,
            delete_model,
            set_loopback_test,
            suggest_vad_thresholds,
            fetch_chat_history,
            send_chat_message,
            edit_chat_message,
            delete_chat_message,
            upload_media,
            inspect_local_file,
            upload_media_file,
            check_media_compatibility,
            read_clipboard_attachment,
            pick_attachment_file,
            download_media,
            get_media_playback_support,
            open_media_player,
            media_player_control,
            media_player_status,
            close_media_player,
            start_watch_party,
            watch_party_control,
            stop_watch_party,
            join_watch_party,
            leave_watch_party,
            draw_game::draw_game_request,
            draw_game::draw_game_view,
            draw_game::open_draw_game_window,
            save_media_to_downloads,
            export_identity_key,
            import_identity_key,
            get_log_dir,
            open_log_folder,
            export_diagnostic_bundle,
            check_for_update,
            install_update
        ])
        .build(tauri::generate_context!())
        .expect("error while building Mumina desktop application");

    app.run(move |_app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            let ctrl = Arc::clone(&exit_controller);
            tauri::async_runtime::block_on(async move {
                let _ =
                    tokio::time::timeout(std::time::Duration::from_millis(300), ctrl.disconnect())
                        .await;
            });
        }
    });
}
