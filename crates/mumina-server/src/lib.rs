//! Mumina self-hosted Linux VoIP & persistent messaging server library.
//!
//! Invariant: this crate is strictly audio-blind (pure SFU voice datagram router).

mod accounts;
pub mod admin;
pub mod arcade;
pub mod bot_panels;
pub mod config;
pub mod files;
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
    ArcadeConfig, DEFAULT_WEB_PORT, InitOutcome, ServerConfig, ServerError, UpdatesConfig,
    WebConfig, init_data_dir, load_cert_and_key,
};
pub use owner::Stopped;
pub use owner::problems::ProblemLayer;
pub use server::MuminaServer;
pub use store::ServerStore;
