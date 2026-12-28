//! Mumina self-hosted Linux VoIP & persistent messaging server library.
//!
//! Invariant: this crate is strictly audio-blind (pure SFU voice datagram router).

mod accounts;
pub mod admin;
pub mod bot_panels;
pub mod config;
pub mod files;
mod games;
pub mod server;
pub mod state;
pub mod store;
pub mod video_relay;
pub mod watch_party;

pub use config::{
    GamesConfig, InitOutcome, ServerConfig, ServerError, init_data_dir, load_cert_and_key,
};
#[cfg(feature = "games")]
pub use mumina_games_server::GameStore;
pub use server::MuminaServer;
pub use store::ServerStore;
