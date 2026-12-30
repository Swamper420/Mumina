//! Cross-platform OS clipboard attachment reader for files and images (copied files from a file
//! manager, screenshots). Text paste is the UI toolkit's job; this finds what it cannot paste.
//!
//! - Windows: Win32 clipboard (`CF_HDROP`, PNG, `CF_DIB`), and writing text to it.
//! - Linux: a native X11 client (`x11rb`, no `xclip` needed), then `wl-paste` / `xclip` as a
//!   last resort. Wayland itself only lets the focused window read the clipboard, so the desktop
//!   app reads it over its own connection and calls [`attachment_from_offers`] with the result.

use std::path::PathBuf;

/// What is on the OS clipboard besides text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardAttachment {
    /// Files copied in a file manager (Explorer, Nautilus, Dolphin, etc.).
    Files(Vec<PathBuf>),
    /// A picture itself (e.g. from a screenshot tool).
    Image {
        filename: String,
        mime_type: String,
        bytes: Vec<u8>,
    },
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
impl ClipboardAttachment {
    fn png(bytes: Vec<u8>) -> Result<Self, ClipboardError> {
        if bytes.len() > MAX_CLIPBOARD_IMAGE_BYTES {
            return Err(ClipboardError::ImageTooLarge);
        }
        Ok(Self::Image {
            filename: "clipboard-image.png".into(),
            mime_type: "image/png".into(),
            bytes,
        })
    }
}

/// Why the clipboard could not be used, in words for the person who tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ClipboardError {
    #[error("Another program is using the clipboard. Try again in a moment.")]
    Busy,
    #[error("The copied picture is too large. Save it as a file and attach that instead.")]
    ImageTooLarge,
    #[error("The copied picture could not be read.")]
    ImageUnreadable,
    #[error("Windows did not accept the copied text.")]
    Refused,
}

/// Inspect the OS clipboard for copied files or a picture. Blocking; call via `spawn_blocking`.
pub fn read_clipboard_attachment() -> Result<Option<ClipboardAttachment>, ClipboardError> {
    #[cfg(target_os = "linux")]
    {
        Ok(linux::read_clipboard_attachment())
    }
    #[cfg(target_os = "windows")]
    {
        windows::read_attachment()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Ok(None)
    }
}

/// Whether pasting should attach what is on the clipboard instead of inserting its text. Quick
/// enough for the UI thread, which has to know before the UI toolkit pastes the text.
#[cfg(target_os = "windows")]
#[must_use]
pub fn clipboard_prefers_attachment() -> bool {
    windows::prefers_attachment()
}

/// Put text on the clipboard, waiting for a program that is using it. Blocking; call via
/// `spawn_blocking`. Elsewhere the UI toolkit does this.
#[cfg(target_os = "windows")]
pub fn write_clipboard_text(text: &str) -> Result<(), ClipboardError> {
    windows::write_text(text)
}

/// Text as Windows programs expect it on the clipboard: CR LF line ends and no NUL, which would
/// cut it short.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn windows_text(text: &str) -> String {
    text.replace('\0', "")
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
}

/// Office copies cells and paragraphs together with a picture of them, and the text is what
/// people mean. A browser copies a picture together with, at most, its address.
fn text_beats_picture(text: &str) -> bool {
    let text = text.trim();
    let address =
        !text.contains(char::is_whitespace) && (text.contains("://") || text.starts_with("data:"));
    !text.is_empty() && !address
}

/// Largest clipboard image Mumina will attach.
pub const MAX_CLIPBOARD_IMAGE_BYTES: usize = 25 * 1024 * 1024;

/// Clipboard formats naming copied files, best first.
const FILE_LIST_MIMES: [&str; 2] = ["text/uri-list", "x-special/gnome-copied-files"];

/// Clipboard image formats Mumina attaches, best first, with the file name it uses.
const IMAGE_MIMES: [(&str, &str); 6] = [
    ("image/png", "clipboard-image.png"),
    ("image/jpeg", "clipboard-image.jpg"),
    ("image/webp", "clipboard-image.webp"),
    ("image/avif", "clipboard-image.avif"),
    ("image/bmp", "clipboard-image.bmp"),
    ("image/gif", "clipboard-image.gif"),
];

/// Clipboard formats of plain text, best first.
const TEXT_MIMES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

/// Pick the attachment from a clipboard that offers the `offered` MIME types (X11 targets or
/// Wayland offer types), fetching payloads with `fetch`: a copied file that exists on disk wins,
/// then an image no larger than [`MAX_CLIPBOARD_IMAGE_BYTES`], unless it only depicts the text.
pub fn attachment_from_offers(
    offered: &[String],
    mut fetch: impl FnMut(&str) -> Option<Vec<u8>>,
) -> Option<ClipboardAttachment> {
    let offers = |mime: &str| offered.iter().any(|o| o.trim() == mime);
    for mime in FILE_LIST_MIMES {
        if offers(mime)
            && let Some(bytes) = fetch(mime)
        {
            let files: Vec<PathBuf> = parse_file_uri_list(&String::from_utf8_lossy(&bytes))
                .into_iter()
                .map(PathBuf::from)
                .filter(|path| path.exists())
                .collect();
            if !files.is_empty() {
                return Some(ClipboardAttachment::Files(files));
            }
        }
    }
    if IMAGE_MIMES.iter().any(|(mime, _)| offers(mime))
        && let Some(mime) = TEXT_MIMES.into_iter().find(|mime| offers(mime))
        && fetch(mime).is_some_and(|text| text_beats_picture(&String::from_utf8_lossy(&text)))
    {
        return None;
    }
    for (mime, filename) in IMAGE_MIMES {
        if offers(mime)
            && let Some(bytes) = fetch(mime)
            && !bytes.is_empty()
            && bytes.len() <= MAX_CLIPBOARD_IMAGE_BYTES
        {
            return Some(ClipboardAttachment::Image {
                filename: filename.to_string(),
                mime_type: mime.to_string(),
                bytes,
            });
        }
    }
    None
}

