//! Connect dialog: saved servers, invite and pairing links, and the TOFU certificate prompt.
//! What the fields mean is worked out in `connect/form.rs`.

use std::rc::Rc;

use mumina_client_core::{
    ClientError, ClientSnapshot, ConnectCredential, ConnectRequest, ConnectResult, ServerBookmark,
};
use mumina_protocol::suggest_username;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::MainPresenter;
use crate::{BookmarkRow, ConnectKind, ConnectState};

mod form;
use form::{Attempt, Form, NextStep, format_address};

/// A certificate the user still has to approve, and the attempt that met it.
struct Approval {
    attempt: Attempt,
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
    /// The user typed a username: it no longer follows the display name.
    own_username: bool,
}

pub fn install(app: &Rc<MainPresenter>) {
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
    cs.on_address_edited(move || {
        let cs = a.ui.global::<ConnectState>();
        cs.set_selected(-1);
        address_changed(&a);
    });
    let a = Rc::clone(app);
    cs.on_username_edited(move || {
        let name = a.ui.global::<ConnectState>().get_username();
        a.model.st.borrow_mut().connect.own_username = !name.is_empty();
        check_username(&a);
    });
    let a = Rc::clone(app);
    cs.on_display_name_edited(move || suggest(&a));
    let a = Rc::clone(app);
    cs.on_code_edited(move || {
        let cs = a.ui.global::<ConnectState>();
        cs.set_code_problem(form::code_problem(&cs.get_code()).into());
    });
    let a = Rc::clone(app);
    cs.on_connect(move || connect(&a, false));
    let a = Rc::clone(app);
    cs.on_connect_bookmark(move |i| {
        select_bookmark(&a, i);
        connect(&a, true);
    });
    let a = Rc::clone(app);
    cs.on_accept_certificate(move || {
        let approval = a.model.st.borrow_mut().connect.approval.take();
        if let Some(ap) = approval {
            run(&a, ap.attempt, Some(ap.fingerprint));
        }
    });
    let a = Rc::clone(app);
    cs.on_reject_certificate(move || {
        a.model.st.borrow_mut().connect.approval = None;
        a.ui.global::<ConnectState>().set_tofu_kind(0);
    });
    let a = Rc::clone(app);
    cs.on_cancel(move || {
        let cs = a.ui.global::<ConnectState>();
        if cs.get_busy() {
            a.model.st.borrow_mut().connect.cancelled = true;
            a.ctrl.cancel_connect();
        } else {
            a.model.st.borrow_mut().connect.approval = None;
            cs.set_code(SharedString::new());
            cs.set_open(false);
        }
    });
}

fn open(app: &Rc<MainPresenter>) {
    let cs = app.ui.global::<ConnectState>();
    cs.set_error(SharedString::new());
    cs.set_next_step(SharedString::new());
    cs.set_tofu_kind(0);
    cs.set_show_more(false);
    cs.set_show_code(false);
    cs.set_code(SharedString::new());
    cs.set_code_problem(SharedString::new());
    cs.set_fingerprint(SharedString::new());
    let first = !app.model.st.borrow().connect.bookmarks.is_empty();
    if first && !app.model.st.borrow().connect.prefilled {
        app.model.st.borrow_mut().connect.prefilled = true;
        select_bookmark(app, 0);
    }
    address_changed(app);
    cs.set_open(true);
}

/// Open the Connect dialog with `address` (e.g. a clicked `mumina://` invite) filled in.
pub fn open_with_address(app: &Rc<MainPresenter>, address: &str) {
    app.model.st.borrow_mut().connect.prefilled = true;
    open(app);
    let cs = app.ui.global::<ConnectState>();
    cs.set_selected(-1);
    cs.set_address(address.into());
    cs.set_label(SharedString::new());
    address_changed(app);
}

