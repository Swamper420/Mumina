//! Connect dialog: saved servers, address / invite parsing, and the TOFU certificate prompt.

use std::rc::Rc;

use mumina_client_core::{
    ClientSnapshot, ConnectRequest, ConnectResult, ServerBookmark, parse_invite_uri,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::App;
use crate::{BookmarkRow, ConnectState};

pub const DEFAULT_PORT: u16 = 7474;

/// A certificate the user still has to approve.
struct Approval {
    host: String,
    port: u16,
    fingerprint: String,
}

#[derive(Default)]
pub struct ConnectUi {
    bookmarks: Vec<ServerBookmark>,
    approval: Option<Approval>,
    /// Set when the user stopped an attempt, so its "cancelled" error is not shown.
    cancelled: bool,
    /// The address field was prefilled from the first bookmark on open.
    prefilled: bool,
}

/// `host`, `host:port`, `[v6]:port` as people type them (default port omitted).
pub fn format_address(host: &str, port: u16) -> String {
    let h = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    if port == DEFAULT_PORT {
        host.to_string()
    } else {
        format!("{h}:{port}")
    }
}

/// Accepts `host`, `host:port`, `[v6]:port`, a bare IPv6 address, or a `mumina://` invite.
pub fn resolve_address(raw: &str) -> Result<(String, u16, Option<String>), String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err("Enter a server address or invite link.".into());
    }
    if text.len() >= 9 && text[..9].eq_ignore_ascii_case("mumina://") {
        let parsed =
            parse_invite_uri(&format!("mumina://{}", &text[9..])).map_err(|e| e.to_string())?;
        return Ok((parsed.host, parsed.port, parsed.fingerprint));
    }
    if text.matches(':').count() > 1 && !text.starts_with('[') {
        return Ok((text.to_string(), DEFAULT_PORT, None));
    }
    let parsed = parse_invite_uri(&format!("mumina://{text}")).map_err(|e| e.to_string())?;
    Ok((parsed.host, parsed.port, None))
}

pub fn install(app: &Rc<App>) {
    let cs = app.ui.global::<ConnectState>();
    let a = Rc::clone(app);
    app.store().on_open_connect(move || open(&a));
    let a = Rc::clone(app);
    app.store().on_disconnect(move || {
        let ctrl = a.ctrl();
        a.spawn(async move { ctrl.disconnect().await }, |app, snap| {
            crate::view::apply_snapshot(app, snap);
        });
    });
    let a = Rc::clone(app);
    cs.on_select_bookmark(move |i| select_bookmark(&a, i));
    let a = Rc::clone(app);
    cs.on_connect(move || connect(&a, false));
    let a = Rc::clone(app);
    cs.on_connect_bookmark(move |i| {
        select_bookmark(&a, i);
        connect(&a, true);
    });
    let a = Rc::clone(app);
    cs.on_accept_certificate(move || {
        let approval = a.st.borrow_mut().connect.approval.take();
        if let Some(ap) = approval {
            run(&a, ap.host, ap.port, Some(ap.fingerprint), None);
        }
    });
    let a = Rc::clone(app);
    cs.on_reject_certificate(move || {
        a.st.borrow_mut().connect.approval = None;
        a.ui.global::<ConnectState>().set_tofu_kind(0);
    });
    let a = Rc::clone(app);
    cs.on_cancel(move || {
        let cs = a.ui.global::<ConnectState>();
        if cs.get_busy() {
            a.st.borrow_mut().connect.cancelled = true;
            a.ctrl.cancel_connect();
        } else {
            cs.set_open(false);
        }
    });
}

fn open(app: &Rc<App>) {
    let cs = app.ui.global::<ConnectState>();
    cs.set_error(SharedString::new());
    cs.set_tofu_kind(0);
    cs.set_show_more(false);
    cs.set_fingerprint(SharedString::new());
    let first = !app.st.borrow().connect.bookmarks.is_empty();
    if first && !app.st.borrow().connect.prefilled {
        app.st.borrow_mut().connect.prefilled = true;
        select_bookmark(app, 0);
    }
    cs.set_open(true);
}

/// Open the Connect dialog with `address` (e.g. a clicked `mumina://` invite) filled in.
pub fn open_with_address(app: &Rc<App>, address: &str) {
    app.st.borrow_mut().connect.prefilled = true;
    open(app);
    let cs = app.ui.global::<ConnectState>();
    cs.set_selected(-1);
    cs.set_address(address.into());
    cs.set_label(SharedString::new());
}

fn select_bookmark(app: &Rc<App>, index: i32) {
    let bm = usize::try_from(index)
        .ok()
        .and_then(|i| app.st.borrow().connect.bookmarks.get(i).cloned());
    let Some(bm) = bm else { return };
    let cs = app.ui.global::<ConnectState>();
    cs.set_selected(index);
    cs.set_address(format_address(&bm.host, bm.port).into());
    cs.set_password(bm.saved_password.clone().unwrap_or_default().into());
    cs.set_label(bm.label.clone().into());
    cs.set_fingerprint(SharedString::new());
    cs.set_tofu_kind(0);
    cs.set_error(SharedString::new());
}

fn connect(app: &Rc<App>, from_bookmark: bool) {
    let cs = app.ui.global::<ConnectState>();
    if cs.get_busy() {
        return;
    }
    if from_bookmark {
        let bm = usize::try_from(cs.get_selected())
            .ok()
            .and_then(|i| app.st.borrow().connect.bookmarks.get(i).cloned());
        if let Some(bm) = bm {
            // Saved servers keep their pin in settings; only pass one the user gave us.
            run(app, bm.host.clone(), bm.port, None, Some(bm));
            return;
        }
    }
    match resolve_address(&cs.get_address()) {
        Ok((host, port, invite_fp)) => {
            let typed = cs.get_fingerprint().trim().to_string();
            let expected = if typed.is_empty() {
                invite_fp
            } else {
                Some(typed)
            };
            run(app, host, port, expected, None);
        }
        Err(e) => cs.set_error(e.into()),
    }
}

