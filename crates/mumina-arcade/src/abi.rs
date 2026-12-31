//! How a sealed game and its host talk.
//!
//! The host hands the game one event at a time, as CBOR. While it handles an event, the game may
//! make calls, also CBOR, and gets an answer to each at once. Pictures and sound skip CBOR.
//!
//! A module exports `memory` and:
//!
//! | Export | Meaning |
//! |---|---|
//! | `arcade_alloc(len) -> ptr` | Memory for the next event. |
//! | `arcade_event(ptr, len) -> ms` | Handle an event and free it. The result says when a client half wants its next [`ClientEvent::Frame`]: 0 with the next picture of the display, -1 not until something happens. A server half returns 0. |
//!
//! and may import from [`MODULE`]:
//!
//! | Import | Meaning |
//! |---|---|
//! | `call(ptr, len) -> len` | Make a [`ServerCall`] or [`ClientCall`]. Returns the length of the [`Reply`]. |
//! | `reply(ptr)` | Copy the last reply to `ptr`. |
//! | `present(ptr, width, height)` | Client: show an opaque RGBA picture. |
//! | `gpu(ptr, len)` | Client: run a list of `gpu::Command`s, if [`ClientStart::gpu`] says there is a graphics card. |
//! | `audio(ptr, frames) -> queued` | Client: queue stereo `f32` sound at 48 kHz. Returns the frames that wait to be heard. |
//!
//! Of WASI only the clocks, random numbers and writing to stdout and stderr (the log) work.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::wire::Activity;

/// Import module of the host's functions.
pub const MODULE: &str = "mumina_arcade";

/// Sound is stereo at this rate.
pub const AUDIO_RATE: u32 = 48_000;
/// Longest key of saved data, in bytes.
pub const MAX_KEY_BYTES: usize = 128;
/// Largest saved value.
pub const MAX_VALUE_BYTES: usize = 4 * 1024 * 1024;
/// Keys in one [`Reply::Keys`].
pub const MAX_KEYS: usize = 1000;
/// Longest [`ClientCall::Record`].
pub const MAX_RECORD_MS: u32 = 5_000;
/// Widest and highest picture.
pub const MAX_PICTURE_SIDE: u32 = 4096;

/// One player in one game, as long as they stay. A person who opens the game on two devices is two
/// players with the same account.
pub type PlayerId = u32;
/// Who somebody is on this server, for good.
pub type Account = [u8; 32];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub account: Account,
    pub name: String,
    /// Admin of the Mumina server.
    #[serde(default)]
    pub admin: bool,
}

/// Somebody connected to the Mumina server, whether they play or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// One connection. Not the same as a [`PlayerId`].
    pub session: u32,
    pub account: Account,
    pub name: String,
    /// The channel they are in.
    pub channel: Option<u32>,
    #[serde(default)]
    pub bot: bool,
}

