//! Cryptographic primitives for Mumina:
//! - Ed25519 client identity & challenge-response auth signatures
//! - SHA-256 TLS certificate fingerprints for TOFU pinning
//! - XChaCha20-Poly1305 AEAD at-rest encryption for chat messages & chunked media blobs
//! - Argon2id password hashing for minimalist Mumble-style server auth
//!
//! Boundary invariant: ZERO networking and ZERO async runtime dependencies.

use std::fs;
use std::path::Path;

use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::phc::PasswordHash};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::TryRng;
use rand::rngs::SysRng;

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
pub fn new_message_id() -> [u8; 16] {
    random_bytes()
}
use sha2::{Digest, Sha256};
use thiserror::Error;

const AUTH_DOMAIN_SEPARATOR: &[u8] = b"mumina-auth-v1";
const MESSAGE_AAD_PREFIX: &[u8] = b"mumina-msg-v1";
const MEDIA_AAD_PREFIX: &[u8] = b"mumina-media-v1";
const DEK_AAD_PREFIX: &[u8] = b"mumina-dek-v1";
const ATTACHMENT_META_AAD_PREFIX: &[u8] = b"mumina-attmeta-v1";
const THUMBNAIL_AAD_PREFIX: &[u8] = b"mumina-thumb-v1";

/// Plaintext chunk size (64 KiB) used for streaming encrypted media blobs.
pub const MEDIA_CHUNK_PLAINTEXT_LEN: usize = 64 * 1024;

