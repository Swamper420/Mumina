//! Ed25519 device identity, challenge signing, message IDs, and SHA-256 helpers for WASM.

use mumina_crypto::{IdentityKeypair, format_pubkey_fingerprint, new_message_id};
use sha2::{Digest, Sha256};
use wasm_bindgen::prelude::*;

/// Generate a fresh 32-byte Ed25519 device private key seed using Web Crypto CSPRNG.
#[wasm_bindgen]
#[must_use]
pub fn generate_device_key() -> Vec<u8> {
    IdentityKeypair::generate().secret_bytes().to_vec()
}

/// Derive the 32-byte Ed25519 public key from a 32-byte private key seed.
#[wasm_bindgen]
pub fn public_key_from_seed(seed: &[u8]) -> Result<Vec<u8>, String> {
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| format!("expected 32-byte seed, got {}", seed.len()))?;
    let kp = IdentityKeypair::from_secret_bytes(seed);
    Ok(kp.public_key_bytes().to_vec())
}

/// Format a 32-byte Ed25519 public key as Mumina's `XX:XX:...` fingerprint string.
#[wasm_bindgen]
pub fn public_key_fingerprint(pubkey: &[u8]) -> Result<String, String> {
    let pk: [u8; 32] = pubkey
        .try_into()
        .map_err(|_| format!("expected 32-byte pubkey, got {}", pubkey.len()))?;
    Ok(format_pubkey_fingerprint(&pk))
}

/// Sign Mumina's v9 auth challenge (`nonce || cert_sha256`) with the device's Ed25519 seed.
#[wasm_bindgen]
pub fn sign_auth_challenge(
    seed: &[u8],
    nonce: &[u8],
    cert_sha256: &[u8],
) -> Result<Vec<u8>, String> {
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| format!("expected 32-byte seed, got {}", seed.len()))?;
    let nonce: [u8; 32] = nonce
        .try_into()
        .map_err(|_| format!("expected 32-byte nonce, got {}", nonce.len()))?;
    let cert: [u8; 32] = cert_sha256
        .try_into()
        .map_err(|_| format!("expected 32-byte cert_sha256, got {}", cert_sha256.len()))?;
    let kp = IdentityKeypair::from_secret_bytes(seed);
    Ok(kp.sign_auth_challenge(&nonce, &cert).to_vec())
}

/// Generate a 16-byte random idempotency key for an outgoing chat message.
#[wasm_bindgen]
#[must_use]
pub fn new_client_msg_id() -> Vec<u8> {
    new_message_id().to_vec()
}

/// Compute SHA-256 digest of arbitrary bytes (used for chunked media upload verification).
#[wasm_bindgen]
#[must_use]
pub fn sha256_bytes(data: &[u8]) -> Vec<u8> {
    Sha256::digest(data).to_vec()
}

/// Hash one browser File slice at a time without retaining its bytes in linear memory.
#[wasm_bindgen]
#[derive(Default)]
pub struct UploadHasher(Sha256);

#[wasm_bindgen]
impl UploadHasher {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    #[must_use]
    pub fn finish(self) -> Vec<u8> {
        self.0.finalize().to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_crypto::verify_auth_challenge;

    #[test]
    fn sliced_upload_digest_matches_one_shot() {
        let bytes = vec![0x42; 131_079];
        let mut hasher = UploadHasher::new();
        for slice in bytes.chunks(65_536) {
            hasher.update(slice);
        }
        assert_eq!(hasher.finish(), sha256_bytes(&bytes));
        assert_eq!(UploadHasher::new().finish(), sha256_bytes(&[]));
    }

    #[test]
    fn identity_roundtrip_and_challenge_signature() {
        let seed = generate_device_key();
        assert_eq!(seed.len(), 32);
        let pubkey = public_key_from_seed(&seed).expect("pubkey");
        let fp = public_key_fingerprint(&pubkey).expect("fp");
        assert!(!fp.is_empty());

        let nonce = [0x11u8; 32];
        let cert = [0x22u8; 32];
        let sig = sign_auth_challenge(&seed, &nonce, &cert).expect("sign");
        let pk: [u8; 32] = pubkey.try_into().unwrap();
        verify_auth_challenge(&pk, &nonce, &cert, &sig).expect("verify");
    }
}
