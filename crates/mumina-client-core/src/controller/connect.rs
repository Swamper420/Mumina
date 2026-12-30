//! Connection, TOFU verification, disconnect, and automatic reconnect loop.

use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_audio::SoundCue;
use mumina_crypto::{IdentityKeypair, format_cert_fingerprint, parse_cert_fingerprint};
use mumina_net::TofuProbePolicy;
use mumina_protocol::{AuthCredential, AuthErrorCode};
use tokio::sync::{RwLock, broadcast};
use tracing::{debug, info, warn};

use super::{
    ClientController, ClientSnapshot, ConnectRequest, ConnectResult, ControllerEvent,
    ControllerState, InviteUri, ReconnectTarget, SessionSignal, join_address, lock_link,
    split_address,
};
use crate::session::{ClientSession, ConnectParams};
use crate::settings::{ClientSettings, ServerBookmark};
use crate::video::VideoSinkHub;
use crate::{ClientError, ConnectionState};

impl ClientController {
    /// Abort a `connect` that is still resolving or handshaking; it returns
    /// [`ClientError::Cancelled`]. Does nothing when no attempt is in flight.
    pub fn cancel_connect(&self) {
        self.connect_cancel.notify_waiters();
    }

    pub async fn connect(&self, req: ConnectRequest) -> Result<ConnectResult, ClientError> {
        // A newer request supersedes one still waiting on an unreachable address.
        self.cancel_connect();
        let _conn_guard = self.connect_lock.lock().await;
        // Created before the first await below so no cancellation can slip past unnoticed.
        let cancelled = self.connect_cancel.notified();
        tokio::pin!(cancelled);
        let (host, port) = split_address(&req.address)?;
        let device_label = self.settings().await.device_label;
        let credential = req.credential.into_auth(&device_label)?;

        // Clean up any existing active session before connecting.
        let _ = self.disconnect_locked(false).await;

        let addr_display = join_address(&host, port);
        // Only the network phase is cancellable: nothing in it touches controller state.
        let attempt = async {
            let raw_addrs: Vec<std::net::SocketAddr> =
                tokio::net::lookup_host((host.as_str(), port))
                    .await?
                    .collect();
            let addrs = interleave_addrs(raw_addrs);
            if addrs.is_empty() {
                return Err(ClientError::InvalidAddress(format!(
                    "could not resolve {addr_display}"
                )));
            }

            let (identity, settings) = {
                let guard = self.state.read().await;
                (
                    IdentityKeypair::from_secret_bytes(guard.engine.identity_secret_bytes()),
                    guard.engine.settings().clone(),
                )
            };

            let explicit_fp = match req.expected_fingerprint.as_deref() {
                Some(raw) if !raw.trim().is_empty() => Some(parse_cert_fingerprint(raw)?),
                _ => None,
            };
            let bookmarked_fp = settings
                .bookmarks
                .iter()
                .find(|b| b.host.eq_ignore_ascii_case(&host) && b.port == port)
                .and_then(|b| b.pinned_fingerprint.as_deref())
                .and_then(|raw| parse_cert_fingerprint(raw).ok());

            let pinned_fp = explicit_fp.or(bookmarked_fp);
            connect_resolved_addrs(&identity, &settings, &addrs, &host, &credential, pinned_fp)
                .await
        };
        let outcome = tokio::select! {
            res = attempt => match res {
                Ok(outcome) => outcome,
                Err(err) => {
                    self.note_server_protocol(&err).await;
                    return Err(err);
                }
            },
            () = &mut cancelled => {
                info!(server = %addr_display, "connection attempt cancelled");
                return Err(ClientError::Cancelled);
            }
        };
        let session = match outcome {
            ConnectAttemptOutcome::Connected(sess) => sess,
            ConnectAttemptOutcome::TofuMismatch { expected, actual } => {
                return Ok(ConnectResult::TofuMismatch {
                    host,
                    port,
                    expected_fingerprint: expected,
                    actual_fingerprint: actual,
                });
            }
            ConnectAttemptOutcome::TofuPrompt { fingerprint } => {
                return Ok(ConnectResult::TofuPrompt {
                    host,
                    port,
                    fingerprint,
                });
            }
        };

        let server_fp_bytes = session.server_cert_fingerprint();
        let server_fp_str = format_cert_fingerprint(&server_fp_bytes);
        let snapshot = {
            let mut guard = self.state.write().await;
            guard.server_requires_update = false;
            let mut next_settings = guard.engine.settings().clone();
            let mut settings_changed = false;

            if let Some(existing) = next_settings
                .bookmarks
                .iter_mut()
                .find(|b| b.host.eq_ignore_ascii_case(&host) && b.port == port)
            {
                if existing.pinned_fingerprint.as_deref() != Some(server_fp_str.as_str()) {
                    existing.pinned_fingerprint = Some(server_fp_str);
                    settings_changed = true;
                }
                if let Some(label) = req.bookmark_label.as_deref()
                    && !label.trim().is_empty()
                {
                    existing.label = label.trim().to_string();
                    settings_changed = true;
                }
            } else if req.save_bookmark {
                let label = req
                    .bookmark_label
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| session.server_name().to_string());
                let id = format!("bm-{}-{}", host.to_lowercase().replace(':', "-"), port);
                next_settings.bookmarks.push(ServerBookmark {
                    id,
                    label,
                    host: host.clone(),
                    port,
                    pinned_fingerprint: Some(server_fp_str),
                });
                settings_changed = true;
            }

            if settings_changed {
                guard.engine.update_settings(next_settings)?;
            }

            guard.engine.set_connection(ConnectionState::Connected {
                server: addr_display.clone(),
                rtt_ms: 0,
            });
            guard.connected_endpoint = Some(addr_display);
            guard.session = Some(Arc::clone(&session));
            guard.voice.current_channel_id = None;
            guard.forget_voice_requests();
            guard.voice.self_muted = false;
            guard.voice.self_deafened = false;
            guard.voice.bots_muted = false;
            self.video_hub.audio.set_deafened(false);
            guard.rtt_ms = None;
            guard.voice.audio_error = None;
            guard.social.peer_overrides.clear();
            guard.social.peer_channels.clear();
            guard.social.bot_sessions.clear();
            let initial_peers = session.peers().await;
            guard.hydrate_peer_preferences(&initial_peers);
            guard.social.chat_cues.reset();
            guard.social.known_watch_party_channels = session
                .watch_parties()
                .await
                .into_iter()
                .map(|p| p.channel_id)
                .collect();
            *lock_link(&self.server_link) = Some(InviteUri {
                address: join_address(&host, port),
                fingerprint: Some(format_cert_fingerprint(&server_fp_bytes)),
                secret: None,
            });
            guard.reconnect_target = Some(ReconnectTarget {
                host,
                port,
                pinned_fingerprint: server_fp_bytes,
                last_channel_id: None,
            });
            guard.signals.send(&SessionSignal::Connected {
                session: Arc::clone(&session),
                reconnected: false,
            });
            guard.tasks = Self::spawn_session_tasks(
                Arc::clone(&self.state),
                self.events_tx.clone(),
                Arc::clone(&self.video_hub),
                Arc::clone(&guard.voice.rx_route),
                Arc::clone(&session),
            );
            guard.play_cue(SoundCue::Connect);
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        info!(server = %session.server_name(), session_id = session.session_id(), "connected to Mumina server");
        Ok(ConnectResult::Connected {
            snapshot: Box::new(snapshot),
        })
    }

