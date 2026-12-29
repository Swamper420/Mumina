//! DXGI Desktop Duplication capturer (see `csrc/mumina_dxgi.cpp`).
//!
//! Change-driven: a still desktop costs nothing, and a game is copied once per frame shown (at
//! most at the configured rate). The pointer comes separately and is drawn in here, on the GPU
//! for frames that stay there and on the CPU for the others. `windows.rs` falls back to GDI when
//! duplication is unavailable (Windows 7, RDP sessions, some laptops with two graphics cards).

use std::ffi::{c_char, c_int, c_longlong, c_void};
use std::time::{Duration, Instant};

use super::cursor;
use super::pace::FramePacer;
use super::win_logic::{
    Damage, Next, Placed, Pointer, Recovery, Rotation, ShapeInfo, Throughput, decode_shape, upright,
};
use super::windows::WinMonitor;
use crate::capture::ScreenCapturer;
use crate::d3d11::{ComRef, ErrText, TexturePool};
use crate::{CaptureConfig, CapturedFrame, PixelFormat, ScreenSource, VideoError};

/// One each for drawing, the capture slot, the encoder and the last frame it keeps for keyframes,
/// and one to spare.
const POOL_SIZE: usize = 5;
/// Between looks for a free texture.
const POOL_POLL: Duration = Duration::from_millis(1);

/// Mirrors `MdxEvent`.
#[repr(C)]
#[derive(Default)]
struct Event {
    image: i32,
    width: i32,
    height: i32,
    rotation: i32,
    pointer: i32,
    pointer_visible: i32,
    pointer_x: i32,
    pointer_y: i32,
    shape_bytes: i32,
    hr: u32,
    image_age_us: i64,
    pointer_age_us: i64,
}

