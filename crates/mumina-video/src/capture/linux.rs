//! Linux screen capture supporting:
//! 1. Wayland via `xdg-desktop-portal` ScreenCast (D-Bus) + GStreamer `pipewiresrc`
//! 2. X11 via dynamically loaded `libX11.so.6` (`x11-dl`) + XRandR monitor enumeration
//! 3. wlroots Wayland fallback via `grim` when PipeWire/GStreamer is unavailable.

use std::collections::{HashMap, VecDeque};
use std::env;
use std::ffi::CStr;
use std::io::{BufRead, BufReader, Read};
use std::os::fd::AsRawFd;
use std::os::raw::c_int;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::ptr;
use std::sync::atomic::{AtomicPtr, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use dbus::arg::{OwnedFd, PropMap, RefArg, Variant};
use dbus::blocking::Connection as DbusConnection;
use dbus::message::MatchRule;
use tracing::{debug, warn};

use crate::capture::ScreenCapturer;
use crate::encoder::compute_scaled_dimensions;
use crate::{
    CaptureConfig, CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError,
};

static PORTAL_TOKEN_SEQ: AtomicU64 = AtomicU64::new(1);

fn has_command(name: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return true;
        }
    }
    false
}

fn is_wayland_session() -> bool {
    env::var_os("WAYLAND_DISPLAY").is_some()
        || env::var("XDG_SESSION_TYPE")
            .map(|v| v.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
}

fn has_x11_display() -> bool {
    env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
}

pub fn list_linux_sources() -> Vec<ScreenSource> {
    let mut sources = Vec::new();

    if is_wayland_session() {
        sources.push(ScreenSource {
            id: "wayland:portal".to_string(),
            name: "Wayland Screen / Window Picker (Desktop Portal)".to_string(),
            width: 0,
            height: 0,
            is_primary: true,
            kind: ScreenSourceKind::Portal,
        });
        if has_command("grim") {
            sources.push(ScreenSource {
                id: "wayland:grim".to_string(),
                name: "Wayland Compositor (grim fallback)".to_string(),
                width: 0,
                height: 0,
                is_primary: false,
                kind: ScreenSourceKind::Monitor,
            });
        }
    }

    // Under a Wayland session `DISPLAY` points at rootless XWayland, whose root window cannot
    // be read back (`XGetImage` fails with BadMatch) and which only ever contains X11 clients.
    // The desktop portal is the only correct capture path there.
    if has_x11_display() && !is_wayland_session() {
        sources.extend(list_x11_monitors());
    }

    sources
}

/// Strip environment variables that an AppImage runtime pointed into its own mount (`$APPDIR`)
/// so system helpers such as `gst-launch-1.0` load the system's libraries and plugins.
pub(super) fn scrub_appimage_env(cmd: &mut Command) {
    let Some(appdir) = env::var_os("APPDIR") else {
        return;
    };
    let appdir = appdir.to_string_lossy().into_owned();
    if appdir.is_empty() {
        return;
    }
    for (key, value) in env::vars_os() {
        if key == "PATH" {
            continue;
        }
        if value.to_string_lossy().contains(appdir.as_str()) {
            cmd.env_remove(&key);
        }
    }
}

pub fn open_linux_capturer(
    source_id: Option<&str>,
    config: &CaptureConfig,
) -> Result<Box<dyn ScreenCapturer>, VideoError> {
    let requested = source_id.unwrap_or_default();

    if requested == "wayland:portal" || (requested.is_empty() && is_wayland_session()) {
        match WaylandPortalCapturer::open(config) {
            Ok(cap) => return Ok(Box::new(cap)),
            Err(err) => {
                if requested == "wayland:portal" {
                    return Err(err);
                }
                warn!(error = %err, "Wayland portal screen capture failed; trying fallbacks");
            }
        }
    }

    if requested == "wayland:grim"
        || (requested.is_empty() && is_wayland_session() && has_command("grim"))
    {
        return Ok(Box::new(GrimCapturer::new(config.fps)?));
    }

    if requested.starts_with("x11:") || (requested.is_empty() && has_x11_display()) {
        let target = if requested.is_empty() {
            None
        } else {
            Some(requested)
        };
        return Ok(Box::new(X11ScreenCapturer::open(target, config.fps)?));
    }

    Err(VideoError::CaptureUnavailable(
        "No Linux screen capture backend available (expected Wayland portal + gst-launch-1.0 pipewiresrc, grim, or X11 DISPLAY)."
            .to_string(),
    ))
}

// ---------------------------------------------------------------------------
// 1. Wayland Desktop Portal (D-Bus ScreenCast) + GStreamer pipewiresrc
// ---------------------------------------------------------------------------

/// Most recent stderr lines from a helper process, kept for error reports.
type StderrTail = Arc<Mutex<VecDeque<String>>>;

const STDERR_TAIL_LINES: usize = 12;

fn spawn_stderr_collector(stderr: std::process::ChildStderr) -> StderrTail {
    let tail: StderrTail = Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_TAIL_LINES)));
    let sink = Arc::clone(&tail);
    let spawned = std::thread::Builder::new()
        .name("mumina-gst-stderr".into())
        .spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                let line = line.trim().to_string();
                if line.is_empty() {
                    continue;
                }
                debug!(target: "mumina_video::gst", "{line}");
                let mut guard = sink.lock().unwrap_or_else(PoisonError::into_inner);
                if guard.len() == STDERR_TAIL_LINES {
                    guard.pop_front();
                }
                guard.push_back(line);
            }
        });
    if let Err(err) = spawned {
        warn!(error = %err, "could not spawn gst-launch stderr reader");
    }
    tail
}

