//! Self-hosted Web / iOS PWA gateway (`feature = "web"`, ADR 0017).
//!
//! Serves:
//! - HTTPS (or plain HTTP behind a reverse proxy) with static Dark Aero PWA assets
//! - `GET /api/info`: server name, protocol version, QUIC cert SHA-256 fingerprint, WebTransport flag
//! - `GET /ws`: audio-blind WebSocket binary stream & voice datagram multiplexer
//! - `GET /api/media/{media_id}`: authenticated HTTP `Range` streaming over O(1)-seekable AEAD blobs
//! - `GET /api/thumbnail/{media_id}`: authenticated JPEG thumbnails
//! - `GET /ca.crt`, `GET /ca.mobileconfig`, `GET /setup`: raw-IP iOS certificate trust helper
//! - UDP HTTP/3 WebTransport (`/wt`) on the same `web.listen_addr` port when TLS is active

pub mod assets;
pub mod ca;
pub mod media;
pub(crate) mod traffic;
pub mod ws;
pub mod wt;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as HyperAutoBuilder;
use mumina_protocol::PROTOCOL_VERSION;
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio_rustls::TlsAcceptor;
use tower::Service;
use tracing::{debug, info, warn};

use crate::config::ServerError;
use crate::server::Shared;

use self::ca::{WebTlsMaterial, load_or_create_web_tls};
use self::media::MediaTokenStore;

const TLS_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const DEFAULT_CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; media-src 'self' blob:; connect-src 'self' ws: wss: https:; frame-ancestors 'none'";

/// Shared state for Axum HTTP/WebSocket handlers and WebTransport sessions.
#[derive(Clone)]
pub(crate) struct WebAppState {
    pub(crate) shared: Shared,
    pub(crate) media_tokens: MediaTokenStore,
    pub(crate) local_ca_pem: Option<String>,
    pub(crate) local_ca_der: Option<Vec<u8>>,
    pub(crate) webtransport_enabled: bool,
    pub(crate) tls_active: bool,
}

#[derive(Debug, Serialize)]
struct ServerInfoResponse {
    server_name: String,
    protocol_version: u8,
    cert_sha256: String,
    webtransport: bool,
    has_local_ca: bool,
}

/// Running web gateway bound to TCP (+ optional UDP WebTransport) on `config.web.listen_addr`.
pub(crate) struct WebGateway {
    tcp_listener: TcpListener,
    tls_acceptor: Option<TlsAcceptor>,
    wt_endpoint: Option<wtransport::Endpoint<wtransport::endpoint::endpoint_side::Server>>,
    app_state: WebAppState,
}

impl WebGateway {
    pub(crate) async fn bind(shared: Shared) -> Result<Self, ServerError> {
        let config = shared.config.get();
        let listen_addr = config.web.listen_addr;
        let tcp_listener = TcpListener::bind(listen_addr).await?;
        let bound_addr = tcp_listener.local_addr()?;

        let (tls_acceptor, wt_endpoint, local_ca_pem, local_ca_der) =
            if config.web.behind_reverse_proxy {
                (None, None, None, None)
            } else {
                let tls: WebTlsMaterial = load_or_create_web_tls(&config)?;
                let https_cfg = tls.build_https_rustls_config()?;
                let acceptor = TlsAcceptor::from(Arc::new(https_cfg));
                let wt_ep = match wt::bind_webtransport(bound_addr, &tls) {
                    Ok(ep) => Some(ep),
                    Err(err) => {
                        warn!(
                            error = %err,
                            "WebTransport UDP bind failed; continuing with HTTPS + WebSocket only"
                        );
                        None
                    }
                };
                (Some(acceptor), wt_ep, tls.local_ca_pem, tls.local_ca_der)
            };

        let tls_active = tls_acceptor.is_some() && !config.web.behind_reverse_proxy;
        let app_state = WebAppState {
            shared,
            media_tokens: MediaTokenStore::default(),
            local_ca_pem,
            local_ca_der,
            webtransport_enabled: wt_endpoint.is_some(),
            tls_active,
        };

        Ok(Self {
            tcp_listener,
            tls_acceptor,
            wt_endpoint,
            app_state,
        })
    }

    #[allow(dead_code)]
    pub(crate) fn local_addr(&self) -> Result<SocketAddr, ServerError> {
        Ok(self.tcp_listener.local_addr()?)
    }

    pub(crate) async fn run(self, mut shutdown_rx: watch::Receiver<bool>) {
        let scheme = if self.tls_acceptor.is_some() {
            "https"
        } else {
            "http"
        };
        if let Ok(addr) = self.tcp_listener.local_addr() {
            info!(
                listen_addr = %addr,
                scheme,
                webtransport = self.wt_endpoint.is_some(),
                "Mumina Web / iOS PWA gateway listening"
            );
        }

        let wt_task = self.wt_endpoint.map(|ep| {
            tokio::spawn(wt::run_webtransport(
                ep,
                self.app_state.clone(),
                shutdown_rx.clone(),
            ))
        });

        let router = build_router(self.app_state);

        loop {
            if *shutdown_rx.borrow() {
                break;
            }
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                accept = self.tcp_listener.accept() => {
                    let Ok((stream, remote)) = accept else {
                        break;
                    };
                    let _ = stream.set_nodelay(true);
                    let router = router.clone();
                    let acceptor = self.tls_acceptor.clone();
                    tokio::spawn(async move {
                        serve_tcp_conn(stream, remote, acceptor, router).await;
                    });
                }
            }
        }

