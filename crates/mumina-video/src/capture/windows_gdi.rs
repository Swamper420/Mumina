//! GDI screen capture: works on every Windows and for the whole virtual desktop, but copies the
//! picture through CPU memory and has to look at all of it to find out whether anything changed.
// Justification: gdi32/user32 FFI on handles that `Canvas` owns and frees exactly once.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::time::{Duration, Instant};

use super::pace::FramePacer;
use super::win_logic::Throughput;
use super::windows::{RealPixels, WinMonitor};
use crate::capture::ScreenCapturer;
use crate::{CapturedFrame, PixelFormat, ScreenSource, VideoError};

const SRCCOPY: u32 = 0x00CC_0020;
const CAPTUREBLT: u32 = 0x4000_0000;
const DIB_RGB_COLORS: u32 = 0;
const CURSOR_SHOWING: u32 = 1;
const DI_NORMAL: u32 = 3;
const DESKTOP_READOBJECTS: u32 = 1;

/// How often to check where the display is now.
const GEOMETRY_CHECK: Duration = Duration::from_secs(1);
/// How long the display may be gone, or refuse to be read, before the share ends.
const PATIENCE: Duration = Duration::from_secs(5);
/// Between attempts while the desktop cannot be read.
const RETRY: Duration = Duration::from_millis(100);

#[repr(C)]
#[derive(Default)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
    colors: [u32; 1],
}

#[repr(C)]
struct CursorInfo {
    size: u32,
    flags: u32,
    cursor: *mut c_void,
    x: i32,
    y: i32,
}

#[repr(C)]
struct IconInfo {
    is_icon: i32,
    hot_x: u32,
    hot_y: u32,
    mask: *mut c_void,
    color: *mut c_void,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
    fn GetCursorInfo(info: *mut CursorInfo) -> i32;
    fn GetIconInfo(icon: *mut c_void, info: *mut IconInfo) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn DrawIconEx(
        hdc: *mut c_void,
        x: i32,
        y: i32,
        icon: *mut c_void,
        width: i32,
        height: i32,
        step: u32,
        brush: *mut c_void,
        flags: u32,
    ) -> i32;
    fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> *mut c_void;
    fn CloseDesktop(desktop: *mut c_void) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn BitBlt(
        hdc: *mut c_void,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        source: *mut c_void,
        source_x: i32,
        source_y: i32,
        rop: u32,
    ) -> i32;
    fn GdiFlush() -> i32;
}

/// A bitmap in our memory that GDI can draw into, and the screen to copy from.
struct Canvas {
    screen: *mut c_void,
    dc: *mut c_void,
    bitmap: *mut c_void,
    previous: *mut c_void,
    bits: *const u8,
    width: u32,
    height: u32,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Result<Self, VideoError> {
        let info = BitmapInfo {
            size: (size_of::<BitmapInfo>() - size_of::<u32>()) as u32,
            width: width as i32,
            height: -(height as i32), // negative: top row first
            planes: 1,
            bit_count: 32,
            ..BitmapInfo::default()
        };
        let mut canvas = Self {
            screen: ptr::null_mut(),
            dc: ptr::null_mut(),
            bitmap: ptr::null_mut(),
            previous: ptr::null_mut(),
            bits: ptr::null(),
            width,
            height,
        };
        let failed = |what: &str| Err(VideoError::CaptureFailed(format!("{what} failed")));
        // SAFETY: plain GDI calls. On an early return `Drop` frees what exists so far.
        unsafe {
            canvas.screen = GetDC(ptr::null_mut());
            if canvas.screen.is_null() {
                return failed("GetDC");
            }
            canvas.dc = CreateCompatibleDC(canvas.screen);
            if canvas.dc.is_null() {
                return failed("CreateCompatibleDC");
            }
            let mut bits = ptr::null_mut();
            canvas.bitmap = CreateDIBSection(
                canvas.dc,
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                ptr::null_mut(),
                0,
            );
            if canvas.bitmap.is_null() || bits.is_null() {
                return failed("CreateDIBSection");
            }
            canvas.bits = bits.cast();
            canvas.previous = SelectObject(canvas.dc, canvas.bitmap);
        }
        Ok(canvas)
    }

