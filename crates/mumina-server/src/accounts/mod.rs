//! Accounts at run time: letting devices in, answering `AccountRequest`s, and keeping connected
//! sessions and the lists they show in line with the database.
//!
//! The database is the only truth. The command line may change it at any time, so everything
//! here is decided from what it says now, and [`Accounts::refresh`] applies it to the roster.

mod auth;
mod pairing;
mod requests;
mod roster;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mumina_protocol::{
    AccountEvent, AccountId, AccountInfo, ControlMessage, DeviceInfo, InviteInfo, PublicKeyBytes,
    ServerCapabilities, ServerNotice, SessionId,
};
use tokio::sync::{RwLock, mpsc};
use tracing::{info, warn};

use crate::config::ServerError;
use crate::arcade::Arcade;
use crate::owner::settings::LiveConfig;
use crate::server::disconnect;
use crate::state::{ActiveSession, ServerState};
use crate::store::ServerStore;
use crate::store::accounts as db;

use pairing::{Attempts, Pairings};
pub(crate) use roster::AskedLists;

/// How often to look for changes made with the command line.
const EXTERNAL_CHANGE_POLL: Duration = Duration::from_secs(2);

/// How long one client that does not read may hold up the others.
const SEND_TIMEOUT: Duration = Duration::from_secs(1);

pub(crate) struct Accounts {
    store: ServerStore,
    state: Arc<RwLock<ServerState>>,
    parties: Arc<crate::watch_party::WatchPartyHub>,
    arcade: Arcade,
    config: Arc<LiveConfig>,
    /// The web client, which stays as it is until the server restarts.
    offered: ServerCapabilities,
    notice: Mutex<Option<Notice>>,
    guesses: Mutex<Guesses>,
    /// Held from reading the database until what it said is sent, so that an older list never
    /// arrives after a newer one.
    order: tokio::sync::Mutex<()>,
}

/// Something everyone is told, and when it happens if that is known.
struct Notice {
    text: &'static str,
    restart_at: Option<Instant>,
}

#[derive(Default)]
struct Guesses {
    pairings: Pairings,
    attempts: Attempts,
}

/// What may be different from what clients were last told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// Someone connected or disconnected. Only lists that were asked for are sent again.
    Presence(AccountId),
    /// The devices of an account.
    Devices(AccountId),
    /// A name, a role, or whether an account is enabled.
    Account,
    Invites,
    /// An invite or a pairing code added a device.
    Enrolled(AccountId),
    /// The command line changed something.
    External,
}

impl Change {
    const fn accounts(self) -> bool {
        !matches!(self, Self::Invites)
    }

    /// A demoted or disabled account loses its invites, so that counts too.
    const fn invites(self) -> bool {
        !matches!(self, Self::Presence(_) | Self::Devices(_))
    }
}

/// Lists as the database has them, without who is online.
#[derive(Default)]
struct Lists {
    devices: HashMap<AccountId, Vec<DeviceInfo>>,
    accounts: Option<Vec<AccountInfo>>,
    invites: Option<Vec<InviteInfo>>,
}

/// Who gets a set of lists.
#[derive(Debug, Clone, Copy)]
enum Audience {
    /// Every session that may see them.
    Allowed,
    /// Those that have asked for them before.
    Asked,
    /// The one that asks now. Its permission is already checked.
    Only(SessionId),
}

type Delivery = (crate::state::ControlTarget, ControlMessage);

impl Accounts {
    pub(crate) fn new(
        config: Arc<LiveConfig>,
        store: ServerStore,
        state: Arc<RwLock<ServerState>>,
        parties: Arc<crate::watch_party::WatchPartyHub>,
        arcade: Arcade,
    ) -> Self {
        let offered = ServerCapabilities {
            web_url: config.get().effective_web_url(),
            server_admin: true,
            ..ServerCapabilities::default()
        };
        Self {
            offered,
            store,
            state,
            parties,
            arcade,
            config,
            notice: Mutex::default(),
            guesses: Mutex::default(),
            order: tokio::sync::Mutex::default(),
        }
    }

