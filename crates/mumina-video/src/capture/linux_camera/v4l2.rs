//! Single-planar V4L2. The C boundary only translates kernel ioctl structures.
//! A dequeued mapping is borrowed until its guard puts it back on the queue.
#![allow(unsafe_code)] // ioctl/mmap/poll boundary, with exclusive ownership of every mapping.
use super::{Mode, supported};
use crate::VideoError;
use std::fs::{File, OpenOptions};
use std::os::{fd::AsRawFd, unix::fs::OpenOptionsExt};
use std::time::{Duration, Instant};
use std::{io, path::Path, ptr::NonNull};

unsafe extern "C" {
    fn mvc_query(fd: i32, name: *mut u8) -> i32;
    fn mvc_format(fd: i32, idx: u32, code: *mut u32) -> i32;
    fn mvc_size(fd: i32, idx: u32, code: u32, w: *mut u32, h: *mut u32) -> i32;
    fn mvc_interval(fd: i32, idx: u32, mode: *mut Mode) -> i32;
    fn mvc_set(fd: i32, mode: *mut Mode) -> i32;
    fn mvc_buffers(fd: i32) -> i32;
    fn mvc_query_buf(fd: i32, idx: u32, offset: *mut u32, len: *mut u32) -> i32;
    fn mvc_queue(fd: i32, idx: u32) -> i32;
    fn mvc_dequeue(fd: i32, idx: *mut u32, used: *mut u32) -> i32;
    fn mvc_stream(fd: i32, start: i32) -> i32;
}
fn failure(e: io::Error) -> VideoError {
    if matches!(e.raw_os_error(), Some(libc::ENODEV | libc::ENXIO)) {
        disconnected()
    } else {
        VideoError::CaptureFailed(format!("V4L2 camera: {e}"))
    }
}
fn disconnected() -> VideoError {
    VideoError::CaptureFailed("camera was disconnected".into())
}
fn check(rc: i32) -> Result<(), VideoError> {
    if rc < 0 {
        Err(failure(io::Error::last_os_error()))
    } else {
        Ok(())
    }
}
pub(super) struct Device {
    file: File,
    pub name: String,
    codes: Vec<u32>,
}
impl Device {
    pub fn open(path: &Path) -> Result<Self, VideoError> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(path)
            .map_err(failure)?;
        let fd = file.as_raw_fd();
        let mut name = [0u8; 32];
        let mut codes = vec![];
        // SAFETY: fd stays open and the card buffer fits the kernel's 32-byte field.
        unsafe {
            let rc = mvc_query(fd, name.as_mut_ptr());
            check(rc)?;
            if rc == 1 {
                for i in 0..256 {
                    let mut code = 0;
                    if mvc_format(fd, i, &mut code) < 0 {
                        break;
                    }
                    if supported(code) {
                        codes.push(code);
                    }
                }
            }
        }
        if codes.is_empty() {
            return Err(VideoError::CaptureUnavailable(
                "No supported streaming camera format".into(),
            ));
        }
        let end = name.iter().position(|&n| n == 0).unwrap_or(32);
        Ok(Self {
            file,
            name: String::from_utf8_lossy(&name[..end]).into_owned(),
            codes,
        })
    }
    pub fn modes(&self, w: u32, h: u32, fps: u32) -> Vec<Mode> {
        let fd = self.file.as_raw_fd();
        let mut modes = Vec::new();
        for &code in &self.codes {
            for i in 0..256 {
                let mut m = Mode {
                    code,
                    w,
                    h,
                    num: 1,
                    den: fps,
                    ..Mode::default()
                };
                // SAFETY: live descriptor and initialized out-parameters. Enumerations
                // are bounded even if a driver fails to terminate a stepwise range.
                let rc = unsafe { mvc_size(fd, i, code, &mut m.w, &mut m.h) };
                if rc < 0 && i != 0 {
                    break;
                }
                if m.valid() {
                    for j in 0..256 {
                        // SAFETY: C updates only the interval fields of this mode.
                        let interval = unsafe { mvc_interval(fd, j, &mut m) };
                        if interval < 0 {
                            if j == 0 {
                                modes.push(m);
                            }
                            break;
                        }
                        if m.num != 0 && m.den != 0 {
                            if interval > 0 && m.fps() >= fps {
                                m.num = 1;
                                m.den = fps;
                            }
                            modes.push(m);
                        }
                        if interval > 0 {
                            break;
                        }
                    }
                }
                if rc != 0 {
                    break;
                }
            }
        }
        modes
    }
    pub fn start(self, mut mode: Mode) -> Result<(Stream, Mode), VideoError> {
        let mut stream = Stream {
            file: self.file,
            maps: Vec::new(),
            started: false,
            queue_error: None,
        };
        let fd = stream.file.as_raw_fd();
        // SAFETY: fd stays open through streamoff. QUERYBUF supplies the offset
        // and length; each successful mmap is immediately owned by a Mapping.
        unsafe {
            check(mvc_set(fd, &mut mode))?;
            if !mode.valid() {
                return Err(VideoError::CaptureFailed(
                    "unsupported negotiated webcam format".into(),
                ));
            }
            let count = mvc_buffers(fd);
            check(count)?;
            if !(1..=64).contains(&count) {
                return Err(VideoError::CaptureFailed(
                    "invalid camera buffer count".into(),
                ));
            }
            for i in 0..count.unsigned_abs() {
                let (mut offset, mut len) = (0, 0);
                check(mvc_query_buf(fd, i, &mut offset, &mut len))?;
                let len = len as usize;
                let addr = libc::mmap(
                    std::ptr::null_mut(),
                    len,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    fd,
                    offset.into(),
                );
                if addr == libc::MAP_FAILED {
                    return Err(failure(io::Error::last_os_error()));
                }
                let Some(addr) = NonNull::new(addr) else {
                    libc::munmap(addr, len);
                    return Err(VideoError::CaptureFailed("null camera mapping".into()));
                };
                stream.maps.push(Mapping { addr, len });
                check(mvc_queue(fd, i))?;
            }
            check(mvc_stream(fd, 1))?;
        }
        stream.started = true;
        Ok((stream, mode))
    }
}
struct Mapping {
    addr: NonNull<libc::c_void>,
    len: usize,
}
// SAFETY: mappings move only with the stream and are read only between DQBUF and QBUF.
unsafe impl Send for Mapping {}
impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: this mapping came from mmap and is unmapped exactly once.
        unsafe {
            libc::munmap(self.addr.as_ptr(), self.len);
        }
    }
}
pub(super) struct Stream {
    maps: Vec<Mapping>,
    file: File,
    started: bool,
    queue_error: Option<VideoError>,
}
impl Drop for Stream {
    fn drop(&mut self) {
        if self.started {
            // SAFETY: stop DMA before the mappings and descriptor are dropped.
            unsafe {
                mvc_stream(self.file.as_raw_fd(), 0);
            }
        }
    }
}
struct Dequeued<'a> {
    stream: &'a mut Stream,
    index: u32,
}
impl Drop for Dequeued<'_> {
    fn drop(&mut self) {
        // SAFETY: DQBUF returned this index and the stream is exclusively borrowed.
        self.stream.queue_error =
            check(unsafe { mvc_queue(self.stream.file.as_raw_fd(), self.index) }).err();
    }
}
impl Stream {
    pub fn read<T>(
        &mut self,
        timeout: Duration,
        decode: impl FnOnce(&[u8]) -> Result<T, VideoError>,
    ) -> Result<Option<T>, VideoError> {
        if let Some(err) = self.queue_error.take() {
            return Err(err);
        }
        let start = Instant::now();
        let mut p = libc::pollfd {
            fd: self.file.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        loop {
            let ms = i32::try_from(timeout.saturating_sub(start.elapsed()).as_millis())
                .unwrap_or(i32::MAX);
            // SAFETY: one live poll descriptor.
            let rc = unsafe { libc::poll(&mut p, 1, ms) };
            if rc == 0 {
                return Ok(None);
            }
            if rc < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted && start.elapsed() < timeout {
                    continue;
                }
                return Err(failure(e));
            }
            if p.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                return Err(disconnected());
            }
            break;
        }
        let (mut index, mut used) = (0, 0);
        // SAFETY: both outputs are live u32s.
        let rc = unsafe { mvc_dequeue(p.fd, &mut index, &mut used) };
        if rc < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::WouldBlock {
                return Ok(None);
            }
            return Err(failure(e));
        }
        let guard = Dequeued {
            stream: self,
            index,
        };
        if rc != 0 {
            return Ok(None);
        }
        let map = guard
            .stream
            .maps
            .get(index as usize)
            .filter(|m| used as usize <= m.len)
            .ok_or_else(|| VideoError::CaptureFailed("invalid V4L2 buffer".into()))?;
        // SAFETY: checked length and the kernel cannot reuse this buffer until
        // the guard drops after decode. The callback cannot return a borrowed slice.
        let bytes = unsafe { std::slice::from_raw_parts(map.addr.as_ptr().cast(), used as usize) };
        decode(bytes).map(Some)
    }
}