    /// Copy the screen from (`x`, `y`) on. `false` if Windows does not let us.
    fn copy_screen(&mut self, x: i32, y: i32) -> bool {
        // SAFETY: live handles.
        unsafe {
            BitBlt(
                self.dc,
                0,
                0,
                self.width as i32,
                self.height as i32,
                self.screen,
                x,
                y,
                SRCCOPY | CAPTUREBLT,
            ) != 0
        }
    }

    /// Draw the pointer where it is now, if it is showing. The canvas covers the screen from
    /// (`x`, `y`) on and cuts off the rest.
    fn draw_pointer(&mut self, x: i32, y: i32) {
        let mut info = CursorInfo {
            size: size_of::<CursorInfo>() as u32,
            flags: 0,
            cursor: ptr::null_mut(),
            x: 0,
            y: 0,
        };
        // SAFETY: `info` announces its size.
        let known = unsafe { GetCursorInfo(&mut info) } != 0;
        // Not showing while an application hides it, or during touch input.
        if !known || info.flags != CURSOR_SHOWING || info.cursor.is_null() {
            return;
        }
        self.draw_cursor(info.cursor, info.x - x, info.y - y);
    }

    /// Draw `cursor` with its hotspot at (`x`, `y`) of the canvas.
    fn draw_cursor(&mut self, cursor: *mut c_void, x: i32, y: i32) {
        let mut icon = IconInfo {
            is_icon: 0,
            hot_x: 0,
            hot_y: 0,
            mask: ptr::null_mut(),
            color: ptr::null_mut(),
        };
        // SAFETY: live handles. GetIconInfo hands over copies of both bitmaps, freed here. If
        // another program destroyed the cursor in the meantime the calls fail without harm.
        unsafe {
            if GetIconInfo(cursor, &mut icon) == 0 {
                return;
            }
            for bitmap in [icon.mask, icon.color] {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
            }
            DrawIconEx(
                self.dc,
                x - icon.hot_x as i32,
                y - icon.hot_y as i32,
                cursor,
                0,
                0,
                0,
                ptr::null_mut(),
                DI_NORMAL,
            );
        }
    }

    /// The canvas as tightly packed BGRX.
    fn pixels(&self) -> &[u8] {
        // SAFETY: the bitmap has 32 bits per pixel, so its rows have no padding. GdiFlush ends
        // all pending drawing, and `&self` keeps new drawing away.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.bits, self.width as usize * self.height as usize * 4)
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: each handle was created by `new` and is freed once, the bitmap after it was
        // taken out of its device context.
        unsafe {
            if !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
            if !self.screen.is_null() {
                ReleaseDC(ptr::null_mut(), self.screen);
            }
        }
    }
}

/// Whether the lock screen or a UAC prompt covers the desktop. Nothing can be captured then.
fn desktop_locked() -> bool {
    // SAFETY: the handle is closed right away.
    unsafe {
        let desktop = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if desktop.is_null() {
            return true;
        }
        CloseDesktop(desktop);
        false
    }
}

pub(super) struct GdiScreenCapturer {
    monitor: WinMonitor,
    pacer: FramePacer,
    canvas: Option<Canvas>,
    /// The last frame, to find out whether the next one differs.
    last: Vec<u8>,
    cost: Throughput,
    checked_at: Instant,
    /// Since when the desktop cannot be read.
    failing: Option<Instant>,
}

// SAFETY: the GDI handles are owned by this value and only used by the thread that has it.
unsafe impl Send for GdiScreenCapturer {}

impl GdiScreenCapturer {
    pub(super) fn open(monitor: WinMonitor, fps: u8) -> Result<Self, VideoError> {
        let mut capturer = Self {
            pacer: FramePacer::new(fps.min(120)),
            canvas: Some(Canvas::new(monitor.width, monitor.height)?),
            last: Vec::new(),
            cost: Throughput::default(),
            checked_at: Instant::now(),
            failing: None,
            monitor,
        };
        capturer.measure();
        Ok(capturer)
    }

    /// Take a few pictures to learn what this screen costs, before anybody relies on the rate.
    fn measure(&mut self) {
        let _real = RealPixels::enter();
        self.cost.clear();
        for _ in 0..3 {
            let start = Instant::now();
            if !self.draw() {
                return;
            }
            if let Some(canvas) = &self.canvas {
                let copy = canvas.pixels().to_vec();
                self.cost.add(start.elapsed());
                drop(copy);
            }
        }
    }

