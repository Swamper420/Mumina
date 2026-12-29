//! Windows screen capture: DXGI Desktop Duplication (`windows_dxgi.rs`) for single monitors, with
//! Win32 GDI (`EnumDisplayMonitors` + reusable `BitBlt`/`GetDIBits`) as the fallback and for the
//! "All Monitors" virtual desktop.
//!
//! GDI uses direct `user32.dll` / `gdi32.dll` FFI so no external Win32 crates are needed.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::time::{Duration, Instant};

use crate::capture::ScreenCapturer;
use crate::{
    CaptureConfig, CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError,
};

const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;
const MONITORINFOF_PRIMARY: u32 = 1;
const SRCCOPY: u32 = 0x00CC_0020;
const CAPTUREBLT: u32 = 0x4000_0000;
const DIB_RGB_COLORS: u32 = 0;
const BI_RGB: u32 = 0;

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

#[repr(C)]
#[derive(Default)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
#[derive(Default)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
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
    fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
}

#[allow(unsafe_code)]
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateCompatibleBitmap(hdc: *mut c_void, cx: i32, cy: i32) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
    fn DeleteObject(ho: *mut c_void) -> i32;
    fn BitBlt(
        hdc: *mut c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdc_src: *mut c_void,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> i32;
    fn GetDIBits(
        hdc: *mut c_void,
        hbm: *mut c_void,
        start: u32,
        c_lines: u32,
        lpv_bits: *mut c_void,
        lpbmi: *mut BitmapInfo,
        usage: u32,
    ) -> i32;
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

    list.push(WinMonitor {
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
                id: "win:virtual".to_string(),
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
        .map(|m| ScreenSource {
            id: m.id,
            name: m.name,
            width: m.width,
            height: m.height,
            is_primary: m.is_primary,
            kind: ScreenSourceKind::Monitor,
            refresh_hz: None,
        })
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
    if chosen.id != "win:virtual" {
        match super::windows_dxgi::DxgiScreenCapturer::open(chosen.clone(), config.fps) {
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
    Ok(Box::new(Win32ScreenCapturer::new(chosen, config.fps)?))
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
                self.active = Box::new(Win32ScreenCapturer::new(self.monitor.clone(), self.fps)?);
                self.on_gdi = true;
                Ok(None)
            }
            other => other,
        }
    }
}

struct Win32ScreenCapturer {
    monitor: WinMonitor,
    frame_interval: Duration,
    last_capture: Option<Instant>,
    screen_dc: *mut c_void,
    mem_dc: *mut c_void,
    bitmap: *mut c_void,
    prev_obj: *mut c_void,
}

// Justification: Win32ScreenCapturer owns its private GDI DC/bitmap exclusively and is only
// driven from the single dedicated capture OS thread once constructed.
#[allow(unsafe_code)]
unsafe impl Send for Win32ScreenCapturer {}

impl Win32ScreenCapturer {
    fn new(monitor: WinMonitor, fps: u8) -> Result<Self, VideoError> {
        let fps = u64::from(fps.clamp(1, 120));
        #[allow(unsafe_code)]
        let (screen_dc, mem_dc, bitmap, prev_obj) = unsafe {
            let screen_dc = GetDC(ptr::null_mut());
            if screen_dc.is_null() {
                return Err(VideoError::CaptureFailed(
                    "GetDC(NULL) returned null".into(),
                ));
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                ReleaseDC(ptr::null_mut(), screen_dc);
                return Err(VideoError::CaptureFailed(
                    "CreateCompatibleDC returned null".into(),
                ));
            }
            let bitmap =
                CreateCompatibleBitmap(screen_dc, monitor.width as i32, monitor.height as i32);
            if bitmap.is_null() {
                DeleteDC(mem_dc);
                ReleaseDC(ptr::null_mut(), screen_dc);
                return Err(VideoError::CaptureFailed(
                    "CreateCompatibleBitmap returned null".into(),
                ));
            }
            let prev_obj = SelectObject(mem_dc, bitmap);
            (screen_dc, mem_dc, bitmap, prev_obj)
        };

        Ok(Self {
            monitor,
            frame_interval: Duration::from_micros(1_000_000 / fps),
            last_capture: None,
            screen_dc,
            mem_dc,
            bitmap,
            prev_obj,
        })
    }
}

impl ScreenCapturer for Win32ScreenCapturer {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            id: self.monitor.id.clone(),
            name: self.monitor.name.clone(),
            width: self.monitor.width,
            height: self.monitor.height,
            is_primary: self.monitor.is_primary,
            kind: ScreenSourceKind::Monitor,
            refresh_hz: None,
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

        storage.resize(
            self.monitor.width as usize * self.monitor.height as usize * 4,
            0,
        );
        let w = self.monitor.width as i32;
        let h = self.monitor.height as i32;

        let mut bmi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: size_of::<BitmapInfoHeader>() as u32,
                bi_width: w,
                bi_height: -h, // Negative height = top-down BGRA bitmap.
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                ..Default::default()
            },
            bmi_colors: [0],
        };

        #[allow(unsafe_code)]
        let ok = unsafe {
            let blt = BitBlt(
                self.mem_dc,
                0,
                0,
                w,
                h,
                self.screen_dc,
                self.monitor.x,
                self.monitor.y,
                SRCCOPY | CAPTUREBLT,
            );
            if blt == 0 {
                return Err(VideoError::CaptureFailed("BitBlt failed".into()));
            }
            GetDIBits(
                self.mem_dc,
                self.bitmap,
                0,
                self.monitor.height,
                storage.as_mut_ptr().cast::<c_void>(),
                &mut bmi,
                DIB_RGB_COLORS,
            ) == self.monitor.height as i32
        };

        if !ok {
            return Err(VideoError::CaptureFailed("GetDIBits failed".into()));
        }

        self.last_capture = Some(Instant::now());
        Ok(Some(CapturedFrame::cpu(
            self.monitor.width,
            self.monitor.height,
            (self.monitor.width as usize) * 4,
            PixelFormat::Bgra,
            std::mem::take(storage),
        )))
    }
}

impl Drop for Win32ScreenCapturer {
    fn drop(&mut self) {
        #[allow(unsafe_code)]
        unsafe {
            if !self.prev_obj.is_null() {
                SelectObject(self.mem_dc, self.prev_obj);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.mem_dc.is_null() {
                DeleteDC(self.mem_dc);
            }
            if !self.screen_dc.is_null() {
                ReleaseDC(ptr::null_mut(), self.screen_dc);
            }
        }
    }
}
