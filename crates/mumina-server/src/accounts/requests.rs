//! Answers `AccountRequest`s. Who may do what is checked here, against the database.

use std::time::{Duration, Instant};

use mumina_protocol::{
    AccountEvent, AccountId, AccountRequest, ControlMessage, InviteKind, PAIRING_TTL_SECS,
    PublicKeyBytes, Role, SessionId, format_pairing_code,
};
use rusqlite::Connection;
use tokio::sync::mpsc;
use tracing::{info, warn};

use super::{Accounts, Audience, Change, Lists, deliver, event_message};
use crate::config::ServerError;
use crate::store::accounts::{self as db, Account};

/// The session a request came from.
#[derive(Clone, Copy)]
struct Actor {
    session_id: SessionId,
    account: AccountId,
    device: PublicKeyBytes,
}

fn refuse<T>(message: &str) -> Result<T, ServerError> {
    Err(ServerError::Store(message.to_string()))
}

fn require_admin(account: &Account) -> Result<(), ServerError> {
    if account.role == Role::Admin {
        Ok(())
    } else {
        refuse("Only admins can do that.")
    }
}

fn require_superuser(account: &Account) -> Result<(), ServerError> {
    if account.superuser {
        Ok(())
    } else {
        refuse("Only a SuperUser can do that.")
    }
}

/// The account an admin wants to do something to. Admins have no power over SuperUsers.
fn target_of(conn: &Connection, me: &Account, target: &AccountId) -> Result<Account, ServerError> {
    require_admin(me)?;
    let Some(target) = db::account(conn, target)? else {
        return refuse("Unknown account.");
    };
    if target.superuser && !me.superuser {
        return refuse("Only a SuperUser can do that to a SuperUser.");
    }
    Ok(target)
}

/// Refuse when nobody could run the server from a client anymore without `target`.
fn keep_a_superuser(conn: &Connection, target: &Account) -> Result<(), ServerError> {
    if target.superuser && !db::has_other_superuser(conn, &target.id)? {
        return refuse("This is the only SuperUser. Make someone else one first.");
    }
    Ok(())
}

/// Members may only bring in other members, and only where the server allows it.
fn check_may_invite(
    account: &Account,
    kind: &InviteKind,
    members_may: bool,
) -> Result<(), ServerError> {
    match account.role {
        Role::Admin => Ok(()),
        Role::Member if members_may => match kind {
            InviteKind::NewAccount { role: Role::Member } => Ok(()),
            _ => refuse("You can only invite members."),
        },
        _ => refuse("Only admins can invite people to this server."),
    }
}

impl Accounts {
    pub(crate) async fn handle(
        &self,
        request: AccountRequest,
        session_id: SessionId,
        reply: &mpsc::Sender<ControlMessage>,
    ) {
        let actor = {
            let state = self.state.read().await;
            state.sessions.get(&session_id).map(|s| Actor {
                session_id,
                account: s.peer.account_id,
                device: s.device,
            })
        };
        let Some(actor) = actor else {
            return;
        };
        let message = match self.perform(request, actor, reply).await {
            Ok(()) => return,
            Err(ServerError::Store(message)) => message,
            Err(error) => {
                warn!(session_id, %error, "an account request failed");
                "The server could not do that.".to_string()
            }
        };
        deliver(reply, event_message(AccountEvent::Error { message })).await;
    }

