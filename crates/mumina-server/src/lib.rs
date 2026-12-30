//! Mumina self-hosted Linux VoIP & persistent messaging server library.
//!
//! Invariant: this crate is strictly audio-blind (pure SFU voice datagram router).

mod accounts;
pub mod admin;
pub mod bot_panels;
pub mod config;
pub mod files;
mod games;
mod owner;
pub mod server;
pub mod state;
pub mod store;
pub mod transport;
pub mod video_relay;
mod voice_router;
pub mod watch_party;
#[cfg(feature = "web")]
pub mod web;

pub use config::{
    DEFAULT_WEB_PORT, GamesConfig, InitOutcome, ServerConfig, ServerError, UpdatesConfig,
    WebConfig, init_data_dir, load_cert_and_key,
};
#[cfg(feature = "games")]
pub use mumina_games_server::GameStore;
pub use owner::Stopped;
pub use owner::problems::ProblemLayer;
pub use server::MuminaServer;
pub use store::ServerStore;