    /// What to tell clients about this server while it has an enabled admin, or has none.
    pub(crate) fn capabilities(&self, has_admin: bool) -> ServerCapabilities {
        let config = self.config.get();
        let notice = self.notice().as_ref().map(|notice| ServerNotice {
            text: notice.text.to_string(),
            restart_in_secs: notice.restart_at.map(|at| {
                let left = at.saturating_duration_since(Instant::now());
                u32::try_from(left.as_secs()).unwrap_or(u32::MAX)
            }),
        });
        ServerCapabilities {
            open_channels: !has_admin,
            member_invites: config.allow_member_invites,
            max_screen_share_bitrate_kbps: config.max_screen_share_bitrate_kbps,
            max_upload_bytes: Some(config.max_upload_bytes),
            notice,
            arcade: self.arcade.is_on(),
            ..self.offered.clone()
        }
    }

    fn notice(&self) -> MutexGuard<'_, Option<Notice>> {
        self.notice.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Show everyone `text` until it is withdrawn.
    pub(crate) async fn announce(&self, text: &'static str, restart_at: Option<Instant>) {
        *self.notice() = Some(Notice { text, restart_at });
        self.announce_capabilities().await;
    }

    pub(crate) async fn withdraw_notice(&self) {
        if self.notice().take().is_some() {
            self.announce_capabilities().await;
        }
    }

    /// Tell everyone what the server offers now.
    pub(crate) async fn announce_capabilities(&self) {
        let state = self.state.read().await;
        let message = ControlMessage::CapabilitiesUpdated(self.capabilities(state.has_admin));
        for tx in state.all_control_txs() {
            tx.send(message.clone());
        }
    }

    /// The name of the SuperUser behind `session_id`, or why it may not run the server.
    pub(crate) async fn require_superuser(
        &self,
        session_id: SessionId,
    ) -> Result<String, ServerError> {
        let refused = || ServerError::Store("Only a SuperUser can do that.".into());
        let (account, device) = {
            let state = self.state.read().await;
            let session = state.sessions.get(&session_id).ok_or_else(refused)?;
            (session.peer.account_id, session.device)
        };
        let account = self
            .store
            .accounts_db(move |conn, _| db::acting_account(conn, &account, &device))
            .await?;
        if account.superuser {
            Ok(account.display_name)
        } else {
            Err(refused())
        }
    }

    fn guesses(&self) -> MutexGuard<'_, Guesses> {
        self.guesses.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A session of `account` has ended, and is no longer in the roster.
    pub(crate) async fn disconnected(&self, account: AccountId, device: PublicKeyBytes) {
        let seen = self
            .store
            .accounts_db(move |conn, now| {
                Ok::<_, ServerError>(db::touch_device(conn, &device, now)?)
            })
            .await;
        if let Err(error) = seen {
            warn!(%error, "could not save when a device was last seen");
        }
        self.refresh(Change::Presence(account)).await;
    }