// Only format the display copy. Approval keeps the original fingerprint byte for byte.
fn display_fingerprint(value: &str, touch: bool) -> SharedString {
    if !touch {
        return value.into();
    }
    let Some(hex) = value.strip_prefix("sha256:") else {
        return value.into();
    };
    let mut display = String::from("sha256:");
    for (i, ch) in hex.chars().enumerate() {
        if i % 8 == 0 {
            display.push(' ');
        }
        display.push(ch);
    }
    display.into()
}

fn run(
    app: &Rc<App>,
    host: String,
    port: u16,
    expected: Option<String>,
    bookmark: Option<ServerBookmark>,
) {
    let cs = app.ui.global::<ConnectState>();
    let password = match &bookmark {
        Some(bm) => bm.saved_password.clone(),
        None => Some(cs.get_password().to_string()),
    }
    .filter(|p| !p.is_empty());
    let label = match &bookmark {
        Some(bm) => Some(bm.label.clone()),
        None => Some(cs.get_label().trim().to_string()),
    }
    .filter(|l| !l.is_empty());
    let req = ConnectRequest {
        host,
        port,
        password,
        expected_fingerprint: expected,
        save_bookmark: cs.get_save_bookmark(),
        bookmark_label: label,
        remember_password: cs.get_remember_password(),
    };
    cs.set_busy(true);
    cs.set_error(SharedString::new());
    cs.set_tofu_kind(0);
    app.st.borrow_mut().connect.cancelled = false;
    let ctrl = app.ctrl();
    app.spawn(async move { ctrl.connect(req).await }, |app, res| {
        let cs = app.ui.global::<ConnectState>();
        cs.set_busy(false);
        let touch = app.ui.global::<crate::Theme>().get_touch();
        let cancelled = std::mem::take(&mut app.st.borrow_mut().connect.cancelled);
        match res {
            Ok(ConnectResult::Connected { snapshot }) => {
                cs.set_open(false);
                cs.set_password(SharedString::new());
                app.store().set_error_text(SharedString::new());
                crate::view::apply_snapshot(app, *snapshot);
            }
            Ok(ConnectResult::TofuPrompt {
                host,
                port,
                fingerprint,
            }) => {
                cs.set_open(true);
                cs.set_tofu_kind(1);
                cs.set_tofu_address(format_address(&host, port).into());
                cs.set_tofu_fingerprint(display_fingerprint(&fingerprint, touch));
                cs.set_tofu_previous(SharedString::new());
                app.st.borrow_mut().connect.approval = Some(Approval {
                    host,
                    port,
                    fingerprint,
                });
            }
            Ok(ConnectResult::TofuMismatch {
                host,
                port,
                expected_fingerprint,
                actual_fingerprint,
            }) => {
                cs.set_open(true);
                cs.set_tofu_kind(2);
                cs.set_tofu_address(format_address(&host, port).into());
                cs.set_tofu_fingerprint(display_fingerprint(&actual_fingerprint, touch));
                cs.set_tofu_previous(display_fingerprint(&expected_fingerprint, touch));
                app.st.borrow_mut().connect.approval = Some(Approval {
                    host,
                    port,
                    fingerprint: actual_fingerprint,
                });
            }
            Err(e) if !cancelled => {
                cs.set_open(true);
                cs.set_error(e.to_string().into());
            }
            Err(_) => {}
        }
    });
}

pub fn on_snapshot(app: &Rc<App>, snap: &ClientSnapshot) {
    let bookmarks = snap.settings.bookmarks.clone();
    let changed = app.st.borrow().connect.bookmarks != bookmarks;
    if !changed {
        return;
    }
    let rows: Vec<BookmarkRow> = bookmarks.iter().map(bookmark_row).collect();
    app.ui
        .global::<ConnectState>()
        .set_bookmarks(ModelRc::new(VecModel::from(rows)));
    app.st.borrow_mut().connect.bookmarks = bookmarks;
}

pub fn bookmark_row(bm: &ServerBookmark) -> BookmarkRow {
    BookmarkRow {
        id: bm.id.clone().into(),
        label: if bm.label.is_empty() {
            format_address(&bm.host, bm.port)
        } else {
            bm.label.clone()
        }
        .into(),
        address: format_address(&bm.host, bm.port).into(),
        pinned: bm.pinned_fingerprint.is_some(),
        has_password: bm.saved_password.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_wrapping_preserves_all_digits() {
        let value = format!("sha256:{}", "0123456789abcdef".repeat(4));
        assert_eq!(display_fingerprint(&value, false).as_str(), value);
        let mobile = display_fingerprint(&value, true);
        assert!(mobile.split_whitespace().all(|word| word.len() <= 8));
        assert_eq!(mobile.replace(' ', ""), value);
    }

    #[test]
    fn addresses() {
        assert_eq!(format_address("example.org", DEFAULT_PORT), "example.org");
        assert_eq!(format_address("example.org", 9000), "example.org:9000");
        assert_eq!(format_address("::1", 9000), "[::1]:9000");
        assert_eq!(
            resolve_address(" example.org ").unwrap(),
            ("example.org".into(), DEFAULT_PORT, None)
        );
        assert_eq!(
            resolve_address("example.org:9000").unwrap(),
            ("example.org".into(), 9000, None)
        );
        assert_eq!(
            resolve_address("fe80::1").unwrap(),
            ("fe80::1".into(), DEFAULT_PORT, None)
        );
        assert!(resolve_address("").is_err());
    }
}