/// Parse `text/uri-list` or `x-special/gnome-copied-files` payload into local filesystem paths.
#[must_use]
pub fn parse_file_uri_list(raw: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in raw.trim_end_matches('\0').lines() {
        let trimmed = line.trim().trim_end_matches('\0');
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

fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(any(target_os = "windows", test))]
mod dib;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "linux")]
mod linux {
    use std::process::{Command, Stdio};

    use super::{ClipboardAttachment, attachment_from_offers};

    /// Native X11 first (also reaches the Wayland clipboard through XWayland on most desktops),
    /// then `wl-paste` / `xclip` if they happen to be installed.
    pub(super) fn read_clipboard_attachment() -> Option<ClipboardAttachment> {
        let x11 = std::env::var_os("DISPLAY").is_some();
        if x11 && let Some(att) = super::x11::read_clipboard_attachment() {
            return Some(att);
        }
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && let Some(att) = read_with_tool("wl-paste", &["--list-types"], |mime| {
                vec!["--no-newline".into(), "--type".into(), mime.into()]
            })
        {
            return Some(att);
        }
        if x11 {
            return read_with_tool(
                "xclip",
                &["-selection", "clipboard", "-t", "TARGETS", "-o"],
                |mime| {
                    ["-selection", "clipboard", "-t", mime, "-o"]
                        .map(String::from)
                        .to_vec()
                },
            );
        }
        None
    }

    fn run_cmd<S: AsRef<std::ffi::OsStr>>(program: &str, args: &[S]) -> Option<Vec<u8>> {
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

    /// Last resort: an external clipboard tool, when one is installed.
    fn read_with_tool(
        program: &str,
        list_args: &[&str],
        fetch_args: impl Fn(&str) -> Vec<String>,
    ) -> Option<ClipboardAttachment> {
        let listed = run_cmd(program, list_args)?;
        let offered: Vec<String> = String::from_utf8_lossy(&listed)
            .lines()
            .map(|l| l.trim().to_string())
            .collect();
        attachment_from_offers(&offered, |mime| run_cmd(program, &fetch_args(mime)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)] // Where offers name files as URIs.
    #[test]
    fn offers_prefer_existing_files_then_images() {
        let dir = std::env::temp_dir();
        let file = dir.join(format!("mumina-clip-{}.txt", std::process::id()));
        std::fs::write(&file, b"x").unwrap();
        let uri = format!(
            "file://{}\nfile:///gone\nfile://{}\n",
            file.display(),
            dir.display()
        )
        .into_bytes();
        let offered: Vec<String> = ["TARGETS", "image/png", "text/uri-list"]
            .map(String::from)
            .to_vec();
        let mut asked = Vec::new();
        let found = attachment_from_offers(&offered, |mime| {
            asked.push(mime.to_string());
            Some(if mime == "image/png" {
                vec![1]
            } else {
                uri.clone()
            })
        });
        std::fs::remove_file(&file).unwrap();
        assert_eq!(
            found,
            Some(ClipboardAttachment::Files(vec![file.clone(), dir.clone()]))
        );
        assert_eq!(asked, ["text/uri-list"]);

        // A missing file falls through to the image; types that are not offered are not asked.
        let mut asked = Vec::new();
        let found = attachment_from_offers(&offered, |mime| {
            asked.push(mime.to_string());
            Some(if mime == "image/png" {
                vec![0x89, b'P']
            } else {
                b"file:///nonexistent/mumina\n".to_vec()
            })
        });
        assert!(
            matches!(found, Some(ClipboardAttachment::Image { ref mime_type, .. }) if mime_type == "image/png")
        );
        assert_eq!(asked, ["text/uri-list", "image/png"]);
    }

    #[test]
    fn oversized_or_empty_images_are_skipped() {
        let offered = vec!["image/png".to_string(), "image/jpeg".to_string()];
        let found = attachment_from_offers(&offered, |mime| {
            Some(if mime == "image/png" {
                vec![0; MAX_CLIPBOARD_IMAGE_BYTES + 1]
            } else {
                Vec::new()
            })
        });
        assert_eq!(found, None);
    }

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

        let uri_list = "# comment\nfile://localhost/tmp/a%2Bb.txt\r\n\0";
        assert_eq!(
            parse_file_uri_list(uri_list),
            vec!["/tmp/a+b.txt".to_string()]
        );
    }

    #[test]
    fn a_picture_of_copied_text_is_not_attached() {
        assert!(text_beats_picture("Name\tTotal\r\nJoe\t4\r\n"));
        assert!(text_beats_picture("see https://example.org/cat.png"));
        for no_words in [
            "",
            " \r\n",
            "https://example.org/cat.png\r\n",
            "data:image/png;x",
        ] {
            assert!(!text_beats_picture(no_words), "{no_words:?}");
        }

        let offered = ["image/png", "UTF8_STRING"].map(String::from);
        let paste = |text: &str| {
            attachment_from_offers(&offered, |mime| {
                Some(if mime == "image/png" {
                    vec![0x89, b'P']
                } else {
                    text.as_bytes().to_vec()
                })
            })
        };
        assert_eq!(paste("Name\tTotal\n"), None);
        assert!(paste("https://example.org/cat.png").is_some());
    }

    #[test]
    fn windows_programs_get_their_line_ends() {
        assert_eq!(windows_text("a\nb\r\nc\0"), "a\r\nb\r\nc");
    }
}