        if let Some(task) = wt_task {
            let _ = task.await;
        }
    }
}

fn build_router(state: WebAppState) -> Router {
    let hsts = state.tls_active;
    Router::new()
        .route("/api/info", get(get_server_info))
        .route("/ws", get(ws::ws_upgrade))
        .route("/api/media/{media_id}", get(media::get_media))
        .route("/api/thumbnail/{media_id}", get(media::get_thumbnail))
        .route("/ca.crt", get(assets::get_ca_crt))
        .route("/ca.mobileconfig", get(assets::get_ca_mobileconfig))
        .route("/setup", get(assets::get_setup_page))
        .fallback(get(assets::serve_static))
        .layer(middleware::from_fn(move |req, next| {
            security_headers(req, next, hsts)
        }))
        .with_state(state)
}

async fn security_headers(req: Request, next: Next, send_hsts: bool) -> Response {
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers
        .entry(header::X_CONTENT_TYPE_OPTIONS)
        .or_insert_with(|| HeaderValue::from_static("nosniff"));
    headers
        .entry(header::X_FRAME_OPTIONS)
        .or_insert_with(|| HeaderValue::from_static("DENY"));
    headers
        .entry(header::REFERRER_POLICY)
        .or_insert_with(|| HeaderValue::from_static("no-referrer"));
    headers
        .entry(header::CONTENT_SECURITY_POLICY)
        .or_insert_with(|| HeaderValue::from_static(DEFAULT_CSP));
    if send_hsts {
        headers
            .entry(header::STRICT_TRANSPORT_SECURITY)
            .or_insert_with(|| HeaderValue::from_static("max-age=31536000; includeSubDomains"));
    }
    resp
}

/// Validate an `Origin` header when present against the request `Host` or configured
/// `web.public_url`. Absent `Origin` is allowed for non-browser clients.
pub(crate) fn is_allowed_origin(
    origin: Option<&str>,
    host: Option<&str>,
    public_url: Option<&str>,
) -> bool {
    let Some(origin) = origin.map(str::trim).filter(|o| !o.is_empty()) else {
        return true;
    };
    let Some((scheme, origin_rest)) = origin.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return false;
    }
    let origin_authority = origin_rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('.');
    if origin_authority.is_empty() {
        return false;
    }
    if let Some(host) = host.map(str::trim).filter(|h| !h.is_empty()) {
        let host_authority = host.trim_end_matches('.');
        if origin_authority.eq_ignore_ascii_case(host_authority) {
            return true;
        }
    }
    if let Some(public_url) = public_url.map(str::trim).filter(|u| !u.is_empty())
        && let Some((pub_scheme, pub_rest)) = public_url.split_once("://")
        && pub_scheme.eq_ignore_ascii_case(scheme)
    {
        let pub_authority = pub_rest
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .trim_end_matches('.');
        if !pub_authority.is_empty() && origin_authority.eq_ignore_ascii_case(pub_authority) {
            return true;
        }
    }
    false
}

async fn get_server_info(State(app): State<WebAppState>) -> Json<ServerInfoResponse> {
    Json(ServerInfoResponse {
        server_name: app.shared.config.get().server_name.clone(),
        protocol_version: PROTOCOL_VERSION,
        cert_sha256: hex::encode(app.shared.cert_sha256),
        webtransport: app.webtransport_enabled,
        has_local_ca: app.local_ca_der.is_some(),
    })
}

async fn serve_tcp_conn(
    stream: tokio::net::TcpStream,
    remote: SocketAddr,
    acceptor: Option<TlsAcceptor>,
    router: Router,
) {
    let stream = traffic::Counted(stream);
    let hyper_service =
        hyper::service::service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
            req.extensions_mut()
                .insert(axum::extract::ConnectInfo(remote));
            let mut svc = router.clone();
            async move { svc.call(req).await }
        });

    if let Some(acceptor) = acceptor {
        let Ok(Ok(tls_stream)) =
            tokio::time::timeout(TLS_HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await
        else {
            return;
        };
        let io = TokioIo::new(tls_stream);
        if let Err(err) = HyperAutoBuilder::new(TokioExecutor::new())
            .serve_connection_with_upgrades(io, hyper_service)
            .await
        {
            debug!(error = %err, "HTTPS connection ended");
        }
    } else {
        let io = TokioIo::new(stream);
        if let Err(err) = HyperAutoBuilder::new(TokioExecutor::new())
            .serve_connection_with_upgrades(io, hyper_service)
            .await
        {
            debug!(error = %err, "HTTP connection ended");
        }
    }
}