fn select_bookmark(app: &Rc<MainPresenter>, index: i32) {
    let bm = usize::try_from(index)
        .ok()
        .and_then(|i| app.model.st.borrow().connect.bookmarks.get(i).cloned());
    let Some(bm) = bm else { return };
    let cs = app.ui.global::<ConnectState>();
    cs.set_selected(index);
    cs.set_address(format_address(&bm.host, bm.port).into());
    cs.set_label(bm.label.clone().into());
    cs.set_fingerprint(SharedString::new());
    cs.set_tofu_kind(0);
    cs.set_error(SharedString::new());
    cs.set_next_step(SharedString::new());
    address_changed(app);
}

/// Ask for what the link in the address field needs, with names ready to accept.
fn address_changed(app: &MainPresenter) {
    let cs = app.ui.global::<ConnectState>();
    let kind = form::kind(&cs.get_address());
    cs.set_kind(kind);
    if kind == ConnectKind::Server {
        return;
    }
    cs.set_next_step(SharedString::new());
    cs.set_error(SharedString::new());
    if kind == ConnectKind::Invite {
        if cs.get_display_name().is_empty() {
            let st = app.model.st.borrow();
            let name = st.snap.as_ref().map(|s| s.settings.nickname.clone());
            cs.set_display_name(name.unwrap_or_default().into());
        }
        suggest(app);
    }
}

/// Until the user types their own, the username follows the display name.
fn suggest(app: &MainPresenter) {
    let cs = app.ui.global::<ConnectState>();
    if !app.model.st.borrow().connect.own_username {
        cs.set_username(suggest_username(&cs.get_display_name()).into());
    }
    check_username(app);
}

fn check_username(app: &MainPresenter) {
    let cs = app.ui.global::<ConnectState>();
    cs.set_username_problem(form::username_problem(&cs.get_username()).into());
}

