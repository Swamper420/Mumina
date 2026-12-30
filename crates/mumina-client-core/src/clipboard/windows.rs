//! Win32 clipboard. Only one program (and one thread) can have the clipboard open at a time, so
//! every access retries for a while, copies the data out and closes it before any slow work.

use std::os::windows::ffi::OsStringExt as _;
use std::path::PathBuf;
use std::time::Duration;

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};

use super::{
    ClipboardAttachment, ClipboardError, MAX_CLIPBOARD_IMAGE_BYTES, dib, text_beats_picture,
};

/// How often to try to open the clipboard, `OPEN_PAUSE` apart: off the UI thread there is time to
/// wait for a clipboard manager or a remote desktop session to let go of it.
const WORKER_ATTEMPTS: u32 = 30;
const UI_ATTEMPTS: u32 = 4;
const OPEN_PAUSE: Duration = Duration::from_millis(10);

/// A screenshot arrives uncompressed: 8K at 32 bits per pixel, and some room.
const MAX_DIB_BYTES: usize = 256 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub(super) fn read_attachment() -> Result<Option<ClipboardAttachment>, ClipboardError> {
    let clipboard = Clipboard::open(WORKER_ATTEMPTS)?;
    let files = clipboard.files();
    if !files.is_empty() {
        return Ok(Some(ClipboardAttachment::Files(files)));
    }
    let png = match clipboard.bytes(png_format(), MAX_CLIPBOARD_IMAGE_BYTES)? {
        Some(png) if png.starts_with(PNG_SIGNATURE) => png,
        _ => {
            let Some(bitmap) = clipboard.bytes(u32::from(CF_DIB), MAX_DIB_BYTES)? else {
                return Ok(None);
            };
            drop(clipboard); // Encoding takes a while; let other programs copy meanwhile.
            dib::to_png(&bitmap).ok_or(ClipboardError::ImageUnreadable)?
        }
    };
    ClipboardAttachment::png(png).map(Some)
}

/// Whether pasting should attach what is on the clipboard instead of inserting its text.
pub(super) fn prefers_attachment() -> bool {
    if has(u32::from(CF_HDROP)) {
        return true;
    }
    if !has(png_format()) && !has(u32::from(CF_DIB)) {
        return false;
    }
    if !has(u32::from(CF_UNICODETEXT)) {
        return true;
    }
    // Both: a picture with its address (browsers), or cells and paragraphs with a picture of them
    // (Office).
    Clipboard::open(UI_ATTEMPTS).is_ok_and(|c| !text_beats_picture(&c.text()))
}

pub(super) fn write_text(text: &str) -> Result<(), ClipboardError> {
    let units: Vec<u16> = super::windows_text(text)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let memory = Memory::holding(&units).ok_or(ClipboardError::Refused)?;
    let _clipboard = Clipboard::open(WORKER_ATTEMPTS)?;
    // SAFETY: the clipboard is open, and `memory` is a movable block with NUL-terminated UTF-16.
    #[allow(unsafe_code)]
    let stored = unsafe {
        EmptyClipboard() != 0
            && !SetClipboardData(u32::from(CF_UNICODETEXT), memory.0 as HANDLE).is_null()
    };
    if !stored {
        return Err(ClipboardError::Refused);
    }
    std::mem::forget(memory); // The clipboard owns it now.
    Ok(())
}

/// Needs no open clipboard.
fn has(format: u32) -> bool {
    // SAFETY: plain query without pointers.
    #[allow(unsafe_code)]
    unsafe {
        format != 0 && IsClipboardFormatAvailable(format) != 0
    }
}

/// The registered "PNG" format, which keeps transparency (0 if it cannot be registered).
fn png_format() -> u32 {
    let name = [u16::from(b'P'), u16::from(b'N'), u16::from(b'G'), 0];
    // SAFETY: `name` is NUL-terminated and outlives the call.
    #[allow(unsafe_code)]
    unsafe {
        RegisterClipboardFormatW(name.as_ptr())
    }
}

/// The clipboard, open until dropped.
struct Clipboard;

impl Clipboard {
    fn open(attempts: u32) -> Result<Self, ClipboardError> {
        for attempt in 0..attempts {
            if attempt > 0 {
                std::thread::sleep(OPEN_PAUSE);
            }
            // SAFETY: no preconditions; `Drop` closes it.
            #[allow(unsafe_code)]
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                return Ok(Self);
            }
        }
        Err(ClipboardError::Busy)
    }

    /// Every file copied in Explorer.
    fn files(&self) -> Vec<PathBuf> {
        if !has(u32::from(CF_HDROP)) {
            return Vec::new();
        }
        // SAFETY: the clipboard is open, so its handle stays valid. `DragQueryFileW` writes at
        // most the given number of characters, the last one a NUL.
        #[allow(unsafe_code)]
        unsafe {
            let drop: HDROP = GetClipboardData(u32::from(CF_HDROP));
            if drop.is_null() {
                return Vec::new();
            }
            let count = DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0);
            (0..count)
                .filter_map(|index| {
                    let len = DragQueryFileW(drop, index, std::ptr::null_mut(), 0);
                    let mut name = vec![0u16; len as usize + 1];
                    let copied = DragQueryFileW(drop, index, name.as_mut_ptr(), len + 1) as usize;
                    (copied > 0).then(|| std::ffi::OsString::from_wide(&name[..copied]).into())
                })
                .collect()
        }
    }

    fn text(&self) -> String {
        let bytes = self
            .bytes(u32::from(CF_UNICODETEXT), MAX_TEXT_BYTES)
            .ok()
            .flatten()
            .unwrap_or_default();
        let units: Vec<u16> = bytes
            .as_chunks()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit))
            .take_while(|&unit| unit != 0)
            .collect();
        String::from_utf16_lossy(&units)
    }

    /// A copy of the data in one format, if the clipboard has it.
    fn bytes(&self, format: u32, limit: usize) -> Result<Option<Vec<u8>>, ClipboardError> {
        if !has(format) {
            return Ok(None);
        }
        // SAFETY: the clipboard is open, so the handle stays valid while it is locked, and the
        // block is `GlobalSize` bytes long.
        #[allow(unsafe_code)]
        unsafe {
            let handle: HGLOBAL = GetClipboardData(format);
            if handle.is_null() {
                return Ok(None);
            }
            let size = GlobalSize(handle);
            if size > limit {
                return Err(ClipboardError::ImageTooLarge);
            }
            let data = GlobalLock(handle);
            if size == 0 || data.is_null() {
                return Ok(None);
            }
            let bytes = std::slice::from_raw_parts(data.cast::<u8>(), size).to_vec();
            GlobalUnlock(handle);
            Ok(Some(bytes))
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: matches the successful `OpenClipboard`.
        #[allow(unsafe_code)]
        unsafe {
            CloseClipboard();
        }
    }
}

/// A movable memory block, as `SetClipboardData` wants it; freed unless the clipboard took it.
struct Memory(HGLOBAL);

impl Memory {
    fn holding(units: &[u16]) -> Option<Self> {
        // SAFETY: the block is as large as `units`, and locked while it is written.
        #[allow(unsafe_code)]
        unsafe {
            let block = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(units));
            if block.is_null() {
                return None;
            }
            let memory = Self(block);
            let data = GlobalLock(block);
            if data.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), data.cast::<u16>(), units.len());
            GlobalUnlock(block);
            Some(memory)
        }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: still ours: `write_text` forgets the block once the clipboard owns it.
        #[allow(unsafe_code)]
        unsafe {
            GlobalFree(self.0);
        }
    }
}

#[cfg(test)]
mod tests;
