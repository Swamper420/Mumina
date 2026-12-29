//! Windows screens: finding them and choosing how to capture one. Single monitors use DXGI Desktop
//! Duplication (`windows_dxgi.rs`), with GDI (`windows_gdi.rs`) as the fallback and for the "All
//! Monitors" virtual desktop.
//!
//! Direct `user32.dll` FFI, so no external Win32 crates are needed.

use std::ffi::{c_char, c_void};
use std::mem::size_of;
use std::ptr;
#[cfg(mumina_dxgi)]
use std::time::Duration;

use super::win_logic::nominal_hz;
use super::windows_gdi::GdiScreenCapturer;
use crate::capture::ScreenCapturer;
#[cfg(mumina_dxgi)]
use crate::CapturedFrame;
use crate::{CaptureConfig, ScreenSource, ScreenSourceKind, VideoError};

const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;
const MONITORINFOF_PRIMARY: u32 = 1;
const VIRTUAL_ID: &str = "win:virtual";

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfoExW {
    cb_size: u32,
    rc_monitor: Rect,
    rc_work: Rect,
    dw_flags: u32,
    sz_device: [u16; 32],
}

/// `DEVMODEW` in the variant for displays.
#[repr(C)]
#[derive(Clone, Copy)]
struct DevModeW {
    device_name: [u16; 32],
    spec_version: u16,
    driver_version: u16,
    size: u16,
    driver_extra: u16,
    fields: u32,
    position: [i32; 2],
    display_orientation: u32,
    display_fixed_output: u32,
    color: i16,
    duplex: i16,
    y_resolution: i16,
    tt_option: i16,
    collate: i16,
    form_name: [u16; 32],
    log_pixels: u16,
    bits_per_pel: u32,
    pels_width: u32,
    pels_height: u32,
    display_flags: u32,
    display_frequency: u32,
    reserved: [u32; 8],
}

// Windows checks the size that `DevModeW::size` announces.
const _: () = assert!(size_of::<DevModeW>() == 220);

impl Default for DevModeW {
    fn default() -> Self {
        // Justification: plain integers, for which zero is valid.
        #[allow(unsafe_code)]
        unsafe {
            std::mem::zeroed()
        }
    }
}

type MonitorEnumProc = unsafe extern "system" fn(
    hmonitor: *mut c_void,
    hdc: *mut c_void,
    rect: *mut Rect,
    lparam: isize,
) -> i32;

// Justification: Minimal Win32 GDI/User32 FFI for monitor enumeration and screen capture
// without introducing heavy external Win32 crates or C build dependencies.
#[allow(unsafe_code)]
#[link(name = "user32")]
unsafe extern "system" {
    fn EnumDisplayMonitors(
        hdc: *mut c_void,
        lprc_clip: *const Rect,
        lpfn_enum: MonitorEnumProc,
        dw_data: isize,
    ) -> i32;
    fn GetMonitorInfoW(hmonitor: *mut c_void, lpmi: *mut MonitorInfoExW) -> i32;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn EnumDisplaySettingsW(device: *const u16, mode: u32, out: *mut DevModeW) -> i32;
}

// Justification: looks up a function that Windows before 10 1607 does not have.
#[allow(unsafe_code)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// While it lives, this thread sees all coordinates in real pixels, whatever the scaling of each
/// monitor. Without it Windows may translate them for the scaling of the main one.
pub(super) struct RealPixels(Option<(SetContext, *mut c_void)>);

type SetContext = unsafe extern "system" fn(*mut c_void) -> *mut c_void;

impl RealPixels {
    pub(super) fn enter() -> Self {
        /// `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`
        const PER_MONITOR_V2: isize = -4;
        // Justification: user32 is loaded (this file links it), and the function has this
        // signature wherever it exists.
        #[allow(unsafe_code)]
        let previous = unsafe {
            let user32 = GetModuleHandleA(c"user32.dll".as_ptr());
            let set = if user32.is_null() {
                ptr::null_mut()
            } else {
                GetProcAddress(user32, c"SetThreadDpiAwarenessContext".as_ptr())
            };
            if set.is_null() {
                None
            } else {
                let set = std::mem::transmute::<*mut c_void, SetContext>(set);
                Some((set, set(PER_MONITOR_V2 as *mut c_void)))
            }
        };
        // Null means the context was refused, so there is nothing to undo.
        Self(previous.filter(|(_, context)| !context.is_null()))
    }
}

