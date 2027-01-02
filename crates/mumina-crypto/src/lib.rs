//! Cryptographic primitives for Mumina:
//! - Ed25519 client identity & challenge-response auth signatures
//! - SHA-256 TLS certificate fingerprints for TOFU pinning
//! - XChaCha20-Poly1305 AEAD at-rest encryption for chat messages & chunked media blobs
//!
//! Boundary invariant: ZERO networking and ZERO async runtime dependencies.

mod aead;
mod identity;
mod tofu;

use std::fs;
use std::io::Write;
use std::path::Path;

use rand::TryRng;
use rand::rngs::SysRng;
use thiserror::Error;

pub use aead::{AEAD_TAG_LEN, MEDIA_CHUNK_PLAINTEXT_LEN, StorageKey};
pub use identity::{IdentityKeypair, format_pubkey_fingerprint, verify_auth_challenge};
pub use tofu::{cert_fingerprint_sha256, format_cert_fingerprint, parse_cert_fingerprint};

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid key material: {0}")]
    InvalidKey(String),
    #[error("signature verification failed")]
    InvalidSignature,
    #[error("AEAD encryption failed")]
    EncryptFailed,
    #[error("AEAD decryption or authentication failed")]
    DecryptFailed,
}

/// `N` random bytes straight from the operating system's CSPRNG.
///
/// Every key, nonce and secret ID comes from here.
///
/// # Panics
/// If the OS cannot supply randomness: carrying on without it would mean predictable keys.
#[must_use]
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    SysRng
        .try_fill_bytes(&mut bytes)
        .expect("the operating system's random number generator failed");
    bytes
}

/// An opaque idempotency key for one outgoing message.
#[must_use]
pub fn new_message_id() -> [u8; 16] {
    random_bytes()
}

/// Create a new file with key material and restricted permissions (`0600` on Unix).
/// Fails with `io::ErrorKind::AlreadyExists` if `path` already exists.
fn write_secret_file_new(path: &Path, data: &[u8]) -> Result<(), CryptoError> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    if let Err(err) = file.write_all(data).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(path);
        return Err(err.into());
    }
    Ok(())
}

/// Write key material atomically with restricted permissions (`0600` on Unix).
fn write_secret_file(path: &Path, data: &[u8]) -> Result<(), CryptoError> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("secret");
    let suffix = hex::encode(random_bytes::<8>());
    let tmp_path = parent.join(format!(".{stem}.{suffix}.tmp"));
    write_secret_file_new(&tmp_path, data)?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}
