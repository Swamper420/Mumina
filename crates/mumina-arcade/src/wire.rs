//! What apps and servers say about games, over `StreamKind::Arcade`.
//!
//! Every stream starts with one [`Open`] from the app:
//!
//! - [`Open::Watch`]: the server sends a [`WatchEvent`] now and whenever something changes.
//! - [`Open::Download`]: one [`DownloadReply`], then the file in byte strings of at most
//!   [`DOWNLOAD_CHUNK_BYTES`].
//! - [`Open::Play`]: [`PlayEvent`] down, [`PlayRequest`] up, until one side closes the stream.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::Manifest;
use crate::abi::PlayerId;

/// Size of a piece of a download.
pub const DOWNLOAD_CHUNK_BYTES: usize = 256 * 1024;
/// Most games on a server.
pub const MAX_GAMES: usize = 64;
/// Most rooms of one game.
pub const MAX_ROOMS: usize = 32;
/// Most activities a game may list.
pub const MAX_ACTIVITIES: usize = 64;
/// Longest room name, in characters.
pub const MAX_ROOM_NAME: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Open {
    Watch,
    Download {
        game: String,
        #[serde(with = "serde_bytes")]
        digest: [u8; 32],
    },
    Play {
        game: String,
        /// The version the app has. The server refuses any other than its own.
        #[serde(with = "serde_bytes")]
        digest: [u8; 32],
        room: Place,
    },
}

/// Where to play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    World,
    /// Open a room of this name.
    NewRoom(String),
    Room(u32),
}

/// A game the server offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub manifest: Manifest,
    /// Of the download for players (`package::digest`).
    #[serde(with = "serde_bytes")]
    pub digest: [u8; 32],
    pub download_bytes: u64,
}

/// Something to join: a room, or whatever a world game calls so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    /// The game's own number. The room's in a game with rooms.
    pub id: u32,
    pub title: String,
    /// A few words, such as the map or the round.
    #[serde(default)]
    pub detail: String,
    pub players: u16,
    pub max_players: u16,
    /// Others can still join.
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WatchEvent {
    /// All games. Their icons follow in [`Self::Icon`].
    Games(Vec<Game>),
    /// A PNG.
    Icon { game: String, png: ByteBuf },
    /// Everything there is to join, with the game's id.
    Activities(Vec<(String, Activity)>),
    /// What waits for this person, as game id and text.
    Waiting(Vec<(String, String)>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadReply {
    Sending { bytes: u64 },
    Refused(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayRequest {
    Message(ByteBuf),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayEvent {
    /// First, unless refused.
    Joined {
        player: crate::abi::Player,
        /// Id and name of the room.
        room: Option<(u32, String)>,
    },
    Refused(String),
    Message(ByteBuf),
    /// The game is over for this player, and why.
    Ended(String),
}

impl PlayEvent {
    #[must_use]
    pub const fn player(&self) -> Option<PlayerId> {
        match self {
            Self::Joined { player, .. } => Some(player.id),
            _ => None,
        }
    }
}

/// A room name as others will see it, or `None` when nothing is left of it.
#[must_use]
pub fn clean_room_name(name: &str) -> Option<String> {
    let words: Vec<&str> = name
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect();
    let clean: String = words.join(" ").chars().take(MAX_ROOM_NAME).collect();
    let clean = clean.trim_end().to_owned();
    (!clean.is_empty()).then_some(clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_survive_the_trip() {
        let open = Open::Play {
            game: "pong".into(),
            digest: [7; 32],
            room: Place::NewRoom("Friday".into()),
        };
        assert_eq!(crate::decode(&crate::encode(&open)), Some(open));
    }

    #[test]
    fn room_names_are_tidied() {
        assert_eq!(clean_room_name("  a \n b "), Some("a b".into()));
        assert_eq!(clean_room_name(" \t"), None);
        assert_eq!(
            clean_room_name(&"x".repeat(99)).unwrap().len(),
            MAX_ROOM_NAME
        );
    }
}