    /// Run `action` as `actor`, unless its device or account has lost its access.
    async fn act<T: Send + 'static>(
        &self,
        actor: Actor,
        action: impl FnOnce(&Connection, &Account, i64) -> Result<T, ServerError> + Send + 'static,
    ) -> Result<T, ServerError> {
        self.store
            .accounts_db(move |conn, now| {
                let account = db::acting_account(conn, &actor.account, &actor.device)?;
                action(conn, &account, now)
            })
            .await
    }

    /// Write what an admin did into the change log.
    async fn log(&self, (who, what): (String, String)) {
        self.store.log_change(who, vec![what]).await;
    }

    /// Send the session that asked the lists `read` returns.
    async fn answer(
        &self,
        actor: Actor,
        read: impl FnOnce(&Connection, &Account, i64) -> Result<Lists, ServerError> + Send + 'static,
    ) -> Result<(), ServerError> {
        let _order = self.order.lock().await;
        let lists = self.act(actor, read).await?;
        self.send_lists(&lists, Audience::Only(actor.session_id))
            .await;
        Ok(())
    }

    async fn perform(
        &self,
        request: AccountRequest,
        actor: Actor,
        reply: &mpsc::Sender<ControlMessage>,
    ) -> Result<(), ServerError> {
        match request {
            AccountRequest::SetDisplayName { display_name } => {
                self.act(actor, move |conn, me, _| {
                    db::set_display_name(conn, &me.id, &display_name)
                })
                .await?;
                self.refresh(Change::Account).await;
            }
            AccountRequest::ListDevices => {
                self.answer(actor, |conn, me, _| {
                    let mut lists = Lists::default();
                    lists.devices.insert(me.id, db::devices(conn, &me.id)?);
                    Ok(lists)
                })
                .await?;
            }
            AccountRequest::RenameDevice { device, label } => {
                self.act(actor, move |conn, me, _| {
                    db::rename_device(conn, &me.id, &device, &label)
                })
                .await?;
                self.refresh(Change::Devices(actor.account)).await;
            }
            AccountRequest::RevokeDevice { device } => {
                self.act(actor, move |conn, me, now| {
                    db::revoke_device(conn, &me.id, &device, now)
                })
                .await?;
                // The device may have shown its holder a code.
                self.guesses().pairings.cancel(&actor.account);
                self.refresh(Change::Devices(actor.account)).await;
            }
            AccountRequest::CreateDevicePairing => {
                let code = self
                    .guesses()
                    .pairings
                    .create(actor.account, Instant::now());
                // Checked after the code exists. If the device is revoked meanwhile, either this
                // fails or the revocation cancels the code.
                if let Err(error) = self.act(actor, |_, _, _| Ok(())).await {
                    self.guesses().pairings.cancel(&actor.account);
                    return Err(error);
                }
                let event = AccountEvent::PairingCreated {
                    code: format_pairing_code(&code),
                    expires_in_secs: PAIRING_TTL_SECS,
                };
                deliver(reply, event_message(event)).await;
            }
            AccountRequest::CancelDevicePairing => {
                self.guesses().pairings.cancel(&actor.account);
            }
            AccountRequest::ListInvites => {
                self.answer(actor, |conn, me, now| {
                    let by = (me.role != Role::Admin).then_some(&me.id);
                    Ok(Lists {
                        invites: Some(db::list_invites(conn, by, now)?),
                        ..Lists::default()
                    })
                })
                .await?;
            }
            AccountRequest::CreateInvite {
                kind,
                max_uses,
                expires_in_secs,
            } => {
                let members_may = self.config.get().allow_member_invites;
                let lifetime = expires_in_secs.map(Duration::from_secs);
                let (invite, token) = self
                    .act(actor, move |conn, me, now| {
                        check_may_invite(me, &kind, members_may)?;
                        if let InviteKind::RecoverAccount { account_id } = &kind {
                            // Whoever uses it is signed in as that account.
                            target_of(conn, me, account_id)?;
                        }
                        db::create_invite(conn, &kind, Some(&me.id), max_uses, lifetime, now)
                    })
                    .await?;
                info!(session_id = actor.session_id, invite = %invite.invite_id, "invite created");
                let event = AccountEvent::InviteCreated { invite, token };
                deliver(reply, event_message(event)).await;
                self.refresh(Change::Invites).await;
            }
            AccountRequest::RevokeInvite { invite_id } => {
                self.act(actor, move |conn, me, now| {
                    let by = (me.role != Role::Admin).then_some(&me.id);
                    db::revoke_invite(conn, &invite_id, by, now)
                })
                .await?;
                self.refresh(Change::Invites).await;
            }
            AccountRequest::ListAccounts => {
                self.answer(actor, |conn, me, _| {
                    require_admin(me)?;
                    Ok(Lists {
                        accounts: Some(db::list_accounts(conn)?),
                        ..Lists::default()
                    })
                })
                .await?;
            }
            AccountRequest::SetRole { account_id, role } => {
                let done = self
                    .act(actor, move |conn, me, now| {
                        let target = target_of(conn, me, &account_id)?;
                        if role != Role::Admin {
                            keep_a_superuser(conn, &target)?;
                        }
                        db::set_role(conn, &account_id, role, now)?;
                        let what = format!("Role of {}: {role:?}", target.display_name);
                        Ok((me.display_name.clone(), what))
                    })
                    .await?;
                info!(session_id = actor.session_id, ?role, "account role changed");
                self.log(done).await;
                self.refresh(Change::Account).await;
            }
            AccountRequest::SetDisabled {
                account_id,
                disabled,
            } => {
                let done = self
                    .act(actor, move |conn, me, now| {
                        let target = target_of(conn, me, &account_id)?;
                        if disabled && account_id == me.id {
                            return refuse("You cannot disable your own account.");
                        }
                        db::set_disabled(conn, &account_id, disabled, now)?;
                        let what = if disabled { "banned" } else { "unbanned" };
                        let what = format!("{} {what}", target.display_name);
                        Ok((me.display_name.clone(), what))
                    })
                    .await?;
                self.log(done).await;
                if disabled {
                    self.guesses().pairings.cancel(&account_id);
                }
                info!(
                    session_id = actor.session_id,
                    disabled, "account enabled or disabled"
                );
                self.refresh(Change::Account).await;
            }
            AccountRequest::SetMuted { account_id, muted } => {
                self.act(actor, move |conn, me, now| {
                    target_of(conn, me, &account_id)?;
                    db::set_muted(conn, &account_id, muted, now)
                })
                .await?;
                info!(
                    session_id = actor.session_id,
                    muted, "account muted or unmuted"
                );
                self.refresh(Change::Account).await;
            }
            AccountRequest::RenameAccount {
                account_id,
                display_name,
            } => {
                self.act(actor, move |conn, me, _| {
                    target_of(conn, me, &account_id)?;
                    db::set_display_name(conn, &account_id, &display_name)
                })
                .await?;
                info!(session_id = actor.session_id, "account renamed");
                self.refresh(Change::Account).await;
            }
            AccountRequest::SignOutAccount { account_id } => {
                let (devices, done) = self
                    .act(actor, move |conn, me, now| {
                        let target = target_of(conn, me, &account_id)?;
                        if account_id == me.id {
                            return refuse("Remove your own devices one by one instead.");
                        }
                        let devices = db::sign_out(conn, &account_id, now)?;
                        let what = format!("{} signed out everywhere", target.display_name);
                        Ok((devices, (me.display_name.clone(), what)))
                    })
                    .await?;
                self.log(done).await;
                // One of the devices may have shown its holder a code.
                self.guesses().pairings.cancel(&account_id);
                info!(
                    session_id = actor.session_id,
                    devices, "account signed out everywhere"
                );
                self.refresh(Change::Account).await;
            }
            AccountRequest::SetSuperUser { account_id, on } => {
                let done = self
                    .act(actor, move |conn, me, now| {
                        require_superuser(me)?;
                        let target = target_of(conn, me, &account_id)?;
                        if !on {
                            keep_a_superuser(conn, &target)?;
                        }
                        db::set_superuser(conn, &account_id, on, now)?;
                        let what = if on { "is" } else { "is not" };
                        let what = format!("{} {what} a SuperUser now", target.display_name);
                        Ok((me.display_name.clone(), what))
                    })
                    .await?;
                if on {
                    // Somebody else may have been shown the code.
                    self.guesses().pairings.cancel(&account_id);
                }
                info!(session_id = actor.session_id, on, "SuperUser changed");
                self.log(done).await;
                self.refresh(Change::Account).await;
            }
        }
        Ok(())
    }
}
