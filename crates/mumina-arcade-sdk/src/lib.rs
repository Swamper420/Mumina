//! Write arcade games for Mumina in Rust.
//!
//! A game has two halves, each a WebAssembly module of its own:
//!
//! - The **server half** implements [`ServerGame`] and runs on the Mumina server, once per room.
//!   It decides what happens. [`server`] has what it can do.
//! - The **client half** implements [`ClientGame`] and runs in every player's app. It shows the
//!   game and reads the controls. [`client`] has what it can do, `gpu` draws with the graphics
//!   card and [`client::present`] shows pictures drawn without it.
//!
//! [`server_game!`] and [`client_game!`] make a module out of them. Build with
//! `--target wasm32-wasip1`. The guide is `docs/ARCADE.md` in Mumina's repository.
//!
//! A whole server half, which counts taps:
//!
//! ```no_run
//! use mumina_arcade_sdk::{ServerEvent, ServerGame, To, server, server_game};
//!
//! struct Counter {
//!     taps: u32,
//! }
//!
//! impl ServerGame for Counter {
//!     fn start(_room: Option<String>) -> Self {
//!         Self { taps: server::load("taps").unwrap_or(0) }
//!     }
//!
//!     fn event(&mut self, event: ServerEvent) {
//!         match event {
//!             ServerEvent::Join(player) => server::send(To::One(player.id), &self.taps),
//!             ServerEvent::Message { .. } => {
//!                 self.taps += 1;
//!                 server::send(To::Everyone, &self.taps);
//!             }
//!             ServerEvent::Stop => {
//!                 let _ = server::save("taps", &self.taps);
//!             }
//!             _ => {}
//!         }
//!     }
//! }
//!
//! server_game!(Counter);
//! ```
//!
//! Outside of the sandbox nothing answers a game, so tests on the desktop use [`testing`].

pub mod client;
#[cfg(feature = "gpu")]
pub mod gpu;
mod host;
pub mod server;
pub mod sound;
#[cfg(not(target_family = "wasm"))]
pub mod testing;

pub use mumina_arcade::abi::{
    Account, Button, ClientEvent, ClientStart, GpuInfo, Person, Player, PlayerId, PointerKind,
    Screen, ServerEvent, To,
};
pub use mumina_arcade::wire::Activity;
#[cfg(feature = "gpu")]
pub use wgpu;

/// The server half of a game.
pub trait ServerGame: 'static {
    /// `room` is the name of the room, or `None` in a game with `rooms = "world"`.
    fn start(room: Option<String>) -> Self;

    /// Everything that happens after the start.
    fn event(&mut self, event: ServerEvent);
}

/// The client half of a game.
pub trait ClientGame: 'static {
    fn start(start: ClientStart) -> Self;

    /// Everything that happens after the start. The result says when to draw next.
    fn event(&mut self, event: ClientEvent) -> Wake;
}

/// When a client half wants its next [`ClientEvent::Frame`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// With the next picture of the display: something moves.
    NextFrame,
    /// In so many milliseconds.
    After(u32),
    /// Not until something else happens. A resting game then costs nothing.
    Idle,
}

impl Wake {
    /// The earlier one.
    #[must_use]
    pub fn or_sooner(self, other: Self) -> Self {
        let rank = |wake| match wake {
            Self::NextFrame => 0,
            Self::After(ms) => u64::from(ms) + 1,
            Self::Idle => u64::MAX,
        };
        if rank(self) <= rank(other) {
            self
        } else {
            other
        }
    }

    #[doc(hidden)]
    #[must_use]
    pub fn encode(self) -> i32 {
        match self {
            Self::NextFrame => 0,
            Self::After(ms) => i32::try_from(ms).unwrap_or(i32::MAX).max(1),
            Self::Idle => -1,
        }
    }
}

/// A message between the halves, in a compact form.
///
/// # Panics
/// `value` can't be serialized, such as a map with keys that aren't plain.
#[must_use]
pub fn pack<T: serde::Serialize>(value: &T) -> Vec<u8> {
    let mut out = Vec::new();
    ciborium::into_writer(value, &mut out).expect("a message that serde can write");
    out
}

