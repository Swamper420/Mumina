//! Pure Draw & Guess: everything the server and the clients must agree on, with no I/O, no
//! async runtime and no UI.
//!
//! - [`DrawGame`]: the server-authoritative game engine (turns, scoring, hints, custom words),
//!   with time and randomness injected.
//! - [`words`]: the built-in list, prompt validation, guess matching and hint masks.
//! - [`surface`]: the deterministic canvas rasterizer (strokes, flood fill, pastes, undo).
//! - [`mask`], [`select`] and [`input`]: paste masks, the select tools and drawer gestures.
//! - [`wire`]: the messages of the room and word-list streams, also re-exported at the root.

mod game;
pub mod input;
pub mod mask;
pub mod select;
pub mod surface;
pub mod wire;
pub mod words;

pub use game::{CHOOSE_TIME, DrawGame, GameEffect, MAX_PLAYERS, REVEAL_TIME};
pub use wire::*;
