//! Wayland desktop portal (D-Bus ScreenCast) capture through GStreamer `pipewiresrc`.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read};
use std::os::fd::AsRawFd;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use dbus::arg::{OwnedFd, PropMap, Variant};
use dbus::blocking::Connection as DbusConnection;
use tracing::{debug, warn};

use super::portal_request::{next_token, portal_call_and_wait};
use super::{has_command, scrub_appimage_env};
use crate::capture::ScreenCapturer;
use crate::scale::compute_scaled_dimensions;
use crate::{
    CaptureConfig, CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError,
};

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

pub(super) struct WaylandPortalCapturer {
    conn: DbusConnection,
    session_handle: String,
    child: Child,
    stdout: ChildStdout,
    stderr_tail: StderrTail,
    width: u32,
    height: u32,
    source_label: String,
}

pub(in crate::capture) fn configure_portal_output(
    cmd: &mut Command,
    out_w: u16,
    out_h: u16,
    fps: u8,
) {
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
    pub(super) fn open(config: &CaptureConfig) -> Result<Self, VideoError> {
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
            refresh_hz: None,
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
        Ok(Some(CapturedFrame::cpu(
            self.width,
            self.height,
            stride,
            PixelFormat::Rgb24,
            std::mem::take(storage),
        )))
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