    pub async fn disconnect(&self) -> ClientSnapshot {
        // Disconnect must work while a connect is still waiting on an unreachable server.
        self.cancel_connect();
        let _conn_guard = self.connect_lock.lock().await;
        self.disconnect_locked(true).await
    }

    /// Disconnect without playing the disconnect sound cue (used during application shutdown).
    pub async fn disconnect_silent(&self) -> ClientSnapshot {
        self.cancel_connect();
        let _conn_guard = self.connect_lock.lock().await;
        self.disconnect_locked(false).await
    }

    /// Flag (and publish) that the server needs a newer client, when `err` says so.
    async fn note_server_protocol(&self, err: &ClientError) {
        if err.server_protocol_newer().is_none() {
            return;
        }
        let snap = {
            let mut guard = self.state.write().await;
            guard.server_requires_update = true;
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
    }

    pub(super) async fn disconnect_locked(&self, play_cue: bool) -> ClientSnapshot {
        let (session_opt, snapshot) = {
            let mut guard = self.state.write().await;
            guard.give_up_reconnecting();
            if let Some(handle) = guard.reconnect_task.take() {
                handle.abort();
            }
            guard.clear_session_tasks();
            guard.stop_local_screen_share();
            guard.reset_video_receive();
            guard.social.known_watch_party_channels.clear();
            guard.signals.send(&SessionSignal::Ended);
            guard.transfers.shared_files = None;
            guard.transfers.bot_panels = None;
            guard.screen.screen_share_error = None;
            guard.screen.screen_share_notice = None;
            guard.stop_audio();
            let sess = guard.session.take();
            if play_cue && sess.is_some() {
                guard.play_cue(SoundCue::Disconnect);
            }
            guard.voice.current_channel_id = None;
            guard.forget_voice_requests();
            guard.connected_endpoint = None;
            guard.voice.self_muted = false;
            guard.voice.self_deafened = false;
            guard.voice.bots_muted = false;
            self.video_hub.audio.set_deafened(false);
            guard.rtt_ms = None;
            guard.voice.audio_error = None;
            guard.social.peer_overrides.clear();
            guard.social.peer_channels.clear();
            guard.social.bot_sessions.clear();
            guard.engine.set_connection(ConnectionState::Disconnected);
            let snap = guard.build_snapshot().await;
            (sess, snap)
        };

        if let Some(sess) = session_opt {
            sess.close_gracefully(Duration::from_millis(150)).await;
        }
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        snapshot
    }
}

enum ConnectAttemptOutcome {
    Connected(Arc<ClientSession>),
    TofuPrompt { fingerprint: String },
    TofuMismatch { expected: String, actual: String },
}

pub(super) fn interleave_addrs(addrs: Vec<std::net::SocketAddr>) -> Vec<std::net::SocketAddr> {
    if addrs.len() <= 1 {
        return addrs;
    }
    let first_is_v4 = addrs[0].is_ipv4();
    let mut v4 = Vec::new();
    let mut v6 = Vec::new();
    for addr in addrs {
        if addr.is_ipv4() {
            v4.push(addr);
        } else {
            v6.push(addr);
        }
    }
    let (mut primary, mut secondary) = if first_is_v4 {
        (v4.into_iter(), v6.into_iter())
    } else {
        (v6.into_iter(), v4.into_iter())
    };
    let mut out = Vec::new();
    loop {
        match (primary.next(), secondary.next()) {
            (Some(a), Some(b)) => {
                out.push(a);
                out.push(b);
            }
            (Some(a), None) => out.push(a),
            (None, Some(b)) => out.push(b),
            (None, None) => break,
        }
    }
    out
}

/// Handshake budget per resolved address when more addresses remain to try.
const NEXT_ADDR_CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
/// Handshake budget for the last (or only) address. A QUIC + auth handshake takes a few round
/// trips, so a live server answers well within this even over a slow link.
const LAST_ADDR_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

async fn connect_resolved_addrs(
    identity: &IdentityKeypair,
    settings: &ClientSettings,
    addrs: &[std::net::SocketAddr],
    host: &str,
    credential: &AuthCredential,
    pinned_fp: Option<[u8; 32]>,
) -> Result<ConnectAttemptOutcome, ClientError> {
    let mut last_err: Option<ClientError> = None;
    for (idx, &server_addr) in addrs.iter().enumerate() {
        let is_last = idx + 1 == addrs.len();
        let policy = match pinned_fp {
            Some(fp) => Arc::new(TofuProbePolicy::pinned(fp)),
            None => Arc::new(TofuProbePolicy::probe()),
        };
        let connect_fut = ClientSession::connect(
            identity,
            settings,
            ConnectParams {
                server_addr,
                server_name: host.to_string(),
                credential: credential.clone(),
                tofu_policy: Arc::clone(&policy) as _,
            },
        );

        // Without a limit an unreachable address waits out the full QUIC idle timeout (30 s).
        let limit = if is_last {
            LAST_ADDR_CONNECT_TIMEOUT
        } else {
            NEXT_ADDR_CONNECT_TIMEOUT
        };
        let attempt = match tokio::time::timeout(limit, connect_fut).await {
            Ok(res) => res,
            Err(_) => {
                debug!(addr = %server_addr, "connect attempt timed out");
                last_err = Some(ClientError::Io(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!(
                        "no answer from {server_addr} within {} s; check the address and port",
                        limit.as_secs()
                    ),
                )));
                continue;
            }
        };

        match attempt {
            Ok(session) => return Ok(ConnectAttemptOutcome::Connected(Arc::new(session))),
            Err(err) => {
                if let Some(observed) = policy.observed() {
                    let observed_str = format_cert_fingerprint(&observed);
                    if let Some(expected) = pinned_fp {
                        if observed != expected {
                            return Ok(ConnectAttemptOutcome::TofuMismatch {
                                expected: format_cert_fingerprint(&expected),
                                actual: observed_str,
                            });
                        }
                    } else {
                        return Ok(ConnectAttemptOutcome::TofuPrompt {
                            fingerprint: observed_str,
                        });
                    }
                }
                if matches!(
                    err,
                    ClientError::Auth { .. }
                        | ClientError::Protocol(_)
                        | ClientError::ProtocolMismatch { .. }
                ) {
                    return Err(err);
                }
                debug!(addr = %server_addr, error = %err, "connect attempt failed, trying next resolved address");
                if matches!(
                    err,
                    ClientError::Net(mumina_net::NetError::Connection(
                        mumina_net::quinn::ConnectionError::TimedOut
                    ))
                ) {
                    last_err = Some(ClientError::Io(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        format!(
                            "no answer from {server_addr} within {} s; check the address and port",
                            limit.as_secs()
                        ),
                    )));
                } else {
                    last_err = Some(err);
                }
            }
        }
    }

    Err(last_err
        .unwrap_or_else(|| ClientError::InvalidAddress("no resolved addresses".to_string())))
}

