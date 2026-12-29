//! The newest picture of one viewer on its way from the viewer's thread to the UI thread.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mumina_client_core::GpuSurface;

use super::{Route, SharedRoute, Support};

/// How long to wait for the UI thread to make buffers. A hidden window does not make any.
const BUFFER_WAIT: Duration = Duration::from_secs(1);

/// Which picture it is, and its size in the stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub counter: u64,
    pub width: u16,
    pub height: u16,
}

pub(super) enum Content {
    Surface(GpuSurface),
    /// NV12, tightly packed at the start of the buffer.
    Staged(Mapped),
}

pub(super) struct Picture {
    pub shown: Shown,
    pub content: Content,
}

/// An OpenGL buffer that is mapped for writing. Only the UI thread makes and unmaps them, and
/// whoever has the `Mapped` is the only one to touch the memory.
pub(super) struct Mapped {
    pub buffer: glow::Buffer,
    pub memory: NonNull<u8>,
    pub len: usize,
}

// SAFETY: the memory may be written from any thread while the buffer is mapped, and it stays
// mapped as long as the value exists (`Feed::take_buffers` waits for a running copy).
unsafe impl Send for Mapped {}

#[derive(Default)]
struct Inner {
    /// Replaced by newer ones until the UI thread takes it.
    next: Option<Picture>,
    free: Vec<Mapped>,
    /// Buffers the viewer's thread is writing to.
    copying: usize,
    /// Buffer size the viewer's thread waits for. 0 = none.
    wanted: usize,
}

/// Shared by the viewer's thread, which puts pictures in, and [`super::VideoGl`].
pub struct Feed {
    inner: Mutex<Inner>,
    changed: Condvar,
    /// Best route that has not failed for this viewer.
    limit: SharedRoute,
    /// Size on the screen in pixels: width in the upper half, height in the lower.
    tile: AtomicU64,
    repeat: AtomicBool,
    closed: AtomicBool,
    nudge: tokio::sync::Notify,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Feed {
    /// `wake` makes the window draw soon. It is called from the viewer's thread.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            inner: Mutex::default(),
            changed: Condvar::new(),
            limit: SharedRoute::new(Route::Surface),
            tile: AtomicU64::new(0),
            repeat: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            nudge: tokio::sync::Notify::new(),
            wake: Box::new(wake),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the next picture should be.
    pub fn route(&self, support: &Support) -> Route {
        support.best().min(self.limit.get())
    }

    /// Something better than `route` failed, so don't try it again for this viewer.
    pub fn limit(&self, route: Route) {
        self.limit.set(route.min(self.limit.get()));
        self.repeat();
    }

    /// Size on the screen in pixels, (0, 0) until it is known.
    pub fn tile(&self) -> (u32, u32) {
        let tile = self.tile.load(Ordering::Acquire);
        ((tile >> 32) as u32, tile as u32)
    }

    pub fn set_tile(&self, (width, height): (u32, u32)) {
        let tile = u64::from(width) << 32 | u64::from(height);
        if self.tile.swap(tile, Ordering::AcqRel) != tile {
            self.repeat();
        }
    }

    /// Bring the last picture once more: the tile, the route or the context is another one.
    pub fn repeat(&self) {
        self.repeat.store(true, Ordering::Release);
        self.nudge.notify_one();
    }

    /// Whether [`Self::repeat`] was called since the last call.
    pub fn take_repeat(&self) -> bool {
        self.repeat.swap(false, Ordering::AcqRel)
    }

    /// Returns after [`Self::repeat`] or [`Self::close`].
    pub async fn nudged(&self) {
        self.nudge.notified().await;
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Nobody looks any more. The viewer's thread ends soon.
    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.nudge.notify_one();
        let next = {
            let mut inner = self.lock();
            // Buffers stay until `VideoGl` deletes them.
            inner
                .next
                .take_if(|p| matches!(p.content, Content::Surface(_)))
        };
        drop(next);
        self.changed.notify_all();
    }

    pub fn wake(&self) {
        (self.wake)();
    }

    /// Show `surface` next.
    pub fn put_surface(&self, shown: Shown, surface: GpuSurface) {
        let picture = Picture {
            shown,
            content: Content::Surface(surface),
        };
        self.put(self.lock(), picture);
    }

    fn put(&self, mut inner: MutexGuard<'_, Inner>, picture: Picture) {
        let old = match inner.next.replace(picture) {
            Some(Picture {
                content: Content::Staged(buffer),
                ..
            }) => {
                inner.free.push(buffer);
                None
            }
            old => old,
        };
        drop(inner);
        // May free GPU memory, so not under the lock.
        drop(old);
        self.wake();
    }

    /// Show NV12 `pixels` next. Copies them here, so call it from the viewer's own thread.
    /// `false`: the window made no buffer to copy to, probably because it is hidden.
    pub fn put_bytes(&self, shown: Shown, pixels: &[u8]) -> bool {
        let Some(buffer) = self.free_buffer(pixels.len()) else {
            return false;
        };
        // SAFETY: this thread owns the mapped memory, which is at least `pixels.len()` long and
        // no Rust memory, so nothing overlaps.
        unsafe {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), buffer.memory.as_ptr(), pixels.len());
        }
        let picture = Picture {
            shown,
            content: Content::Staged(buffer),
        };
        // In one step, or `take_buffers` could miss the buffer.
        let mut inner = self.lock();
        inner.copying -= 1;
        self.put(inner, picture);
        self.changed.notify_all();
        true
    }

    fn free_buffer(&self, len: usize) -> Option<Mapped> {
        let deadline = Instant::now() + BUFFER_WAIT;
        let mut inner = self.lock();
        while !self.is_closed() {
            if let Some(at) = inner.free.iter().position(|b| b.len >= len) {
                inner.wanted = 0;
                inner.copying += 1;
                return Some(inner.free.swap_remove(at));
            }
            let left = deadline.checked_duration_since(Instant::now())?;
            inner.wanted = len;
            self.wake();
            inner = self
                .changed
                .wait_timeout(inner, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        None
    }

    /// Whether the UI thread has something to do for this viewer.
    pub(super) fn has_work(&self) -> bool {
        let inner = self.lock();
        inner.next.is_some() || inner.wanted > 0
    }

    pub(super) fn take(&self) -> Option<Picture> {
        self.lock().next.take()
    }

    /// Buffer size that is missing.
    pub(super) fn wanted(&self) -> Option<usize> {
        let wanted = self.lock().wanted;
        (wanted > 0).then_some(wanted)
    }

    /// A buffer that may be written.
    pub(super) fn give(&self, buffer: Mapped) {
        let mut inner = self.lock();
        inner.wanted = 0;
        inner.free.push(buffer);
        drop(inner);
        self.changed.notify_all();
    }

    /// Take back all buffers, waiting for a copy that is just running.
    pub(super) fn take_buffers(&self) -> Vec<Mapped> {
        let mut inner = self.lock();
        loop {
            let mut buffers = std::mem::take(&mut inner.free);
            if let Some(Picture {
                content: Content::Staged(buffer),
                ..
            }) = inner
                .next
                .take_if(|p| matches!(p.content, Content::Staged(_)))
            {
                buffers.push(buffer);
            }
            if inner.copying == 0 {
                return buffers;
            }
            inner.free = buffers;
            inner = self
                .changed
                .wait(inner)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}
