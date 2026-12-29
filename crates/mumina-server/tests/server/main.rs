//! The server over real loopback connections, spoken to with bare protocol messages.

mod accounts;
mod chat;
mod games;
mod moderation;
mod support;
#[cfg(feature = "web")]
mod web;
