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
use std::path::Path;

use rand::RngCore;
use rand::rngs::OsRng;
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

/// An opaque idempotency key for one outgoing message.
pub fn new_message_id() -> [u8; 16] {
    let mut id = [0; 16];
    OsRng.fill_bytes(&mut id);
    id
}

/// Write key material with restricted permissions (`0600` on Unix).
fn write_secret_file(path: &Path, data: &[u8]) -> Result<(), CryptoError> {
    fs::write(path, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}