struct WaylandPortalCapturer {
    conn: DbusConnection,
    session_handle: String,
    child: Child,
    stdout: ChildStdout,
    stderr_tail: StderrTail,
    width: u32,
    height: u32,
    source_label: String,
}

pub(super) fn configure_portal_output(cmd: &mut Command, out_w: u16, out_h: u16, fps: u8) {
    // A fixed framerate would duplicate sparse compositor updates. Keep the
    // one-second PipeWire keepalive and only limit the maximum delivery rate.
    let caps = format!("video/x-raw,format=RGB,width={out_w},height={out_h}");
    cmd.args([
        "!",
        "videoconvert",
        "!",
        "videoscale",
        "add-borders=true",
        "!",
        "videorate",
        "drop-only=true",
        &format!("max-rate={fps}"),
        "!",
        &caps,
        "!",
        "fdsink",
        "fd=1",
    ]);
}

impl WaylandPortalCapturer {
    fn open(config: &CaptureConfig) -> Result<Self, VideoError> {
        if !has_command("gst-launch-1.0") {
            return Err(VideoError::CaptureUnavailable(
                "gst-launch-1.0 (GStreamer + pipewiresrc) is required for Wayland portal screen sharing"
                    .to_string(),
            ));
        }

        let conn = DbusConnection::new_session()
            .map_err(|e| VideoError::CaptureFailed(format!("D-Bus session connect failed: {e}")))?;
        let sender_name = conn.unique_name().trim_start_matches(':').replace('.', "_");

        // Step 1: CreateSession
        let req_tok = next_token("sc_create");
        let sess_tok = next_token("sc_sess");
        let mut opts: PropMap = HashMap::new();
        opts.insert(
            "handle_token".to_string(),
            Variant(Box::new(req_tok.clone())),
        );
        opts.insert(
            "session_handle_token".to_string(),
            Variant(Box::new(sess_tok)),
        );
        let create_resp = portal_call_and_wait(
            &conn,
            &sender_name,
            &req_tok,
            "CreateSession",
            (opts,),
            Duration::from_secs(15),
        )?;
        let session_handle = create_resp.session_handle.ok_or_else(|| {
            VideoError::CaptureFailed(
                "ScreenCast CreateSession did not return session_handle".into(),
            )
        })?;

        // Step 2: SelectSources (Monitor | Window, embedded cursor)
        let req_tok = next_token("sc_select");
        let mut opts: PropMap = HashMap::new();
        opts.insert(
            "handle_token".to_string(),
            Variant(Box::new(req_tok.clone())),
        );
        opts.insert("types".to_string(), Variant(Box::new(3u32))); // 1=Monitor | 2=Window
        opts.insert("multiple".to_string(), Variant(Box::new(false)));
        opts.insert("cursor_mode".to_string(), Variant(Box::new(2u32))); // Embedded cursor
        let sess_path = dbus::Path::new(session_handle.clone())
            .map_err(|e| VideoError::CaptureFailed(format!("invalid session path: {e}")))?;
        portal_call_and_wait(
            &conn,
            &sender_name,
            &req_tok,
            "SelectSources",
            (sess_path.clone(), opts),
            Duration::from_secs(15),
        )?;

        // Step 3: Start (interactive desktop picker dialog — give user up to 120 seconds)
        let req_tok = next_token("sc_start");
        let mut opts: PropMap = HashMap::new();
        opts.insert(
            "handle_token".to_string(),
            Variant(Box::new(req_tok.clone())),
        );
        let start_resp = portal_call_and_wait(
            &conn,
            &sender_name,
            &req_tok,
            "Start",
            (sess_path.clone(), "", opts),
            Duration::from_secs(120),
        )?;

        let (node_id, reported_size) = start_resp.stream.unwrap_or(Err(
            VideoError::CaptureFailed("desktop portal Start response contained no streams".into()),
        ))?;

        // Step 4: OpenPipeWireRemote -> OwnedFd
        let empty_opts: PropMap = HashMap::new();
        let proxy = conn.with_proxy(
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            Duration::from_secs(10),
        );
        let (pw_fd,): (OwnedFd,) = proxy
            .method_call(
                "org.freedesktop.portal.ScreenCast",
                "OpenPipeWireRemote",
                (sess_path, empty_opts),
            )
            .map_err(|e| VideoError::CaptureFailed(format!("OpenPipeWireRemote failed: {e}")))?;

        let (src_w, src_h) = reported_size.unwrap_or((
            u32::from(config.max_width.clamp(320, 1920)),
            u32::from(config.max_height.clamp(240, 1080)),
        ));
        let (out_w, out_h) =
            compute_scaled_dimensions(src_w, src_h, config.max_width, config.max_height);
        let fps = config.fps.clamp(1, 60);

        // Duplicate PipeWire FD without FD_CLOEXEC so gst-launch-1.0 inherits it.
        #[allow(unsafe_code)]
        let dup_fd = unsafe {
            let fd = libc::dup(pw_fd.as_raw_fd());
            if fd < 0 {
                return Err(VideoError::CaptureFailed(
                    "dup() on PipeWire remote fd failed".into(),
                ));
            }
            if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                libc::close(fd);
                return Err(VideoError::CaptureFailed(
                    "fcntl(F_SETFD, 0) on PipeWire fd failed".into(),
                ));
            }
            fd
        };