// ---- Server half ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerEvent {
    /// Always first. `room` is its name, or `None` in a world.
    Start {
        room: Option<String>,
    },
    Join(Player),
    /// Somebody's name or role changed.
    Changed(Player),
    Leave(PlayerId),
    Message {
        from: PlayerId,
        data: ByteBuf,
    },
    /// See [`ServerCall::Tick`]. `now_ms` starts at zero and never goes back.
    Tick {
        now_ms: u64,
    },
    /// With the presence permission: somebody connected, moved or changed their name.
    Online(Person),
    /// With the presence permission: this session disconnected.
    Offline(u32),
    /// Another game published something this one listens to.
    Topic {
        topic: String,
        data: ByteBuf,
    },
    /// Always last: save what is not saved yet.
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum To {
    Everyone,
    One(PlayerId),
    EveryoneBut(PlayerId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerCall {
    Send {
        to: To,
        data: ByteBuf,
        /// Only the newest counts, such as positions in a race: a player who can't keep up skips
        /// older messages sent this way instead of falling behind.
        latest: bool,
    },
    /// Take a player out of the game.
    Kick {
        player: PlayerId,
        reason: String,
    },
    /// Send [`ServerEvent::Tick`] this often (at least every 8 ms), or not at all.
    Tick {
        every_ms: Option<u32>,
    },
    /// Answered by [`Reply::Value`].
    Get {
        key: String,
    },
    Put {
        key: String,
        value: ByteBuf,
    },
    Delete {
        key: String,
    },
    /// Up to [`MAX_KEYS`] keys in order that start with `prefix` and come after `after`. Answered
    /// by [`Reply::Keys`].
    Keys {
        prefix: String,
        after: Option<String>,
    },
    /// What the Arcade lists for this game. A room starts out with one activity of its own, and
    /// only its first activity counts.
    Activities(Vec<Activity>),
    /// Something waits for this person: their Arcade button says so until it is `None` again.
    Nudge {
        account: Account,
        text: Option<String>,
    },
    /// Tell the games that listen to `this-game/topic`.
    Publish {
        topic: String,
        data: ByteBuf,
    },
    /// End this room.
    Close {
        reason: String,
    },
}

// ---- Client half ----

/// The game's part of the screen, in pixels of the picture it should present.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    /// Pixels per point: how much larger to draw text and buttons.
    pub scale: f32,
    /// There is a touch screen and probably no keyboard.
    pub touch: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientStart {
    pub me: Player,
    /// The room's name, or `None` in a world.
    pub room: Option<String>,
    /// The activity the player picked in the Arcade or in chat.
    pub activity: Option<u32>,
    pub screen: Screen,
    /// `None`: the game has to draw its pictures itself.
    #[serde(default)]
    pub gpu: Option<GpuInfo>,
}

/// The graphics card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: String,
    /// Largest side of a 2D texture.
    pub max_texture: u32,
    /// Shaders can compute and use storage buffers.
    pub compute: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointerKind {
    Down,
    Up,
    Move,
    /// It left the game, or the system took it away.
    Gone,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Button {
    /// Also a finger.
    #[default]
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientEvent {
    /// Always first.
    Start(ClientStart),
    Screen(Screen),
    Message(ByteBuf),
    /// Draw, if something changed. `now_ms` starts at zero and never goes back.
    Frame {
        now_ms: f64,
    },
    Pointer {
        /// 0 is the mouse. Fingers count from 1.
        id: u32,
        kind: PointerKind,
        x: f32,
        y: f32,
        button: Button,
    },
    /// The mouse wheel, in pixels.
    Wheel {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
    },
    Key {
        down: bool,
        repeat: bool,
        /// `ArrowUp`, `Enter`, `Escape`, `Backspace`, `Tab`, `Shift`, `Control`, `Alt`, `Space`,
        /// `F1`..., and otherwise the character on the key in lower case.
        key: String,
        /// What it types, if anything.
        text: String,
    },
    /// The game's window became active or inactive. Release all keys when it is inactive.
    Focus(bool),
    /// The answer to [`ClientCall::Record`]: mono sound at 48 kHz in signed 16-bit little-endian
    /// samples, or nothing when the player said no or there is no microphone.
    Recorded(Option<ByteBuf>),
    /// The answer to `gpu::Command::Read` with this ticket.
    GpuRead {
        ticket: u32,
        data: ByteBuf,
    },
    /// The answer to [`ClientCall::Paste`].
    Pasted(String),
    /// The player closes the game: save what is not saved yet.
    Stop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientCall {
    /// To the server half.
    Send(ByteBuf),
    /// Leave and close the game.
    Close,
    /// What the game keeps on this device, for this server. Answered by [`Reply::Value`].
    Get {
        key: String,
    },
    Put {
        key: String,
        value: ByteBuf,
    },
    Delete {
        key: String,
    },
    /// Like [`ServerCall::Keys`].
    Keys {
        prefix: String,
        after: Option<String>,
    },
    /// Show or hide the keyboard on the screen.
    Keyboard(bool),
    /// Put text on the clipboard.
    Copy(String),
    /// Ask for the clipboard's text, only after the player pressed something for it.
    Paste,
    /// Save a PNG among the player's pictures. Answered by [`Reply::Done`] once it is written.
    SavePicture {
        name: String,
        png: ByteBuf,
    },
    /// With the microphone permission: record this long (at most [`MAX_RECORD_MS`]).
    Record {
        ms: u32,
    },
}

// ---- Both ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    Done,
    Value(Option<ByteBuf>),
    Keys(Vec<String>),
    /// It didn't work, or this Mumina doesn't know the call.
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_and_events_survive_the_trip() {
        let call = ServerCall::Send {
            to: To::EveryoneBut(3),
            data: ByteBuf::from(vec![1, 2, 3]),
            latest: true,
        };
        assert_eq!(crate::decode(&crate::encode(&call)), Some(call));
        let event = ClientEvent::Frame { now_ms: 16.5 };
        assert_eq!(crate::decode(&crate::encode(&event)), Some(event));
    }

    #[test]
    fn unknown_calls_are_recognised_as_such() {
        #[derive(Serialize)]
        enum Later {
            Teleport { to: u32 },
        }
        let bytes = crate::encode(&Later::Teleport { to: 1 });
        assert_eq!(crate::decode::<ServerCall>(&bytes), None);
    }
}