impl Drop for RealPixels {
    fn drop(&mut self) {
        if let Some((set, previous)) = self.0 {
            // Justification: restores what the same function returned on this thread (the raw
            // pointer keeps this type from moving to another one).
            #[allow(unsafe_code)]
            unsafe {
                set(previous);
            }
        }
    }
}

#[derive(Clone)]
pub(super) struct WinMonitor {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
    pub refresh_hz: Option<u16>,
    /// `\\.\DISPLAYn`, NUL-terminated. Empty for the virtual desktop.
    pub device: Vec<u16>,
}

impl WinMonitor {
    pub(super) fn is_virtual(&self) -> bool {
        self.id == VIRTUAL_ID
    }

    pub(super) fn source(&self) -> ScreenSource {
        ScreenSource {
            id: self.id.clone(),
            name: self.name.clone(),
            width: self.width,
            height: self.height,
            is_primary: self.is_primary,
            kind: ScreenSourceKind::Monitor,
            refresh_hz: self.refresh_hz,
        }
    }

    /// The same display as it is now: resolution and position may have changed. `None` if it is
    /// gone.
    pub(super) fn current(&self) -> Option<Self> {
        let now = enumerate_monitors().into_iter().find(|m| {
            if self.is_virtual() || self.device.is_empty() {
                m.id == self.id
            } else {
                m.device == self.device
            }
        });
        if now.is_none() && self.is_virtual() {
            // All but one were unplugged: what is left is the whole desktop.
            return enumerate_monitors()
                .into_iter()
                .find(|m| m.is_primary)
                .map(|m| Self {
                    id: self.id.clone(),
                    name: self.name.clone(),
                    device: Vec::new(),
                    is_primary: false,
                    ..m
                });
        }
        now
    }
}

/// The current refresh rate of a display.
fn refresh_hz(device: &[u16]) -> Option<u16> {
    const ENUM_CURRENT_SETTINGS: u32 = u32::MAX;
    let mut mode = DevModeW {
        size: size_of::<DevModeW>() as u16,
        ..DevModeW::default()
    };
    // Justification: `device` is NUL-terminated and `mode` announces its size.
    #[allow(unsafe_code)]
    let ok = unsafe { EnumDisplaySettingsW(device.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) };
    (ok != 0)
        .then(|| nominal_hz(mode.display_frequency))
        .flatten()
}

#[allow(unsafe_code)]
unsafe extern "system" fn enum_monitor_cb(
    hmonitor: *mut c_void,
    _hdc: *mut c_void,
    rect: *mut Rect,
    lparam: isize,
) -> i32 {
    let list = unsafe { &mut *(lparam as *mut Vec<WinMonitor>) };
    let mut info = MonitorInfoExW {
        cb_size: size_of::<MonitorInfoExW>() as u32,
        rc_monitor: Rect::default(),
        rc_work: Rect::default(),
        dw_flags: 0,
        sz_device: [0u16; 32],
    };
    let (r, is_primary, dev_name) = if unsafe { GetMonitorInfoW(hmonitor, &mut info) } != 0 {
        let nul = info
            .sz_device
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.sz_device.len());
        let name = String::from_utf16_lossy(&info.sz_device[..nul]);
        (
            info.rc_monitor,
            (info.dw_flags & MONITORINFOF_PRIMARY) != 0,
            name,
        )
    } else if !rect.is_null() {
        (unsafe { *rect }, list.is_empty(), String::new())
    } else {
        return 1;
    };

    let width = (r.right - r.left).max(0) as u32;
    let height = (r.bottom - r.top).max(0) as u32;
    if width == 0 || height == 0 {
        return 1;
    }

    let idx = list.len();
    let suffix = if is_primary { " (Primary)" } else { "" };
    let clean_dev = dev_name.trim_start_matches(r"\\.\");
    let label = if clean_dev.is_empty() {
        format!("Monitor {}{suffix} ({width}x{height})", idx + 1)
    } else {
        format!(
            "Monitor {} — {clean_dev}{suffix} ({width}x{height})",
            idx + 1
        )
    };

    let device: Vec<u16> = dev_name.encode_utf16().chain([0]).collect();
    list.push(WinMonitor {
        refresh_hz: refresh_hz(&device),
        device: if dev_name.is_empty() {
            Vec::new()
        } else {
            device
        },
        id: format!("win:monitor:{idx}"),
        name: label,
        x: r.left,
        y: r.top,
        width,
        height,
        is_primary,
    });
    1
}

