//! Embedded static PWA asset serving, `/ca.crt`, `/ca.mobileconfig`, and `/setup` helper page.

use std::collections::HashMap;
use std::io::Write;
use std::sync::LazyLock;

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Response};
use flate2::Compression;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};

use super::WebAppState;
use super::ca::build_ios_mobileconfig;

include!(concat!(env!("OUT_DIR"), "/web_assets.rs"));

struct CachedAsset {
    raw: &'static [u8],
    etag: String,
    gzip: Option<Vec<u8>>,
    gzip_etag: Option<String>,
}

impl CachedAsset {
    fn build(path: &str, raw: &'static [u8]) -> Self {
        let hash = hex::encode(Sha256::digest(raw));
        let etag = format!("\"{hash}\"");
        let gzip = if is_compressible(path) {
            let mut enc = GzEncoder::new(Vec::new(), Compression::best());
            (enc.write_all(raw).is_ok())
                .then(|| enc.finish().ok())
                .flatten()
                .filter(|gz| gz.len() < raw.len())
        } else {
            None
        };
        let gzip_etag = gzip.as_ref().map(|_| format!("\"{hash}-gz\""));
        Self {
            raw,
            etag,
            gzip,
            gzip_etag,
        }
    }
}

static ASSET_CACHE: LazyLock<HashMap<&'static str, CachedAsset>> = LazyLock::new(|| {
    EMBEDDED_ASSETS
        .iter()
        .map(|&(path, bytes)| (path, CachedAsset::build(path, bytes)))
        .collect()
});

