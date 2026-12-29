//! Linux screen capture supporting:
//! 1. Wayland via `xdg-desktop-portal` ScreenCast (D-Bus) + PipeWire, on the GPU where possible
//! 2. X11 via shared memory, XFixes, XDamage and RandR
//! 3. wlroots Wayland fallback via `grim` when there is no portal.

mod grim;
#[cfg(mumina_pipewire)]
mod pipewire;
#[cfg(mumina_pipewire)]
mod portal_pipewire;
#[cfg(mumina_pipewire)]
mod portal_request;
mod x11;

use std::env;
use std::process::Command;

use tracing::warn;

use crate::capture::ScreenCapturer;
use crate::{CaptureConfig, ScreenSource, ScreenSourceKind, VideoError};

use grim::GrimCapturer;
use x11::{X11ScreenCapturer, list_x11_monitors};

fn open_portal(config: &CaptureConfig) -> Result<Box<dyn ScreenCapturer>, VideoError> {
    #[cfg(mumina_pipewire)]
    return Ok(Box::new(portal_pipewire::WaylandPortalCapturer::open(
        config,
    )?));
    #[cfg(not(mumina_pipewire))]
    {
        let _ = config;
        Err(VideoError::CaptureUnavailable(
            "this build has no PipeWire support, so it can't share Wayland screens".into(),
        ))
    }
}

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
            refresh_hz: None,
        });
        if has_command("grim") {
            sources.push(ScreenSource {
                id: "wayland:grim".to_string(),
                name: "Wayland Compositor (grim fallback)".to_string(),
                width: 0,
                height: 0,
                is_primary: false,
                kind: ScreenSourceKind::Monitor,
                refresh_hz: None,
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
        match open_portal(config) {
            Ok(cap) => return Ok(cap),
            // The user said no: don't take another way to the same screen.
            Err(VideoError::Cancelled) => return Err(VideoError::Cancelled),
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
        "No Linux screen capture backend available (expected the desktop portal with PipeWire, grim, or X11 DISPLAY)."
            .to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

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
            eprintln!("portal frame {}x{}", frame.width, frame.height);
        }
    }
}
