//! Cross-platform OS clipboard attachment reader for files and images.
//!
//! WebView2 (Windows) and WebKitGTK (Linux) frequently omit OS file copies (`CF_HDROP`,
//! `text/uri-list`, `x-special/gnome-copied-files`) and some screenshot images from the
//! DOM `ClipboardEvent.clipboardData` object. This module reads them directly from the OS
//! clipboard so Ctrl+V works reliably on Linux (Wayland/X11) and Windows.

use serde::{Deserialize, Serialize};

/// An attachment discovered on the OS clipboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClipboardAttachment {
    /// Local filesystem path copied from a file manager (Explorer, Nautilus, Dolphin, etc.).
    FilePath { path: String },
    /// Raw image payload copied to the clipboard (e.g. screenshot tool).
    Image {
        filename: String,
        mime_type: String,
        data_base64: String,
    },
}

/// Inspect the OS clipboard for a copied file path or image. Blocking; call via `spawn_blocking`.
#[must_use]
pub fn read_clipboard_attachment() -> Option<ClipboardAttachment> {
    #[cfg(target_os = "linux")]
    {
        linux::read_clipboard_attachment()
    }
    #[cfg(target_os = "windows")]
    {
        windows::read_clipboard_attachment()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

/// Parse `text/uri-list` or `x-special/gnome-copied-files` payload into local filesystem paths.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn parse_file_uri_list(raw: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.eq_ignore_ascii_case("copy")
            || trimmed.eq_ignore_ascii_case("cut")
        {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("file://") {
            let without_host = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
                format!("/{after_localhost}")
            } else if rest.starts_with('/') {
                rest.to_string()
            } else {
                continue;
            };
            if let Some(decoded) = percent_decode(&without_host) {
                paths.push(decoded);
            }
        }
    }
    paths
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = from_hex(bytes[i + 1])?;
            let lo = from_hex(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Wrap a raw Windows `CF_DIB` buffer in a 14-byte `BITMAPFILEHEADER` so it becomes a valid BMP.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn wrap_dib_as_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let header_size = u32::from_le_bytes(dib[0..4].try_into().ok()?);
    if header_size < 40 || (header_size as usize) > dib.len() {
        return None;
    }
    let bit_count = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    let clr_used = u32::from_le_bytes(dib[32..36].try_into().ok()?);

    let color_table_bytes = if clr_used > 0 {
        clr_used.saturating_mul(4)
    } else if bit_count <= 8 {
        (1u32 << bit_count).saturating_mul(4)
    } else if compression == 3 && header_size == 40 {
        // BI_BITFIELDS with BITMAPINFOHEADER carries 3 extra DWORD color masks after the header.
        12
    } else {
        0
    };

    let pixel_offset = 14u32
        .checked_add(header_size)?
        .checked_add(color_table_bytes)?;
    let total_size = 14u32.checked_add(u32::try_from(dib.len()).ok()?)?;

    let mut bmp = Vec::with_capacity(14 + dib.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&total_size.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&pixel_offset.to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::Path;
    use std::process::{Command, Stdio};

    use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};

    use super::{ClipboardAttachment, parse_file_uri_list};

    const MAX_CLIPBOARD_IMAGE_BYTES: usize = 25 * 1024 * 1024;
    const IMAGE_MIME_CANDIDATES: &[(&str, &str)] = &[
        ("image/png", "clipboard-image.png"),
        ("image/jpeg", "clipboard-image.jpg"),
        ("image/webp", "clipboard-image.webp"),
        ("image/bmp", "clipboard-image.bmp"),
        ("image/gif", "clipboard-image.gif"),
    ];

    pub(super) fn read_clipboard_attachment() -> Option<ClipboardAttachment> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && let Some(att) = read_wayland()
        {
            return Some(att);
        }
        if std::env::var_os("DISPLAY").is_some()
            && let Some(att) = read_x11()
        {
            return Some(att);
        }
        None
    }

    fn run_cmd(program: &str, args: &[&str]) -> Option<Vec<u8>> {
        let output = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() || output.stdout.is_empty() {
            return None;
        }
        Some(output.stdout)
    }

    fn pick_existing_file(raw_uris: &[u8]) -> Option<String> {
        let text = std::str::from_utf8(raw_uris).ok()?;
        parse_file_uri_list(text)
            .into_iter()
            .find(|p| Path::new(p).exists())
    }

    fn read_wayland() -> Option<ClipboardAttachment> {
        let types_raw = run_cmd("wl-paste", &["--list-types"])?;
        let types_str = std::str::from_utf8(&types_raw).ok()?;
        let types: Vec<&str> = types_str.lines().map(str::trim).collect();

        for uri_mime in ["text/uri-list", "x-special/gnome-copied-files"] {
            if types.contains(&uri_mime)
                && let Some(bytes) = run_cmd("wl-paste", &["--no-newline", "--type", uri_mime])
                && let Some(path) = pick_existing_file(&bytes)
            {
                return Some(ClipboardAttachment::FilePath { path });
            }
        }

        for &(mime, filename) in IMAGE_MIME_CANDIDATES {
            if types.contains(&mime)
                && let Some(bytes) = run_cmd("wl-paste", &["--no-newline", "--type", mime])
                && bytes.len() <= MAX_CLIPBOARD_IMAGE_BYTES
            {
                return Some(ClipboardAttachment::Image {
                    filename: filename.to_string(),
                    mime_type: mime.to_string(),
                    data_base64: BASE64_STANDARD.encode(&bytes),
                });
            }
        }
        None
    }

    fn read_x11() -> Option<ClipboardAttachment> {
        let targets_raw = run_cmd("xclip", &["-selection", "clipboard", "-t", "TARGETS", "-o"])?;
        let targets_str = std::str::from_utf8(&targets_raw).ok()?;
        let targets: Vec<&str> = targets_str.lines().map(str::trim).collect();

        for uri_mime in ["text/uri-list", "x-special/gnome-copied-files"] {
            if targets.contains(&uri_mime)
                && let Some(bytes) =
                    run_cmd("xclip", &["-selection", "clipboard", "-t", uri_mime, "-o"])
                && let Some(path) = pick_existing_file(&bytes)
            {
                return Some(ClipboardAttachment::FilePath { path });
            }
        }

        for &(mime, filename) in IMAGE_MIME_CANDIDATES {
            if targets.contains(&mime)
                && let Some(bytes) =
                    run_cmd("xclip", &["-selection", "clipboard", "-t", mime, "-o"])
                && bytes.len() <= MAX_CLIPBOARD_IMAGE_BYTES
            {
                return Some(ClipboardAttachment::Image {
                    filename: filename.to_string(),
                    mime_type: mime.to_string(),
                    data_base64: BASE64_STANDARD.encode(&bytes),
                });
            }
        }
        None
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};

    use super::{ClipboardAttachment, wrap_dib_as_bmp};

    const CF_DIB: u32 = 8;
    const CF_HDROP: u32 = 15;
    const MAX_CLIPBOARD_IMAGE_BYTES: usize = 25 * 1024 * 1024;

    // Justification: Minimal Win32 clipboard FFI for reading Explorer file copies (CF_HDROP)
    // and clipboard images (PNG / CF_DIB) without adding heavy external Windows crates.
    #[allow(unsafe_code)]
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn RegisterClipboardFormatW(lpsz_format: *const u16) -> u32;
    }

    #[allow(unsafe_code)]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalLock(hmem: *mut c_void) -> *const u8;
        fn GlobalUnlock(hmem: *mut c_void) -> i32;
        fn GlobalSize(hmem: *mut c_void) -> usize;
    }

    #[allow(unsafe_code)]
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn DragQueryFileW(hdrop: *mut c_void, i_file: u32, lpsz_file: *mut u16, cch: u32) -> u32;
    }

    struct ClipboardGuard;

    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            // Justification: matches successful OpenClipboard call.
            #[allow(unsafe_code)]
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    #[allow(unsafe_code)]
    unsafe fn copy_global_bytes(handle: *mut c_void) -> Option<Vec<u8>> {
        if handle.is_null() {
            return None;
        }
        let size = unsafe { GlobalSize(handle) };
        if size == 0 || size > MAX_CLIPBOARD_IMAGE_BYTES {
            return None;
        }
        let ptr = unsafe { GlobalLock(handle) };
        if ptr.is_null() {
            return None;
        }
        let bytes = unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec();
        unsafe {
            let _ = GlobalUnlock(handle);
        }
        Some(bytes)
    }

    pub(super) fn read_clipboard_attachment() -> Option<ClipboardAttachment> {
        // Justification: standard Win32 clipboard access guarded by RAII CloseClipboard.
        #[allow(unsafe_code)]
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let _guard = ClipboardGuard;

            // 1. Explorer copied files (CF_HDROP)
            if IsClipboardFormatAvailable(CF_HDROP) != 0 {
                let hdrop = GetClipboardData(CF_HDROP);
                if !hdrop.is_null() {
                    let count = DragQueryFileW(hdrop, u32::MAX, std::ptr::null_mut(), 0);
                    if count > 0 {
                        let len = DragQueryFileW(hdrop, 0, std::ptr::null_mut(), 0);
                        if len > 0 {
                            let mut buf = vec![0u16; (len as usize) + 1];
                            let copied = DragQueryFileW(hdrop, 0, buf.as_mut_ptr(), len + 1);
                            if copied > 0 {
                                let os = std::ffi::OsString::from_wide(&buf[..copied as usize]);
                                let path = PathBuf::from(os);
                                return Some(ClipboardAttachment::FilePath {
                                    path: path.to_string_lossy().into_owned(),
                                });
                            }
                        }
                    }
                }
            }

            // 2. Registered "PNG" image format
            let png_name: [u16; 4] = [b'P' as u16, b'N' as u16, b'G' as u16, 0];
            let cf_png = RegisterClipboardFormatW(png_name.as_ptr());
            if cf_png != 0 && IsClipboardFormatAvailable(cf_png) != 0 {
                let handle = GetClipboardData(cf_png);
                if let Some(bytes) = copy_global_bytes(handle) {
                    return Some(ClipboardAttachment::Image {
                        filename: "clipboard-image.png".to_string(),
                        mime_type: "image/png".to_string(),
                        data_base64: BASE64_STANDARD.encode(&bytes),
                    });
                }
            }

            // 3. Fallback: CF_DIB wrapped as BMP
            if IsClipboardFormatAvailable(CF_DIB) != 0 {
                let handle = GetClipboardData(CF_DIB);
                if let Some(dib) = copy_global_bytes(handle)
                    && let Some(bmp) = wrap_dib_as_bmp(&dib)
                {
                    return Some(ClipboardAttachment::Image {
                        filename: "clipboard-image.bmp".to_string(),
                        mime_type: "image/bmp".to_string(),
                        data_base64: BASE64_STANDARD.encode(&bmp),
                    });
                }
            }

            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gnome_and_uri_list_payloads() {
        let gnome = "copy\nfile:///home/joe/My%20Videos/clip%201.mp4\nfile:///tmp/second.png\n";
        assert_eq!(
            parse_file_uri_list(gnome),
            vec![
                "/home/joe/My Videos/clip 1.mp4".to_string(),
                "/tmp/second.png".to_string(),
            ]
        );

        let uri_list = "# comment\nfile://localhost/tmp/a%2Bb.txt\r\n";
        assert_eq!(
            parse_file_uri_list(uri_list),
            vec!["/tmp/a+b.txt".to_string()]
        );
    }

    #[test]
    fn wraps_minimal_dib_as_bmp() {
        let mut dib = vec![0u8; 44];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes()); // BITMAPINFOHEADER
        dib[14..16].copy_from_slice(&32u16.to_le_bytes()); // 32 bpp
        let bmp = wrap_dib_as_bmp(&dib).expect("bmp");
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(u32::from_le_bytes(bmp[2..6].try_into().unwrap()), 58);
        assert_eq!(u32::from_le_bytes(bmp[10..14].try_into().unwrap()), 54);
    }
}