fn connect(app: &Rc<MainPresenter>, from_bookmark: bool) {
    let cs = app.ui.global::<ConnectState>();
    if cs.get_busy() {
        return;
    }
    if from_bookmark {
        let bm = usize::try_from(cs.get_selected())
            .ok()
            .and_then(|i| app.model.st.borrow().connect.bookmarks.get(i).cloned());
        if let Some(bm) = bm {
            // Saved servers keep their pin in settings; only pass one the user gave us.
            let attempt = Attempt {
                address: format_address(&bm.host, bm.port),
                credential: ConnectCredential::Enrolled,
                label: Some(bm.label).filter(|l| !l.is_empty()),
            };
            run(app, attempt, None);
            return;
        }
    }
    let form = Form {
        address: cs.get_address().to_string(),
        username: cs.get_username().to_string(),
        display_name: cs.get_display_name().to_string(),
        code: if cs.get_show_code() {
            cs.get_code().to_string()
        } else {
            String::new()
        },
        fingerprint: cs.get_fingerprint().to_string(),
    };
    match form.plan() {
        Ok((address, credential, expected)) => {
            let label = Some(cs.get_label().trim().to_string()).filter(|l| !l.is_empty());
            let attempt = Attempt {
                address,
                credential,
                label,
            };
            run(app, attempt, expected);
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

fn run(app: &Rc<MainPresenter>, attempt: Attempt, expected: Option<String>) {
    let cs = app.ui.global::<ConnectState>();
    let req = ConnectRequest {
        address: attempt.address.clone(),
        credential: attempt.credential.clone(),
        expected_fingerprint: expected,
        save_bookmark: cs.get_save_bookmark(),
        bookmark_label: attempt.label.clone(),
    };
    cs.set_busy(true);
    cs.set_error(SharedString::new());
    cs.set_next_step(SharedString::new());
    cs.set_tofu_kind(0);
    app.model.st.borrow_mut().connect.cancelled = false;
    let ctrl = app.ctrl();
    app.spawn(async move { ctrl.connect(req).await }, move |app, res| {
        let cs = app.ui.global::<ConnectState>();
        cs.set_busy(false);
        let cancelled = std::mem::take(&mut app.model.st.borrow_mut().connect.cancelled);
        match res {
            Ok(ConnectResult::Connected { snapshot }) => {
                cs.set_open(false);
                forget_secrets(app);
                app.store().set_error_text(SharedString::new());
                crate::view::apply_snapshot(app, *snapshot);
            }
            Ok(ConnectResult::TofuPrompt { fingerprint, .. }) => {
                ask_about_certificate(app, attempt, fingerprint, None);
            }
            Ok(ConnectResult::TofuMismatch {
                expected_fingerprint,
                actual_fingerprint,
                ..
            }) => {
                ask_about_certificate(
                    app,
                    attempt,
                    actual_fingerprint,
                    Some(&expected_fingerprint),
                );
            }
            Err(e) if !cancelled => {
                cs.set_open(true);
                show_failure(app, &e, &attempt);
            }
            Err(_) => {}
        }
    });
}

pub fn certificate_changed(
    app: &Rc<MainPresenter>,
    address: String,
    expected: &str,
    actual: String,
) {
    open_with_address(app, &address);
    ask_about_certificate(
        app,
        Attempt {
            address,
            credential: ConnectCredential::Enrolled,
            label: None,
        },
        actual,
        Some(expected),
    );
}

fn ask_about_certificate(
    app: &MainPresenter,
    attempt: Attempt,
    fingerprint: String,
    previous: Option<&str>,
) {
    let cs = app.ui.global::<ConnectState>();
    let touch = app.ui.global::<crate::Theme>().get_touch();
    cs.set_open(true);
    cs.set_tofu_kind(if previous.is_some() { 2 } else { 1 });
    cs.set_tofu_address(attempt.address.clone().into());
    cs.set_tofu_fingerprint(display_fingerprint(&fingerprint, touch));
    cs.set_tofu_previous(display_fingerprint(previous.unwrap_or_default(), touch));
    app.model.st.borrow_mut().connect.approval = Some(Approval {
        attempt,
        fingerprint,
    });
}

fn show_failure(app: &MainPresenter, error: &ClientError, attempt: &Attempt) {
    let cs = app.ui.global::<ConnectState>();
    let ClientError::Auth { code, reason } = error else {
        cs.set_error(error.to_string().into());
        return;
    };
    let username = match &attempt.credential {
        ConnectCredential::Invite { username, .. } => username.as_str(),
        ConnectCredential::Enrolled | ConnectCredential::Pair { .. } => "",
    };
    match form::next_step(*code, reason, username) {
        NextStep::Enroll(text) => {
            cs.set_next_step(text.into());
            cs.set_show_code(true);
        }
        NextStep::Username(text) => cs.set_username_problem(text.into()),
        NextStep::Error(text) => cs.set_error(text.into()),
    }
}

/// A used invite or code is worthless: leave the plain address in the field.
fn forget_secrets(app: &MainPresenter) {
    let cs = app.ui.global::<ConnectState>();
    cs.set_code(SharedString::new());
    cs.set_show_code(false);
    if cs.get_kind() != ConnectKind::Server {
        let address = form::resolve_address(&cs.get_address()).map(|link| link.address);
        cs.set_address(address.unwrap_or_default().into());
        cs.set_kind(ConnectKind::Server);
    }
}

pub fn on_snapshot(app: &Rc<MainPresenter>, snap: &ClientSnapshot) {
    let bookmarks = snap.settings.bookmarks.clone();
    let changed = app.model.st.borrow().connect.bookmarks != bookmarks;
    if !changed {
        return;
    }
    let rows: Vec<BookmarkRow> = bookmarks.iter().map(bookmark_row).collect();
    app.ui
        .global::<ConnectState>()
        .set_bookmarks(ModelRc::new(VecModel::from(rows)));
    app.model.st.borrow_mut().connect.bookmarks = bookmarks;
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
}