    /// Apply changes made with the command line, until the task is aborted.
    pub(crate) async fn follow_external_changes(self: Arc<Self>) {
        let mut seen = None;
        let mut poll = tokio::time::interval(EXTERNAL_CHANGE_POLL);
        poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            poll.tick().await;
            let version = self
                .store
                .accounts_db(|conn, _| Ok::<_, ServerError>(db::data_version(conn)?))
                .await;
            match version {
                Ok(version) => {
                    if seen.replace(version).is_some_and(|old| old != version) {
                        self.refresh(Change::External).await;
                    }
                }
                Err(error) => warn!(%error, "could not look for account changes"),
            }
        }
    }

    /// Bring the connected sessions in line with the database: update names and roles, disconnect
    /// devices and accounts that lost their access, and send the lists `change` affects.
    pub(crate) async fn refresh(&self, change: Change) {
        let _order = self.order.lock().await;
        let audience = match change {
            Change::Presence(_) => Audience::Asked,
            _ => Audience::Allowed,
        };
        // Sessions that register after this are left alone: the snapshot may be older than they
        // are, and each new session refreshes once itself.
        let (sessions, devices_of) = {
            let state = self.state.read().await;
            let sessions: Vec<SessionId> = state.sessions.keys().copied().collect();
            let accounts = state.sessions.values().map(|s| s.peer.account_id);
            let devices_of: HashSet<AccountId> = match change {
                Change::External => accounts.collect(),
                Change::Presence(id) | Change::Devices(id) | Change::Enrolled(id) => {
                    accounts.filter(|a| *a == id).collect()
                }
                Change::Account | Change::Invites => HashSet::new(),
            };
            (sessions, devices_of)
        };
        let read = self
            .store
            .accounts_db(move |conn, now| {
                let mut lists = Lists::default();
                for account in devices_of {
                    lists.devices.insert(account, db::devices(conn, &account)?);
                }
                if change.accounts() {
                    lists.accounts = Some(db::list_accounts(conn)?);
                }
                if change.invites() {
                    lists.invites = Some(db::list_invites(conn, None, now)?);
                }
                Ok::<_, ServerError>((db::snapshot(conn)?, lists))
            })
            .await;
        let (snapshot, lists) = match read {
            Ok(read) => read,
            Err(error) => {
                warn!(%error, "could not read the accounts");
                return;
            }
        };

        let allow_bots = self.config.get().allow_bots;
        let applied = self
            .parties
            .update_roster(
                &self.state,
                |roster| roster.apply_accounts(&sessions, &snapshot, allow_bots),
                |applied| &applied.renamed,
            )
            .await;
        for kicked in applied.kicked {
            info!(
                session_id = kicked.session_id,
                reason = kicked.reason,
                "disconnecting"
            );
            disconnect(kicked.conn, &kicked.control_tx, kicked.reason);
        }
        for (session_id, name) in applied.renamed {
            self.arcade.renamed(session_id, &name);
        }
        let capabilities = applied
            .has_admin
            .map(|has_admin| ControlMessage::CapabilitiesUpdated(self.capabilities(has_admin)));
        for message in applied.messages.into_iter().chain(capabilities) {
            for tx in &applied.control_targets {
                tx.send(message.clone());
            }
        }
        self.send_lists(&lists, audience).await;
    }

    /// Fill in who is online and send each session in `audience` what it may see.
    async fn send_lists(&self, lists: &Lists, audience: Audience) {
        let deliveries = {
            let mut state = self.state.write().await;
            if let Audience::Only(id) = audience
                && let Some(session) = state.sessions.get_mut(&id)
            {
                session.asked.devices |= !lists.devices.is_empty();
                session.asked.accounts |= lists.accounts.is_some();
            }
            let accounts: HashSet<AccountId> =
                state.sessions.values().map(|s| s.peer.account_id).collect();
            let devices: HashSet<PublicKeyBytes> =
                state.sessions.values().map(|s| s.device).collect();
            let mut out = Vec::new();
            for (id, session) in &state.sessions {
                if matches!(audience, Audience::Only(only) if only != *id) {
                    continue;
                }
                self.lists_for(session, lists, audience, &accounts, &devices, &mut out);
            }
            out
        };
        for (tx, message) in deliveries {
            tx.send(message);
        }
    }

    fn lists_for(
        &self,
        session: &ActiveSession,
        lists: &Lists,
        audience: Audience,
        online_accounts: &HashSet<AccountId>,
        online_devices: &HashSet<PublicKeyBytes>,
        out: &mut Vec<Delivery>,
    ) {
        let peer = &session.peer;
        let only = matches!(audience, Audience::Only(_));
        let all_allowed = matches!(audience, Audience::Allowed);
        let mut push = |event| out.push((session.control_target(), event_message(event)));
        if let Some(devices) = lists.devices.get(&peer.account_id)
            && (all_allowed || session.asked.devices)
        {
            let mut devices = devices.clone();
            for device in &mut devices {
                device.online = online_devices.contains(&device.pubkey);
                device.current = device.pubkey == session.device;
            }
            push(AccountEvent::Devices(devices));
        }
        if let Some(accounts) = &lists.accounts
            && (only || (peer.is_admin && (all_allowed || session.asked.accounts)))
        {
            let mut accounts = accounts.clone();
            for account in &mut accounts {
                account.online = online_accounts.contains(&account.account_id);
            }
            push(AccountEvent::Accounts(accounts));
        }
        if let Some(invites) = &lists.invites {
            // A single session's list was already made for it.
            if only || peer.is_admin {
                push(AccountEvent::Invites(invites.clone()));
            } else if self.config.get().allow_member_invites && !peer.is_bot {
                let own = invites
                    .iter()
                    .filter(|i| i.created_by == Some(peer.account_id))
                    .cloned()
                    .collect();
                push(AccountEvent::Invites(own));
            }
        }
    }
}

fn event_message(event: AccountEvent) -> ControlMessage {
    ControlMessage::AccountEvent(event)
}

/// Send without letting one stuck client block the others for long. Its connection times out by
/// itself.
async fn deliver(tx: &mpsc::Sender<ControlMessage>, message: ControlMessage) {
    let _ = tx.send_timeout(message, SEND_TIMEOUT).await;
}
