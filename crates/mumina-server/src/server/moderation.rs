//! What admins do to people who are connected. Bans, roles and names are account requests
//! (`crate::accounts`).

use mumina_protocol::{AccountRequest, ControlMessage, SessionId};
use tokio::sync::mpsc;
use tracing::info;

use super::control::{announce_move, stop_screen_share};
use super::{Shared, disconnect};

const MAX_REASON_CHARS: usize = 200;
const GONE: &str = "They are not connected anymore.";

/// Carry out `message` for the admin at `session_id`, or say why not.
pub(super) async fn handle(
    message: ControlMessage,
    session_id: SessionId,
    shared: &Shared,
    control_tx: &mpsc::Sender<ControlMessage>,
) -> Result<(), String> {
    if !shared.state.read().await.is_admin(session_id) {
        return Err("Only server admins can do that.".into());
    }
    let check_superuser_target = |state: &crate::state::ServerState, target: SessionId| {
        let superuser = |id| {
            let session = state.sessions.get(&id);
            session.is_some_and(|s| s.peer.is_superuser)
        };
        if superuser(target) && !superuser(session_id) {
            return Err("Only a SuperUser can do that to a SuperUser.".to_string());
        }
        Ok(())
    };
    match message {
        ControlMessage::ServerMutePeer {
            session_id: target,
            muted,
        } => {
            let account_id = {
                let state = shared.state.read().await;
                state.sessions.get(&target).map(|s| s.peer.account_id)
            };
            let account_id = account_id.ok_or(GONE)?;
            let request = AccountRequest::SetMuted { account_id, muted };
            shared
                .accounts
                .handle(request, session_id, control_tx)
                .await;
        }
        ControlMessage::MovePeer {
            session_id: target,
            channel_id,
        } => {
            {
                let state = shared.state.read().await;
                check_superuser_target(&state, target)?;
            }
            let update = shared
                .parties
                .membership(&shared.state, |s| s.join_channel(target, channel_id))
                .await;
            let update = update.ok_or("They or the channel are gone.")?;
            info!(session_id, target, ?channel_id, "peer moved by an admin");
            announce_move(update, &shared.arcade).await;
        }
        ControlMessage::KickPeer {
            session_id: target,
            reason,
        } => {
            if target == session_id {
                return Err("You cannot kick yourself.".into());
            }
            let kicked = {
                let state = shared.state.read().await;
                check_superuser_target(&state, target)?;
                state.kick_target(target)
            };
            let (conn, tx) = kicked.ok_or(GONE)?;
            let reason = reason.unwrap_or_default();
            let reason: String = reason.trim().chars().take(MAX_REASON_CHARS).collect();
            info!(session_id, target, "peer kicked by an admin");
            let reason = if reason.is_empty() {
                "Kicked by server administrator"
            } else {
                &reason
            };
            disconnect(conn, &tx, reason);
        }
        ControlMessage::StopPeerScreenShare { session_id: target } => {
            {
                let state = shared.state.read().await;
                check_superuser_target(&state, target)?;
            }
            if !stop_screen_share(target, shared).await {
                return Err("They are not sharing their screen anymore.".into());
            }
            info!(session_id, target, "screen share stopped by an admin");
        }
        // Not for admins: `handle_control_message` never passes it here.
        _ => {}
    }
    Ok(())
}
