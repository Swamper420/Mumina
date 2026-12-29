//! Monitors of an X server, and their refresh rates.

use x11rb::connection::Connection;
use x11rb::protocol::randr::{ConnectionExt as _, ModeFlag, ModeInfo};
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use super::X11Error;

/// A part of the root window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Region {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
    pub refresh_hz: Option<u16>,
}

/// The monitors, then the whole screen.
pub(super) fn regions(conn: &RustConnection, screen: usize) -> Result<Vec<Region>, X11Error> {
    let root = conn.setup().roots[screen].root;
    let mut found = monitors(conn, root).unwrap_or_default();
    let whole = conn.get_geometry(root)?.reply()?;
    let (width, height) = (u32::from(whole.width), u32::from(whole.height));
    let label = if found.is_empty() {
        "Screen"
    } else {
        "All Monitors"
    };
    found.push(Region {
        id: "x11:root".into(),
        name: format!("X11 {label} ({width}x{height})"),
        x: 0,
        y: 0,
        width,
        height,
        is_primary: found.is_empty(),
        refresh_hz: found.iter().filter_map(|m| m.refresh_hz).max(),
    });
    Ok(found)
}

pub(super) fn monitors(conn: &RustConnection, root: u32) -> Result<Vec<Region>, X11Error> {
    conn.randr_query_version(1, 5)?.reply()?;
    let monitors = conn.randr_get_monitors(root, true)?.reply()?;
    let resources = conn.randr_get_screen_resources_current(root)?.reply()?;
    let rate = |output: u32| -> Option<u16> {
        let output = conn
            .randr_get_output_info(output, resources.config_timestamp)
            .ok()?
            .reply()
            .ok()?;
        let crtc = conn
            .randr_get_crtc_info(output.crtc, resources.config_timestamp)
            .ok()?
            .reply()
            .ok()?;
        refresh(resources.modes.iter().find(|m| m.id == crtc.mode)?)
    };
    let mut found = Vec::new();
    for (idx, monitor) in monitors.monitors.iter().enumerate() {
        if monitor.width == 0 || monitor.height == 0 {
            continue;
        }
        let name = conn.get_atom_name(monitor.name)?.reply()?.name;
        let name = match String::from_utf8_lossy(&name) {
            name if name.is_empty() => format!("Display {}", idx + 1),
            name => name.into_owned(),
        };
        let primary = if monitor.primary { " (Primary)" } else { "" };
        found.push(Region {
            id: format!("x11:monitor:{idx}"),
            name: format!("X11 {name}{primary} ({}x{})", monitor.width, monitor.height),
            x: i32::from(monitor.x),
            y: i32::from(monitor.y),
            width: u32::from(monitor.width),
            height: u32::from(monitor.height),
            is_primary: monitor.primary,
            refresh_hz: monitor.outputs.iter().filter_map(|o| rate(*o)).max(),
        });
    }
    Ok(found)
}

/// In whole Hz: 59.94 counts as 60.
fn refresh(mode: &ModeInfo) -> Option<u16> {
    let flags = u32::from(mode.mode_flags);
    let mut lines = u64::from(mode.vtotal);
    if flags & u32::from(ModeFlag::DOUBLE_SCAN) != 0 {
        lines *= 2;
    }
    if flags & u32::from(ModeFlag::INTERLACE) != 0 {
        lines /= 2;
    }
    let dots = u64::from(mode.htotal) * lines;
    if dots == 0 || mode.dot_clock == 0 {
        return None;
    }
    u16::try_from((u64::from(mode.dot_clock) + dots / 2) / dots).ok()
}

/// The highest refresh rate that what the user picked on a Wayland desktop can have. XWayland knows
/// the monitors, though not always at the same size as the portal.
pub(super) fn matching_refresh(
    monitors: &[Region],
    position: Option<(i32, i32)>,
    size: Option<(i32, i32)>,
) -> Option<u16> {
    let exact = monitors
        .iter()
        .find(|m| position == Some((m.x, m.y)) && size == Some((m.width as i32, m.height as i32)));
    exact
        .and_then(|m| m.refresh_hz)
        .or_else(|| monitors.iter().filter_map(|m| m.refresh_hz).max())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(dot_clock: u32, htotal: u16, vtotal: u16, flags: ModeFlag) -> ModeInfo {
        ModeInfo {
            dot_clock,
            htotal,
            vtotal,
            mode_flags: flags,
            ..ModeInfo::default()
        }
    }

    #[test]
    fn refresh_rates_come_from_the_mode_timing() {
        let none = ModeFlag::default();
        assert_eq!(refresh(&mode(148_500_000, 2200, 1125, none)), Some(60));
        assert_eq!(refresh(&mode(148_351_648, 2200, 1125, none)), Some(60));
        assert_eq!(refresh(&mode(586_590_000, 2720, 1498, none)), Some(144));
        let interlaced = ModeFlag::INTERLACE;
        assert_eq!(refresh(&mode(74_250_000, 2200, 1125, interlaced)), Some(60));
        assert_eq!(refresh(&mode(0, 0, 0, none)), None);
    }

    #[test]
    fn an_unknown_window_may_be_on_the_fastest_monitor() {
        let monitor = |x, hz| Region {
            id: String::new(),
            name: String::new(),
            x,
            y: 0,
            width: 1920,
            height: 1080,
            is_primary: false,
            refresh_hz: hz,
        };
        let monitors = [monitor(-1920, Some(60)), monitor(0, Some(144))];
        let size = Some((1920, 1080));
        assert_eq!(
            matching_refresh(&monitors, Some((-1920, 0)), size),
            Some(60)
        );
        assert_eq!(matching_refresh(&monitors, None, size), Some(144));
        assert_eq!(matching_refresh(&[], None, None), None);
    }
}
