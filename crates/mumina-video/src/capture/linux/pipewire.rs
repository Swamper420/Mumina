//! One PipeWire video stream: pictures on the GPU or in shared memory, and the pointer where the
//! desktop sends it separately.
// Justification: FFI to `csrc/mumina_pipewire.c`, which locks its own state. The stream is freed
// after everything that refers to it, because each of those holds an `Arc` of it.
#![allow(unsafe_code)]

use std::ffi::{c_char, c_int, c_void};
use std::os::fd::{FromRawFd, IntoRawFd, OwnedFd};
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tracing::{debug, info, warn};

use crate::capture::cursor::{self, CursorImage};
use crate::capture::pace::FramePacer;
use crate::gl::{Converter, MODIFIER_INVALID};
use crate::gpu::{DmaBuf, DmaBufPlane, PointerOverlay, with_converter};
use crate::{CapturedFrame, GpuSurface, PixelFormat, VideoError};

/// A picture nobody asked for is still what the screen shows, so it does not get older than this.
const MAX_AGE: Duration = Duration::from_millis(100);
/// The encoder's last picture, the waiting one, ours, and one or two for the desktop to draw into.
const MIN_GPU_BUFFERS: u32 = 5;
const ERR_LEN: usize = 256;

#[repr(C)]
struct MpwLayouts {
    fourcc: u32,
    n_modifiers: u32,
    modifiers: *const u64,
}

#[repr(C)]
struct MpwPicture {
    handle: *mut c_void,
    width: u32,
    height: u32,
    fourcc: u32,
    n_planes: u32,
    fds: [i32; 4],
    offsets: [u32; 4],
    strides: [u32; 4],
    modifier: u64,
    crop_x: u32,
    crop_y: u32,
    crop_w: u32,
    crop_h: u32,
    age_ns: u64,
    pool: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MpwCursor {
    visible: i32,
    x: i32,
    y: i32,
    hot_x: i32,
    hot_y: i32,
    serial: u32,
    width: u32,
    height: u32,
}

#[repr(C)]
struct Mpw {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn mpw_open(
        fd: c_int,
        node: u32,
        fps: u32,
        layouts: *const MpwLayouts,
        n_layouts: u32,
        err: *mut c_char,
        errlen: usize,
    ) -> *mut Mpw;
    fn mpw_stop(s: *mut Mpw);
    fn mpw_free(s: *mut Mpw);
    fn mpw_format(s: *mut Mpw, width: *mut u32, height: *mut u32, dmabuf: *mut i32) -> c_int;
    fn mpw_wait(
        s: *mut Mpw,
        timeout_ns: u64,
        out: *mut MpwPicture,
        cursor: *mut MpwCursor,
        err: *mut c_char,
        errlen: usize,
    ) -> c_int;
    fn mpw_cursor_image(s: *mut Mpw, serial: u32, dst: *mut u8, len: usize) -> c_int;
    fn mpw_copy(s: *mut Mpw, picture: *const MpwPicture, dst: *mut u8, len: usize) -> c_int;
    fn mpw_release(s: *mut Mpw, handle: *mut c_void);
    fn mpw_allow_dmabuf(s: *mut Mpw, allow: c_int);
}

struct Raw(NonNull<Mpw>);

// SAFETY: every function locks PipeWire's thread loop before touching anything.
unsafe impl Send for Raw {}
// SAFETY: as above.
unsafe impl Sync for Raw {}

impl Raw {
    fn ptr(&self) -> *mut Mpw {
        self.0.as_ptr()
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        // SAFETY: nothing else refers to it any more.
        unsafe { mpw_free(self.ptr()) }
    }
}

/// A picture that the desktop can't draw into until this is dropped.
struct Held {
    raw: Arc<Raw>,
    picture: MpwPicture,
    /// Descriptors of the planes, our own.
    fds: Vec<OwnedFd>,
}

// SAFETY: the handle is only passed to functions that take the lock.
unsafe impl Send for Held {}
// SAFETY: as above.
unsafe impl Sync for Held {}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: the handle came from `mpw_wait` and is released once.
        unsafe { mpw_release(self.raw.ptr(), self.picture.handle) }
    }
}

