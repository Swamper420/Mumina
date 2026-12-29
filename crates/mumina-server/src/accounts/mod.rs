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
use std::time::Duration;

use mumina_protocol::{
    AccountEvent, AccountId, AccountInfo, ControlMessage, DeviceInfo, InviteInfo, PublicKeyBytes,
    ServerCapabilities, SessionId,
};
use tokio::sync::{RwLock, mpsc};
use tracing::{info, warn};

use crate::config::{ServerConfig, ServerError};
use crate::games::Games;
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
    games: Arc<Games>,
    allow_bots: bool,
    allow_member_invites: bool,
    /// What the server offers whoever its admins are.
    offered: ServerCapabilities,
    guesses: Mutex<Guesses>,
    /// Held from reading the database until what it said is sent, so that an older list never
    /// arrives after a newer one.
    order: tokio::sync::Mutex<()>,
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
        config: &ServerConfig,
        store: ServerStore,
        state: Arc<RwLock<ServerState>>,
        parties: Arc<crate::watch_party::WatchPartyHub>,
        games: Arc<Games>,
    ) -> Self {
        let offered = ServerCapabilities {
            member_invites: config.allow_member_invites,
            web_url: config.effective_web_url(),
            moderation: true,
            max_screen_share_bitrate_kbps: config.max_screen_share_bitrate_kbps,
            ..games.offered()
        };
        Self {
            offered,
            store,
            state,
            parties,
            games,
            allow_bots: config.allow_bots,
            allow_member_invites: config.allow_member_invites,
            guesses: Mutex::default(),
            order: tokio::sync::Mutex::default(),
        }
    }

    /// What to tell clients about this server while it has an enabled admin, or has none.
    pub(crate) fn capabilities(&self, has_admin: bool) -> ServerCapabilities {
        ServerCapabilities {
            open_channels: !has_admin,
            ..self.offered.clone()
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

        let applied = self
            .parties
            .update_roster(
                &self.state,
                |roster| roster.apply_accounts(&sessions, &snapshot, self.allow_bots),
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
            self.games.renamed(session_id, &name).await;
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
            } else if self.allow_member_invites && !peer.is_bot {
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
