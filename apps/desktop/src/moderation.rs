//! What admins do to people who are online, from the member tree and the chat. Anything that
//! throws someone out or deletes something asks first. The Members list is in `account.rs`.

use std::cell::RefCell;
use std::rc::Rc;

use mumina_client_core::{ClientSnapshot, PeerView};
use mumina_protocol::{AccountId, AccountRequest, SessionId};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::MainPresenter;
use crate::{ModerationState, MoveTarget};

/// Waits for the dialog to be confirmed.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    Kick(SessionId),
    Ban(AccountId),
    DeleteMessage(i64),
}

pub fn install(app: &Rc<MainPresenter>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_server_mute_peer(move |sid, muted| {
        let Ok(sid) = u16::try_from(sid) else { return };
        let ctrl = a.ctrl();
        a.spawn_try(async move { ctrl.server_mute_peer(sid, muted).await });
    });
    let a = Rc::clone(app);
    store.on_move_peer(move |sid, ch| {
        let Ok(sid) = u16::try_from(sid) else { return };
        let ctrl = a.ctrl();
        a.spawn_try(async move { ctrl.move_peer(sid, u16::try_from(ch).ok()).await });
    });
    let a = Rc::clone(app);
    store.on_stop_peer_share(move |sid| {
        let Ok(sid) = u16::try_from(sid) else { return };
        let ctrl = a.ctrl();
        a.spawn_try(async move { ctrl.stop_peer_screen_share(sid).await });
    });

    let asked: Rc<RefCell<Option<Action>>> = Rc::default();
    let (a, pending) = (Rc::clone(app), Rc::clone(&asked));
    store.on_ask_kick(move |sid| {
        if let Some((snap, peer)) = find_peer(&a, sid) {
            let name = crate::view::peer_name(&snap, &peer);
            ask(
                &a,
                &pending,
                Action::Kick(peer.session_id),
                "Kick",
                format!("{name} is disconnected, but can come back. Ban them to keep them out."),
            );
        }
    });
    let (a, pending) = (Rc::clone(app), Rc::clone(&asked));
    store.on_ask_ban(move |sid| {
        if let Some((_, peer)) = find_peer(&a, sid) {
            ask(
                &a,
                &pending,
                Action::Ban(peer.pubkey),
                "Ban",
                format!(
                    "{} (@{}) is disconnected on every device and cannot come back until an admin unbans them under Settings, Members & Invites. Their messages stay.",
                    peer.nickname, peer.username
                ),
            );
        }
    });
    let (a, pending) = (Rc::clone(app), Rc::clone(&asked));
    store.on_ask_delete_message(move |row| {
        let message = {
            let conversation = a.model.chat.conversation();
            let message = conversation.chat.message_at(row);
            message.map(|m| (m.id, m.sender_nickname.clone(), excerpt(&m.body)))
        };
        if let Some((id, author, excerpt)) = message {
            ask(
                &a,
                &pending,
                Action::DeleteMessage(id),
                "Delete",
                format!("Delete this message from {author} for everyone?{excerpt}"),
            );
        }
    });
    let a = Rc::clone(app);
    app.ui.global::<ModerationState>().on_confirm(move || {
        let dialog = a.ui.global::<ModerationState>();
        dialog.set_open(false);
        let Some(action) = asked.borrow_mut().take() else {
            return;
        };
        let reason = dialog.get_reason().trim().to_string();
        let ctrl = a.ctrl();
        a.spawn_try(async move {
            match action {
                Action::Kick(sid) => {
                    let reason = (!reason.is_empty()).then_some(reason);
                    ctrl.kick_peer(sid, reason).await
                }
                Action::Ban(account_id) => {
                    let disabled = true;
                    ctrl.account_request(AccountRequest::SetDisabled {
                        account_id,
                        disabled,
                    })
                    .await
                }
                Action::DeleteMessage(id) => ctrl.delete_chat_message(id).await,
            }
        });
    });
}

fn find_peer(app: &MainPresenter, sid: i32) -> Option<(ClientSnapshot, PeerView)> {
    let snap = app.snapshot()?;
    let peer = snap.peers.iter().find(|p| i32::from(p.session_id) == sid);
    let peer = peer.cloned()?;
    Some((snap, peer))
}

fn ask(
    app: &MainPresenter,
    pending: &RefCell<Option<Action>>,
    action: Action,
    verb: &str,
    body: String,
) {
    let dialog = app.ui.global::<ModerationState>();
    let what = match action {
        Action::DeleteMessage(_) => "Message",
        _ => "Member",
    };
    dialog.set_title(format!("{verb} {what}").into());
    dialog.set_body(body.into());
    dialog.set_confirm_text(verb.into());
    dialog.set_ask_reason(matches!(action, Action::Kick(_)));
    dialog.set_reason(SharedString::new());
    *pending.borrow_mut() = Some(action);
    dialog.set_open(true);
}

/// The start of a message, to tell which one is meant. Empty for a bare attachment.
fn excerpt(body: &str) -> String {
    const MAX: usize = 80;
    let line = body.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(MAX) {
        _ if line.is_empty() => String::new(),
        Some((end, _)) => format!("\n\n\"{}...\"", line[..end].trim_end()),
        None => format!("\n\n\"{line}\""),
    }
}

/// Where `peer` can be moved: every other channel, and the lobby.
pub fn move_targets(snap: &ClientSnapshot, peer: &PeerView) -> ModelRc<MoveTarget> {
    let channels = snap
        .channels
        .iter()
        .filter(|c| Some(c.id) != peer.channel_id);
    let mut targets: Vec<_> = channels
        .map(|c| MoveTarget {
            channel_id: i32::from(c.id),
            name: format!("#{}", c.name).into(),
        })
        .collect();
    if peer.channel_id.is_some() {
        targets.push(MoveTarget {
            channel_id: -1,
            name: "Lobby (no voice)".into(),
        });
    }
    ModelRc::new(VecModel::from(targets))
}

#[cfg(test)]
mod tests {
    use super::excerpt;

    #[test]
    fn excerpts_are_one_short_line() {
        assert_eq!(excerpt("  \n"), "");
        assert_eq!(excerpt("one\ntwo"), "\n\n\"one two\"");
        let long = excerpt(&"ä".repeat(200));
        assert_eq!(long.chars().filter(|c| *c == 'ä').count(), 80);
        assert!(long.ends_with("...\""));
    }
}
