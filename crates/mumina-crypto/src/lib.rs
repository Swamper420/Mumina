//! Cryptographic primitives for Mumina:
//! - Ed25519 client identity & challenge-response auth signatures
//! - SHA-256 TLS certificate fingerprints for TOFU pinning
//! - XChaCha20-Poly1305 AEAD at-rest encryption for chat messages & chunked media blobs
//! - Argon2id password hashing for minimalist Mumble-style server auth
//!
//! Boundary invariant: ZERO networking and ZERO async runtime dependencies.

use std::fs;
use std::path::Path;

use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng as ArgonOsRng},
};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::RngCore;
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};
use thiserror::Error;

const AUTH_DOMAIN_SEPARATOR: &[u8] = b"mumina-auth-v1";
const MESSAGE_AAD_PREFIX: &[u8] = b"mumina-msg-v1";
const MEDIA_AAD_PREFIX: &[u8] = b"mumina-media-v1";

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
    #[error("password hashing failed: {0}")]
    PasswordHash(String),
}

/// Persistent Ed25519 client identity keypair.
pub struct IdentityKeypair {
    signing: SigningKey,
}

impl IdentityKeypair {
    /// Generate a fresh random Ed25519 keypair using OS CSPRNG.
    #[must_use]
    pub fn generate() -> Self {
        let mut secret = [0u8; 32];
        OsRng.fill_bytes(&mut secret);
        Self {
            signing: SigningKey::from_bytes(&secret),
        }
    }

    /// Reconstruct from 32-byte raw secret key.
    #[must_use]
    pub fn from_secret_bytes(bytes: [u8; 32]) -> Self {
        Self {
            signing: SigningKey::from_bytes(&bytes),
        }
    }

    #[must_use]
    pub fn secret_bytes(&self) -> [u8; 32] {
        self.signing.to_bytes()
    }

    #[must_use]
    pub fn public_key_bytes(&self) -> [u8; 32] {
        self.signing.verifying_key().to_bytes()
    }

    /// Human-readable short fingerprint (`sha256` prefix of public key, colon-separated).
    #[must_use]
    pub fn fingerprint(&self) -> String {
        format_pubkey_fingerprint(&self.public_key_bytes())
    }

    /// Sign a server auth challenge bound to both the server nonce and server TLS cert SHA-256.
    #[must_use]
    pub fn sign_auth_challenge(
        &self,
        server_nonce: &[u8; 32],
        server_cert_sha256: &[u8; 32],
    ) -> [u8; 64] {
        let msg = build_auth_signing_input(server_nonce, server_cert_sha256);
        self.signing.sign(&msg).to_bytes()
    }

