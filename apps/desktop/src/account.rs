//! Settings → Account & Devices and Members & Invites: maps the server's account lists onto
//! `AccountState` and sends the requests. Codes and links only ever go to the screen and the
//! clipboard, never to a log.

use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use mumina_client_core::{AccountSnapshot, ClientSnapshot, InviteSecret};
use mumina_protocol::{
    AccountEvent, AccountId, AccountInfo, AccountRequest, DeviceInfo, InviteInfo,
    MAX_DISPLAY_NAME_CHARS, Role,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::AccountInvitesPresenter;
use crate::ui_util::string_model;
use crate::{AccountState, SettingsState};

mod pairing;
mod text;
use text::Action;

/// What the account may see and do; a change means loading the lists again.
#[derive(Clone, PartialEq, Eq)]
struct Access {
    account_id: AccountId,
    admin: bool,
    superuser: bool,
    invite: bool,
}

#[derive(Default)]
pub struct AccountUi {
    /// Settings is open: keep the lists loaded.
    open: bool,
    access: Option<Access>,
    /// Whose lists and links are held. Outlives a lost connection.
    owner: Option<AccountId>,
    devices: Vec<DeviceInfo>,
    invites: Vec<InviteInfo>,
    accounts: Vec<AccountInfo>,
    pairing: pairing::Pairing,
    /// Waiting for the confirmation dialog.
    asked: Option<Action>,
}

fn state(app: &AccountInvitesPresenter) -> AccountState<'_> {
    app.ui.global::<AccountState>()
}

pub fn install(app: &Rc<AccountInvitesPresenter>) {
    let st = state(app);
    st.set_invite_roles(string_model(text::ROLES.map(|(name, _)| name)));
    st.set_invite_use_names(string_model(text::USES.map(|(name, _)| name)));
    st.set_invite_expiry_names(string_model(text::EXPIRIES.map(|(name, _)| name)));
    pairing::install(app);
    let a = Rc::clone(app);
    st.on_copy(move |text| crate::clipboard::copy_text(&a, text));
    let a = Rc::clone(app);
    st.on_save_display_name(move || save_display_name(&a));
    let a = Rc::clone(app);
    st.on_invite_edited(move || check_invite(&a));
    let a = Rc::clone(app);
    st.on_create_invite(move || create_invite(&a));
    let a = Rc::clone(app);
    st.on_dismiss_invite(move || forget_invite_link(&a));
    let a = Rc::clone(app);
    st.on_ask_revoke_device(move |id| {
        let action = a
            .model
            .borrow()
            .devices
            .iter()
            .find(|d| text::row_id(&d.pubkey) == id.as_str())
            .map(|d| Action::RevokeDevice {
                device: d.pubkey,
                label: text::device_name(d),
            });
        ask(&a, action);
    });
    let a = Rc::clone(app);
    st.on_ask_revoke_invite(move |id| {
        let action = {
            let ui = &a.model.borrow();
            ui.invites
                .iter()
                .find(|i| i.invite_id == id.as_str())
                .map(|i| Action::RevokeInvite {
                    invite_id: i.invite_id.clone(),
                    title: text::invite_title(i, &ui.accounts),
                })
        };
        ask(&a, action);
    });
    let a = Rc::clone(app);
    st.on_ask_set_admin(move |id, admin| {
        let action = find_account(&a, &id).map(|(account_id, username)| Action::SetAdmin {
            account_id,
            username,
            admin,
        });
        ask(&a, action);
    });
    let a = Rc::clone(app);
    st.on_ask_set_superuser(move |id, on| {
        let action = find_account(&a, &id).map(|(account_id, username)| Action::SetSuperUser {
            account_id,
            username,
            on,
        });
        ask(&a, action);
    });
    let a = Rc::clone(app);
    st.on_ask_set_disabled(move |id, disabled| {
        let action = find_account(&a, &id).map(|(account_id, username)| Action::SetDisabled {
            account_id,
            username,
            disabled,
        });
        ask(&a, action);
    });
    let a = Rc::clone(app);
    st.on_ask_recover(move |id| {
        let action = find_account(&a, &id).map(|(account_id, username)| Action::Recover {
            account_id,
            username,
        });
        ask(&a, action);
    });
    let a = Rc::clone(app);
    st.on_ask_sign_out(move |id| {
        let action = find_account(&a, &id).map(|(account_id, username)| Action::SignOut {
            account_id,
            username,
        });
        ask(&a, action);
    });
    let a = Rc::clone(app);
    st.on_set_muted(move |id, muted| {
        if let Some((account_id, _)) = find_account(&a, &id) {
            state(&a).set_error(SharedString::new());
            request(&a, AccountRequest::SetMuted { account_id, muted });
        }
    });
    let a = Rc::clone(app);
    st.on_rename(move |id| rename(&a, &id));
    let a = Rc::clone(app);
    st.on_confirm(move || {
        let action = a.model.borrow_mut().asked.take();
        let st = state(&a);
        st.set_confirm_open(false);
        st.set_error(SharedString::new());
        if let Some(action) = action {
            request(&a, action.into_request());
        }
    });
    let a = Rc::clone(app);
    st.on_cancel_confirm(move || cancel_question(&a));
}

