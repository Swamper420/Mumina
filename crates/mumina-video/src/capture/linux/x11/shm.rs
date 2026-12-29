//! Shared memory that the X server copies pictures into.
// Justification: System V shared memory has no safe interface.
#![allow(unsafe_code)]

use std::ptr::NonNull;

use x11rb::connection::Connection;
use x11rb::protocol::shm::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use super::X11Error;

pub(super) struct Segment {
    /// The X server's name for it.
    pub id: u32,
    memory: NonNull<u8>,
    len: usize,
}

// SAFETY: owned memory that only this struct points to.
unsafe impl Send for Segment {}

impl Segment {
    /// `None` if the server runs on another machine or lacks the extension.
    pub fn new(conn: &RustConnection, len: usize) -> Option<Self> {
        conn.shm_query_version().ok()?.reply().ok()?;
        // SAFETY: plain system calls. The segment is marked for removal right after the server and
        // this process attached it, so it can't outlive them.
        let (key, memory) = unsafe {
            let key = libc::shmget(libc::IPC_PRIVATE, len, libc::IPC_CREAT | 0o600);
            if key < 0 {
                return None;
            }
            let memory = libc::shmat(key, std::ptr::null(), 0);
            if memory as isize == -1 {
                libc::shmctl(key, libc::IPC_RMID, std::ptr::null_mut());
                return None;
            }
            (key, NonNull::new(memory.cast::<u8>())?)
        };
        let mut this = Self { id: 0, memory, len };
        let attached = this.attach(conn, key as u32);
        // SAFETY: the segment created above.
        unsafe { libc::shmctl(key, libc::IPC_RMID, std::ptr::null_mut()) };
        attached.ok()?;
        Some(this)
    }

    fn attach(&mut self, conn: &RustConnection, key: u32) -> Result<(), X11Error> {
        self.id = conn.generate_id()?;
        conn.shm_attach(self.id, key, false)?.check()?;
        Ok(())
    }

    /// Only the server writes, and only while it answers a request.
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: attached memory of this length.
        unsafe { std::slice::from_raw_parts(self.memory.as_ptr(), self.len) }
    }
}

impl Drop for Segment {
    fn drop(&mut self) {
        // SAFETY: attached in `new`. The server lets go when it is told or the connection closes.
        unsafe { libc::shmdt(self.memory.as_ptr().cast()) };
    }
}
