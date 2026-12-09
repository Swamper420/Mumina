//! Thin Tauri bridge for Draw & Guess: typed request/view commands and the separate game window.

use mumina_client_core::{DrawGameRequest, DrawGameView};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::AppState;

/// Label of the game window (also listed in `capabilities/default.json`).
pub const DRAW_GAME_WINDOW: &str = "draw-game";
/// Game events, sent to the game window only.
pub const DRAW_GAME_EVENT: &str = "mumina://draw-game";
/// Sent to the game window when it missed events: it must refetch `draw_game_view`.
pub const DRAW_GAME_RESYNC_EVENT: &str = "mumina://draw-game-resync";

#[tauri::command]
pub async fn draw_game_request(
    state: State<'_, AppState>,
    request: DrawGameRequest,
) -> Result<(), String> {
    state
        .controller
        .draw_game_request(request)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn draw_game_view(state: State<'_, AppState>) -> Result<DrawGameView, String> {
    Ok(state.controller.draw_game_view().await)
}

/// Open the game window, or bring it to the front.
#[tauri::command]
pub async fn open_draw_game_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(DRAW_GAME_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    WebviewWindowBuilder::new(&app, DRAW_GAME_WINDOW, WebviewUrl::App("draw.html".into()))
        .title("Draw & Guess")
        .inner_size(1180.0, 780.0)
        .min_inner_size(860.0, 600.0)
        .resizable(true)
        .decorations(false)
        .shadow(true)
        .build()
        .map_err(|e| format!("cannot open the game window: {e}"))?;
    Ok(())
}

/// Close the game window without asking (the main window is going away).
pub fn destroy_draw_game_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(DRAW_GAME_WINDOW) {
        let _ = window.destroy();
    }
}
