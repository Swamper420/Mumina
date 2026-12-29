//! X11 screen capture via dynamic `x11-dl` (zero link-time X11 dev deps).

use std::ffi::CStr;
use std::os::raw::c_int;
use std::ptr;
use std::sync::atomic::{AtomicPtr, AtomicU8, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tracing::warn;

use crate::capture::ScreenCapturer;
use crate::{CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError};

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

pub(super) fn list_x11_monitors() -> Vec<ScreenSource> {
    list_x11_regions()
        .into_iter()
        .map(|r| ScreenSource {
            id: r.id,
            name: r.name,
            width: r.width,
            height: r.height,
            is_primary: r.is_primary,
            kind: ScreenSourceKind::Monitor,
            refresh_hz: None,
        })
        .collect()
}

pub(super) struct X11ScreenCapturer {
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
    pub(super) fn open(source_id: Option<&str>, fps: u8) -> Result<Self, VideoError> {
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
        Ok(Some(CapturedFrame::cpu(
            self.region.width,
            self.region.height,
            w * 3,
            PixelFormat::Rgb24,
            std::mem::take(storage),
        )))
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

#[cfg(test)]
mod tests {
    use super::super::has_x11_display;
    use super::*;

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
}