        let mut cmd = Command::new("gst-launch-1.0");
        cmd.args([
            "-q",
            "pipewiresrc",
            &format!("fd={dup_fd}"),
            &format!("path={node_id}"),
            "do-timestamp=true",
            // Compositors only emit frames on damage; resend the last one every second so a
            // static screen still reaches viewers who start watching later.
            "keepalive-time=1000",
        ]);
        configure_portal_output(&mut cmd, out_w, out_h, fps);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        scrub_appimage_env(&mut cmd);

        let spawn_res = cmd.spawn();
        // Close parent's inherited duplicate immediately after spawn.
        #[allow(unsafe_code)]
        unsafe {
            libc::close(dup_fd);
        }
        drop(pw_fd);

        let mut child = spawn_res.map_err(|e| {
            VideoError::CaptureFailed(format!("failed to spawn gst-launch-1.0 pipewiresrc: {e}"))
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            VideoError::CaptureFailed("gst-launch-1.0 stdout pipe unavailable".into())
        })?;
        let stderr_tail = match child.stderr.take() {
            Some(stderr) => spawn_stderr_collector(stderr),
            None => Arc::default(),
        };

        debug!(
            node_id,
            out_w, out_h, fps, "started Wayland portal PipeWire capture"
        );

        Ok(Self {
            conn,
            session_handle,
            child,
            stdout,
            stderr_tail,
            width: u32::from(out_w),
            height: u32::from(out_h),
            source_label: format!("Wayland Screen ({out_w}x{out_h})"),
        })
    }
}

impl ScreenCapturer for WaylandPortalCapturer {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            id: "wayland:portal".to_string(),
            name: self.source_label.clone(),
            width: self.width,
            height: self.height,
            is_primary: true,
            kind: ScreenSourceKind::Portal,
        }
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame_reusing(timeout, &mut Vec::new())
    }

    fn next_frame_reusing(
        &mut self,
        _timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        // GStreamer pads packed RGB rows to four bytes.
        let stride = (self.width as usize * 3).next_multiple_of(4);
        storage.resize(stride * self.height as usize, 0);
        if let Err(err) = self.stdout.read_exact(storage) {
            // Give gst-launch a moment to exit and flush its diagnostics.
            std::thread::sleep(Duration::from_millis(100));
            let status = self
                .child
                .try_wait()
                .ok()
                .flatten()
                .map_or_else(|| "still running".to_string(), |s| s.to_string());
            let tail = self
                .stderr_tail
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(" | ");
            let detail = if tail.is_empty() {
                String::new()
            } else {
                format!("; gst-launch-1.0: {tail}")
            };
            return Err(VideoError::CaptureFailed(format!(
                "PipeWire video stream ended ({err}; gst-launch-1.0 {status}){detail}"
            )));
        }
        Ok(Some(CapturedFrame {
            width: self.width,
            height: self.height,
            stride,
            format: PixelFormat::Rgb24,
            data: std::mem::take(storage),
        }))
    }
}

impl Drop for WaylandPortalCapturer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Ok(path) = dbus::Path::new(self.session_handle.clone()) {
            let proxy = self.conn.with_proxy(
                "org.freedesktop.portal.Desktop",
                path,
                Duration::from_secs(2),
            );
            let _: Result<(), _> = proxy.method_call("org.freedesktop.portal.Session", "Close", ());
        }
    }
}

fn next_token(prefix: &str) -> String {
    let n = PORTAL_TOKEN_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("mumina_{prefix}_{}_{}", std::process::id(), n)
}

struct PortalResponseData {
    session_handle: Option<String>,
    /// Parsed `streams` entry (`None` when the response carries no `streams` key).
    stream: Option<Result<PortalStream, VideoError>>,
}

/// PipeWire node id plus the stream's reported size, if any.
type PortalStream = (u32, Option<(u32, u32)>);

