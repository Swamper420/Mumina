//! What Mumina and its arcade games agree on. Pure data: no I/O, no tokio, no sandbox.
//!
//! A game is one `.mgame` file ([`package`]) that a server owner puts into the server's `arcade`
//! folder. It holds a [`Manifest`] and two WebAssembly modules: one half runs on the server, the
//! other in the players' apps. Both are sealed off and only reach the world through [`abi`].
//! [`wire`] is what apps and servers say to each other about games.

pub mod abi;
#[cfg(feature = "gpu")]
pub mod gpu;
mod manifest;
#[cfg(feature = "package")]
pub mod package;
pub mod wire;

pub use manifest::{ManifestError, Manifest, Permission, Rooms, is_valid_id};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Version of everything in this crate that games see. A game names the one it was built for.
/// Additions keep the number: both sides ignore what they don't know.
pub const ARCADE_API: u16 = 1;

/// The oldest game API this Mumina still runs.
pub const OLDEST_ARCADE_API: u16 = 1;

/// Longest message between the two halves of a game.
pub const MAX_MESSAGE_BYTES: usize = 512 * 1024;

/// CBOR of a value from this crate.
///
/// # Panics
/// Never for the types in this crate: writing to memory can't fail.
#[must_use]
pub fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    let mut out = Vec::new();
    ciborium::into_writer(value, &mut out).expect("arcade types always encode");
    out
}

/// The value in `bytes`, or `None` when they are something else.
#[must_use]
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    ciborium::from_reader(bytes).ok()
}