impl Held {
    /// The picture as a surface with `pointer` on top.
    fn surface(self: &Arc<Self>, pointer: Option<PointerOverlay>) -> Option<GpuSurface> {
        let p = &self.picture;
        let fds: Result<Vec<_>, _> = self.fds.iter().map(OwnedFd::try_clone).collect();
        let planes = (0..self.fds.len()).map(|i| DmaBufPlane {
            fd: i,
            offset: p.offsets[i],
            stride: p.strides[i],
        });
        Some(GpuSurface::DmaBuf(Arc::new(DmaBuf {
            width: p.width,
            height: p.height,
            fourcc: p.fourcc,
            modifier: p.modifier,
            fds: fds.ok()?,
            planes: planes.collect(),
            crop: Some((p.crop_x, p.crop_y, p.crop_w, p.crop_h)),
            pointer,
            release: Some(Box::new(Arc::clone(self))),
        })))
    }
}

/// The last picture without the pointer, for when only that moves.
enum Clean {
    Gpu(Arc<Held>),
    /// Tightly packed BGRA.
    Cpu(Vec<u8>),
}

struct Picture {
    clean: Clean,
    width: u32,
    height: u32,
    /// Top left corner of the picture in the desktop's buffer.
    origin: (u32, u32),
}

pub(super) struct Stream {
    raw: Arc<Raw>,
    pacer: FramePacer,
    /// Size of the newest picture, or what was agreed on before the first.
    size: (u32, u32),
    gpu_allowed: bool,
    /// Pictures on the GPU turned out to be of no use.
    gpu_failed: bool,
    gpu_checked: bool,
    last: Option<Picture>,
    cursor: MpwCursor,
    cursor_image: Option<Arc<CursorImage>>,
    /// The first picture, taken while opening.
    first: Option<CapturedFrame>,
}

fn read_error(err: &[u8]) -> String {
    let end = err.iter().position(|b| *b == 0).unwrap_or(err.len());
    String::from_utf8_lossy(&err[..end]).into_owned()
}

/// The layouts this GPU reads, for each pixel format.
fn gpu_layouts() -> Vec<(u32, Vec<u64>)> {
    let found = with_converter(|gpu: &mut Converter| {
        Ok([b"XR24", b"AR24", b"XB24", b"AB24"].map(|name| {
            let fourcc = u32::from_le_bytes(*name);
            let mut modifiers = gpu.modifiers(fourcc);
            if !modifiers.is_empty() && !modifiers.contains(&MODIFIER_INVALID) {
                modifiers.push(MODIFIER_INVALID);
            }
            (fourcc, modifiers)
        }))
    });
    match found {
        Ok(layouts) => layouts.into_iter().filter(|(_, m)| !m.is_empty()).collect(),
        Err(err) => {
            info!(error = %err, "capturing through shared memory");
            Vec::new()
        }
    }
}