/// The message in `bytes`, or `None` when it is something else. Players can send anything, so a
/// server half ignores what it can't read.
#[must_use]
pub fn unpack<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    ciborium::from_reader(bytes).ok()
}

/// Make this module the server half of a game.
#[macro_export]
macro_rules! server_game {
    ($game:ty) => {
        ::std::thread_local! {
            static ARCADE_GAME: ::std::cell::RefCell<::std::option::Option<$game>> =
                const { ::std::cell::RefCell::new(None) };
        }

        #[unsafe(no_mangle)]
        extern "C" fn arcade_event(ptr: *mut u8, len: usize) -> i32 {
            // SAFETY: the host passes on what `arcade_alloc` gave it, once.
            #[allow(unsafe_code)]
            let bytes = unsafe { $crate::take_event(ptr, len) };
            ARCADE_GAME.with_borrow_mut(|game| $crate::run_server(game, &bytes));
            0
        }
    };
}

/// Make this module the client half of a game.
#[macro_export]
macro_rules! client_game {
    ($game:ty) => {
        ::std::thread_local! {
            static ARCADE_GAME: ::std::cell::RefCell<::std::option::Option<$game>> =
                const { ::std::cell::RefCell::new(None) };
        }

        #[unsafe(no_mangle)]
        extern "C" fn arcade_event(ptr: *mut u8, len: usize) -> i32 {
            // SAFETY: the host passes on what `arcade_alloc` gave it, once.
            #[allow(unsafe_code)]
            let bytes = unsafe { $crate::take_event(ptr, len) };
            ARCADE_GAME.with_borrow_mut(|game| $crate::run_client(game, &bytes))
        }
    };
}

/// Memory for the next event.
#[cfg(target_family = "wasm")]
#[allow(unsafe_code)] // An export of the module.
#[unsafe(no_mangle)]
extern "C" fn arcade_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0_u8; len].into_boxed_slice()).cast()
}

/// # Safety
/// `ptr` came from `arcade_alloc(len)` and is not used again.
#[doc(hidden)]
#[must_use]
#[allow(unsafe_code)] // The other end of `arcade_alloc`.
pub unsafe fn take_event(ptr: *mut u8, len: usize) -> Box<[u8]> {
    // SAFETY: see above.
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) }
}

#[doc(hidden)]
pub fn run_server<G: ServerGame>(game: &mut Option<G>, event: &[u8]) {
    // Events of a newer Mumina that this game doesn't know are none of its business.
    match (mumina_arcade::decode(event), game) {
        (Some(ServerEvent::Start { room }), game) => *game = Some(G::start(room)),
        (Some(event), Some(game)) => game.event(event),
        _ => {}
    }
}

#[doc(hidden)]
pub fn run_client<G: ClientGame>(game: &mut Option<G>, event: &[u8]) -> i32 {
    let wake = match (mumina_arcade::decode(event), &mut *game) {
        (Some(ClientEvent::Start(start)), game) => {
            *game = Some(G::start(start));
            Wake::NextFrame
        }
        #[cfg(feature = "gpu")]
        (Some(ClientEvent::GpuRead { ticket, data }), Some(_)) => {
            gpu::finish_read(ticket, data.into_vec());
            Wake::NextFrame
        }
        (Some(event), Some(game)) => game.event(event),
        _ => Wake::NextFrame,
    };
    #[cfg(feature = "gpu")]
    gpu::flush();
    wake.encode()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sooner_wake_wins() {
        assert_eq!(Wake::Idle.or_sooner(Wake::After(5)), Wake::After(5));
        assert_eq!(Wake::After(0).or_sooner(Wake::NextFrame), Wake::NextFrame);
        assert_eq!(Wake::After(0).encode(), 1);
        assert_eq!(Wake::Idle.encode(), -1);
    }
}
