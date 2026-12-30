//! Signed self-updater for the Mumina **server** and **bot** release bundles (Linux + systemd).
//!
//! The desktop and Android client updates itself with the `client` feature's module, which shares
//! this crate's release source and [`Verifier`] and prefers small patches over full downloads.
//! Servers and bots run as hardened systemd services that cannot write their own binaries, so a
//! separate `mumina-update` binary, run as root by `mumina-update.timer`, keeps them current:
//!
//! 1. Read the version of the latest (non-pre-release) GitHub release from its `latest.json`.
//! 2. Download the bundle tarball for this machine's architecture and its `.sig`, and verify the
//!    Minisign signature against the release public key compiled into this binary (the same key
//!    that signs desktop updates). Nothing unsigned is ever unpacked.
//! 3. Unpack it into `<install_dir>-releases/<version>/` and check that its `VERSION` file names
//!    the version we asked for (so an old, validly signed bundle cannot be replayed).
//! 4. Atomically point the `<install_dir>` symlink at the new release, restart the bundle's
//!    running services, and point it back if any of them fails to stay up.
//!
//! A server may say when that happens ([`control`]). It can never say what is installed.

pub mod bundle;
#[cfg(feature = "client")]
pub mod client;
pub mod control;
pub mod install;
pub mod release;
pub mod signature;
pub mod state;
pub mod systemd;

pub use bundle::{Bundle, host_arch};
pub use install::{Layout, VERSION_FILE};
pub use release::{ReleaseSource, parse_manifest_version};
pub use signature::{RELEASE_PUBKEY, Verifier};
pub use state::UpdateState;

/// Errors from checking, verifying or installing an update.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("download failed: {0}")]
    Http(String),
    #[error("release manifest is invalid: {0}")]
    Manifest(String),
    #[error("signature check failed: {0}")]
    Signature(String),
    #[error("bundle is invalid: {0}")]
    Bundle(String),
    #[error("systemctl failed: {0}")]
    Systemd(String),
    #[error("update failed for: {0}")]
    Failed(String),
    #[error("unsupported architecture '{0}' (release bundles exist for x86_64 and aarch64)")]
    UnsupportedArch(String),
}

impl UpdateError {
    pub(crate) fn io(path: impl Into<std::path::PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}

pub type Result<T> = std::result::Result<T, UpdateError>;