pub(super) async fn run_reconnect_loop(
    state: Arc<RwLock<ControllerState>>,
    events_tx: broadcast::Sender<ControllerEvent>,
    video_hub: Arc<VideoSinkHub>,
    target: ReconnectTarget,
) {
    let mut backoff_secs: u64 = 1;
    let addr_display = join_address(&target.host, target.port);

    loop {
        tokio::time::sleep(Duration::from_secs(backoff_secs)).await;

        let (identity, settings, active_target) = {
            let guard = state.read().await;
            if guard.session.is_some() {
                return;
            }
            let Some(cur_target) = guard.reconnect_target.clone() else {
                return;
            };
            (
                IdentityKeypair::from_secret_bytes(guard.engine.identity_secret_bytes()),
                guard.engine.settings().clone(),
                cur_target,
            )
        };

        let max_backoff = u64::from(settings.reconnect_max_backoff_secs.clamp(2, 120));
        let Ok(raw_addrs) =
            tokio::net::lookup_host((active_target.host.as_str(), active_target.port)).await
        else {
            backoff_secs = backoff_secs.saturating_mul(2).min(max_backoff);
            continue;
        };
        let addrs = interleave_addrs(raw_addrs.collect());
        if addrs.is_empty() {
            backoff_secs = backoff_secs.saturating_mul(2).min(max_backoff);
            continue;
        };

        match connect_resolved_addrs(
            &identity,
            &settings,
            &addrs,
            &active_target.host,
            &AuthCredential::EnrolledDevice,
            Some(active_target.pinned_fingerprint),
        )
        .await
        {
            Ok(ConnectAttemptOutcome::Connected(session)) => {
                let mut rejoined_channel = None;
                if let Some(cid) = active_target.last_channel_id
                    && session.channels().await.iter().any(|c| c.id == cid)
                    && session.join_channel(Some(cid)).await.is_ok()
                {
                    rejoined_channel = Some(cid);
                }

                let snap = {
                    let mut guard = state.write().await;
                    if guard.reconnect_target.is_none() || guard.session.is_some() {
                        session.close();
                        return;
                    }
                    // A fresh server session defaults to unmuted and hearing.
                    // Restore presence before starting any replacement audio.
                    if (guard.voice.self_muted || guard.voice.self_deafened)
                        && session
                            .set_voice_state(guard.voice.self_muted, guard.voice.self_deafened)
                            .await
                            .is_err()
                    {
                        session.close();
                        continue;
                    }
                    guard.clear_session_tasks();
                    guard.engine.set_connection(ConnectionState::Connected {
                        server: addr_display.clone(),
                        rtt_ms: 0,
                    });
                    guard.connected_endpoint = Some(addr_display);
                    guard.session = Some(Arc::clone(&session));
                    guard.voice.current_channel_id = rejoined_channel;
                    guard.forget_voice_requests();
                    if rejoined_channel.is_some() {
                        let now = Instant::now();
                        guard.voice.pending_joins.requested(rejoined_channel, now);
                    }
                    guard.rtt_ms = None;
                    guard.voice.audio_error = None;
                    guard.server_requires_update = false;
                    guard.social.peer_overrides.clear();
                    guard.social.peer_channels.clear();
                    guard.social.bot_sessions.clear();
                    let initial_peers = session.peers().await;
                    guard.hydrate_peer_preferences(&initial_peers);
                    guard.reconnect_task = None;
                    guard.social.chat_cues.reset();
                    guard.announce(SoundCue::Connect);
                    if rejoined_channel.is_some() {
                        ClientController::start_audio_locked(&mut guard, Arc::clone(&session));
                    }
                    guard.signals.send(&SessionSignal::Connected {
                        session: Arc::clone(&session),
                        reconnected: true,
                    });
                    guard.tasks = ClientController::spawn_session_tasks(
                        Arc::clone(&state),
                        events_tx.clone(),
                        Arc::clone(&video_hub),
                        Arc::clone(&guard.voice.rx_route),
                        Arc::clone(&session),
                    );
                    guard.build_snapshot().await
                };
                info!(server = %session.server_name(), "reconnected to Mumina server");
                let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
                return;
            }
            Ok(
                ConnectAttemptOutcome::TofuPrompt {
                    fingerprint: actual,
                }
                | ConnectAttemptOutcome::TofuMismatch { actual, .. },
            ) => {
                let mut guard = state.write().await;
                if guard.session.is_some() || guard.reconnect_target.is_none() {
                    return;
                }
                guard.give_up_reconnecting();
                guard.reconnect_task = None;
                guard.engine.set_connection(ConnectionState::Disconnected);
                let snap = guard.build_snapshot().await;
                let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
                let _ = events_tx.send(ControllerEvent::CertificateChanged {
                    address: addr_display,
                    expected: format_cert_fingerprint(&active_target.pinned_fingerprint),
                    actual,
                });
                return;
            }
            Err(err) => {
                if let ClientError::Auth {
                    code: AuthErrorCode::NotEnrolled | AuthErrorCode::AccountDisabled,
                    ..
                } = &err
                {
                    info!("this device may no longer sign in; not reconnecting");
                    let snap = {
                        let mut guard = state.write().await;
                        guard.give_up_reconnecting();
                        guard.reconnect_task = None;
                        guard.engine.set_connection(ConnectionState::Disconnected);
                        guard.build_snapshot().await
                    };
                    let message = err.to_string();
                    let _ = events_tx.send(ControllerEvent::ChatError { message });
                    let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
                    return;
                }
                debug!(error = %err, backoff_secs, "reconnect attempt failed");
                if err.server_protocol_newer().is_some() {
                    let mut guard = state.write().await;
                    if !guard.server_requires_update {
                        warn!("{err}");
                        guard.server_requires_update = true;
                        let snap = guard.build_snapshot().await;
                        let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                }
                backoff_secs = backoff_secs.saturating_mul(2).min(max_backoff);
            }
        }
    }
}
