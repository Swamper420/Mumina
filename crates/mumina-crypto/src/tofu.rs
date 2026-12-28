//! SHA-256 TLS certificate fingerprints for TOFU pinning.

use sha2::{Digest, Sha256};

use crate::CryptoError;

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

#[cfg(test)]
mod tests {
    use super::*;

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
