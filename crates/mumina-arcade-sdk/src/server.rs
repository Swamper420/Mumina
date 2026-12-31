//! What the server half of a game can do.

use mumina_arcade::abi::ServerCall;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Account, Activity, PlayerId, To, host};

fn tell(call: &ServerCall) {
    // The host only refuses what a game got wrong, which is worth a line in the log.
    if let Err(e) = host::done(host::ask(call)) {
        eprintln!("{e}");
    }
}

/// Send a message, packed with [`crate::pack`]. Messages arrive in order.
pub fn send<T: Serialize>(to: To, message: &T) {
    send_bytes(to, crate::pack(message), false);
}

/// Like [`send`] for what is soon out of date, such as positions in a race. A player who can't
/// keep up skips older messages sent this way.
pub fn send_latest<T: Serialize>(to: To, message: &T) {
    send_bytes(to, crate::pack(message), true);
}

pub fn send_bytes(to: To, data: Vec<u8>, latest: bool) {
    tell(&ServerCall::Send {
        to,
        data: data.into(),
        latest,
    });
}

/// Take a player out of the game.
pub fn kick(player: PlayerId, reason: impl Into<String>) {
    tell(&ServerCall::Kick {
        player,
        reason: reason.into(),
    });
}

/// Send `ServerEvent::Tick` this often from now on (at least every 8 ms), or not at all.
pub fn tick_every(ms: Option<u32>) {
    tell(&ServerCall::Tick { every_ms: ms });
}

/// A value the game saved on this server. All rooms of a game share them.
#[must_use]
pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    load_bytes(key).and_then(|bytes| crate::unpack(&bytes))
}

#[must_use]
pub fn load_bytes(key: &str) -> Option<Vec<u8>> {
    host::value(host::ask(&ServerCall::Get { key: key.into() }))
}

/// Save a value on this server.
///
/// # Errors
/// It is too large, or the game has no room left.
pub fn save<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    save_bytes(key, crate::pack(value))
}

/// # Errors
/// See [`save`].
pub fn save_bytes(key: &str, value: Vec<u8>) -> Result<(), String> {
    host::done(host::ask(&ServerCall::Put {
        key: key.into(),
        value: value.into(),
    }))
}

pub fn delete(key: &str) {
    tell(&ServerCall::Delete { key: key.into() });
}

/// All saved keys that start with `prefix`, in order.
#[must_use]
pub fn keys(prefix: &str) -> Vec<String> {
    host::all_keys(|after| {
        host::ask(&ServerCall::Keys {
            prefix: prefix.into(),
            after,
        })
    })
}

/// What the Arcade lists for this game. In a game with rooms, only the first counts, and it
/// describes the room.
pub fn set_activities(activities: Vec<Activity>) {
    tell(&ServerCall::Activities(activities));
}

/// Something waits for this person: their Arcade button says so until it is `None` again.
pub fn nudge(account: Account, text: Option<String>) {
    tell(&ServerCall::Nudge { account, text });
}

/// Tell the games that listen to `this-game/topic`.
pub fn publish<T: Serialize>(topic: &str, message: &T) {
    tell(&ServerCall::Publish {
        topic: topic.into(),
        data: crate::pack(message).into(),
    });
}

/// End this room.
pub fn close(reason: impl Into<String>) {
    tell(&ServerCall::Close {
        reason: reason.into(),
    });
}
