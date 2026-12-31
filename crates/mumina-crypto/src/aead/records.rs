//! Encryption of small server records, each bound to its owner (and name, or list revision)
//! under its own domain prefix.

use super::StorageKey;
use crate::CryptoError;

impl StorageKey {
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

    /// Encrypt the name of a Shared Files folder, bound to the folder's id.
    pub fn encrypt_folder_name(
        &self,
        folder_id: i64,
        name: &str,
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        self.encrypt_with_aad(&folder_name_aad(folder_id), name.as_bytes())
    }
    pub fn decrypt_folder_name(
        &self,
        folder_id: i64,
        nonce: &[u8; 24],
        data: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_aad(&folder_name_aad(folder_id), nonce, data)
    }

    /// Encrypt what an arcade game saved, bound to the game and the key it saved it under.
    pub fn encrypt_arcade_value(
        &self,
        game: &str,
        key: &str,
        value: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), CryptoError> {
        self.encrypt_with_aad(&arcade_value_aad(game, key), value)
    }
    pub fn decrypt_arcade_value(
        &self,
        game: &str,
        key: &str,
        nonce: &[u8; 24],
        data: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_aad(&arcade_value_aad(game, key), nonce, data)
    }
}

fn arcade_value_aad(game: &str, key: &str) -> Vec<u8> {
    // The length keeps "ab" + "c" apart from "a" + "bc".
    let len = (game.len() as u64).to_be_bytes();
    let parts = [
        b"mumina/arcade/1".as_slice(),
        &len,
        game.as_bytes(),
        key.as_bytes(),
    ];
    parts.concat()
}

fn folder_name_aad(folder_id: i64) -> Vec<u8> {
    [b"mumina/folder/1".as_slice(), &folder_id.to_be_bytes()].concat()
}

fn draw_words_aad(list_id: u32, revision: u32, owner: &[u8; 32]) -> Vec<u8> {
    let mut aad = b"mumina-draw-words-v1".to_vec();
    aad.extend_from_slice(&list_id.to_be_bytes());
    aad.extend_from_slice(&revision.to_be_bytes());
    aad.extend_from_slice(owner);
    aad
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn folder_name_aead_binds_the_folder() {
        let key = StorageKey::generate();
        let (nonce, ct) = key.encrypt_folder_name(7, "Albums").unwrap();
        assert_eq!(key.decrypt_folder_name(7, &nonce, &ct).unwrap(), b"Albums");
        assert!(key.decrypt_folder_name(8, &nonce, &ct).is_err());
    }

    #[test]
    fn arcade_value_aead_binds_game_and_key() {
        let key = StorageKey::generate();
        let (nonce, ct) = key.encrypt_arcade_value("pong", "best", b"7").unwrap();
        let read = |game, k| key.decrypt_arcade_value(game, k, &nonce, &ct);
        assert_eq!(read("pong", "best").unwrap(), b"7");
        assert!(read("pon", "gbest").is_err());
        assert!(read("pong", "worst").is_err());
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
}