    /// Load an identity keypair from disk, or generate and save one with restricted permissions.
    pub fn load_or_create(path: &Path) -> Result<Self, CryptoError> {
        if path.exists() {
            let raw = fs::read(path)?;
            let bytes: [u8; 32] = raw
                .try_into()
                .map_err(|_| CryptoError::InvalidKey("identity.key must be 32 bytes".into()))?;
            return Ok(Self::from_secret_bytes(bytes));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let kp = Self::generate();
        write_secret_file(path, &kp.secret_bytes())?;
        Ok(kp)
    }
}

/// Verify an Ed25519 auth challenge signature bound to nonce + server TLS cert fingerprint.
pub fn verify_auth_challenge(
    pubkey_bytes: &[u8; 32],
    server_nonce: &[u8; 32],
    server_cert_sha256: &[u8; 32],
    signature_bytes: &[u8],
) -> Result<(), CryptoError> {
    let verifying = VerifyingKey::from_bytes(pubkey_bytes)
        .map_err(|_| CryptoError::InvalidKey("invalid Ed25519 public key".into()))?;
    let sig_arr: [u8; 64] = signature_bytes
        .try_into()
        .map_err(|_| CryptoError::InvalidSignature)?;
    let sig = Signature::from_bytes(&sig_arr);
    let msg = build_auth_signing_input(server_nonce, server_cert_sha256);
    verifying
        .verify(&msg, &sig)
        .map_err(|_| CryptoError::InvalidSignature)
}

fn build_auth_signing_input(server_nonce: &[u8; 32], server_cert_sha256: &[u8; 32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(AUTH_DOMAIN_SEPARATOR.len() + 64);
    out.extend_from_slice(AUTH_DOMAIN_SEPARATOR);
    out.extend_from_slice(server_nonce);
    out.extend_from_slice(server_cert_sha256);
    out
}

/// Compute raw SHA-256 fingerprint of a DER-encoded X.509 certificate.
#[must_use]
pub fn cert_fingerprint_sha256(cert_der: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(cert_der);
    hasher.finalize().into()
}

/// Format a 32-byte SHA-256 fingerprint as `sha256:<hex>`.
#[must_use]
pub fn format_cert_fingerprint(sha256: &[u8; 32]) -> String {
    format!("sha256:{}", hex::encode(sha256))
}

/// Parse a SHA-256 certificate fingerprint from `"sha256:<64-hex>"` or bare 64-char hex.
pub fn parse_cert_fingerprint(input: &str) -> Result<[u8; 32], CryptoError> {
    let trimmed = input.trim();
    let hex_part = trimmed
        .strip_prefix("sha256:")
        .or_else(|| trimmed.strip_prefix("SHA256:"))
        .unwrap_or(trimmed)
        .trim();
    let decoded = hex::decode(hex_part)
        .map_err(|_| CryptoError::InvalidKey("invalid SHA-256 hex fingerprint".into()))?;
    decoded
        .try_into()
        .map_err(|_| CryptoError::InvalidKey("SHA-256 fingerprint must be 32 bytes".into()))
}

/// Format a 32-byte Ed25519 public key into a compact, readable fingerprint.
#[must_use]
pub fn format_pubkey_fingerprint(pubkey: &[u8; 32]) -> String {
    let digest: [u8; 32] = Sha256::digest(pubkey).into();
    let hex_str = hex::encode(&digest[..12]);
    hex_str
        .as_bytes()
        .chunks(4)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("-")
}

/// 256-bit master storage key for server-side XChaCha20-Poly1305 AEAD at rest.
pub struct StorageKey {
    bytes: [u8; 32],
}

impl StorageKey {
    #[must_use]
    pub fn generate() -> Self {
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        Self { bytes }
    }

    #[must_use]
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self { bytes }
    }

    pub fn load_or_create(path: &Path) -> Result<Self, CryptoError> {
        if path.exists() {
            let raw = fs::read(path)?;
            let bytes: [u8; 32] = raw
                .try_into()
                .map_err(|_| CryptoError::InvalidKey("storage.key must be 32 bytes".into()))?;
            return Ok(Self::from_bytes(bytes));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let key = Self::generate();
        write_secret_file(path, &key.bytes)?;
        Ok(key)
    }

    /// Encrypt a chat message body with random 192-bit nonce and bound AAD.
    pub fn encrypt_message(
        &self,
        channel_id: u16,
        message_id: i64,
        sender_pubkey: &[u8; 32],
        plaintext: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        let cipher = XChaCha20Poly1305::new((&self.bytes).into());
        let mut nonce_bytes = [0u8; 24];
        OsRng.fill_bytes(&mut nonce_bytes);
        let aad = message_aad(channel_id, message_id, sender_pubkey);
        let ciphertext = cipher
            .encrypt(
                XNonce::from_slice(&nonce_bytes),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| CryptoError::EncryptFailed)?;
        Ok((nonce_bytes, ciphertext))
    }

    /// Decrypt and authenticate a chat message body using bound AAD.
    pub fn decrypt_message(
        &self,
        channel_id: u16,
        message_id: i64,
        sender_pubkey: &[u8; 32],
        nonce_bytes: &[u8; 24],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let cipher = XChaCha20Poly1305::new((&self.bytes).into());
        let aad = message_aad(channel_id, message_id, sender_pubkey);
        cipher
            .decrypt(
                XNonce::from_slice(nonce_bytes),
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| CryptoError::DecryptFailed)
    }

    /// Encrypt a single chunk of a streaming media blob with index & finality bound in nonce+AAD.
    pub fn encrypt_media_chunk(
        &self,
        media_id: &str,
        file_nonce_prefix: &[u8; 15],
        chunk_index: u64,
        is_final: bool,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let cipher = XChaCha20Poly1305::new((&self.bytes).into());
        let nonce = media_chunk_nonce(file_nonce_prefix, chunk_index, is_final);
        let aad = media_chunk_aad(media_id, chunk_index, is_final);
        cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| CryptoError::EncryptFailed)
    }

    /// Decrypt and authenticate a single chunk of a streaming media blob.
    pub fn decrypt_media_chunk(
        &self,
        media_id: &str,
        file_nonce_prefix: &[u8; 15],
        chunk_index: u64,
        is_final: bool,
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let cipher = XChaCha20Poly1305::new((&self.bytes).into());
        let nonce = media_chunk_nonce(file_nonce_prefix, chunk_index, is_final);
        let aad = media_chunk_aad(media_id, chunk_index, is_final);
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| CryptoError::DecryptFailed)
    }
}