fn portal_call_and_wait<A: dbus::arg::AppendAll>(
    conn: &DbusConnection,
    sender_clean: &str,
    token: &str,
    method: &str,
    args: A,
    timeout: Duration,
) -> Result<PortalResponseData, VideoError> {
    let expected_path = format!("/org/freedesktop/portal/desktop/request/{sender_clean}/{token}");
    let rule = MatchRule::new_signal("org.freedesktop.portal.Request", "Response")
        .with_path(expected_path);

    let response_slot: Arc<Mutex<Option<(u32, PortalResponseData)>>> = Arc::new(Mutex::new(None));
    let slot_cb = Arc::clone(&response_slot);
    let match_token = conn
        .add_match(rule, move |(code, results): (u32, PropMap), _, _| {
            let parsed = PortalResponseData {
                session_handle: results
                    .get("session_handle")
                    .and_then(|v| v.as_str().map(ToString::to_string)),
                stream: results
                    .contains_key("streams")
                    .then(|| extract_portal_stream(&results)),
            };
            if let Ok(mut guard) = slot_cb.lock() {
                *guard = Some((code, parsed));
            }
            true
        })
        .map_err(|e| VideoError::CaptureFailed(format!("D-Bus add_match failed: {e}")))?;

    let proxy = conn.with_proxy(
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        Duration::from_secs(10),
    );
    let call_res: Result<(dbus::Path<'static>,), dbus::Error> =
        proxy.method_call("org.freedesktop.portal.ScreenCast", method, args);

    if let Err(err) = call_res {
        let _ = conn.remove_match(match_token);
        return Err(VideoError::CaptureFailed(format!(
            "portal ScreenCast.{method} failed: {err}"
        )));
    }

    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(mut guard) = response_slot.lock()
            && let Some((code, data)) = guard.take()
        {
            let _ = conn.remove_match(match_token);
            return match code {
                0 => Ok(data),
                1 => Err(VideoError::Cancelled),
                other => Err(VideoError::CaptureFailed(format!(
                    "desktop portal {method} failed with response code {other}"
                ))),
            };
        }
        if Instant::now() >= deadline {
            let _ = conn.remove_match(match_token);
            return Err(VideoError::CaptureFailed(format!(
                "timed out waiting for desktop portal response to {method}"
            )));
        }
        let _ = conn.process(Duration::from_millis(50));
    }
}

/// Parse the `streams` (`a(ua{sv})`) entry of a ScreenCast `Start` response.
fn extract_portal_stream(results: &PropMap) -> Result<PortalStream, VideoError> {
    let streams_var = results.get("streams").ok_or_else(|| {
        VideoError::CaptureFailed("desktop portal Start response contained no streams".into())
    })?;
    // `PropMap` values are `Variant`s, and `Variant::as_iter` yields the wrapped value itself, so
    // iterate the inner array (`.0`) to reach the stream structs. Iterating the variant directly
    // made the code read the first *struct* as the node id, and that parse failure was reported
    // as "cancelled by user".
    let mut outer = streams_var.0.as_iter().ok_or_else(|| {
        VideoError::CaptureFailed("desktop portal streams value is not an array".into())
    })?;
    let first_stream = outer.next().ok_or_else(|| {
        VideoError::CaptureFailed("desktop portal returned an empty stream list".into())
    })?;
    let mut fields = first_stream.as_iter().ok_or_else(|| {
        VideoError::CaptureFailed("desktop portal stream entry is not a struct".into())
    })?;
    let node_id = fields
        .next()
        .and_then(|v| v.as_u64())
        .map(|n| n as u32)
        .ok_or_else(|| {
            VideoError::CaptureFailed("missing PipeWire node_id in portal stream".into())
        })?;

    let mut size: Option<(u32, u32)> = None;
    if let Some(props) = fields.next()
        && let Some(mut prop_iter) = props.as_iter()
    {
        while let (Some(k), Some(v)) = (prop_iter.next(), prop_iter.next()) {
            if k.as_str() == Some("size")
                && let Some(mut dims) = v.as_iter()
            {
                let inner = dims.next().and_then(|d| d.as_iter());
                if let Some(mut pair) = inner {
                    let w = pair.next().and_then(|x| x.as_i64()).unwrap_or(0);
                    let h = pair.next().and_then(|x| x.as_i64()).unwrap_or(0);
                    if w > 0 && h > 0 {
                        size = Some((w as u32, h as u32));
                    }
                }
            }
        }
    }

    Ok((node_id, size))
}

// ---------------------------------------------------------------------------
// 2. X11 Screen Capture via dynamic x11-dl (zero link-time X11 dev deps)
// ---------------------------------------------------------------------------

type XErrorHandlerFn =
    unsafe extern "C" fn(*mut x11_dl::xlib::Display, *mut x11_dl::xlib::XErrorEvent) -> c_int;

/// Display whose protocol errors are currently being trapped by an [`XErrorTrap`].
static X_TRAP_DISPLAY: AtomicPtr<x11_dl::xlib::Display> = AtomicPtr::new(ptr::null_mut());
/// First X error code seen on [`X_TRAP_DISPLAY`] while trapped (0 = none).
static X_TRAP_ERROR: AtomicU8 = AtomicU8::new(0);
/// Handler that was installed before the trap; errors on other displays are forwarded to it.
static X_TRAP_PREV: Mutex<Option<XErrorHandlerFn>> = Mutex::new(None);
/// Serialises traps: the Xlib error handler is process-global.
static X_TRAP_LOCK: Mutex<()> = Mutex::new(());

