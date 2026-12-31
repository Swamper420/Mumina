//! The server over real loopback connections, spoken to with bare protocol messages.

mod accounts;
mod chat;
mod arcade;
mod moderation;
#[cfg(unix)]
mod program;
mod shares;
mod superuser;
mod support;
mod upload_test;
#[cfg(feature = "web")]
mod web;
