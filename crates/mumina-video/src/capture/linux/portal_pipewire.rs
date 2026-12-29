//! Screens and windows picked in the Wayland desktop portal (D-Bus ScreenCast), received through
//! PipeWire.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dbus::arg::{OwnedFd, PropMap, Variant};
use dbus::blocking::Connection as DbusConnection;
use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;
use dbus::message::MatchRule;
use tracing::{debug, info};

use super::pipewire::Stream;
use super::portal_request::{PortalStream, next_token, portal_call_and_wait};
use super::x11::monitor_refresh;
use crate::capture::ScreenCapturer;
use crate::{CaptureConfig, CapturedFrame, ScreenSource, ScreenSourceKind, VideoError};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const SCREEN_CAST: &str = "org.freedesktop.portal.ScreenCast";
const SESSION: &str = "org.freedesktop.portal.Session";
/// How long the first picture may take once the user picked something.
const START_TIMEOUT: Duration = Duration::from_secs(5);

/// Ways the portal can deliver the pointer (`AvailableCursorModes`).
const CURSOR_EMBEDDED: u32 = 2;
const CURSOR_METADATA: u32 = 4;

/// What the user allowed, until this is dropped.
struct Session {
    conn: DbusConnection,
    path: dbus::Path<'static>,
    closed: Arc<AtomicBool>,
}

impl Session {
    /// The desktop or the user ended it.
    fn is_closed(&self) -> bool {
        while matches!(self.conn.process(Duration::ZERO), Ok(true)) {}
        self.closed.load(Ordering::Relaxed)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let proxy = self
            .conn
            .with_proxy(PORTAL, self.path.clone(), Duration::from_secs(2));
        let _: Result<(), _> = proxy.method_call(SESSION, "Close", ());
    }
}

pub(super) struct WaylandPortalCapturer {
    // Dropped first: the stream before the permission for it.
    stream: Stream,
    session: Session,
    refresh_hz: Option<u16>,
}

fn options<const N: usize>(entries: [(&str, Box<dyn dbus::arg::RefArg>); N]) -> PropMap {
    entries
        .into_iter()
        .map(|(key, value)| (key.to_string(), Variant(value)))
        .collect()
}

/// The pointer drawn in by the desktop is always right. The next best is its image and position.
fn cursor_mode(available: u32) -> Option<u32> {
    [CURSOR_EMBEDDED, CURSOR_METADATA]
        .into_iter()
        .find(|mode| available & mode != 0)
}

/// Ask the user for a screen or window. The dialog may stay open for two minutes.
fn pick() -> Result<(Session, PortalStream), VideoError> {
    let failed = |what: &str, err: &dyn std::fmt::Display| {
        VideoError::CaptureFailed(format!("{what} failed: {err}"))
    };
    let conn = DbusConnection::new_session().map_err(|e| failed("D-Bus connection", &e))?;
    let sender = conn.unique_name().trim_start_matches(':').replace('.', "_");
    let request = |method: &str, token: &str, args, timeout| {
        portal_call_and_wait(&conn, &sender, token, method, args, timeout)
    };

    let token = next_token("sc_create");
    let created = portal_call_and_wait(
        &conn,
        &sender,
        &token,
        "CreateSession",
        (options([
            ("handle_token", Box::new(token.clone())),
            ("session_handle_token", Box::new(next_token("sc_sess"))),
        ]),),
        Duration::from_secs(15),
    )?;
    let handle = created.session_handle.ok_or_else(|| {
        VideoError::CaptureFailed("the desktop portal returned no session".into())
    })?;
    let path = dbus::Path::new(handle).map_err(|e| failed("reading the session", &e))?;
    let closed = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&closed);
    conn.add_match(
        MatchRule::new_signal(SESSION, "Closed").with_path(path.clone()),
        move |(): (), _, _| {
            flag.store(true, Ordering::Relaxed);
            true
        },
    )
    .map_err(|e| failed("watching the session", &e))?;

    let modes: Result<u32, _> = conn
        .with_proxy(PORTAL, PORTAL_PATH, Duration::from_secs(5))
        .get(SCREEN_CAST, "AvailableCursorModes");
    let token = next_token("sc_select");
    let mut select = options([
        ("handle_token", Box::new(token.clone())),
        ("types", Box::new(3u32)), // Monitors and windows.
        ("multiple", Box::new(false)),
    ]);
    // Version 1 of the portal has neither the property nor the option.
    let mode = modes.ok().and_then(cursor_mode);
    if let Some(mode) = mode {
        select.insert("cursor_mode".into(), Variant(Box::new(mode)));
    }
    debug!(?mode, "pointer in the shared picture");
    request(
        "SelectSources",
        &token,
        (path.clone(), select),
        Duration::from_secs(15),
    )?;

    let token = next_token("sc_start");
    let started = portal_call_and_wait(
        &conn,
        &sender,
        &token,
        "Start",
        (
            path.clone(),
            "",
            options([("handle_token", Box::new(token.clone()))]),
        ),
        Duration::from_secs(120),
    )?;
    let stream = started.stream.unwrap_or_else(|| {
        Err(VideoError::CaptureFailed(
            "the desktop portal started no stream".into(),
        ))
    })?;
    Ok((Session { conn, path, closed }, stream))
}

impl WaylandPortalCapturer {
    pub(super) fn open(config: &CaptureConfig) -> Result<Self, VideoError> {
        let (session, picked) = pick()?;
        let (fd,): (OwnedFd,) = session
            .conn
            .with_proxy(PORTAL, PORTAL_PATH, Duration::from_secs(10))
            .method_call(
                SCREEN_CAST,
                "OpenPipeWireRemote",
                (session.path.clone(), PropMap::new()),
            )
            .map_err(|e| VideoError::CaptureFailed(format!("OpenPipeWireRemote failed: {e}")))?;
        let stream = Stream::open(fd, picked.node, config.fps, config.allow_gpu, START_TIMEOUT)?;
        let refresh_hz = monitor_refresh(picked.position, picked.size);
        info!(size = ?stream.size(), ?refresh_hz, "sharing through the desktop portal");
        Ok(Self {
            stream,
            session,
            refresh_hz,
        })
    }
}

impl ScreenCapturer for WaylandPortalCapturer {
    fn source_info(&self) -> ScreenSource {
        let (width, height) = self.stream.size();
        ScreenSource {
            id: "wayland:portal".to_string(),
            name: format!("Wayland Screen ({width}x{height})"),
            width,
            height,
            is_primary: true,
            kind: ScreenSourceKind::Portal,
            refresh_hz: self.refresh_hz,
        }
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame_reusing(timeout, &mut Vec::new())
    }

    fn next_frame_reusing(
        &mut self,
        timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        if self.session.is_closed() {
            return Err(VideoError::CaptureFailed(
                "the desktop ended the screen sharing".into(),
            ));
        }
        self.stream.next(timeout, storage)
    }

    fn set_gpu_frames(&mut self, allow: bool) {
        self.stream.set_gpu_frames(allow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_is_part_of_the_picture_where_the_desktop_can_do_that() {
        assert_eq!(cursor_mode(1 | 2 | 4), Some(CURSOR_EMBEDDED));
        assert_eq!(cursor_mode(1 | 4), Some(CURSOR_METADATA));
        assert_eq!(cursor_mode(1), None);
    }
}