#[allow(unsafe_code)] // Justification: Xlib error callback; only reads the event it is given.
unsafe extern "C" fn x_trap_handler(
    display: *mut x11_dl::xlib::Display,
    event: *mut x11_dl::xlib::XErrorEvent,
) -> c_int {
    if !display.is_null() && display == X_TRAP_DISPLAY.load(Ordering::Acquire) {
        // SAFETY: Xlib passes a valid event pointer for the duration of the callback.
        let code = if event.is_null() {
            u8::MAX
        } else {
            unsafe { (*event).error_code }
        };
        let _ = X_TRAP_ERROR.compare_exchange(0, code.max(1), Ordering::AcqRel, Ordering::Acquire);
        return 0;
    }
    let prev = *X_TRAP_PREV.lock().unwrap_or_else(PoisonError::into_inner);
    match prev {
        // SAFETY: forwarding to the handler Xlib had installed before the trap.
        Some(handler) => unsafe { handler(display, event) },
        None => 0,
    }
}

/// Scoped guard that keeps X protocol errors on one display from reaching Xlib's default
/// handler, which prints the error and calls `exit()`, killing the whole app.
struct XErrorTrap<'a> {
    xlib: &'a x11_dl::xlib::Xlib,
    display: *mut x11_dl::xlib::Display,
    prev: Option<XErrorHandlerFn>,
    _lock: MutexGuard<'static, ()>,
}

impl<'a> XErrorTrap<'a> {
    fn new(xlib: &'a x11_dl::xlib::Xlib, display: *mut x11_dl::xlib::Display) -> Self {
        let lock = X_TRAP_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        X_TRAP_ERROR.store(0, Ordering::Release);
        X_TRAP_DISPLAY.store(display, Ordering::Release);
        #[allow(unsafe_code)]
        // SAFETY: installs a valid `extern "C"` handler; restored in `Drop`.
        let prev = unsafe { (xlib.XSetErrorHandler)(Some(x_trap_handler)) };
        *X_TRAP_PREV.lock().unwrap_or_else(PoisonError::into_inner) = prev;
        Self {
            xlib,
            display,
            prev,
            _lock: lock,
        }
    }

    /// Flush outstanding requests and return the first trapped X error code, if any.
    fn check(&self) -> Option<u8> {
        #[allow(unsafe_code)]
        // SAFETY: `display` is the live connection this trap was created for.
        unsafe {
            (self.xlib.XSync)(self.display, 0);
        }
        match X_TRAP_ERROR.load(Ordering::Acquire) {
            0 => None,
            code => Some(code),
        }
    }
}

impl Drop for XErrorTrap<'_> {
    fn drop(&mut self) {
        #[allow(unsafe_code)]
        // SAFETY: restores the handler that was installed before this trap.
        unsafe {
            (self.xlib.XSetErrorHandler)(self.prev);
        }
        *X_TRAP_PREV.lock().unwrap_or_else(PoisonError::into_inner) = None;
        X_TRAP_DISPLAY.store(ptr::null_mut(), Ordering::Release);
    }
}

fn x_error_name(code: u8) -> &'static str {
    match code {
        2 => "BadValue",
        3 => "BadWindow",
        8 => "BadMatch",
        11 => "BadAlloc",
        _ => "X protocol error",
    }
}

#[derive(Clone)]
struct X11Region {
    id: String,
    name: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    is_primary: bool,
}

fn list_x11_regions() -> Vec<X11Region> {
    let Ok(xlib) = x11_dl::xlib::Xlib::open() else {
        return Vec::new();
    };
    #[allow(unsafe_code)]
    unsafe {
        let display = (xlib.XOpenDisplay)(ptr::null());
        if display.is_null() {
            return Vec::new();
        }
        let trap = XErrorTrap::new(&xlib, display);
        let screen = (xlib.XDefaultScreen)(display);
        let root = (xlib.XRootWindow)(display, screen);
        let mut attrs = std::mem::MaybeUninit::<x11_dl::xlib::XWindowAttributes>::zeroed();
        let root_ok = (xlib.XGetWindowAttributes)(display, root, attrs.as_mut_ptr()) != 0;
        let (root_w, root_h) = if root_ok {
            let a = attrs.assume_init();
            (a.width.max(0) as u32, a.height.max(0) as u32)
        } else {
            (0, 0)
        };

        let mut regions = Vec::new();
        if let Ok(xrandr) = x11_dl::xrandr::Xrandr::open() {
            let mut count = 0i32;
            let monitors = (xrandr.XRRGetMonitors)(display, root, 1, &mut count);
            if !monitors.is_null() && count > 0 {
                let slice = std::slice::from_raw_parts(monitors, count as usize);
                for (idx, mon) in slice.iter().enumerate() {
                    if mon.width <= 0 || mon.height <= 0 {
                        continue;
                    }
                    let atom_ptr = (xlib.XGetAtomName)(display, mon.name);
                    let mon_name = if !atom_ptr.is_null() {
                        let s = CStr::from_ptr(atom_ptr).to_string_lossy().into_owned();
                        (xlib.XFree)(atom_ptr.cast());
                        s
                    } else {
                        format!("Display {}", idx + 1)
                    };
                    let is_primary = mon.primary != 0;
                    let primary_tag = if is_primary { " (Primary)" } else { "" };
                    regions.push(X11Region {
                        id: format!("x11:monitor:{idx}"),
                        name: format!("X11 {mon_name}{primary_tag} ({}x{})", mon.width, mon.height),
                        x: mon.x,
                        y: mon.y,
                        width: mon.width as u32,
                        height: mon.height as u32,
                        is_primary,
                    });
                }
                (xrandr.XRRFreeMonitors)(monitors);
            }
        }

        if root_w > 0 && root_h > 0 {
            let is_primary = regions.is_empty();
            regions.push(X11Region {
                id: "x11:root".to_string(),
                name: if regions.is_empty() {
                    format!("X11 Screen ({root_w}x{root_h})")
                } else {
                    format!("X11 All Monitors ({root_w}x{root_h})")
                },
                x: 0,
                y: 0,
                width: root_w,
                height: root_h,
                is_primary,
            });
        }

        let failed = trap.check();
        drop(trap);
        (xlib.XCloseDisplay)(display);
        if let Some(code) = failed {
            warn!(
                error = x_error_name(code),
                "X11 monitor enumeration failed; no X11 capture sources"
            );
            return Vec::new();
        }
        regions
    }
}

