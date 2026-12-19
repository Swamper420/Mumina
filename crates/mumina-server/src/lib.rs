//! Mumina self-hosted Linux VoIP & persistent messaging server library.
//!
//! Invariant: this crate is strictly audio-blind (pure SFU voice datagram router).

pub mod bot_panels;
pub mod config;
mod coop;
pub mod draw_game;
pub mod files;
mod racing;
pub mod server;
pub mod state;
pub mod store;
pub mod video_relay;
pub mod watch_party;

pub use config::{ServerConfig, ServerError, init_data_dir, load_cert_and_key};
pub use server::MuminaServer;
pub use store::ServerStore;