fn message_aad(channel_id: u16, message_id: i64, sender_pubkey: &[u8; 32]) -> Vec<u8> {
    let mut aad = Vec::with_capacity(MESSAGE_AAD_PREFIX.len() + 2 + 8 + 32);
    aad.extend_from_slice(MESSAGE_AAD_PREFIX);
    aad.extend_from_slice(&channel_id.to_be_bytes());
    aad.extend_from_slice(&message_id.to_be_bytes());
    aad.extend_from_slice(sender_pubkey);
    aad
}

fn media_chunk_nonce(prefix: &[u8; 15], chunk_index: u64, is_final: bool) -> [u8; 24] {
    let mut nonce = [0u8; 24];
    nonce[..15].copy_from_slice(prefix);
    nonce[15..23].copy_from_slice(&chunk_index.to_be_bytes());
    nonce[23] = u8::from(is_final);
    nonce
}

fn media_chunk_aad(media_id: &str, chunk_index: u64, is_final: bool) -> Vec<u8> {
    let mut aad = Vec::with_capacity(MEDIA_AAD_PREFIX.len() + media_id.len() + 9);
    aad.extend_from_slice(MEDIA_AAD_PREFIX);
    aad.extend_from_slice(media_id.as_bytes());
    aad.extend_from_slice(&chunk_index.to_be_bytes());
    aad.push(u8::from(is_final));
    aad
}

/// Hash a shared server password using Argon2id (must be called off async executor threads).
pub fn hash_password(password: &str) -> Result<String, CryptoError> {
    let salt = SaltString::generate(&mut ArgonOsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| CryptoError::PasswordHash(e.to_string()))
}

/// Verify a plaintext password against a PHC-formatted Argon2id hash.
pub fn verify_password(password: &str, phc_hash: &str) -> Result<bool, CryptoError> {
    let parsed =
        PasswordHash::new(phc_hash).map_err(|e| CryptoError::PasswordHash(e.to_string()))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

fn write_secret_file(path: &Path, data: &[u8]) -> Result<(), CryptoError> {
    fs::write(path, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_challenge_binds_nonce_and_cert() {
        let kp = IdentityKeypair::generate();
        let nonce = [1u8; 32];
        let cert_fp = [2u8; 32];
        let wrong_cert_fp = [3u8; 32];

        let sig = kp.sign_auth_challenge(&nonce, &cert_fp);
        assert!(verify_auth_challenge(&kp.public_key_bytes(), &nonce, &cert_fp, &sig).is_ok());
        assert!(
            verify_auth_challenge(&kp.public_key_bytes(), &nonce, &wrong_cert_fp, &sig).is_err()
        );
    }

    #[test]
    fn message_aead_round_trip_and_aad_binding() {
        let key = StorageKey::generate();
        let pubkey = [9u8; 32];
        let (nonce, ct) = key
            .encrypt_message(1, 55, &pubkey, b"hello mumina")
            .expect("encrypt");
        let pt = key
            .decrypt_message(1, 55, &pubkey, &nonce, &ct)
            .expect("decrypt");
        assert_eq!(pt, b"hello mumina");

        // Swapping channel_id must fail authentication.
        assert!(key.decrypt_message(2, 55, &pubkey, &nonce, &ct).is_err());
    }

    #[test]
    fn media_chunk_aead_detects_reordering_and_truncation() {
        let key = StorageKey::generate();
        let prefix = [4u8; 15];
        let ct = key
            .encrypt_media_chunk("media-1", &prefix, 0, true, b"chunk-bytes")
            .expect("encrypt");
        let pt = key
            .decrypt_media_chunk("media-1", &prefix, 0, true, &ct)
            .expect("decrypt");
        assert_eq!(pt, b"chunk-bytes");

        // Flipping is_final or chunk index must fail.
        assert!(
            key.decrypt_media_chunk("media-1", &prefix, 0, false, &ct)
                .is_err()
        );
        assert!(
            key.decrypt_media_chunk("media-1", &prefix, 1, true, &ct)
                .is_err()
        );
    }

    #[test]
    fn argon2_password_hash_and_verify() {
        let hash = hash_password("correct-horse-battery").expect("hash");
        assert!(verify_password("correct-horse-battery", &hash).expect("verify"));
        assert!(!verify_password("wrong-password", &hash).expect("verify"));
    }

    #[test]
    fn cert_fingerprint_parse_round_trip() {
        let raw = [0xABu8; 32];
        let formatted = format_cert_fingerprint(&raw);
        assert_eq!(parse_cert_fingerprint(&formatted).expect("prefixed"), raw);
        let bare_upper = formatted.strip_prefix("sha256:").unwrap().to_uppercase();
        assert_eq!(
            parse_cert_fingerprint(&format!("  {bare_upper}  ")).expect("bare upper"),
            raw
        );
        assert!(parse_cert_fingerprint("sha256:deadbeef").is_err());
        assert!(parse_cert_fingerprint("not-hex").is_err());
    }
}