impl Stream {
    /// Receive `node` from the PipeWire server behind `fd`, and wait until its size is known.
    pub(super) fn open(
        fd: impl IntoRawFd,
        node: u32,
        fps: u8,
        allow_gpu: bool,
        timeout: Duration,
    ) -> Result<Self, VideoError> {
        let layouts = if allow_gpu { gpu_layouts() } else { Vec::new() };
        let c_layouts: Vec<_> = layouts
            .iter()
            .map(|(fourcc, modifiers)| MpwLayouts {
                fourcc: *fourcc,
                n_modifiers: modifiers.len() as u32,
                modifiers: modifiers.as_ptr(),
            })
            .collect();
        let mut err = [0u8; ERR_LEN];
        // SAFETY: the layouts and what they point to outlive the call, which copies them. The
        // descriptor changes owner.
        let raw = unsafe {
            mpw_open(
                fd.into_raw_fd(),
                node,
                u32::from(fps),
                c_layouts.as_ptr(),
                c_layouts.len() as u32,
                err.as_mut_ptr().cast(),
                ERR_LEN,
            )
        };
        let Some(raw) = NonNull::new(raw) else {
            return Err(VideoError::CaptureUnavailable(read_error(&err)));
        };
        let mut this = Self {
            raw: Arc::new(Raw(raw)),
            pacer: FramePacer::new(fps),
            size: (0, 0),
            gpu_allowed: !layouts.is_empty(),
            gpu_failed: false,
            gpu_checked: false,
            last: None,
            cursor: MpwCursor::default(),
            cursor_image: None,
            first: None,
        };
        // The first picture tells the real size: a window is often only a part of the buffer.
        this.first = this.next(timeout, &mut Vec::new())?;
        if this.first.is_none() && this.gpu_failed {
            this.first = this.next(timeout, &mut Vec::new())?;
        }
        if this.first.is_none() {
            let (mut w, mut h, mut gpu) = (0, 0, 0);
            // SAFETY: a live stream and valid out-pointers.
            if unsafe { mpw_format(this.raw.ptr(), &mut w, &mut h, &mut gpu) } == 0 {
                return Err(VideoError::CaptureFailed(
                    "the desktop did not start the screen stream".into(),
                ));
            }
            this.size = (w, h);
        }
        debug!(size = ?this.size, "receiving a PipeWire stream");
        Ok(this)
    }

    pub(super) const fn size(&self) -> (u32, u32) {
        self.size
    }

    pub(super) fn set_gpu_frames(&mut self, allow: bool) {
        if allow == self.gpu_allowed || (allow && self.gpu_failed) {
            return;
        }
        self.gpu_allowed = allow;
        // SAFETY: a live stream.
        unsafe { mpw_allow_dmabuf(self.raw.ptr(), c_int::from(allow)) };
    }

    /// The next picture, at most as many per second as asked for. `storage` is taken for pictures
    /// in CPU memory.
    pub(super) fn next(
        &mut self,
        timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        if let Some(first) = self.first.take() {
            return Ok(Some(first));
        }
        let deadline = Instant::now() + timeout;
        // Waiting before taking a picture leaves the newest one, not the oldest.
        if !self.pacer.wait_for_push(timeout) {
            return Ok(None);
        }
        let mut picture = std::mem::MaybeUninit::<MpwPicture>::zeroed();
        let mut cursor = MpwCursor::default();
        let mut err = [0u8; ERR_LEN];
        let left = deadline.saturating_duration_since(Instant::now());
        // SAFETY: a live stream and valid out-pointers.
        let got = unsafe {
            mpw_wait(
                self.raw.ptr(),
                left.as_nanos() as u64,
                picture.as_mut_ptr(),
                &mut cursor,
                err.as_mut_ptr().cast(),
                ERR_LEN,
            )
        };
        if got < 0 {
            return Err(VideoError::CaptureFailed(read_error(&err)));
        }
        if got == 0 {
            return Ok(None);
        }
        self.update_cursor(cursor);
        let mut age = Duration::ZERO;
        if got == 1 {
            // SAFETY: `mpw_wait` filled it in.
            let picture = unsafe { picture.assume_init() };
            age = Duration::from_nanos(picture.age_ns).min(MAX_AGE);
            let fds = picture.fds[..picture.n_planes as usize]
                .iter()
                // SAFETY: `mpw_wait` duplicated them for us.
                .map(|fd| unsafe { OwnedFd::from_raw_fd(*fd) })
                .collect();
            let held = Held {
                raw: Arc::clone(&self.raw),
                picture,
                fds,
            };
            if !self.take(held) {
                return Ok(None);
            }
        }
        let Some(mut frame) = self.compose(storage)? else {
            return Ok(None);
        };
        self.pacer.took();
        frame.captured_at = Instant::now().checked_sub(age).unwrap_or(frame.captured_at);
        self.size = (frame.width, frame.height);
        Ok(Some(frame))
    }