// Justification: FFI to the in-tree C++ DXGI shim compiled by build.rs for Windows targets.
#[allow(unsafe_code)]
unsafe extern "C" {
    fn mdx_open(name: *const u16, err: *mut c_char, errlen: c_int) -> *mut c_void;
    fn mdx_duplicate(c: *mut c_void) -> i32;
    fn mdx_acquire(c: *mut c_void, timeout_ms: c_int, event: *mut Event) -> c_int;
    fn mdx_shape(
        c: *const c_void,
        kind: *mut i32,
        width: *mut i32,
        height: *mut i32,
        pitch: *mut i32,
        out: *mut u8,
        cap: c_int,
    ) -> c_int;
    fn mdx_device(c: *const c_void) -> *mut c_void;
    fn mdx_device_lost(c: *const c_void) -> c_int;
    fn mdx_can_compose(c: *const c_void) -> c_int;
    fn mdx_set_pointer(
        c: *mut c_void,
        over: *const u8,
        invert: *const u8,
        width: c_int,
        height: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mdx_compose(
        c: *mut c_void,
        target: *mut c_void,
        visible: c_int,
        x: c_int,
        y: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mdx_prepare(
        c: *mut c_void,
        width: c_int,
        height: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mdx_read(
        c: *mut c_void,
        out: *mut u8,
        cap: c_longlong,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mdx_close(c: *mut c_void);
}

fn check(rc: c_int, err: &ErrText) -> Result<(), VideoError> {
    if rc == 1 {
        Ok(())
    } else {
        Err(VideoError::CaptureFailed(err.text()))
    }
}

/// Owns the C++ side.
struct Duplicator(*mut c_void);

// Justification: exclusively owned, and used by one thread at a time.
#[allow(unsafe_code)]
unsafe impl Send for Duplicator {}

// Justification (all calls): `self.0` is alive as long as `self`, and every buffer is passed with
// its real size.
#[allow(unsafe_code)]
impl Duplicator {
    fn open(monitor: &WinMonitor) -> Result<Self, VideoError> {
        if monitor.device.last() != Some(&0) {
            return Err(VideoError::CaptureUnavailable(
                "the monitor has no device name".into(),
            ));
        }
        let mut err = ErrText::new();
        let handle = unsafe { mdx_open(monitor.device.as_ptr(), err.ptr(), ErrText::LEN) };
        if handle.is_null() {
            return Err(VideoError::CaptureUnavailable(err.text()));
        }
        if unsafe { mdx_can_compose(handle) } == 0 {
            tracing::warn!(reason = %err.text(), "no pointer drawing on the GPU; capturing through CPU memory");
        }
        Ok(Self(handle))
    }

    /// `Err` is the HRESULT.
    fn duplicate(&mut self) -> Result<(), u32> {
        let hr = unsafe { mdx_duplicate(self.0) };
        if hr >= 0 { Ok(()) } else { Err(hr as u32) }
    }

    /// `Ok(None)` if nothing happened within `timeout`, `Err` is the HRESULT.
    fn acquire(&mut self, timeout: Duration) -> Result<Option<Event>, u32> {
        // Rounded up: at 0 ms the call returns at once, and the caller would spin.
        let ms = timeout.as_micros().div_ceil(1000).min(60_000) as c_int;
        let mut event = Event::default();
        match unsafe { mdx_acquire(self.0, ms, &mut event) } {
            0 => Ok(None),
            1 => Ok(Some(event)),
            _ => Err(event.hr),
        }
    }

    fn shape(&self, bytes: i32) -> Option<cursor::CursorImage> {
        let mut data = vec![0; usize::try_from(bytes).ok()?];
        let mut info = ShapeInfo {
            kind: 0,
            width: 0,
            height: 0,
            pitch: 0,
        };
        let len = unsafe {
            mdx_shape(
                self.0,
                &mut info.kind,
                &mut info.width,
                &mut info.height,
                &mut info.pitch,
                data.as_mut_ptr(),
                bytes,
            )
        };
        decode_shape(info, data.get(..usize::try_from(len).ok()?)?)
    }

    fn device(&self) -> *mut c_void {
        unsafe { mdx_device(self.0) }
    }

    fn device_lost(&self) -> bool {
        unsafe { mdx_device_lost(self.0) != 0 }
    }

    fn can_compose(&self) -> bool {
        unsafe { mdx_can_compose(self.0) != 0 }
    }

    fn set_pointer(&mut self, image: &cursor::CursorImage) -> Result<(), VideoError> {
        let mut err = ErrText::new();
        let rc = unsafe {
            mdx_set_pointer(
                self.0,
                image.bgra().as_ptr(),
                image.xor().map_or(std::ptr::null(), <[u8]>::as_ptr),
                image.width as c_int,
                image.height as c_int,
                err.ptr(),
                ErrText::LEN,
            )
        };
        check(rc, &err)
    }

    /// `target` must be a live BGRA texture of this device in the size of the upright picture.
    fn compose(&mut self, target: *mut c_void, at: Option<Placed>) -> Result<(), VideoError> {
        let mut err = ErrText::new();
        let (x, y) = at.map_or((0, 0), |p| (p.x, p.y));
        let visible = c_int::from(at.is_some());
        let rc = unsafe { mdx_compose(self.0, target, visible, x, y, err.ptr(), ErrText::LEN) };
        check(rc, &err)
    }

    fn prepare(&mut self, width: u32, height: u32) -> Result<(), VideoError> {
        let mut err = ErrText::new();
        let rc = unsafe {
            mdx_prepare(
                self.0,
                width as c_int,
                height as c_int,
                err.ptr(),
                ErrText::LEN,
            )
        };
        check(rc, &err)
    }

    fn read(&mut self, out: &mut [u8]) -> Result<(), VideoError> {
        let mut err = ErrText::new();
        let rc = unsafe {
            mdx_read(
                self.0,
                out.as_mut_ptr(),
                out.len() as c_longlong,
                err.ptr(),
                ErrText::LEN,
            )
        };
        check(rc, &err)
    }
}

impl Drop for Duplicator {
    fn drop(&mut self) {
        // Justification: opened by `mdx_open` and closed once.
        #[allow(unsafe_code)]
        unsafe {
            mdx_close(self.0);
        }
    }
}

pub struct DxgiScreenCapturer {
    monitor: WinMonitor,
    dup: Duplicator,
    pacer: FramePacer,
    /// Size of the upright picture.
    size: (u32, u32),
    rotation: Rotation,
    damage: Damage,
    pointer: Pointer,
    recovery: Recovery,
    /// The caller takes GPU frames.
    gpu_wanted: bool,
    /// ... and this device can make them.
    gpu: bool,
    pool: Option<TexturePool>,
    /// Pointer image that the GPU has.
    uploaded: u32,
    /// The picture as scanned out, for rotated displays.
    turned: Vec<u8>,
    cost: Throughput,
}

impl DxgiScreenCapturer {
    pub fn open(monitor: WinMonitor, config: &CaptureConfig) -> Result<Self, VideoError> {
        let dup = Duplicator::open(&monitor)?;
        Self::start(dup, monitor, config)
    }

    fn start(
        mut dup: Duplicator,
        monitor: WinMonitor,
        config: &CaptureConfig,
    ) -> Result<Self, VideoError> {
        dup.duplicate().map_err(|hr| {
            VideoError::CaptureUnavailable(format!("DuplicateOutput failed (hr=0x{hr:08X})"))
        })?;
        let mut capturer = Self {
            size: (monitor.width, monitor.height),
            gpu: config.allow_gpu && dup.can_compose(),
            gpu_wanted: config.allow_gpu,
            monitor,
            dup,
            pacer: FramePacer::new(config.fps.min(120)),
            rotation: Rotation::None,
            damage: Damage::default(),
            pointer: Pointer::default(),
            recovery: Recovery::default(),
            pool: None,
            uploaded: 0,
            turned: Vec::new(),
            cost: Throughput::default(),
        };
        if !capturer.gpu {
            capturer.measure()?;
        }
        Ok(capturer)
    }

    /// Time the way through CPU memory with an empty picture, before anybody relies on the rate.
    fn measure(&mut self) -> Result<(), VideoError> {
        self.cost.clear();
        let (w, h) = self.size;
        self.dup.prepare(w, h)?;
        let mut buffer = vec![0; w as usize * h as usize * 4];
        for _ in 0..3 {
            let start = Instant::now();
            // Otherwise it would reuse the picture it has read before.
            self.dup.prepare(w, h)?;
            self.dup.read(&mut buffer)?;
            self.cost.add(start.elapsed());
        }
        Ok(())
    }

    fn update_monitor(&mut self) {
        if let Some(monitor) = self.monitor.current() {
            self.monitor = monitor;
        }
    }

    /// Try to get duplication running again.
    fn restart(&mut self, reopen: bool) {
        if reopen {
            match Duplicator::open(&self.monitor) {
                Ok(dup) => {
                    self.dup = dup;
                    self.gpu = self.gpu_wanted && self.dup.can_compose();
                    self.pool = None;
                    self.uploaded = 0;
                    // The old picture went with the old device.
                    self.damage = self.damage.without_image();
                }
                Err(err) => {
                    tracing::debug!(%err, "display not available yet");
                    self.recovery.failed(Instant::now(), 0);
                    return;
                }
            }
        }
        match self.dup.duplicate() {
            Ok(()) => {
                tracing::info!("desktop duplication restarted");
                self.pointer.forget_position();
                self.update_monitor();
                self.recovery.restarted();
            }
            Err(hr) => self.recovery.failed(Instant::now(), hr),
        }
    }

    fn take_in(&mut self, event: &Event) {
        let now = Instant::now();
        let ago = |us: i64| {
            let age = Duration::from_micros(u64::try_from(us).unwrap_or(0).min(1_000_000));
            now.checked_sub(age).unwrap_or(now)
        };
        if event.image != 0 {
            let size = (event.width.max(1) as u32, event.height.max(1) as u32);
            if size != self.size {
                self.size = size;
                self.cost.clear();
            }
            self.rotation = Rotation::from_dxgi(event.rotation);
            self.damage.image(ago(event.image_age_us));
        }
        if event.pointer != 0 {
            let visible = event.pointer_visible != 0;
            self.pointer
                .moved(visible, event.pointer_x, event.pointer_y);
            self.damage.pointer(ago(event.pointer_age_us));
        }
        if event.shape_bytes > 0 {
            self.pointer.reshaped(self.dup.shape(event.shape_bytes));
            self.damage.pointer(now);
        }
    }

    fn placed(&self) -> Option<Placed> {
        self.pointer.placed(self.size.0, self.size.1)
    }

    /// The current picture. `Ok(None)` if all textures are in use.
    fn deliver(&mut self, storage: &mut Vec<u8>) -> Result<Option<CapturedFrame>, VideoError> {
        let at = self.placed();
        let mut frame = if self.gpu {
            match self.draw_on_gpu(at) {
                Ok(Some(frame)) => frame,
                Ok(None) => return Ok(None),
                Err(err) if self.dup.device_lost() => return Err(err),
                Err(err) => {
                    tracing::warn!(%err, "GPU frames failed; capturing through CPU memory");
                    self.gpu = false;
                    self.pool = None;
                    self.read_to_cpu(at, storage)?
                }
            }
        } else {
            self.read_to_cpu(at, storage)?
        };
        frame.captured_at = self.damage.delivered(at, Instant::now());
        Ok(Some(frame))
    }

    fn draw_on_gpu(&mut self, at: Option<Placed>) -> Result<Option<CapturedFrame>, VideoError> {
        let (w, h) = self.size;
        let device = self.dup.device();
        if self.pool.as_ref().is_none_or(|p| !p.fits(device, w, h)) {
            // Justification: the duplicator keeps its device alive during the call.
            #[allow(unsafe_code)]
            let device = unsafe { ComRef::from_borrowed(device) };
            self.pool = device.map(|device| TexturePool::new(device, w, h, POOL_SIZE));
        }
        let Some(pool) = &mut self.pool else {
            return Err(VideoError::CaptureFailed("no graphics device".into()));
        };
        let Some(blank) = pool.take()? else {
            return Ok(None);
        };
        if let Some((image, shape)) = self.pointer.image()
            && at.is_some()
            && shape != self.uploaded
        {
            self.dup.set_pointer(image)?;
            self.uploaded = shape;
        }
        self.dup.compose(blank.raw_texture(), at)?;
        Ok(Some(CapturedFrame::gpu(w, h, blank.finish())))
    }

    fn read_to_cpu(
        &mut self,
        at: Option<Placed>,
        storage: &mut Vec<u8>,
    ) -> Result<CapturedFrame, VideoError> {
        let start = Instant::now();
        let (w, h) = self.size;
        let stride = w as usize * 4;
        storage.resize(stride * h as usize, 0);
        if self.rotation == Rotation::None {
            self.dup.read(storage)?;
        } else {
            self.turned.resize(storage.len(), 0);
            self.dup.read(&mut self.turned)?;
            upright(&self.turned, storage, w, h, self.rotation);
        }
        if let (Some(at), Some((image, _))) = (at, self.pointer.image()) {
            cursor::blend(storage, stride, w, h, at.x, at.y, image);
        }
        self.cost.add(start.elapsed());
        Ok(CapturedFrame::cpu(
            w,
            h,
            stride,
            PixelFormat::Bgra,
            std::mem::take(storage),
        ))
    }
}

impl ScreenCapturer for DxgiScreenCapturer {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            width: self.size.0,
            height: self.size.1,
            ..self.monitor.source()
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
        let deadline = Instant::now() + timeout;
        // Windows collects changes in the meantime, so the next acquire returns the newest image.
        if !self.pacer.wait(timeout) {
            return Ok(None);
        }
        loop {
            let now = Instant::now();
            let left = deadline.saturating_duration_since(now);
            match self.recovery.next(now) {
                Next::Capture => {
                    let due = self.damage.frame_due(self.placed());
                    // A frame that is still due only waits for a free texture.
                    let wait = if due { Duration::ZERO } else { left };
                    match self.dup.acquire(wait) {
                        Ok(event) => {
                            self.recovery.healthy();
                            if let Some(event) = event {
                                self.take_in(&event);
                            }
                        }
                        Err(hr) => {
                            tracing::debug!("desktop duplication ended (hr=0x{hr:08X})");
                            self.recovery.failed(Instant::now(), hr);
                            continue;
                        }
                    }
                    if self.damage.frame_due(self.placed()) {
                        match self.deliver(storage) {
                            Ok(Some(frame)) => return Ok(Some(frame)),
                            Ok(None) => std::thread::sleep(POOL_POLL.min(left)),
                            // The next acquire reports the lost device, and it gets replaced.
                            Err(_) if self.dup.device_lost() => {
                                self.recovery.failed(Instant::now(), DEVICE_REMOVED);
                            }
                            Err(err) => return Err(err),
                        }
                    }
                }
                Next::Wait(time) => std::thread::sleep(time.min(left)),
                Next::Duplicate => self.restart(false),
                Next::Reopen => self.restart(true),
                Next::GiveUp => {
                    return Err(VideoError::CaptureFailed(format!(
                        "desktop duplication did not come back (hr=0x{:08X})",
                        self.recovery.last_error()
                    )));
                }
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
        }
    }

    fn max_fps(&self) -> Option<u8> {
        if self.gpu {
            // Copy and pointer take a fraction of a millisecond of GPU time.
            Throughput::default().max_fps(self.monitor.refresh_hz)
        } else {
            self.cost.max_fps(self.monitor.refresh_hz)
        }
    }

    fn set_gpu_frames(&mut self, allow: bool) {
        self.gpu_wanted = allow;
        self.gpu = allow && self.dup.can_compose();
        if !self.gpu {
            self.pool = None;
        }
    }
}

/// `DXGI_ERROR_DEVICE_REMOVED`
const DEVICE_REMOVED: u32 = 0x887A_0005;

#[cfg(test)]
#[path = "windows_dxgi_fake.rs"]
mod fake;
#[cfg(test)]
#[path = "windows_dxgi_tests.rs"]
mod tests;