fn enumerate_monitors() -> Vec<WinMonitor> {
    let _real = RealPixels::enter();
    let mut monitors: Vec<WinMonitor> = Vec::new();
    // Justification: Standard Win32 EnumDisplayMonitors callback passing a valid stack Vec pointer.
    #[allow(unsafe_code)]
    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            enum_monitor_cb,
            (&mut monitors as *mut Vec<WinMonitor>) as isize,
        );
    }

    if monitors.len() > 1 {
        #[allow(unsafe_code)]
        let (vx, vy, vw, vh) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN).max(0) as u32,
                GetSystemMetrics(SM_CYVIRTUALSCREEN).max(0) as u32,
            )
        };
        if vw > 0 && vh > 0 {
            monitors.push(WinMonitor {
                refresh_hz: monitors.iter().filter_map(|m| m.refresh_hz).max(),
                device: Vec::new(),
                id: VIRTUAL_ID.to_string(),
                name: format!("All Monitors ({vw}x{vh})"),
                x: vx,
                y: vy,
                width: vw,
                height: vh,
                is_primary: false,
            });
        }
    }

    monitors
}

pub fn list_windows_sources() -> Vec<ScreenSource> {
    enumerate_monitors()
        .into_iter()
        .map(|m| m.source())
        .collect()
}

pub fn open_windows_capturer(
    source_id: Option<&str>,
    config: &CaptureConfig,
) -> Result<Box<dyn ScreenCapturer>, VideoError> {
    let monitors = enumerate_monitors();
    if monitors.is_empty() {
        return Err(VideoError::CaptureUnavailable(
            "no Windows display monitors detected".to_string(),
        ));
    }

    let chosen = match source_id {
        Some(id) => monitors
            .iter()
            .find(|m| m.id == id)
            .cloned()
            .ok_or_else(|| VideoError::SourceNotFound(id.to_string()))?,
        None => monitors
            .iter()
            .find(|m| m.is_primary)
            .cloned()
            .unwrap_or_else(|| monitors[0].clone()),
    };

    #[cfg(mumina_dxgi)]
    if !chosen.is_virtual() {
        match super::windows_dxgi::DxgiScreenCapturer::open(chosen.clone(), config) {
            Ok(dxgi) => {
                tracing::info!(monitor = %chosen.name, "screen capture: DXGI desktop duplication");
                return Ok(Box::new(FallbackCapturer {
                    monitor: chosen,
                    fps: config.fps,
                    active: Box::new(dxgi),
                    on_gdi: false,
                }));
            }
            Err(err) => {
                tracing::warn!(%err, "DXGI desktop duplication unavailable; using GDI capture");
            }
        }
    }

    tracing::info!(monitor = %chosen.name, "screen capture: GDI BitBlt");
    Ok(Box::new(GdiScreenCapturer::open(chosen, config.fps)?))
}

/// Runs DXGI capture and permanently switches to GDI if duplication fails mid-share
/// (e.g. the output is reassigned to another adapter), so a share survives instead of ending.
#[cfg(mumina_dxgi)]
struct FallbackCapturer {
    monitor: WinMonitor,
    fps: u8,
    active: Box<dyn ScreenCapturer>,
    on_gdi: bool,
}

#[cfg(mumina_dxgi)]
impl ScreenCapturer for FallbackCapturer {
    fn source_info(&self) -> ScreenSource {
        self.active.source_info()
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame_reusing(timeout, &mut Vec::new())
    }

    fn next_frame_reusing(
        &mut self,
        timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        match self.active.next_frame_reusing(timeout, storage) {
            Err(err) if !self.on_gdi => {
                tracing::warn!(%err, "DXGI capture failed; falling back to GDI");
                // Its position may have changed. Without the display there is nothing to capture,
                // and the old position would show whatever is there now.
                let monitor = self.monitor.current().ok_or_else(|| {
                    VideoError::CaptureFailed("the shared monitor was disconnected".into())
                })?;
                self.active = Box::new(GdiScreenCapturer::open(monitor, self.fps)?);
                self.on_gdi = true;
                Ok(None)
            }
            other => other,
        }
    }

    fn max_fps(&self) -> Option<u8> {
        self.active.max_fps()
    }

    fn set_gpu_frames(&mut self, allow: bool) {
        self.active.set_gpu_frames(allow);
    }
}

/// The main display, for tests.
#[cfg(test)]
pub(super) fn primary_monitor() -> Option<WinMonitor> {
    enumerate_monitors().into_iter().find(|m| m.is_primary)
}
