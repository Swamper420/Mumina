//! Against the real clipboard, so run them one at a time and expect it to be overwritten:
//! `cargo test -p mumina-client-core clipboard::windows -- --ignored --test-threads=1`

use std::path::PathBuf;

use windows_sys::Win32::Foundation::HWND;

use super::*;

#[allow(unsafe_code)]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetDesktopWindow() -> HWND;
}

/// Replace what is on the clipboard.
fn put(formats: &[(u32, Vec<u8>)]) {
    let _clipboard = Clipboard::open(WORKER_ATTEMPTS).unwrap();
    // SAFETY: the clipboard is open.
    #[allow(unsafe_code)]
    unsafe {
        assert_ne!(EmptyClipboard(), 0);
    }
    for (format, bytes) in formats {
        // SAFETY: the block is as large as `bytes`, and the clipboard takes it over.
        #[allow(unsafe_code)]
        unsafe {
            let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(block).cast(), bytes.len());
            GlobalUnlock(block);
            assert!(!SetClipboardData(*format, block).is_null());
        }
    }
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn text(text: &str) -> (u32, Vec<u8>) {
    (u32::from(CF_UNICODETEXT), utf16(&format!("{text}\0")))
}

/// What Explorer copies: a `DROPFILES` header and the names, each with a NUL and one at the end.
fn files(names: &[&str]) -> (u32, Vec<u8>) {
    let mut drop = Vec::new();
    for word in [20u32, 0, 0, 0, 1] {
        drop.extend(word.to_le_bytes());
    }
    drop.extend(utf16(&format!("{}\0\0", names.join("\0"))));
    (u32::from(CF_HDROP), drop)
}

/// A black screenshot, 32 bits per pixel.
fn screenshot(width: i32, height: i32) -> (u32, Vec<u8>) {
    let mut dib = Vec::new();
    dib.extend(40u32.to_le_bytes());
    dib.extend(width.to_le_bytes());
    dib.extend(height.to_le_bytes());
    dib.extend(1u16.to_le_bytes());
    dib.extend(32u16.to_le_bytes());
    dib.extend([0; 24]);
    dib.resize(40 + (width * height * 4) as usize, 0);
    (u32::from(CF_DIB), dib)
}

fn picture() -> Vec<u8> {
    match read_attachment().unwrap() {
        Some(ClipboardAttachment::Image { bytes, .. }) => bytes,
        other => panic!("not a picture: {other:?}"),
    }
}

#[test]
#[ignore = "overwrites the clipboard"]
fn every_copied_file_is_found() {
    put(&[files(&[r"C:\Users\Jürgen\a b.txt", r"D:\日本.png"])]);
    assert!(prefers_attachment());
    assert_eq!(
        read_attachment().unwrap(),
        Some(ClipboardAttachment::Files(vec![
            PathBuf::from(r"C:\Users\Jürgen\a b.txt"),
            PathBuf::from(r"D:\日本.png"),
        ]))
    );
}

#[test]
#[ignore = "overwrites the clipboard"]
fn a_4k_screenshot_becomes_a_small_png() {
    put(&[screenshot(3840, 2160)]);
    assert!(prefers_attachment());
    let png = picture();
    assert!(png.starts_with(PNG_SIGNATURE));
    assert!(png.len() < 1024 * 1024, "{} bytes", png.len());
}

#[test]
#[ignore = "overwrites the clipboard"]
fn a_png_is_taken_as_it_is_and_a_broken_one_is_not() {
    let png = [PNG_SIGNATURE, b"pixels"].concat();
    put(&[screenshot(2, 2), (png_format(), png.clone())]);
    assert!(picture().starts_with(&png));
    put(&[screenshot(2, 2), (png_format(), b"no picture".to_vec())]);
    assert!(picture().len() > png.len());
}

#[test]
#[ignore = "overwrites the clipboard"]
fn cells_paste_as_text_and_web_pictures_as_pictures() {
    put(&[text("Name\tTotal\r\nJoe\t4\r\n"), screenshot(2, 2)]);
    assert!(!prefers_attachment());
    put(&[text("https://example.org/cat.png"), screenshot(2, 2)]);
    assert!(prefers_attachment());
    put(&[text("only words")]);
    assert!(!prefers_attachment());
    assert_eq!(read_attachment().unwrap(), None);
}

#[test]
#[ignore = "overwrites the clipboard"]
fn copied_text_has_windows_line_ends() {
    write_text("one\ntwo\r\nthree 🐔").unwrap();
    let clipboard = Clipboard::open(WORKER_ATTEMPTS).unwrap();
    assert_eq!(clipboard.text(), "one\r\ntwo\r\nthree 🐔");
}

#[test]
#[ignore = "overwrites the clipboard"]
fn a_busy_clipboard_is_waited_for() {
    put(&[text("before")]);
    let (opened, ready) = std::sync::mpsc::channel();
    let holder = std::thread::spawn(move || {
        // SAFETY: the desktop window always exists. Another window is what makes it busy for us.
        #[allow(unsafe_code)]
        unsafe {
            assert_ne!(OpenClipboard(GetDesktopWindow()), 0);
        }
        let clipboard = Clipboard; // Closes it.
        opened.send(()).unwrap();
        std::thread::sleep(OPEN_PAUSE * (WORKER_ATTEMPTS / 3));
        drop(clipboard);
    });
    ready.recv().unwrap();
    assert!(matches!(Clipboard::open(1), Err(ClipboardError::Busy)));
    write_text("after").unwrap();
    holder.join().unwrap();
    assert_eq!(Clipboard::open(WORKER_ATTEMPTS).unwrap().text(), "after");
}