fn find_account(app: &AccountInvitesPresenter, id: &str) -> Option<(AccountId, String)> {
    let ui = &app.model.borrow();
    ui.accounts
        .iter()
        .find(|a| text::row_id(&a.account_id) == id)
        .map(|a| (a.account_id, a.username.clone()))
}

fn ask(app: &AccountInvitesPresenter, action: Option<Action>) {
    // Gone from the list since it was drawn.
    let Some(action) = action else { return };
    let question = action.question();
    let st = state(app);
    st.set_confirm_title(question.title.into());
    st.set_confirm_body(question.body.into());
    st.set_confirm_text(question.confirm.into());
    st.set_confirm_danger(question.danger);
    app.model.borrow_mut().asked = Some(action);
    st.set_confirm_open(true);
}

fn cancel_question(app: &AccountInvitesPresenter) {
    app.model.borrow_mut().asked = None;
    state(app).set_confirm_open(false);
}

fn request(app: &Rc<AccountInvitesPresenter>, request: AccountRequest) {
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.account_request(request).await },
        |app, res| {
            if let Err(e) = res {
                failed(app, e.to_string());
            }
        },
    );
}

fn failed(app: &AccountInvitesPresenter, message: String) {
    let st = state(app);
    st.set_pairing_busy(false);
    st.set_invite_busy(false);
    st.set_devices_loading(false);
    st.set_invites_loading(false);
    st.set_accounts_loading(false);
    if app.model.borrow().open {
        app.sound(mumina_client_core::SoundCue::Fail);
        st.set_error(message.into());
    } else {
        app.error(message);
    }
}

fn save_display_name(app: &Rc<AccountInvitesPresenter>) {
    let st = state(app);
    let name = text::clip(&st.get_display_name_draft(), MAX_DISPLAY_NAME_CHARS);
    st.set_display_name_draft(name.clone().into());
    if name.is_empty() {
        st.set_display_name_draft(st.get_display_name());
    } else if name != st.get_display_name().as_str() {
        st.set_error(SharedString::new());
        request(app, AccountRequest::SetDisplayName { display_name: name });
    }
}

fn rename(app: &Rc<AccountInvitesPresenter>, id: &str) {
    let st = state(app);
    let display_name = text::clip(&st.get_rename_draft(), MAX_DISPLAY_NAME_CHARS);
    if let Some((account_id, _)) = find_account(app, id).filter(|_| !display_name.is_empty()) {
        st.set_rename_draft(display_name.clone().into());
        st.set_error(SharedString::new());
        request(
            app,
            AccountRequest::RenameAccount {
                account_id,
                display_name,
            },
        );
    }
}