    /// Screen and pointer onto the canvas.
    fn draw(&mut self) -> bool {
        let (x, y) = (self.monitor.x, self.monitor.y);
        let Some(canvas) = &mut self.canvas else {
            return false;
        };
        if !canvas.copy_screen(x, y) {
            return false;
        }
        canvas.draw_pointer(x, y);
        true
    }

    /// What is on the canvas, unless it looks like the last frame.
    fn take_if_new(&mut self, storage: &mut Vec<u8>) -> Option<CapturedFrame> {
        let captured_at = Instant::now();
        let canvas = self.canvas.as_ref()?;
        let pixels = canvas.pixels();
        if self.last == pixels {
            return None;
        }
        self.last.clear();
        self.last.extend_from_slice(pixels);
        storage.clear();
        storage.extend_from_slice(pixels);
        Some(CapturedFrame {
            captured_at,
            ..CapturedFrame::cpu(
                canvas.width,
                canvas.height,
                canvas.width as usize * 4,
                PixelFormat::Bgra,
                std::mem::take(storage),
            )
        })
    }

    /// Follow the display to a new resolution or position.
    fn follow_display(&mut self, now: Instant) -> Result<(), VideoError> {
        if self.canvas.is_some() && now.duration_since(self.checked_at) < GEOMETRY_CHECK {
            return Ok(());
        }
        self.checked_at = now;
        let Some(current) = self.monitor.current() else {
            self.canvas = None;
            return self.unreadable(now, "the shared monitor was disconnected");
        };
        let resized = (current.width, current.height) != (self.monitor.width, self.monitor.height);
        self.monitor = current;
        if resized || self.canvas.is_none() {
            self.canvas = None;
            self.last.clear();
            match Canvas::new(self.monitor.width, self.monitor.height) {
                Ok(canvas) => self.canvas = Some(canvas),
                Err(err) => return self.unreadable(now, &err.to_string()),
            }
            if resized {
                self.measure();
            }
        }
        Ok(())
    }

    /// The desktop cannot be read right now. An error once that has lasted too long, unless the
    /// user is at the lock screen.
    fn unreadable(&mut self, now: Instant, why: &str) -> Result<(), VideoError> {
        if desktop_locked() {
            self.failing = None;
            return Ok(());
        }
        let since = *self.failing.get_or_insert(now);
        if now.duration_since(since) < PATIENCE {
            return Ok(());
        }
        Err(VideoError::CaptureFailed(why.to_string()))
    }
}

impl ScreenCapturer for GdiScreenCapturer {
    fn source_info(&self) -> ScreenSource {
        self.monitor.source()
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame_reusing(timeout, &mut Vec::new())
    }

    fn next_frame_reusing(
        &mut self,
        timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        if !self.pacer.wait(timeout) {
            return Ok(None);
        }
        let _real = RealPixels::enter();
        let start = Instant::now();
        self.follow_display(start)?;
        if !self.draw() {
            // Its screen handle may be the reason: start over with new ones.
            self.canvas = None;
            self.unreadable(start, "Windows does not let the screen be copied")?;
            std::thread::sleep(RETRY.min(timeout));
            return Ok(None);
        }
        self.failing = None;
        let frame = self.take_if_new(storage);
        if frame.is_some() {
            self.cost.add(start.elapsed());
        }
        Ok(frame)
    }

