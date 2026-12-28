//! Rooms: the opening frame of `StreamKind::DrawGame` and the room list.
//!
//! A client opens the stream with one [`DrawRoomOpen`]. After `Create` or `Join` it sends
//! `DrawGameRequest`s and gets `DrawGameEvent`s until either side closes the stream.

use mumina_protocol::SessionId;
use serde::{Deserialize, Serialize};

/// Most rooms open at once.
pub const MAX_DRAW_ROOMS: usize = 8;
/// Longest room name (characters).
pub const MAX_DRAW_ROOM_NAME_CHARS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawRoomOpen {
    /// Answer with the room list once.
    List,
    /// Answer with the room list now and after every change.
    Watch,
    /// Open a room and join it as its host.
    Create {
        name: String,
    },
    Join {
        room_id: u32,
    },
}

/// One room in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawRoomSummary {
    /// Random and never reused, `1..=i32::MAX`.
    pub room_id: u32,
    pub name: String,
    pub host_name: String,
    pub host_session_id: SessionId,
    pub player_count: u8,
    pub in_progress: bool,
    pub round: u8,
    pub rounds: u8,
}

/// A room name fit to show: trimmed, without control characters, never empty.
#[must_use]
pub fn clean_room_name(raw: &str) -> String {
    let name: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_DRAW_ROOM_NAME_CHARS)
        .collect();
    let name = name.trim_end();
    if name.is_empty() {
        "Drawing Room".into()
    } else {
        name.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_names_are_cleaned() {
        assert_eq!(clean_room_name("  Friday\n night\u{7} "), "Friday night");
        assert_eq!(clean_room_name(" \t\u{0} "), "Drawing Room");
        assert_eq!(clean_room_name(&"\u{e4}".repeat(50)), "\u{e4}".repeat(32));
        assert_eq!(
            clean_room_name(&format!("{} tail", "x".repeat(31))),
            "x".repeat(31),
            "no space left at the end by the cut"
        );
    }
}