fn list_x11_monitors() -> Vec<ScreenSource> {
    list_x11_regions()
        .into_iter()
        .map(|r| ScreenSource {
            id: r.id,
            name: r.name,
            width: r.width,
            height: r.height,
            is_primary: r.is_primary,
            kind: ScreenSourceKind::Monitor,
        })
        .collect()
}

struct X11ScreenCapturer {
    xlib: x11_dl::xlib::Xlib,
    display: *mut x11_dl::xlib::Display,
    root: x11_dl::xlib::Window,
    region: X11Region,
    frame_interval: Duration,
    last_capture: Option<Instant>,
}

// Justification: X11ScreenCapturer owns its private X11 Display connection exclusively and is
// driven from the single dedicated capture OS thread.
#[allow(unsafe_code)]
unsafe impl Send for X11ScreenCapturer {}

impl X11ScreenCapturer {
    fn open(source_id: Option<&str>, fps: u8) -> Result<Self, VideoError> {
        let regions = list_x11_regions();
        if regions.is_empty() {
            return Err(VideoError::CaptureUnavailable(
                "no X11 display available".to_string(),
            ));
        }
        let region = match source_id {
            Some(id) => regions
                .iter()
                .find(|r| r.id == id)
                .cloned()
                .ok_or_else(|| VideoError::SourceNotFound(id.to_string()))?,
            None => regions
                .iter()
                .find(|r| r.is_primary)
                .cloned()
                .unwrap_or_else(|| regions[0].clone()),
        };

        let xlib = x11_dl::xlib::Xlib::open()
            .map_err(|e| VideoError::CaptureUnavailable(format!("libX11 unavailable: {e}")))?;
        #[allow(unsafe_code)]
        let (display, root) = unsafe {
            let d = (xlib.XOpenDisplay)(ptr::null());
            if d.is_null() {
                return Err(VideoError::CaptureFailed(
                    "XOpenDisplay returned null".into(),
                ));
            }
            let screen = (xlib.XDefaultScreen)(d);
            let r = (xlib.XRootWindow)(d, screen);
            (d, r)
        };

        let fps = u64::from(fps.clamp(1, 60));
        Ok(Self {
            xlib,
            display,
            root,
            region,
            frame_interval: Duration::from_millis((1000 / fps).max(1)),
            last_capture: None,
        })
    }
}

impl ScreenCapturer for X11ScreenCapturer {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            id: self.region.id.clone(),
            name: self.region.name.clone(),
            width: self.region.width,
            height: self.region.height,
            is_primary: self.region.is_primary,
            kind: ScreenSourceKind::Monitor,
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
        if let Some(last) = self.last_capture {
            let elapsed = last.elapsed();
            if elapsed < self.frame_interval {
                let rem = self.frame_interval - elapsed;
                if rem > timeout {
                    std::thread::sleep(timeout);
                    return Ok(None);
                }
                std::thread::sleep(rem);
            }
        }

        let w = self.region.width as usize;
        let h = self.region.height as usize;
        storage.resize(w * h * 3, 0);