/// Poly1305 authentication tag overhead (16 bytes) appended to each encrypted chunk.
pub const AEAD_TAG_LEN: usize = 16;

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
        Self {
            signing: SigningKey::from_bytes(&random_bytes()),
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

    /// Persist this identity keypair to disk with restricted permissions (`0600` on Unix).
    pub fn save(&self, path: &Path) -> Result<(), CryptoError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        write_secret_file(path, &self.secret_bytes())
    }

    /// Export this identity's 32-byte Ed25519 secret key as `mumina-id-v1:<hex>`.
    #[must_use]
    pub fn export_hex(&self) -> String {
        format!("mumina-id-v1:{}", hex::encode(self.secret_bytes()))
    }

    /// Import an identity keypair from `mumina-id-v1:<64-hex>` or bare 64-char hex.
    pub fn import_hex(raw: &str) -> Result<Self, CryptoError> {
        let trimmed = raw.trim();
        let hex_part =
            if trimmed.len() >= 13 && trimmed[..13].eq_ignore_ascii_case("mumina-id-v1:") {
                &trimmed[13..]
            } else {
                trimmed
            }
            .trim();
        let decoded = hex::decode(hex_part)
            .map_err(|_| CryptoError::InvalidKey("invalid identity key hex".into()))?;
        let bytes: [u8; 32] = decoded
            .try_into()
            .map_err(|_| CryptoError::InvalidKey("identity key must be 32 bytes".into()))?;
        Ok(Self::from_secret_bytes(bytes))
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
        Self {
            bytes: random_bytes(),
        }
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
        let nonce_bytes = random_bytes();
        let aad = message_aad(channel_id, message_id, sender_pubkey);
        let ciphertext = cipher
            .encrypt(
                &XNonce::from(nonce_bytes),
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
                &XNonce::from(*nonce_bytes),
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
                &XNonce::from(nonce),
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
                &XNonce::from(nonce),
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| CryptoError::DecryptFailed)
    }

    /// Wrap a per-file 256-bit data encryption key (DEK) with this master `StorageKey`.
    pub fn wrap_dek(
        &self,
        media_id: &str,
        dek: &StorageKey,
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        let aad = prefixed_media_id_aad(DEK_AAD_PREFIX, media_id);
        self.encrypt_with_aad(&aad, &dek.bytes)
    }

    /// Unwrap a per-file 256-bit data encryption key (DEK) and verify its `media_id` AAD binding.
    pub fn unwrap_dek(
        &self,
        media_id: &str,
        nonce_bytes: &[u8; 24],
        wrapped: &[u8],
    ) -> Result<StorageKey, CryptoError> {
        let aad = prefixed_media_id_aad(DEK_AAD_PREFIX, media_id);
        let raw = self.decrypt_with_aad(&aad, nonce_bytes, wrapped)?;
        let bytes: [u8; 32] = raw
            .try_into()
            .map_err(|_| CryptoError::InvalidKey("unwrapped DEK must be 32 bytes".into()))?;
        Ok(StorageKey::from_bytes(bytes))
    }

    /// Encrypt attachment metadata (original filename, MIME type) bound to `media_id`.
    pub fn encrypt_attachment_meta(
        &self,
        media_id: &str,
        plaintext: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        let aad = prefixed_media_id_aad(ATTACHMENT_META_AAD_PREFIX, media_id);
        self.encrypt_with_aad(&aad, plaintext)
    }

    /// Decrypt and authenticate attachment metadata bound to `media_id`.
    pub fn decrypt_attachment_meta(
        &self,
        media_id: &str,
        nonce_bytes: &[u8; 24],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let aad = prefixed_media_id_aad(ATTACHMENT_META_AAD_PREFIX, media_id);
        self.decrypt_with_aad(&aad, nonce_bytes, ciphertext)
    }

    /// Encrypt a server-generated preview JPEG of an attachment, bound to its `media_id`.
    pub fn encrypt_media_thumbnail(
        &self,
        media_id: &str,
        jpeg: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        let aad = prefixed_media_id_aad(THUMBNAIL_AAD_PREFIX, media_id);
        self.encrypt_with_aad(&aad, jpeg)
    }

    /// Decrypt and authenticate a stored preview JPEG bound to `media_id`.
    pub fn decrypt_media_thumbnail(
        &self,
        media_id: &str,
        nonce_bytes: &[u8; 24],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let aad = prefixed_media_id_aad(THUMBNAIL_AAD_PREFIX, media_id);
        self.decrypt_with_aad(&aad, nonce_bytes, ciphertext)
    }

    /// Encrypt the prompts in a saved Draw & Guess list.
    pub fn encrypt_draw_words(
        &self,
        list_id: u32,
        revision: u32,
        owner: &[u8; 32],
        plaintext: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        self.encrypt_with_aad(&draw_words_aad(list_id, revision, owner), plaintext)
    }

    /// Decrypt prompts bound to their list, revision and creator.
    pub fn decrypt_draw_words(
        &self,
        list_id: u32,
        revision: u32,
        owner: &[u8; 32],
        nonce: &[u8; 24],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_aad(&draw_words_aad(list_id, revision, owner), nonce, ciphertext)
    }

    pub fn encrypt_avatar(
        &self,
        owner: &[u8; 32],
        rgba: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        self.encrypt_with_aad(&[b"mumina/avatar/1".as_slice(), owner].concat(), rgba)
    }
    pub fn decrypt_avatar(
        &self,
        owner: &[u8; 32],
        nonce: &[u8; 24],
        data: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_aad(
            &[b"mumina/avatar/1".as_slice(), owner].concat(),
            nonce,
            data,
        )
    }

    /// Encrypt a pet chicken profile bound to its owner.
    pub fn encrypt_chicken(
        &self,
        owner: &[u8; 32],
        profile: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        self.encrypt_with_aad(&[b"mumina/chicken/1".as_slice(), owner].concat(), profile)
    }
    pub fn decrypt_chicken(
        &self,
        owner: &[u8; 32],
        nonce: &[u8; 24],
        data: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_aad(
            &[b"mumina/chicken/1".as_slice(), owner].concat(),
            nonce,
            data,
        )
    }

    /// Encrypt a recorded chicken cluck bound to its owner.
    pub fn encrypt_cluck(
        &self,
        owner: &[u8; 32],
        cluck: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        self.encrypt_with_aad(&[b"mumina/cluck/1".as_slice(), owner].concat(), cluck)
    }
    pub fn decrypt_cluck(
        &self,
        owner: &[u8; 32],
        nonce: &[u8; 24],
        data: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_aad(&[b"mumina/cluck/1".as_slice(), owner].concat(), nonce, data)
    }

    pub fn encrypt_track(
        &self,
        owner: &[u8; 32],
        name: &str,
        track: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        self.encrypt_with_aad(
            &[b"mumina/track/1".as_slice(), owner, name.as_bytes()].concat(),
            track,
        )
    }
    pub fn decrypt_track(
        &self,
        owner: &[u8; 32],
        name: &str,
        nonce: &[u8; 24],
        data: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_aad(
            &[b"mumina/track/1".as_slice(), owner, name.as_bytes()].concat(),
            nonce,
            data,
        )
    }

    pub fn encrypt_emoji(
        &self,
        owner: &[u8; 32],
        name: &str,
        rgba: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        self.encrypt_with_aad(
            &[b"mumina/emoji/1".as_slice(), owner, name.as_bytes()].concat(),
            rgba,
        )
    }
    pub fn decrypt_emoji(
        &self,
        owner: &[u8; 32],
        name: &str,
        nonce: &[u8; 24],
        data: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_aad(
            &[b"mumina/emoji/1".as_slice(), owner, name.as_bytes()].concat(),
            nonce,
            data,
        )
    }

    /// Encrypt a historical message revision bound to its channel, message, edit ID, and author.
    pub fn encrypt_message_edit(
        &self,
        channel_id: u16,
        message_id: i64,
        edit_id: i64,
        sender_pubkey: &[u8; 32],
        plaintext: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        self.encrypt_with_aad(
            &message_edit_aad(channel_id, message_id, edit_id, sender_pubkey),
            plaintext,
        )
    }

    /// Decrypt a historical message revision bound to its channel, message, edit ID, and author.
    pub fn decrypt_message_edit(
        &self,
        channel_id: u16,
        message_id: i64,
        edit_id: i64,
        sender_pubkey: &[u8; 32],
        nonce: &[u8; 24],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_aad(
            &message_edit_aad(channel_id, message_id, edit_id, sender_pubkey),
            nonce,
            ciphertext,
        )
    }
    fn encrypt_with_aad(
        &self,
        aad: &[u8],
        plaintext: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        let cipher = XChaCha20Poly1305::new((&self.bytes).into());
        let nonce_bytes = random_bytes();
        let ciphertext = cipher
            .encrypt(
                &XNonce::from(nonce_bytes),
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| CryptoError::EncryptFailed)?;
        Ok((nonce_bytes, ciphertext))
    }

    fn decrypt_with_aad(
        &self,
        aad: &[u8],
        nonce_bytes: &[u8; 24],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let cipher = XChaCha20Poly1305::new((&self.bytes).into());
        cipher
            .decrypt(
                &XNonce::from(*nonce_bytes),
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| CryptoError::DecryptFailed)
    }
}

