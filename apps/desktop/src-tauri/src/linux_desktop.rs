//! Linux desktop integrations for the Tauri shell:
//! 1. Native GTK/GDK clipboard reader over our own focused Wayland/X11 connection so
//!    file copy-paste (`text/uri-list`, `x-special/gnome-copied-files`) and screenshots work
//!    without external CLI tools (`wl-paste` / `xclip`).
//! 2. `xdg-desktop-portal` FileChooser over D-Bus so the Attach button opens the user's
//!    system default file dialog (e.g. KDE/Dolphin on Plasma, GNOME Files on GNOME) instead
//!    of WebKitGTK's hardcoded GTK file chooser.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use dbus::arg::{PropMap, RefArg, Variant};
use dbus::blocking::Connection as DbusConnection;
use dbus::message::MatchRule;
use mumina_client_core::{ClipboardAttachment, parse_file_uri_list};
use tauri::AppHandle;
use tokio::sync::oneshot;
use tracing::debug;

use crate::PickFileResult;

const MAX_CLIPBOARD_IMAGE_BYTES: usize = 25 * 1024 * 1024;

const URI_MIME_CANDIDATES: &[&str] = &["text/uri-list", "x-special/gnome-copied-files"];

const IMAGE_MIME_CANDIDATES: &[(&str, &str)] = &[
    ("image/png", "clipboard-image.png"),
    ("image/jpeg", "clipboard-image.jpg"),
    ("image/webp", "clipboard-image.webp"),
    ("image/bmp", "clipboard-image.bmp"),
    ("image/gif", "clipboard-image.gif"),
];

enum ClipboardCandidate {
    FileUri(gdk::Atom),
    Image {
        atom: gdk::Atom,
        mime: &'static str,
        filename: &'static str,
    },
}

/// Read a copied file path or image directly from the focused GTK/GDK clipboard
/// (works natively on Wayland via `wl_data_device` and on X11, without `wl-paste` or `xclip`).
pub async fn read_clipboard_attachment_gtk(app: &AppHandle) -> Option<ClipboardAttachment> {
    let (tx, rx) = oneshot::channel::<Option<ClipboardAttachment>>();
    let tx_slot = Arc::new(Mutex::new(Some(tx)));
    let dispatch_slot = Arc::clone(&tx_slot);

    let scheduled = app.run_on_main_thread(move || {
        let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        let slot = Arc::clone(&dispatch_slot);
        let targets_atom = gdk::Atom::intern("TARGETS");
        clipboard.request_contents(&targets_atom, move |cb, selection| {
            let targets = selection.targets().unwrap_or_default();
            let mut candidates = Vec::new();
            let target_names: Vec<(String, gdk::Atom)> =
                targets.iter().map(|a| (a.name().to_string(), *a)).collect();

            if target_names.is_empty() {
                for &uri_mime in URI_MIME_CANDIDATES {
                    candidates.push(ClipboardCandidate::FileUri(gdk::Atom::intern(uri_mime)));
                }
                candidates.push(ClipboardCandidate::Image {
                    atom: gdk::Atom::intern("image/png"),
                    mime: "image/png",
                    filename: "clipboard-image.png",
                });
            } else {
                for &uri_mime in URI_MIME_CANDIDATES {
                    if let Some((_, atom)) = target_names.iter().find(|(n, _)| n == uri_mime) {
                        candidates.push(ClipboardCandidate::FileUri(*atom));
                    }
                }
                for &(mime, filename) in IMAGE_MIME_CANDIDATES {
                    if let Some((_, atom)) = target_names.iter().find(|(n, _)| n == mime) {
                        candidates.push(ClipboardCandidate::Image {
                            atom: *atom,
                            mime,
                            filename,
                        });
                    }
                }
            }

            if candidates.is_empty() {
                finish_oneshot(&slot, None);
                return;
            }
            try_next_candidate(cb.clone(), candidates, 0, slot);
        });
    });

    if let Err(err) = scheduled {
        debug!(error = %err, "failed to schedule GTK clipboard read on main thread");
        return None;
    }

    match tokio::time::timeout(Duration::from_secs(2), rx).await {
        Ok(Ok(att)) => att,
        _ => None,
    }
}

fn finish_oneshot(
    slot: &Arc<Mutex<Option<oneshot::Sender<Option<ClipboardAttachment>>>>>,
    value: Option<ClipboardAttachment>,
) {
    if let Ok(mut guard) = slot.lock()
        && let Some(tx) = guard.take()
    {
        let _ = tx.send(value);
    }
}