        #[allow(unsafe_code)]
        unsafe {
            let trap = XErrorTrap::new(&self.xlib, self.display);
            let img = (self.xlib.XGetImage)(
                self.display,
                self.root,
                self.region.x,
                self.region.y,
                self.region.width,
                self.region.height,
                (self.xlib.XAllPlanes)(),
                x11_dl::xlib::ZPixmap,
            );
            let failed = trap.check();
            drop(trap);
            if let Some(code) = failed {
                if !img.is_null() {
                    (self.xlib.XDestroyImage)(img);
                }
                return Err(VideoError::CaptureFailed(format!(
                    "X11 XGetImage failed ({}); the screen region may have changed or is not readable",
                    x_error_name(code)
                )));
            }
            if img.is_null() {
                return Err(VideoError::CaptureFailed("XGetImage returned null".into()));
            }
            let r_mask = (*img).red_mask;
            let g_mask = (*img).green_mask;
            let b_mask = (*img).blue_mask;
            let r_shift = r_mask.trailing_zeros();
            let g_shift = g_mask.trailing_zeros();
            let b_shift = b_mask.trailing_zeros();
            let bpp = ((*img).bits_per_pixel / 8).max(1) as usize;
            let bytes_per_line = (*img).bytes_per_line.max(0) as usize;
            let data_ptr = (*img).data as *const u8;

            if bpp == 4 && r_mask == 0x00FF_0000 && g_mask == 0x0000_FF00 && b_mask == 0x0000_00FF {
                // Fast BGRX/BGRA little-endian path.
                for y in 0..h {
                    let row = std::slice::from_raw_parts(data_ptr.add(y * bytes_per_line), w * 4);
                    let dst = &mut storage[y * w * 3..(y + 1) * w * 3];
                    for (px, out) in row
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(dst.as_chunks_mut::<3>().0.iter_mut())
                    {
                        out[0] = px[2];
                        out[1] = px[1];
                        out[2] = px[0];
                    }
                }
            } else {
                for y in 0..h {
                    for x in 0..w {
                        let px = (self.xlib.XGetPixel)(img, x as i32, y as i32);
                        let d = (y * w + x) * 3;
                        storage[d] = ((px & r_mask) >> r_shift) as u8;
                        storage[d + 1] = ((px & g_mask) >> g_shift) as u8;
                        storage[d + 2] = ((px & b_mask) >> b_shift) as u8;
                    }
                }
            }

            (self.xlib.XDestroyImage)(img);
        }

        self.last_capture = Some(Instant::now());
        Ok(Some(CapturedFrame {
            width: self.region.width,
            height: self.region.height,
            stride: w * 3,
            format: PixelFormat::Rgb24,
            data: std::mem::take(storage),
        }))
    }
}