fn invite_form(st: &AccountState<'_>) -> Result<AccountRequest, &'static str> {
    let role = if st.get_is_admin() {
        st.get_invite_role()
    } else {
        0
    };
    text::new_invite(role, st.get_invite_uses(), st.get_invite_expiry())
}

fn check_invite(app: &AccountInvitesPresenter) {
    let st = state(app);
    st.set_invite_problem(invite_form(&st).err().unwrap_or_default().into());
}

fn create_invite(app: &Rc<AccountInvitesPresenter>) {
    let st = state(app);
    if st.get_invite_busy() {
        return;
    }
    match invite_form(&st) {
        Ok(invite) => {
            st.set_invite_busy(true);
            st.set_error(SharedString::new());
            request(app, invite);
        }
        Err(problem) => st.set_invite_problem(problem.into()),
    }
}

fn show_invite_link(app: &AccountInvitesPresenter, invite: &InviteInfo, token: String) {
    let (title, web) = {
        let ui = app.model.borrow();
        let url = app
            .current()
            .as_ref()
            .and_then(|s| s.capabilities.web_url.clone());
        (
            text::invite_title(invite, &ui.accounts),
            url.map(|url| text::web_link(&url, "invite", &token)),
        )
    };
    let link = app.ctrl.share_uri(InviteSecret::Invite(token));
    let st = state(app);
    st.set_invite_busy(false);
    st.set_new_invite_title(format!("New: {title}").into());
    st.set_new_invite_web_link(web.unwrap_or_default().into());
    st.set_new_invite_link(link.unwrap_or_default().into());
}

fn forget_invite_link(app: &AccountInvitesPresenter) {
    let st = state(app);
    st.set_new_invite_link(SharedString::new());
    st.set_new_invite_web_link(SharedString::new());
}

/// Settings opened.
pub fn opened(app: &Rc<AccountInvitesPresenter>) {
    app.model.borrow_mut().open = true;
    let st = state(app);
    st.set_error(SharedString::new());
    st.set_display_name_draft(st.get_display_name());
    load(app);
    pairing::resume(app);
}

/// Settings closed: a new invite link goes away for good, a pairing code stays valid.
pub fn closed(app: &Rc<AccountInvitesPresenter>) {
    app.model.borrow_mut().open = false;
    state(app).set_managed(SharedString::new());
    pairing::pause(app);
    forget_invite_link(app);
    cancel_question(app);
}

fn load(app: &Rc<AccountInvitesPresenter>) {
    let access = app.model.borrow().access.clone();
    let Some(access) = access else { return };
    let st = state(app);
    st.set_devices_loading(true);
    request(app, AccountRequest::ListDevices);
    if access.invite {
        st.set_invites_loading(true);
        request(app, AccountRequest::ListInvites);
    }
    if access.admin {
        st.set_accounts_loading(true);
        request(app, AccountRequest::ListAccounts);
    }
}

fn signed_in(snap: &ClientSnapshot) -> Option<&AccountSnapshot> {
    snap.account
        .as_ref()
        .filter(|_| crate::view::is_connected(snap))
}

pub fn on_snapshot(app: &Rc<AccountInvitesPresenter>, snap: &ClientSnapshot) {
    let st = state(app);
    let account = signed_in(snap);
    let access = account.map(|a| Access {
        account_id: a.account_id,
        admin: a.role == Role::Admin,
        superuser: snap.can_run_server(),
        invite: a.role == Role::Admin
            || (a.role == Role::Member && snap.capabilities.member_invites),
    });
    if app.model.borrow().access == access && account.is_none() {
        return;
    }
    let new_owner = access
        .as_ref()
        .is_some_and(|a| app.model.borrow().owner != Some(a.account_id));
    if new_owner {
        forget_everything(app);
        app.model.borrow_mut().owner = access.as_ref().map(|a| a.account_id);
    }
    if let Some(a) = account {
        // A name being typed stays; an untouched field follows the server.
        if st.get_display_name_draft() == st.get_display_name() {
            st.set_display_name_draft(a.display_name.clone().into());
        }
        st.set_display_name(a.display_name.clone().into());
        st.set_username(a.username.clone().into());
        st.set_role(
            match a.role {
                Role::Admin if a.superuser => "SUPERUSER",
                Role::Admin => "ADMIN",
                Role::Bot => "BOT",
                Role::Member => "",
            }
            .into(),
        );
        st.set_server_name(snap.server_name.clone().unwrap_or_default().into());
    }
    st.set_connected(account.is_some());
    st.set_is_admin(access.as_ref().is_some_and(|a| a.admin));
    st.set_can_make_superusers(access.as_ref().is_some_and(|a| a.superuser));
    let can_invite = access.as_ref().is_some_and(|a| a.invite);
    st.set_can_invite(can_invite);
    let ss = app.ui.global::<SettingsState>();
    if !can_invite && ss.get_tab() == "members" {
        ss.set_tab("account".into());
    }
    let changed = app.model.borrow().access != access;
    if changed {
        app.model.borrow_mut().access = access;
        cancel_question(app);
        check_invite(app);
        if app.model.borrow().open {
            load(app);
        }
    }
}

/// Another account: nothing on screen may be the last one's.
fn forget_everything(app: &AccountInvitesPresenter) {
    {
        let ui = &mut app.model.borrow_mut();
        ui.devices.clear();
        ui.invites.clear();
        ui.accounts.clear();
    }
    pairing::clear(app);
    forget_invite_link(app);
    let st = state(app);
    st.set_error(SharedString::new());
    st.set_display_name(SharedString::new());
    st.set_display_name_draft(SharedString::new());
    st.set_devices(ModelRc::default());
    st.set_invites(ModelRc::default());
    st.set_accounts(ModelRc::default());
    st.set_managed(SharedString::new());
}

pub fn on_event(app: &Rc<AccountInvitesPresenter>, event: AccountEvent) {
    let st = state(app);
    match event {
        AccountEvent::Devices(devices) => {
            st.set_devices_loading(false);
            let rows: Vec<_> = devices.iter().map(text::device_row).collect();
            st.set_devices(ModelRc::new(VecModel::from(rows)));
            let before = std::mem::replace(&mut app.model.borrow_mut().devices, devices.clone());
            pairing::devices_changed(app, &before, &devices);
        }
        AccountEvent::PairingCreated {
            code,
            expires_in_secs,
        } => pairing::show(app, code, expires_in_secs),
        AccountEvent::Invites(invites) => {
            st.set_invites_loading(false);
            app.model.borrow_mut().invites = invites;
            show_invites(app);
        }
        AccountEvent::InviteCreated { invite, token } => show_invite_link(app, &invite, token),
        AccountEvent::Accounts(mut accounts) => {
            st.set_accounts_loading(false);
            text::sort_accounts(&mut accounts);
            app.model.borrow_mut().accounts = accounts;
            show_accounts(app);
            // Invites name the people behind them.
            show_invites(app);
        }
        AccountEvent::Error { message } => failed(app, message),
    }
}

fn show_invites(app: &AccountInvitesPresenter) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let rows: Vec<_> = {
        let ui = &app.model.borrow();
        ui.invites
            .iter()
            .filter(|i| text::is_open(i, now))
            .map(|i| text::invite_row(i, &ui.accounts))
            .collect()
    };
    state(app).set_invites(ModelRc::new(VecModel::from(rows)));
}

fn show_accounts(app: &AccountInvitesPresenter) {
    let rows: Vec<_> = {
        let ui = &app.model.borrow();
        let own = ui.access.as_ref().map(|a| &a.account_id);
        let superuser = ui.access.as_ref().is_some_and(|a| a.superuser);
        ui.accounts
            .iter()
            .map(|a| text::account_row(a, own, superuser))
            .collect()
    };
    state(app).set_accounts(ModelRc::new(VecModel::from(rows)));
}
