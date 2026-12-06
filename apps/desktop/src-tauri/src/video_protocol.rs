//! `mumvid://` custom protocol: the UI long-polls screen-share video as raw binary bodies.
//!
//! Thin adapter only: parses the query string and forwards to
//! `ClientController::pull_video` (all buffering, decoding and keyframe logic lives in
//! `mumina-client-core`). A pull-based binary channel avoids base64/JSON event overhead and
//! naturally back-pressures: the UI asks for the next frame only when it is ready to draw.
//!
//! `GET mumvid://localhost/pull?presenter=7&mode=encoded&timeout=1000`
//! `GET mumvid://localhost/pull?presenter=7&mode=decoded&format=i420&maxw=1920&maxh=1080&after=42`
//! (on Windows the webview addresses it as `http://mumvid.localhost/pull?...`).

use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::{ClientController, DecodedPixelFormat, VideoPullMode};
use tauri::http::{Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

use crate::AppState;

pub const SCHEME: &str = "mumvid";

/// Longest a single pull may wait for new video before returning an empty body.
const MAX_PULL_TIMEOUT_MS: u64 = 2_000;

#[derive(Debug, PartialEq, Eq)]
struct PullQuery {
    presenter: u16,
    mode: VideoPullMode,
    after: u64,
    timeout: Duration,
}

fn parse_query(query: &str) -> Result<PullQuery, String> {
    let mut presenter = None;
    let mut mode = "encoded";
    let mut format = DecodedPixelFormat::I420;
    let mut max_w: u16 = 1920;
    let mut max_h: u16 = 1080;
    let mut after = 0u64;
    let mut timeout_ms = 1_000u64;
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "presenter" => presenter = value.parse::<u16>().ok(),
            "mode" => {
                mode = if value == "decoded" {
                    "decoded"
                } else {
                    "encoded"
                }
            }
            "format" => {
                format = if value == "rgba" {
                    DecodedPixelFormat::Rgba
                } else {
                    DecodedPixelFormat::I420
                }
            }
            "maxw" => max_w = value.parse().unwrap_or(max_w),
            "maxh" => max_h = value.parse().unwrap_or(max_h),
            "after" => after = value.parse().unwrap_or(0),
            "timeout" => timeout_ms = value.parse().unwrap_or(timeout_ms),
            _ => {}
        }
    }
    let presenter = presenter.ok_or_else(|| "missing presenter".to_string())?;
    let mode = if mode == "decoded" {
        VideoPullMode::Decoded {
            format,
            max_width: max_w.clamp(16, 7680),
            max_height: max_h.clamp(16, 4320),
        }
    } else {
        VideoPullMode::Encoded
    };
    Ok(PullQuery {
        presenter,
        mode,
        after,
        timeout: Duration::from_millis(timeout_ms.clamp(0, MAX_PULL_TIMEOUT_MS)),
    })
}

fn respond(responder: UriSchemeResponder, status: StatusCode, body: Vec<u8>) {
    let response = Response::builder()
        .status(status)
        .header("Content-Type", "application/octet-stream")
        .header("Cache-Control", "no-store")
        .header("Access-Control-Allow-Origin", "*")
        .body(body);
    match response {
        Ok(r) => responder.respond(r),
        Err(_) => responder.respond(Response::new(Vec::new())),
    }
}

pub fn handle<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let query = match parse_query(request.uri().query().unwrap_or_default()) {
        Ok(q) => q,
        Err(err) => {
            respond(responder, StatusCode::BAD_REQUEST, err.into_bytes());
            return;
        }
    };
    let controller: Arc<ClientController> =
        Arc::clone(&ctx.app_handle().state::<AppState>().controller);
    tauri::async_runtime::spawn(async move {
        let pull = controller
            .pull_video(query.presenter, query.mode, query.after, query.timeout)
            .await;
        respond(responder, StatusCode::OK, pull.to_bytes());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_encoded_and_decoded_queries() {
        let q = parse_query("presenter=7&mode=encoded&timeout=500").expect("parse");
        assert_eq!(q.presenter, 7);
        assert_eq!(q.mode, VideoPullMode::Encoded);
        assert_eq!(q.timeout, Duration::from_millis(500));

        let q = parse_query("presenter=3&mode=decoded&format=rgba&maxw=1280&maxh=720&after=9")
            .expect("parse");
        assert_eq!(
            q.mode,
            VideoPullMode::Decoded {
                format: DecodedPixelFormat::Rgba,
                max_width: 1280,
                max_height: 720
            }
        );
        assert_eq!(q.after, 9);

        assert!(parse_query("mode=encoded").is_err());
        let q = parse_query("presenter=1&timeout=999999").expect("parse");
        assert_eq!(q.timeout, Duration::from_millis(MAX_PULL_TIMEOUT_MS));
    }
}