impl Drop for X11ScreenCapturer {
    fn drop(&mut self) {
        #[allow(unsafe_code)]
        unsafe {
            if !self.display.is_null() {
                (self.xlib.XCloseDisplay)(self.display);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 3. wlroots Wayland fallback via `grim -t ppm -`
// ---------------------------------------------------------------------------

struct GrimCapturer {
    frame_interval: Duration,
    last_capture: Option<Instant>,
    last_w: u32,
    last_h: u32,
}

impl GrimCapturer {
    fn new(fps: u8) -> Result<Self, VideoError> {
        if !has_command("grim") {
            return Err(VideoError::CaptureUnavailable(
                "grim command not found in PATH".to_string(),
            ));
        }
        let fps = u64::from(fps.clamp(1, 30));
        Ok(Self {
            frame_interval: Duration::from_millis((1000 / fps).max(1)),
            last_capture: None,
            last_w: 0,
            last_h: 0,
        })
    }
}

impl ScreenCapturer for GrimCapturer {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            id: "wayland:grim".to_string(),
            name: "Wayland Screen (grim)".to_string(),
            width: self.last_w,
            height: self.last_h,
            is_primary: true,
            kind: ScreenSourceKind::Monitor,
        }
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        if let Some(last) = self.last_capture {
            let elapsed = last.elapsed();
            if elapsed < self.frame_interval {
                let rem = self.frame_interval - elapsed;
                if rem > timeout {
                    std::thread::sleep(timeout);
                    return Ok(None);
                }
                std::thread::sleep(rem);
            }
        }

        let output = Command::new("grim")
            .args(["-t", "ppm", "-"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| VideoError::CaptureFailed(format!("grim failed: {e}")))?;
        if !output.status.success() {
            return Err(VideoError::CaptureFailed(format!(
                "grim exited with status {}",
                output.status
            )));
        }

        let (w, h, rgb) = parse_ppm_p6(&output.stdout)?;
        self.last_w = w;
        self.last_h = h;
        self.last_capture = Some(Instant::now());
        Ok(Some(CapturedFrame {
            width: w,
            height: h,
            stride: (w as usize) * 3,
            format: PixelFormat::Rgb24,
            data: rgb,
        }))
    }
}

fn parse_ppm_p6(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), VideoError> {
    let mut i = 0usize;
    let mut tokens = Vec::with_capacity(4);
    while tokens.len() < 4 && i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if start < i {
            tokens.push(&bytes[start..i]);
        }
    }
    if tokens.len() < 4 || tokens[0] != b"P6" {
        return Err(VideoError::InvalidFrame("invalid PPM P6 header".into()));
    }
    // Skip single whitespace byte separating maxval and raw RGB bytes.
    if i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let w: u32 = std::str::from_utf8(tokens[1])
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| VideoError::InvalidFrame("invalid PPM width".into()))?;
    let h: u32 = std::str::from_utf8(tokens[2])
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| VideoError::InvalidFrame("invalid PPM height".into()))?;
    let expected = (w as usize) * (h as usize) * 3;
    if bytes.len() < i + expected {
        return Err(VideoError::InvalidFrame("truncated PPM payload".into()));
    }
    Ok((w, h, bytes[i..i + expected].to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a ScreenCast `Start` response the way the portal sends it and read it back through
    /// the D-Bus wire format, so the parser sees the real nested `Variant` representation.
    fn start_response_roundtrip(streams: Vec<(u32, PropMap)>) -> PropMap {
        let mut results: PropMap = HashMap::new();
        results.insert("streams".to_string(), Variant(Box::new(streams)));
        let msg = dbus::Message::new_signal(
            "/org/freedesktop/portal/desktop/request/x/y",
            "org.freedesktop.portal.Request",
            "Response",
        )
        .expect("signal")
        .append2(0u32, results);
        let mut msg = msg;
        msg.set_serial(1); // libdbus refuses to marshal a message without a serial.
        let mut bytes = Vec::new();
        msg.marshal(|chunk| {
            bytes.extend_from_slice(chunk);
            Ok::<(), ()>(())
        })
        .expect("marshal");
        let msg = dbus::Message::demarshal(&bytes).expect("demarshal");
        let (_code, results): (u32, PropMap) = msg.read2().expect("read");
        results
    }

    #[test]
    fn portal_stream_parses_node_id_and_size() {
        let mut props: PropMap = HashMap::new();
        props.insert("size".to_string(), Variant(Box::new((2560i32, 1440i32))));
        props.insert("source_type".to_string(), Variant(Box::new(1u32)));
        let results = start_response_roundtrip(vec![(73u32, props)]);

        let (node_id, size) = extract_portal_stream(&results).expect("parse");
        assert_eq!(node_id, 73);
        assert_eq!(size, Some((2560, 1440)));
    }

    #[test]
    fn portal_stream_without_size_still_yields_node() {
        let results = start_response_roundtrip(vec![(5u32, HashMap::new())]);
        assert_eq!(extract_portal_stream(&results).expect("parse"), (5, None));
    }

    #[test]
    fn portal_empty_stream_list_is_an_error_not_cancel() {
        let results = start_response_roundtrip(Vec::new());
        assert!(matches!(
            extract_portal_stream(&results),
            Err(VideoError::CaptureFailed(_))
        ));
    }

    /// Regression: an X protocol error used to hit Xlib's default handler, which calls `exit()`
    /// and killed the app. Reading an off-screen region always fails with BadMatch.
    #[test]
    fn x11_protocol_error_is_reported_not_fatal() {
        if !has_x11_display() {
            return; // No X server (e.g. CI): nothing to exercise.
        }
        let Ok(mut cap) = X11ScreenCapturer::open(None, 30) else {
            return;
        };
        cap.region.x = 1 << 20;
        cap.region.y = 1 << 20;
        cap.region.width = 16;
        cap.region.height = 16;
        let err = cap.next_frame(Duration::from_millis(50));
        assert!(matches!(err, Err(VideoError::CaptureFailed(_))), "{err:?}");
        // The connection stays usable after a trapped error.
        assert!(matches!(
            cap.next_frame(Duration::from_millis(50)),
            Err(VideoError::CaptureFailed(_))
        ));
    }

    #[test]
    #[ignore = "requires gst-launch-1.0 and videotestsrc"]
    fn portal_rate_limit_preserves_sparse_frames_and_caps_fast_sources() {
        for (rate, count, expected) in [(1, 61, 61), (60, 120, 120), (120, 240, 120)] {
            let mut cmd = Command::new("gst-launch-1.0");
            cmd.args([
                "-q",
                "videotestsrc",
                "pattern=black",
                &format!("num-buffers={count}"),
                "!",
                &format!("video/x-raw,width=66,height=32,framerate={rate}/1"),
            ]);
            configure_portal_output(&mut cmd, 66, 32, 60);
            let output = cmd.output().expect("launch pipeline");
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            // 66 RGB pixels occupy 198 bytes plus two bytes of row padding.
            assert_eq!(output.stdout.len(), expected * 200 * 32, "input fps {rate}");
        }
    }

    /// Interactive end-to-end check of the Wayland portal path (opens the compositor's picker):
    /// `cargo test -p mumina-video --lib portal_live -- --ignored --nocapture`
    #[test]
    #[ignore = "interactive: needs a Wayland session and a click in the portal picker"]
    fn portal_live_capture_produces_frames() {
        let config = CaptureConfig::default();
        let mut cap = open_linux_capturer(Some("wayland:portal"), &config).expect("portal open");
        for _ in 0..3 {
            let frame = cap
                .next_frame(Duration::from_secs(5))
                .expect("frame")
                .expect("some frame");
            assert_eq!(frame.data.len(), frame.stride * frame.height as usize);
            eprintln!("portal frame {}x{}", frame.width, frame.height);
        }
    }
}
