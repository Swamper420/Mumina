//! The server's side of the arcade (feature `arcade`, crate `mumina-arcade-server`).

#[cfg(not(feature = "arcade"))]
#[path = "arcade/absent.rs"]
mod imp;
#[cfg(feature = "arcade")]
#[path = "arcade/hosted.rs"]
mod imp;

#[cfg(feature = "arcade")]
pub use imp::folder;
pub(crate) use imp::{Arcade, StreamPeer, open_arcade};

/// The folder inside of the data folder that games go into.
pub const ARCADE_DIR: &str = "arcade";
