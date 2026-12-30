//! Applies what the database says about accounts to the connected sessions.

use mumina_protocol::{ControlMessage, PeerInfo, Role, SessionId};
use tokio::sync::mpsc;

use crate::state::ServerState;
use crate::store::accounts::AccountSnapshot;
use crate::transport::PeerConn;

const DEVICE_REMOVED: &str = "This device was removed from its account.";
const ACCOUNT_DISABLED: &str = "This account was disabled.";
const BOTS_REFUSED: &str = "This server does not accept bots.";

/// Which lists a session has asked for, and so gets again when someone comes or goes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AskedLists {
    pub(crate) devices: bool,
    pub(crate) accounts: bool,
}

pub(super) struct Kicked {
    pub(super) session_id: SessionId,
    pub(super) conn: PeerConn,
    pub(super) control_tx: mpsc::Sender<ControlMessage>,
    pub(super) reason: &'static str,
}

/// What [`ServerState::apply_accounts`] changed, for the caller to pass on.
#[derive(Default)]
pub(super) struct Applied {
    pub(super) kicked: Vec<Kicked>,
    pub(super) renamed: Vec<(SessionId, String)>,
    /// Set when the server got its first enabled admin, or lost its last one.
    pub(super) has_admin: Option<bool>,
    /// For everyone in `control_targets`.
    pub(super) messages: Vec<ControlMessage>,
    pub(super) control_targets: Vec<crate::state::ControlTarget>,
}

impl ServerState {
    /// Bring `sessions` in line with `snapshot`.
    pub(super) fn apply_accounts(
        &mut self,
        sessions: &[SessionId],
        snapshot: &AccountSnapshot,
        allow_bots: bool,
    ) -> Applied {
        let mut applied = Applied::default();
        let has_admin = snapshot.has_admin();
        if self.has_admin != has_admin {
            self.has_admin = has_admin;
            applied.has_admin = Some(has_admin);
        }
        for id in sessions {
            let Some(session) = self.sessions.get_mut(id) else {
                continue;
            };
            let account = snapshot.accounts.get(&session.peer.account_id);
            let device = snapshot.devices.get(&session.device);
            let access = match (account, device) {
                (Some(account), _) if account.disabled => Err(ACCOUNT_DISABLED),
                (Some(account), Some((owner, label))) if *owner == account.id => {
                    if account.role == Role::Bot && !allow_bots {
                        Err(BOTS_REFUSED)
                    } else {
                        Ok((account, label))
                    }
                }
                _ => Err(DEVICE_REMOVED),
            };
            let (account, label) = match access {
                Ok(access) => access,
                Err(reason) => {
                    // Its connection closes in a moment. Until then it is nobody special.
                    session.peer.is_admin = false;
                    session.peer.is_superuser = false;
                    applied.kicked.push(Kicked {
                        session_id: *id,
                        conn: session.conn.clone(),
                        control_tx: session.control_tx.clone(),
                        reason,
                    });
                    continue;
                }
            };
            let peer = PeerInfo {
                username: account.username.clone(),
                display_name: account.display_name.clone(),
                device_label: label.clone(),
                is_admin: account.role == Role::Admin,
                is_bot: account.role == Role::Bot,
                is_superuser: account.superuser,
                server_muted: account.muted,
                ..session.peer.clone()
            };
            if peer == session.peer {
                continue;
            }
            let renamed = peer.display_name != session.peer.display_name;
            session.peer = peer.clone();
            if renamed {
                applied.renamed.push((*id, peer.display_name.clone()));
            }
            applied.messages.push(ControlMessage::PeerUpdated(peer));
        }
        if !applied.messages.is_empty() || applied.has_admin.is_some() {
            self.sync_voice_routes();
            applied.control_targets = self.all_control_txs();
        }
        applied
    }
}