/// `GET /ca.crt`: downloads the auto-generated local Root CA in PEM format.
pub(crate) async fn get_ca_crt(State(app): State<WebAppState>) -> Response {
    let Some(pem) = &app.local_ca_pem else {
        return (
            StatusCode::NOT_FOUND,
            "this server uses a custom TLS certificate (no local Root CA)",
        )
            .into_response();
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/x-x509-ca-cert")
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"mumina-ca.crt\"",
        )
        .body(Body::from(pem.clone()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// `GET /ca.mobileconfig`: 1-tap Apple configuration profile installing the local Root CA on iOS.
pub(crate) async fn get_ca_mobileconfig(State(app): State<WebAppState>) -> Response {
    let Some(der) = &app.local_ca_der else {
        return (
            StatusCode::NOT_FOUND,
            "this server uses a custom TLS certificate (no local Root CA)",
        )
            .into_response();
    };
    let plist = build_ios_mobileconfig(&app.shared.config.get().server_name, der);
    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            "application/x-apple-aspen-config; charset=utf-8",
        )
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"mumina-ca.mobileconfig\"",
        )
        .body(Body::from(plist))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// `GET /setup`: Dark Aero raw-IP certificate & iOS Home Screen installation guide.
pub(crate) async fn get_setup_page(State(app): State<WebAppState>) -> Html<String> {
    let name = escape_html(&app.shared.config.get().server_name);
    let has_ca = app.local_ca_der.is_some();
    let ca_section = if has_ca {
        r#"<div class="card">
<h2>1. Trust this server's Local Root CA (raw IP)</h2>
<p>On iPhone / iPad, tap below in Safari to install the certificate profile:</p>
<p><a class="btn primary" href="/ca.mobileconfig">Install iOS Trust Profile (.mobileconfig)</a>
<a class="btn" href="/ca.crt">Download Root CA (.crt)</a></p>
<ol>
  <li>Tap <strong>Allow</strong> when Safari asks to download the profile.</li>
  <li>Open <strong>Settings &rarr; General &rarr; VPN &amp; Device Management</strong> and install the Mumina CA profile.</li>
  <li>Open <strong>Settings &rarr; General &rarr; About &rarr; Certificate Trust Settings</strong> and turn on <strong>Full Trust</strong> for this CA.</li>
</ol>
</div>"#
    } else {
        r#"<div class="card">
<h2>1. TLS Certificate</h2>
<p>This server is configured with a standard TLS certificate — no manual CA install is needed.</p>
</div>"#
    };

    Html(format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>{name} — Mumina iOS &amp; Web Setup</title>
<style>
body{{margin:0;background:#121b26;color:#e6eff9;font:14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif;padding:20px}}
.wrap{{max-width:560px;margin:0 auto}}
.card{{background:linear-gradient(180deg,#1e2d3f,#16212f);border:1px solid #3c5a7c;box-shadow:inset 0 1px 0 rgba(255,255,255,.15);border-radius:4px;padding:16px;margin-bottom:14px}}
h1{{font-size:18px;margin:0 0 12px;color:#fff}}
h2{{font-size:15px;margin:0 0 8px;color:#b8d7f7}}
.btn{{display:inline-block;padding:8px 14px;margin:4px 6px 4px 0;border-radius:3px;text-decoration:none;color:#eef6ff;border:1px solid #4e739c;background:linear-gradient(180deg,#2e4968,#1e3249);box-shadow:inset 0 1px 0 rgba(255,255,255,.22)}}
.btn.primary{{border-color:#5a95d1;background:linear-gradient(180deg,#3d7ab8,#235182)}}
ol{{padding-left:20px;margin:8px 0 0}}
li{{margin:4px 0}}
</style>
</head>
<body>
<div class="wrap">
  <h1>{name} — Mumina Web &amp; iOS Setup</h1>
  {ca_section}
  <div class="card">
    <h2>2. Add Mumina to your iPhone Home Screen</h2>
    <p>Install the PWA <em>before</em> opening a single-use invite link so iOS keeps your device identity in its own Home Screen storage.</p>
    <ol>
      <li>Open <a style="color:#8ec5ff" href="/">Mumina Web</a> in Safari.</li>
      <li>Tap the <strong>Share</strong> button, then tap <strong>Add to Home Screen</strong>.</li>
      <li>Launch Mumina from your Home Screen and redeem your invite or enter an <code>XXXX-XXXX</code> pairing code from your PC.</li>
    </ol>
    <p><a class="btn primary" href="/">Open Mumina Web</a></p>
  </div>
</div>
</body>
</html>"#
    ))
}

/// Fallback handler serving embedded PWA files from `apps/web/dist/` (or `index.html` for SPA paths).
pub async fn serve_static(uri: Uri, headers: HeaderMap) -> Response {
    let raw_path = uri.path().trim_start_matches('/');
    let lookup = if raw_path.is_empty() {
        "index.html"
    } else {
        raw_path
    };

    if let Some(asset) = ASSET_CACHE.get(lookup) {
        return asset_response_cached(lookup, asset, &headers);
    }

    // SPA fallback to index.html for routes without a file extension.
    if !lookup.contains('.')
        && let Some(asset) = ASSET_CACHE.get("index.html")
    {
        return asset_response_cached("index.html", asset, &headers);
    }

    if EMBEDDED_ASSETS.is_empty() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Mumina web assets are not bundled yet. Run `scripts/build-web.sh` and rebuild with `--features web`.",
        )
            .into_response();
    }

    (StatusCode::NOT_FOUND, "not found").into_response()
}

fn is_compressible(path: &str) -> bool {
    path.ends_with(".html")
        || path.ends_with(".js")
        || path.ends_with(".mjs")
        || path.ends_with(".css")
        || path.ends_with(".wasm")
        || path.ends_with(".webmanifest")
        || path.ends_with(".json")
        || path.ends_with(".svg")
}

fn accepts_gzip(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|item| {
            let mut parts = item.split(';');
            let coding = parts.next().map(str::trim).unwrap_or("");
            if !coding.eq_ignore_ascii_case("gzip") {
                return false;
            }
            for param in parts {
                if let Some(q) = param.trim().strip_prefix("q=")
                    && q.trim().parse::<f32>().ok() == Some(0.0)
                {
                    return false;
                }
            }
            true
        })
}

/// The modules, the worklet and the WASM only work with the ones from their own release, so the
/// browser asks about each on every load. The `ETag` spares it the bytes when nothing changed.
fn asset_response_cached(path: &str, asset: &CachedAsset, request: &HeaderMap) -> Response {
    let use_gzip = asset.gzip.is_some() && accepts_gzip(request);
    let etag = if use_gzip {
        asset.gzip_etag.as_deref().unwrap_or(&asset.etag)
    } else {
        &asset.etag
    };
    let known = request
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|tag| tag.trim().trim_start_matches("W/") == etag);
    let (status, body) = if known {
        (StatusCode::NOT_MODIFIED, Body::empty())
    } else if use_gzip {
        (
            StatusCode::OK,
            Body::from(asset.gzip.as_deref().unwrap_or(asset.raw).to_vec()),
        )
    } else {
        (StatusCode::OK, Body::from(asset.raw))
    };
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type_for(path))
        .header(header::CACHE_CONTROL, "no-cache")
        .header(header::ETAG, etag);
    if asset.gzip.is_some() {
        builder = builder.header(header::VARY, "Accept-Encoding");
    }
    if use_gzip {
        builder = builder.header(header::CONTENT_ENCODING, "gzip");
    }
    if path == "sw.js" {
        builder = builder.header("Service-Worker-Allowed", "/");
    }
    builder
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn content_type_for(path: &str) -> &'static str {
    if path.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if path.ends_with(".js") || path.ends_with(".mjs") {
        "application/javascript; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".wasm") {
        "application/wasm"
    } else if path.ends_with(".webmanifest") || path.ends_with(".json") {
        "application/manifest+json; charset=utf-8"
    } else if path.ends_with(".svg") {
        "image/svg+xml"
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".ico") {
        "image/x-icon"
    } else {
        "application/octet-stream"
    }
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use std::io::Read;

    fn asset_response(path: &str, bytes: &'static [u8], request: &HeaderMap) -> Response {
        let cached = CachedAsset::build(path, bytes);
        asset_response_cached(path, &cached, request)
    }

    #[test]
    fn assets_are_revalidated_and_only_resent_when_changed() {
        for path in ["index.html", "js/voice.js", "pkg/mumina_web_core_bg.wasm"] {
            let first = asset_response(path, b"one", &HeaderMap::new());
            assert_eq!(first.status(), StatusCode::OK);
            assert_eq!(first.headers()[header::CACHE_CONTROL], "no-cache", "{path}");

            let mut request = HeaderMap::new();
            request.insert(header::IF_NONE_MATCH, first.headers()[header::ETAG].clone());
            let same = asset_response(path, b"one", &request);
            assert_eq!(same.status(), StatusCode::NOT_MODIFIED);
            assert_eq!(same.headers()[header::CACHE_CONTROL], "no-cache");
            assert_eq!(
                asset_response(path, b"two", &request).status(),
                StatusCode::OK
            );
        }
    }

    #[tokio::test]
    async fn compressible_assets_serve_gzip_when_accepted() {
        const PAYLOAD: &[u8] =
            b"function mumina() { return 'hello world hello world hello world hello world'; }";
        let cached = CachedAsset::build("js/app.js", PAYLOAD);
        assert!(cached.gzip.is_some());

        let mut req = HeaderMap::new();
        req.insert(header::ACCEPT_ENCODING, "br, gzip".parse().unwrap());
        let resp = asset_response_cached("js/app.js", &cached, &req);
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers()[header::CONTENT_ENCODING], "gzip");
        assert_eq!(resp.headers()[header::VARY], "Accept-Encoding");

        let etag = resp.headers()[header::ETAG].clone();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(bytes.len() < PAYLOAD.len());
        let mut decoded = Vec::new();
        GzDecoder::new(bytes.as_ref())
            .read_to_end(&mut decoded)
            .unwrap();
        assert_eq!(decoded, PAYLOAD);

        req.insert(header::IF_NONE_MATCH, etag);
        let not_mod = asset_response_cached("js/app.js", &cached, &req);
        assert_eq!(not_mod.status(), StatusCode::NOT_MODIFIED);

        let mut rejected = HeaderMap::new();
        rejected.insert(header::ACCEPT_ENCODING, "gzip;q=0".parse().unwrap());
        let plain = asset_response_cached("js/app.js", &cached, &rejected);
        assert!(!plain.headers().contains_key(header::CONTENT_ENCODING));
    }
}
