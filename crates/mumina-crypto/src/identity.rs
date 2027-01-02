//! Ed25519 client identity and challenge-response auth signatures.

use std::fs;
use std::path::Path;

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::{CryptoError, random_bytes, write_secret_file, write_secret_file_new};

const AUTH_DOMAIN_SEPARATOR: &[u8] = b"mumina-auth-v1";

/// Persistent Ed25519 client identity keypair.
pub struct IdentityKeypair {
    signing: SigningKey,
}

impl IdentityKeypair {
    /// Generate a fresh random Ed25519 keypair using OS CSPRNG.
    #[must_use]
    pub fn generate() -> Self {
        let mut raw = random_bytes();
        let signing = SigningKey::from_bytes(&raw);
        raw.zeroize();
        Self { signing }
    }

    /// Reconstruct from 32-byte raw secret key.
    #[must_use]
    pub fn from_secret_bytes(mut bytes: [u8; 32]) -> Self {
        let signing = SigningKey::from_bytes(&bytes);
        bytes.zeroize();
        Self { signing }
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
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let kp = Self::generate();
        let secret = Zeroizing::new(kp.secret_bytes());
        match write_secret_file_new(path, secret.as_ref()) {
            Ok(()) => Ok(kp),
            Err(CryptoError::Io(err)) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                let raw = Zeroizing::new(fs::read(path)?);
                let mut bytes: [u8; 32] = raw
                    .as_slice()
                    .try_into()
                    .map_err(|_| CryptoError::InvalidKey("identity.key must be 32 bytes".into()))?;
                let loaded = Self::from_secret_bytes(bytes);
                bytes.zeroize();
                Ok(loaded)
            }
            Err(err) => Err(err),
        }
    }

    /// Persist this identity keypair to disk with restricted permissions (`0600` on Unix).
    pub fn save(&self, path: &Path) -> Result<(), CryptoError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let secret = Zeroizing::new(self.secret_bytes());
        write_secret_file(path, secret.as_ref())
    }

    /// Export this identity's 32-byte Ed25519 secret key as `mumina-id-v1:<hex>`.
    #[must_use]
    pub fn export_hex(&self) -> String {
        let secret = Zeroizing::new(self.secret_bytes());
        let hex_secret = Zeroizing::new(hex::encode(secret.as_ref()));
        format!("mumina-id-v1:{}", hex_secret.as_str())
    }

    /// Import an identity keypair from `mumina-id-v1:<64-hex>` or bare 64-char hex.
    pub fn import_hex(raw: &str) -> Result<Self, CryptoError> {
        let trimmed = raw.trim();
        let hex_part = if trimmed
            .get(..13)
            .is_some_and(|p| p.eq_ignore_ascii_case("mumina-id-v1:"))
        {
            &trimmed[13..]
        } else {
            trimmed
        }
        .trim();
        let decoded = Zeroizing::new(
            hex::decode(hex_part)
                .map_err(|_| CryptoError::InvalidKey("invalid identity key hex".into()))?,
        );
        let mut bytes: [u8; 32] = decoded
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::InvalidKey("identity key must be 32 bytes".into()))?;
        let kp = Self::from_secret_bytes(bytes);
        bytes.zeroize();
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
        .verify_strict(&msg, &sig)
        .map_err(|_| CryptoError::InvalidSignature)
}

fn build_auth_signing_input(server_nonce: &[u8; 32], server_cert_sha256: &[u8; 32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(AUTH_DOMAIN_SEPARATOR.len() + 64);
    out.extend_from_slice(AUTH_DOMAIN_SEPARATOR);
    out.extend_from_slice(server_nonce);
    out.extend_from_slice(server_cert_sha256);
    out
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
        // Multi-byte UTF-8 character straddling byte offset 13 (12 ASCII bytes + 2-byte 'é').
        assert!(IdentityKeypair::import_hex("123456789012érest").is_err());

        let dir = std::env::temp_dir().join(format!("mumina-id-save-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let key_path = dir.join("nested/identity.key");
        kp.save(&key_path).expect("save");
        let loaded = IdentityKeypair::load_or_create(&key_path).expect("load");
        assert_eq!(loaded.public_key_bytes(), kp.public_key_bytes());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
