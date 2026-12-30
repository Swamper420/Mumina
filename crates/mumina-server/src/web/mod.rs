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

use axum::extract::State;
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

/// Shared state for Axum HTTP/WebSocket handlers and WebTransport sessions.
#[derive(Clone)]
pub(crate) struct WebAppState {
    pub(crate) shared: Shared,
    pub(crate) media_tokens: MediaTokenStore,
    pub(crate) local_ca_pem: Option<String>,
    pub(crate) local_ca_der: Option<Vec<u8>>,
    pub(crate) webtransport_enabled: bool,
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

        let app_state = WebAppState {
            shared,
            media_tokens: MediaTokenStore::default(),
            local_ca_pem,
            local_ca_der,
            webtransport_enabled: wt_endpoint.is_some(),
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
    Router::new()
        .route("/api/info", get(get_server_info))
        .route("/ws", get(ws::ws_upgrade))
        .route("/api/media/{media_id}", get(media::get_media))
        .route("/api/thumbnail/{media_id}", get(media::get_thumbnail))
        .route("/ca.crt", get(assets::get_ca_crt))
        .route("/ca.mobileconfig", get(assets::get_ca_mobileconfig))
        .route("/setup", get(assets::get_setup_page))
        .fallback(get(assets::serve_static))
        .with_state(state)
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
        let Ok(tls_stream) = acceptor.accept(stream).await else {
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
