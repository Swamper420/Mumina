//! VA-API pictures as DMA-BUFs.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::fd::{BorrowedFd, OwnedFd};

use crate::gl::FOURCC_NV12;
use crate::gpu::{DmaBuf, DmaBufPlane};

/// Mirrors `MffDmaBuf` in `csrc/mumina_ffmpeg_dmabuf.cpp`.
#[repr(C)]
pub(super) struct MffDmaBuf {
    owner: *mut c_void,
    width: i32,
    height: i32,
    modifier: u64,
    fd_count: i32,
    fds: [i32; 4],
    plane_count: i32,
    plane_fd: [i32; 4],
    plane_offset: [u32; 4],
    plane_stride: [u32; 4],
}

unsafe extern "C" {
    fn mff_dmabuf_release(owner: *mut c_void);
    fn mff_render_node() -> *const c_char;
}

/// Keeps a picture out of FFmpeg's pool until dropped.
struct Owner(*mut c_void);

// SAFETY: a frame reference of its own; FFmpeg counts references atomically, so it may be given
// back from any thread.
unsafe impl Send for Owner {}
// SAFETY: no access through a shared reference.
unsafe impl Sync for Owner {}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: handed out by the shim once and released once.
        unsafe { mff_dmabuf_release(self.0) }
    }
}

/// Run `describe`, which fills in a description and returns 1 if it did.
pub(super) fn describe(
    describe: impl FnOnce(&mut MffDmaBuf) -> c_int,
) -> Result<Option<DmaBuf>, c_int> {
    // SAFETY: a plain struct of integers and one pointer, for which zero is a valid value.
    let mut raw: MffDmaBuf = unsafe { std::mem::zeroed() };
    match describe(&mut raw) {
        1 => {}
        code if code < 0 => return Err(code),
        _ => return Ok(None),
    }
    let owner = Owner(raw.owner);
    let count = |n: i32| n.clamp(0, 4) as usize;
    let fds: Result<Vec<OwnedFd>, _> = raw.fds[..count(raw.fd_count)]
        .iter()
        // SAFETY: `owner` keeps these descriptors open.
        .map(|&fd| unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned())
        .collect();
    let Ok(fds) = fds else {
        return Ok(None);
    };
    Ok(Some(DmaBuf {
        width: raw.width as u32,
        height: raw.height as u32,
        fourcc: FOURCC_NV12,
        modifier: raw.modifier,
        fds,
        planes: (0..count(raw.plane_count))
            .map(|i| DmaBufPlane {
                fd: raw.plane_fd[i] as usize,
                offset: raw.plane_offset[i],
                stride: raw.plane_stride[i],
            })
            .collect(),
        crop: None,
        pointer: None,
        release: Some(Box::new(owner)),
    }))
}

/// Device file of the GPU that encodes and decodes.
pub(in crate::hw) fn render_node() -> Option<String> {
    // SAFETY: null or a static NUL-terminated string.
    let node = unsafe { mff_render_node() };
    (!node.is_null()).then(|| {
        // SAFETY: checked for null above.
        unsafe { CStr::from_ptr(node) }
            .to_string_lossy()
            .into_owned()
    })
}