    fn max_fps(&self) -> Option<u8> {
        self.cost.max_fps(self.monitor.refresh_hz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "system" {
        fn CreateCursor(
            instance: *mut c_void,
            hot_x: i32,
            hot_y: i32,
            width: i32,
            height: i32,
            and_mask: *const u8,
            xor_mask: *const u8,
        ) -> *mut c_void;
        fn DestroyCursor(cursor: *mut c_void) -> i32;
        fn GdiSetBatchLimit(limit: u32) -> u32;
        fn PatBlt(hdc: *mut c_void, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32;
    }

    const WHITENESS: u32 = 0x00FF_0062;

    fn canvas(width: u32, height: u32) -> Canvas {
        let canvas = Canvas::new(width, height).expect("canvas");
        // SAFETY: a plain setting. Batching makes sure that `pixels` has to flush.
        unsafe { GdiSetBatchLimit(20) };
        fill(&canvas, 0, 0, width as i32, height as i32, WHITENESS);
        canvas
    }

    fn black(canvas: &Canvas) -> Vec<(u32, u32)> {
        let mut found = Vec::new();
        for (i, px) in canvas.pixels().chunks(4).enumerate() {
            if px[..3] == [0; 3] {
                found.push((i as u32 % canvas.width, i as u32 / canvas.width));
            }
        }
        found
    }

    #[test]
    fn the_pointer_is_drawn_at_its_hotspot_inverts_and_is_cut_off() {
        // 32 x 32, everything clear but two pixels: (3, 5) inverts and (4, 5) is black.
        let mut and_mask = [0xFFu8; 128];
        let mut xor_mask = [0u8; 128];
        and_mask[5 * 4] = 0b1111_0111;
        xor_mask[5 * 4] = 0b0001_0000;
        // SAFETY: masks of 32 x 32 bits; the cursor is destroyed below.
        let cursor = unsafe {
            CreateCursor(
                ptr::null_mut(),
                3,
                4,
                32,
                32,
                and_mask.as_ptr(),
                xor_mask.as_ptr(),
            )
        };
        assert!(!cursor.is_null());

        let mut middle = canvas(64, 48);
        middle.draw_cursor(cursor, 20, 10);
        assert_eq!(black(&middle), [(20, 11), (21, 11)], "hotspot (3, 4)");

        // Left of and above the picture, as on a monitor with negative coordinates.
        let mut corner = canvas(64, 48);
        corner.draw_cursor(cursor, -1, -1);
        assert_eq!(black(&corner), [(0, 0)]);
        let mut outside = canvas(64, 48);
        outside.draw_cursor(cursor, 500, -500);
        assert!(black(&outside).is_empty());
        // SAFETY: created above.
        unsafe { DestroyCursor(cursor) };
    }

    fn fill(canvas: &Canvas, x: i32, y: i32, width: i32, height: i32, rop: u32) {
        // SAFETY: live device context.
        assert_ne!(unsafe { PatBlt(canvas.dc, x, y, width, height, rop) }, 0);
    }

    #[test]
    fn only_a_changed_picture_makes_a_frame() {
        const BLACKNESS: u32 = 0x0000_0042;
        let monitor = WinMonitor {
            id: "test".into(),
            name: "Test".into(),
            x: 0,
            y: 0,
            width: 64,
            height: 48,
            is_primary: true,
            refresh_hz: None,
            device: Vec::new(),
        };
        let mut capturer = GdiScreenCapturer::open(monitor, 60).expect("canvas");
        capturer.last.clear();
        let mut storage = Vec::new();
        fill(
            capturer.canvas.as_ref().expect("canvas"),
            0,
            0,
            64,
            48,
            WHITENESS,
        );
        let first = capturer.take_if_new(&mut storage).expect("first frame");
        assert_eq!((first.width, first.height, first.stride), (64, 48, 256));
        assert!(first.data.chunks(4).all(|px| px[..3] == [255; 3]));
        assert!(capturer.take_if_new(&mut storage).is_none(), "same picture");
        fill(
            capturer.canvas.as_ref().expect("canvas"),
            63,
            47,
            1,
            1,
            BLACKNESS,
        );
        let second = capturer.take_if_new(&mut storage).expect("one new pixel");
        assert_eq!(
            second.data[..second.data.len() - 4],
            first.data[..first.data.len() - 4]
        );
        assert_eq!(second.data[second.data.len() - 4..][..3], [0; 3]);
    }

    #[test]
    fn the_real_screen_can_be_copied() {
        let Some(monitor) = super::super::windows::primary_monitor() else {
            eprintln!("skipped: no display");
            return;
        };
        let size = (monitor.width, monitor.height);
        let mut capturer = GdiScreenCapturer::open(monitor, 120).expect("canvas");
        let Ok(Some(frame)) = capturer.next_frame(Duration::from_secs(1)) else {
            eprintln!("skipped: the screen cannot be captured here");
            return;
        };
        assert_eq!((frame.width, frame.height), size);
        assert_eq!(frame.data.len(), frame.stride * frame.height as usize);
        assert!(capturer.max_fps().is_some());
    }
}