fn try_next_candidate(
    clipboard: gtk::Clipboard,
    candidates: Vec<ClipboardCandidate>,
    idx: usize,
    slot: Arc<Mutex<Option<oneshot::Sender<Option<ClipboardAttachment>>>>>,
) {
    let Some(candidate) = candidates.get(idx) else {
        finish_oneshot(&slot, None);
        return;
    };

    let (atom, image_meta) = match candidate {
        ClipboardCandidate::FileUri(atom) => (*atom, None),
        ClipboardCandidate::Image {
            atom,
            mime,
            filename,
        } => (*atom, Some((*mime, *filename))),
    };

    clipboard.request_contents(&atom, move |cb, selection| {
        let bytes = selection.data();
        if !bytes.is_empty() {
            if let Some((mime, filename)) = image_meta {
                if bytes.len() <= MAX_CLIPBOARD_IMAGE_BYTES {
                    finish_oneshot(
                        &slot,
                        Some(ClipboardAttachment::Image {
                            filename: filename.to_string(),
                            mime_type: mime.to_string(),
                            data_base64: BASE64_STANDARD.encode(&bytes),
                        }),
                    );
                    return;
                }
            } else if let Ok(text) = std::str::from_utf8(&bytes)
                && let Some(path) = parse_file_uri_list(text)
                    .into_iter()
                    .find(|p| Path::new(p).exists())
            {
                finish_oneshot(&slot, Some(ClipboardAttachment::FilePath { path }));
                return;
            }
        }
        try_next_candidate(cb.clone(), candidates, idx + 1, slot);
    });
}

// ---------------------------------------------------------------------------
// xdg-desktop-portal FileChooser (D-Bus)
// ---------------------------------------------------------------------------

static FILE_CHOOSER_TOKEN_SEQ: AtomicU64 = AtomicU64::new(1);

type PortalFileResponse = Arc<Mutex<Option<(u32, Vec<String>)>>>;

fn next_portal_token() -> String {
    let seq = FILE_CHOOSER_TOKEN_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("mumina_fc_{}_{}", std::process::id(), seq)
}

/// Open the desktop's native file chooser via `org.freedesktop.portal.FileChooser.OpenFile`.
/// Blocking; call from `spawn_blocking`.
pub fn pick_attachment_file_portal() -> PickFileResult {
    let Ok(conn) = DbusConnection::new_session() else {
        return PickFileResult::Unavailable;
    };

    let sender_name = conn.unique_name().trim_start_matches(':').replace('.', "_");
    let token = next_portal_token();
    let expected_path = format!("/org/freedesktop/portal/desktop/request/{sender_name}/{token}");

    let received: PortalFileResponse = Arc::new(Mutex::new(None));
    let received_cb = Arc::clone(&received);

    let mut rule = MatchRule::new_signal("org.freedesktop.portal.Request", "Response");
    rule.path = Some(dbus::Path::from(expected_path.clone()));

    let match_token = match conn.add_match(rule, move |_: (), _c, msg| {
        if let Ok((code, results)) = msg.read2::<u32, PropMap>() {
            let mut uris = Vec::new();
            if let Some(val) = results.get("uris")
                && let Some(iter) = val.0.as_iter()
            {
                for item in iter {
                    if let Some(uri) = item.as_str() {
                        uris.push(uri.to_string());
                    }
                }
            }
            if let Ok(mut guard) = received_cb.lock() {
                *guard = Some((code, uris));
            }
        }
        true
    }) {
        Ok(tok) => tok,
        Err(err) => {
            debug!(error = %err, "failed to subscribe to FileChooser portal response");
            return PickFileResult::Unavailable;
        }
    };

    let mut opts: PropMap = HashMap::new();
    opts.insert("handle_token".to_string(), Variant(Box::new(token)));
    opts.insert("modal".to_string(), Variant(Box::new(true)));
    opts.insert("multiple".to_string(), Variant(Box::new(false)));
    opts.insert(
        "accept_label".to_string(),
        Variant(Box::new("Attach".to_string())),
    );

    let proxy = conn.with_proxy(
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        Duration::from_secs(10),
    );
    let call_res: Result<(dbus::Path<'static>,), dbus::Error> = proxy.method_call(
        "org.freedesktop.portal.FileChooser",
        "OpenFile",
        ("", "Attach file", opts),
    );

    if let Err(err) = call_res {
        let _ = conn.remove_match(match_token);
        debug!(error = %err, "org.freedesktop.portal.FileChooser.OpenFile unavailable");
        return PickFileResult::Unavailable;
    }

    let deadline = Instant::now() + Duration::from_secs(300);
    let outcome = loop {
        if let Ok(mut guard) = received.lock()
            && let Some((code, uris)) = guard.take()
        {
            break match code {
                0 => {
                    let joined = uris.join("\n");
                    match parse_file_uri_list(&joined)
                        .into_iter()
                        .find(|p| Path::new(p).exists())
                    {
                        Some(path) => PickFileResult::Selected { path },
                        None => PickFileResult::Cancelled,
                    }
                }
                _ => PickFileResult::Cancelled,
            };
        }
        let now = Instant::now();
        if now >= deadline {
            break PickFileResult::Cancelled;
        }
        let wait = (deadline - now).min(Duration::from_millis(100));
        if conn.process(wait).is_err() {
            break PickFileResult::Unavailable;
        }
    };

    let _ = conn.remove_match(match_token);
    outcome
}
