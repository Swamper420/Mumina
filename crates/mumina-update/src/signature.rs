//! Minisign verification of release bundles.
//!
//! CI signs every server and bot tarball, and every desktop AppImage / installer, with
//! `tauri signer sign` (used purely as a Minisign signing tool). Both the public key and the
//! `.sig` file are base64 encodings of the Minisign text formats.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use base64::Engine;
use minisign_verify::{PublicKey, Signature};

use crate::{Result, UpdateError};

/// Release signing public key, shared by `mumina-update` and the desktop client's updater, unless
/// the build overrides it with a non-empty `MUMINA_UPDATE_PUBKEY` (forks with their own key).
pub const RELEASE_PUBKEY: &str = match option_env!("MUMINA_UPDATE_PUBKEY") {
    Some(key) if !key.is_empty() => key,
    _ => {
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDgxMkU4NjdFRTk2QTg4NEEKUldSS2lHcnBmb1l1Z2FuNVJwc3I1d2pTYkFmTXBZUzhOZ2FJNjMxN3U2bVFpSjRtT25wKzJ4T0UK"
    }
};

/// Largest accepted `.sig` file.
pub const MAX_SIGNATURE_BYTES: u64 = 16 * 1024;

/// Checks files against one release public key.
pub struct Verifier {
    key: PublicKey,
}

impl Verifier {
    /// Parse a public key in `tauri signer` format (base64 of the Minisign `.pub` file).
    pub fn from_tauri_pubkey(encoded: &str) -> Result<Self> {
        let text = decode_base64_text(encoded, "public key")?;
        let key = PublicKey::decode(&text)
            .map_err(|e| UpdateError::Signature(format!("bad public key: {e}")))?;
        Ok(Self { key })
    }

    /// Verifier for [`RELEASE_PUBKEY`].
    pub fn release() -> Result<Self> {
        Self::from_tauri_pubkey(RELEASE_PUBKEY)
    }

    /// Verify `path` against a `tauri signer` signature (base64 of the Minisign `.sig` file).
    ///
    /// The signature's trusted comment must also name `expected_file`, so a validly signed
    /// tarball of another bundle or architecture cannot stand in for this one.
    pub fn verify_file(&self, path: &Path, signature: &str, expected_file: &str) -> Result<()> {
        let sig = decode_and_check_signature(signature, expected_file)?;
        let mut verifier = self
            .key
            .verify_stream(&sig)
            .map_err(|e| UpdateError::Signature(e.to_string()))?;
        let mut file = File::open(path).map_err(|e| UpdateError::io(path, e))?;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = file.read(&mut buf).map_err(|e| UpdateError::io(path, e))?;
            if n == 0 {
                break;
            }
            verifier.update(&buf[..n]);
        }
        verifier
            .finalize()
            .map_err(|e| UpdateError::Signature(format!("{expected_file}: {e}")))
    }

    /// Verify in-memory `data` against a Minisign `.sig` whose trusted comment names
    /// `expected_file`.
    pub fn verify_bytes(&self, data: &[u8], signature: &str, expected_file: &str) -> Result<()> {
        let sig = decode_and_check_signature(signature, expected_file)?;
        let mut verifier = self
            .key
            .verify_stream(&sig)
            .map_err(|e| UpdateError::Signature(e.to_string()))?;
        verifier.update(data);
        verifier
            .finalize()
            .map_err(|e| UpdateError::Signature(format!("{expected_file}: {e}")))
    }
}

fn decode_and_check_signature(signature: &str, expected_file: &str) -> Result<Signature> {
    let text = decode_base64_text(signature.trim(), "signature")?;
    let sig = Signature::decode(&text)
        .map_err(|e| UpdateError::Signature(format!("bad signature: {e}")))?;
    let names_file = sig
        .trusted_comment()
        .split('\t')
        .any(|field| field.trim() == format!("file:{expected_file}"));
    if !names_file {
        return Err(UpdateError::Signature(format!(
            "signature is for a different file (trusted comment: '{}')",
            sig.trusted_comment()
        )));
    }
    Ok(sig)
}

fn decode_base64_text(encoded: &str, what: &str) -> Result<String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|e| UpdateError::Signature(format!("{what} is not base64: {e}")))?;
    String::from_utf8(bytes).map_err(|_| UpdateError::Signature(format!("{what} is not text")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_release_key_parses() {
        Verifier::release().expect("release public key must parse");
    }
}