fn draw_words_aad(list_id: u32, revision: u32, owner: &[u8; 32]) -> Vec<u8> {
    let mut aad = b"mumina-draw-words-v1".to_vec();
    aad.extend_from_slice(&list_id.to_be_bytes());
    aad.extend_from_slice(&revision.to_be_bytes());
    aad.extend_from_slice(owner);
    aad
}

fn prefixed_media_id_aad(prefix: &[u8], media_id: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(prefix.len() + media_id.len());
    aad.extend_from_slice(prefix);
    aad.extend_from_slice(media_id.as_bytes());
    aad
}

fn message_aad(channel_id: u16, message_id: i64, sender_pubkey: &[u8; 32]) -> Vec<u8> {
    let mut aad = Vec::with_capacity(MESSAGE_AAD_PREFIX.len() + 2 + 8 + 32);
    aad.extend_from_slice(MESSAGE_AAD_PREFIX);
    aad.extend_from_slice(&channel_id.to_be_bytes());
    aad.extend_from_slice(&message_id.to_be_bytes());
    aad.extend_from_slice(sender_pubkey);
    aad
}

fn message_edit_aad(
    channel_id: u16,
    message_id: i64,
    edit_id: i64,
    sender_pubkey: &[u8; 32],
) -> Vec<u8> {
    const PREFIX: &[u8] = b"mumina-msg-edit-v1";
    let mut aad = Vec::with_capacity(PREFIX.len() + 2 + 8 + 8 + 32);
    aad.extend_from_slice(PREFIX);
    aad.extend_from_slice(&channel_id.to_be_bytes());
    aad.extend_from_slice(&message_id.to_be_bytes());
    aad.extend_from_slice(&edit_id.to_be_bytes());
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
    Argon2::default()
        .hash_password(password.as_bytes())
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

    /// Values written by v8.1.0 (argon2 0.5, chacha20poly1305 0.10). Servers upgrade in
    /// place, so a dependency bump must keep reading what an older release stored.
    #[test]
    fn reads_data_stored_by_older_releases() {
        let key = StorageKey::from_bytes([7; 32]);

        let nonce = hex::decode("efa2928818bf3ff910d14a1e21da72847b74f02fddf3081a").unwrap();
        let body =
            hex::decode("962e78ab98709ce03fb601123489c597b0fabdb30ecd847af305e13b243b58").unwrap();
        assert_eq!(
            key.decrypt_message(3, 41, &[9; 32], &nonce.try_into().unwrap(), &body)
                .expect("old message"),
            b"written by v8.1"
        );

        let chunk = hex::decode("65726f9ec85cee921ba11e61490cd773f9cb5bccdb").unwrap();
        assert_eq!(
            key.decrypt_media_chunk("media-1", &[5; 15], 2, true, &chunk)
                .expect("old media chunk"),
            b"chunk"
        );
        assert_eq!(
            key.encrypt_media_chunk("media-1", &[5; 15], 2, true, b"chunk")
                .expect("encrypt"),
            chunk
        );

        let hash = "$argon2id$v=19$m=19456,t=2,p=1$Q/iSVqwmQ1FclkWjzlceLA$5Wl2ljW6DH6ZwhzQepPJlR5tEMZq+OEKwDr8/8AHaSQ";
        assert!(verify_password("correct horse", hash).expect("old hash"));
        assert!(!verify_password("wrong horse", hash).expect("old hash"));
    }

    #[test]
    fn new_password_hashes_keep_their_parameters_and_differ_by_salt() {
        let a = hash_password("same password").expect("hash");
        let b = hash_password("same password").expect("hash");
        assert!(a.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), "{a}");
        assert_ne!(a, b);
    }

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
    fn track_aead_binds_owner_name_and_domain() {
        let key = StorageKey::generate();
        let owner = [9u8; 32];
        let (nonce, ct) = key.encrypt_track(&owner, "Dunes", b"circuit").unwrap();
        assert_eq!(
            key.decrypt_track(&owner, "Dunes", &nonce, &ct).unwrap(),
            b"circuit"
        );
        assert!(key.decrypt_track(&owner, "Lake", &nonce, &ct).is_err());
        assert!(key.decrypt_track(&[8; 32], "Dunes", &nonce, &ct).is_err());
        assert!(key.decrypt_emoji(&owner, "Dunes", &nonce, &ct).is_err());
    }

    #[test]
    fn chicken_and_cluck_aead_bind_owner_and_domain() {
        let key = StorageKey::generate();
        let owner = [9u8; 32];
        let (nonce, ct) = key.encrypt_chicken(&owner, b"profile").unwrap();
        assert_eq!(
            key.decrypt_chicken(&owner, &nonce, &ct).unwrap(),
            b"profile"
        );
        assert!(key.decrypt_chicken(&[8; 32], &nonce, &ct).is_err());
        assert!(key.decrypt_cluck(&owner, &nonce, &ct).is_err());
        let (nonce, ct) = key.encrypt_cluck(&owner, b"cluck").unwrap();
        assert_eq!(key.decrypt_cluck(&owner, &nonce, &ct).unwrap(), b"cluck");
        assert!(key.decrypt_cluck(&[8; 32], &nonce, &ct).is_err());
        assert!(key.decrypt_chicken(&owner, &nonce, &ct).is_err());
        assert!(key.decrypt_avatar(&owner, &nonce, &ct).is_err());
    }

    #[test]
    fn draw_word_list_aead_binds_list_owner_and_revision() {
        let key = StorageKey::generate();
        let owner = [9u8; 32];
        let words = "jäätelö".as_bytes();
        let (nonce, ct) = key.encrypt_draw_words(5, 1, &owner, words).unwrap();
        assert_eq!(
            key.decrypt_draw_words(5, 1, &owner, &nonce, &ct).unwrap(),
            words
        );
        assert!(key.decrypt_draw_words(6, 1, &owner, &nonce, &ct).is_err());
        assert!(key.decrypt_draw_words(5, 2, &owner, &nonce, &ct).is_err());
        assert!(key.decrypt_draw_words(5, 1, &[8; 32], &nonce, &ct).is_err());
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

    #[test]
    fn dek_wrapping_round_trip_and_aad_binding() {
        let master = StorageKey::generate();
        let dek = StorageKey::generate();
        let (nonce, wrapped) = master.wrap_dek("media-abc", &dek).expect("wrap dek");
        let unwrapped = master
            .unwrap_dek("media-abc", &nonce, &wrapped)
            .expect("unwrap dek");
        assert_eq!(unwrapped.bytes, dek.bytes);

        // Swapping media_id must fail authentication.
        assert!(master.unwrap_dek("media-other", &nonce, &wrapped).is_err());
    }

    #[test]
    fn attachment_meta_aead_round_trip_and_aad_binding() {
        let master = StorageKey::generate();
        let meta = br#"{"filename":"photo.png","mime_type":"image/png"}"#;
        let (nonce, ct) = master
            .encrypt_attachment_meta("media-123", meta)
            .expect("encrypt meta");
        let pt = master
            .decrypt_attachment_meta("media-123", &nonce, &ct)
            .expect("decrypt meta");
        assert_eq!(pt, meta);

        // Swapping media_id must fail authentication.
        assert!(
            master
                .decrypt_attachment_meta("media-999", &nonce, &ct)
                .is_err()
        );
    }

    #[test]
    fn media_thumbnail_aead_round_trip_and_aad_binding() {
        let master = StorageKey::generate();
        let jpeg = b"\xff\xd8 not really a jpeg \xff\xd9";
        let (nonce, ct) = master
            .encrypt_media_thumbnail("media-123", jpeg)
            .expect("encrypt thumbnail");
        let pt = master
            .decrypt_media_thumbnail("media-123", &nonce, &ct)
            .expect("decrypt thumbnail");
        assert_eq!(pt, jpeg);
        assert!(
            master
                .decrypt_media_thumbnail("media-999", &nonce, &ct)
                .is_err()
        );
        // A thumbnail ciphertext is not accepted as attachment metadata (domain separation).
        assert!(
            master
                .decrypt_attachment_meta("media-123", &nonce, &ct)
                .is_err()
        );
    }

    #[test]
    fn identity_export_import_and_save_round_trip() {
        let kp = IdentityKeypair::generate();
        let exported = kp.export_hex();
        assert!(exported.starts_with("mumina-id-v1:"));

        let reimported = IdentityKeypair::import_hex(&exported).expect("import prefixed");
        assert_eq!(reimported.public_key_bytes(), kp.public_key_bytes());
        assert_eq!(reimported.fingerprint(), kp.fingerprint());

        let bare_upper = exported
            .strip_prefix("mumina-id-v1:")
            .unwrap()
            .to_uppercase();
        let reimported_bare =
            IdentityKeypair::import_hex(&format!("  {bare_upper}  ")).expect("import bare");
        assert_eq!(reimported_bare.public_key_bytes(), kp.public_key_bytes());

        let mixed_prefix = format!(
            "MUMINA-ID-V1:{}",
            exported.strip_prefix("mumina-id-v1:").unwrap()
        );
        let reimported_mixed = IdentityKeypair::import_hex(&mixed_prefix).expect("import mixed");
        assert_eq!(reimported_mixed.public_key_bytes(), kp.public_key_bytes());

        assert!(IdentityKeypair::import_hex("mumina-id-v1:deadbeef").is_err());
        assert!(IdentityKeypair::import_hex("not-hex").is_err());

        let dir = std::env::temp_dir().join(format!("mumina-id-save-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let key_path = dir.join("nested/identity.key");
        kp.save(&key_path).expect("save");
        let loaded = IdentityKeypair::load_or_create(&key_path).expect("load");
        assert_eq!(loaded.public_key_bytes(), kp.public_key_bytes());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
