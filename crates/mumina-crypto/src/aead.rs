//! XChaCha20-Poly1305 encryption at rest for chat messages, chunked media blobs and their
//! metadata. Named records (avatars, emoji, tracks, ...) are in [`records`].

mod records;

use std::fs;
use std::path::Path;

use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use zeroize::{Zeroize, Zeroizing};

use crate::{CryptoError, random_bytes, write_secret_file_new};

const MESSAGE_AAD_PREFIX: &[u8] = b"mumina-msg-v1";
const MEDIA_AAD_PREFIX: &[u8] = b"mumina-media-v1";
const DEK_AAD_PREFIX: &[u8] = b"mumina-dek-v1";
const ATTACHMENT_META_AAD_PREFIX: &[u8] = b"mumina-attmeta-v1";
const THUMBNAIL_AAD_PREFIX: &[u8] = b"mumina-thumb-v1";

/// Plaintext chunk size (64 KiB) used for streaming encrypted media blobs.
pub const MEDIA_CHUNK_PLAINTEXT_LEN: usize = 64 * 1024;

/// Poly1305 authentication tag overhead (16 bytes) appended to each encrypted chunk.
pub const AEAD_TAG_LEN: usize = 16;

/// 256-bit master storage key for server-side XChaCha20-Poly1305 AEAD at rest.
pub struct StorageKey {
    bytes: [u8; 32],
}

impl Drop for StorageKey {
    fn drop(&mut self) {
        self.bytes.zeroize();
    }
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
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let key = Self::generate();
        match write_secret_file_new(path, &key.bytes) {
            Ok(()) => Ok(key),
            Err(CryptoError::Io(err)) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                let raw = Zeroizing::new(fs::read(path)?);
                let mut bytes: [u8; 32] = raw
                    .as_slice()
                    .try_into()
                    .map_err(|_| CryptoError::InvalidKey("storage.key must be 32 bytes".into()))?;
                let loaded = Self::from_bytes(bytes);
                bytes.zeroize();
                Ok(loaded)
            }
            Err(err) => Err(err),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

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

    /// Values written by v8.1.0 (chacha20poly1305 0.10). Servers upgrade in place,
    /// so a dependency bump must keep reading what an older release stored.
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
    }
}