    fn update_cursor(&mut self, cursor: MpwCursor) {
        if cursor.serial != self.cursor.serial {
            let mut pixels = vec![0; (cursor.width * cursor.height * 4) as usize];
            // SAFETY: the buffer has the length passed.
            let same = unsafe {
                mpw_cursor_image(
                    self.raw.ptr(),
                    cursor.serial,
                    pixels.as_mut_ptr(),
                    pixels.len(),
                )
            };
            if same == 0 {
                return; // Changed again already: the next call gets it.
            }
            self.cursor_image = CursorImage::from_premultiplied(
                cursor.width,
                cursor.height,
                (cursor.hot_x, cursor.hot_y),
                pixels,
            )
            .map(Arc::new);
        }
        self.cursor = cursor;
    }

    fn pointer(&self) -> Option<PointerOverlay> {
        (self.cursor.visible != 0).then_some(())?;
        Some(PointerOverlay {
            image: Arc::clone(self.cursor_image.as_ref()?),
            x: self.cursor.x,
            y: self.cursor.y,
        })
    }

    /// Make `held` the current picture. `false` if it is of no use.
    fn take(&mut self, held: Held) -> bool {
        let p = &held.picture;
        let (width, height, origin) = (p.crop_w, p.crop_h, (p.crop_x, p.crop_y));
        let clean = if held.fds.is_empty() {
            let mut pixels = match self.last.take() {
                Some(Picture {
                    clean: Clean::Cpu(old),
                    ..
                }) => old,
                _ => Vec::new(),
            };
            pixels.resize(width as usize * height as usize * 4, 0);
            // SAFETY: the buffer has the length passed.
            let ok = unsafe { mpw_copy(self.raw.ptr(), p, pixels.as_mut_ptr(), pixels.len()) };
            if ok == 0 {
                return false;
            }
            Clean::Cpu(pixels)
        } else {
            let held = Arc::new(held);
            if !self.gpu_checked {
                if !can_read(&held) {
                    warn!("can't read the desktop's pictures on the GPU; using shared memory");
                    self.set_gpu_frames(false);
                    self.gpu_failed = true;
                    return false;
                }
                info!(
                    modifier = format!("{:#x}", held.picture.modifier),
                    buffers = held.picture.pool,
                    "capturing on the GPU"
                );
                self.gpu_checked = true;
            }
            Clean::Gpu(held)
        };
        self.last = Some(Picture {
            clean,
            width,
            height,
            origin,
        });
        true
    }

    /// The current picture with the pointer.
    fn compose(&mut self, storage: &mut Vec<u8>) -> Result<Option<CapturedFrame>, VideoError> {
        let pointer = self.pointer();
        let Some(last) = &mut self.last else {
            return Ok(None);
        };
        let (width, height) = (last.width, last.height);
        match &mut last.clean {
            Clean::Gpu(held) => {
                let Some(surface) = held.surface(pointer) else {
                    return Err(VideoError::CaptureFailed("out of file descriptors".into()));
                };
                if self.gpu_allowed {
                    return Ok(Some(CapturedFrame::gpu(width, height, surface)));
                }
                // On its way out already when the desktop was asked for shared memory.
                surface.read_bgra(storage)?;
            }
            Clean::Cpu(pixels) => {
                // With the pointer in the picture already there is no need to keep a clean copy.
                if self.cursor.serial == 0 {
                    std::mem::swap(storage, pixels);
                    self.last = None;
                } else {
                    storage.clone_from(pixels);
                    if let Some(p) = pointer {
                        let (x, y) = (p.x - last.origin.0 as i32, p.y - last.origin.1 as i32);
                        let stride = width as usize * 4;
                        cursor::blend(storage, stride, width, height, x, y, &p.image);
                    }
                }
            }
        }
        Ok(Some(CapturedFrame::cpu(
            width,
            height,
            width as usize * 4,
            PixelFormat::Bgra,
            std::mem::take(storage),
        )))
    }
}

