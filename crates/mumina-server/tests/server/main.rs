//! The server over real loopback connections, spoken to with bare protocol messages.

mod accounts;
mod chat;
mod games;
mod moderation;
mod support;
mod upload_test;
#[cfg(feature = "web")]
mod web;