fn can_read(held: &Arc<Held>) -> bool {
    if held.picture.pool < MIN_GPU_BUFFERS {
        return false;
    }
    let Some(GpuSurface::DmaBuf(buffer)) = held.surface(None) else {
        return false;
    };
    with_converter(|gpu| Ok(gpu.can_read(&buffer))).unwrap_or(false)
}

impl Drop for Stream {
    fn drop(&mut self) {
        // Pictures that are still in use elsewhere keep the memory, but not the stream.
        // SAFETY: a live stream.
        unsafe { mpw_stop(self.raw.ptr()) };
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;

    use super::*;

    /// Watch a node of any PipeWire server, for checks by hand on a desktop of their own:
    /// `MUMINA_TEST_NODE=42 XDG_RUNTIME_DIR=... <test binary> --ignored --nocapture live_node`.
    /// `MUMINA_TEST_GPU=0` asks for shared memory, `MUMINA_TEST_OUT` writes the last picture as PPM.
    #[test]
    #[ignore = "needs a PipeWire server with a video node"]
    fn live_node() {
        let var = |name: &str| std::env::var(name).ok();
        let number = |name, default| var(name).map_or(default, |v| v.parse().expect("number"));
        let socket = std::path::PathBuf::from(var("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR"))
            .join("pipewire-0");
        let mut stream = Stream::open(
            UnixStream::connect(socket).expect("connect"),
            number("MUMINA_TEST_NODE", 0),
            number("MUMINA_TEST_FPS", 60) as u8,
            number("MUMINA_TEST_GPU", 1) != 0,
            Duration::from_secs(5),
        )
        .expect("open");
        eprintln!("size {:?}", stream.size());
        let switch = number("MUMINA_TEST_SWITCH", 0) != 0;
        let (mut storage, mut last) = (Vec::new(), None);
        for second in 0..number("MUMINA_TEST_SECONDS", 4) {
            if switch {
                stream.set_gpu_frames(second % 2 == 1);
            }
            let (start, mut gpu, mut cpu) = (Instant::now(), 0, 0);
            let (mut oldest, mut pointers) = (Duration::ZERO, 0);
            while start.elapsed() < Duration::from_secs(1) {
                let left = Duration::from_secs(1).saturating_sub(start.elapsed());
                let Some(frame) = stream.next(left, &mut storage).expect("picture") else {
                    continue;
                };
                assert_eq!((frame.width, frame.height), stream.size());
                oldest = oldest.max(frame.captured_at.elapsed());
                match &frame.surface {
                    Some(GpuSurface::DmaBuf(buffer)) => {
                        gpu += 1;
                        pointers += u32::from(buffer.pointer.is_some());
                    }
                    None => cpu += 1,
                }
                if let Some(old) = last.replace(frame) {
                    storage = old.data;
                }
            }
            eprintln!(
                "{gpu} pictures on the GPU ({pointers} with a pointer), {cpu} in memory, \
                 {oldest:?} old at most"
            );
        }
        let last: CapturedFrame = last.expect("some picture");
        let mut pixels = last.data;
        if let Some(surface) = &last.surface {
            surface.read_bgra(&mut pixels).expect("read");
        }
        drop(stream);
        if let Some(path) = var("MUMINA_TEST_OUT") {
            let mut out = format!("P6 {} {} 255\n", last.width, last.height).into_bytes();
            out.extend(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| [p[2], p[1], p[0]]),
            );
            std::fs::write(path, out).expect("write");
        }
    }
}
