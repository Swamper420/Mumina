//! The `.mgame` file: a magic line, then deflated CBOR.
//!
//! Players only get the [`ClientPart`], so the server half can keep secrets such as the answers
//! of a quiz.

use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{Manifest, ManifestError};

/// Extension of game files.
pub const EXTENSION: &str = "mgame";

/// Largest game file, and largest part sent to players.
pub const MAX_PACKED_BYTES: usize = 64 * 1024 * 1024;
/// Largest game once unpacked.
pub const MAX_UNPACKED_BYTES: usize = 256 * 1024 * 1024;
/// Largest icon.
pub const MAX_ICON_BYTES: usize = 64 * 1024;

const GAME_MAGIC: &[u8] = b"MUMINA GAME 1\n";
const CLIENT_MAGIC: &[u8] = b"MUMINA PLAY 1\n";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PackageError {
    #[error("this is not a Mumina game file, or it is damaged")]
    Damaged,
    #[error("the game is too large")]
    TooLarge,
    #[error("the game's icon must be a PNG of at most 64 KiB")]
    BadIcon,
    #[error("the game's {0} half is not a WebAssembly module")]
    NotWasm(&'static str),
    #[error(transparent)]
    Manifest(#[from] ManifestError),
}

/// A whole game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    pub manifest: Manifest,
    /// A square PNG. May be empty.
    #[serde(with = "serde_bytes")]
    pub icon: Vec<u8>,
    #[serde(with = "serde_bytes")]
    pub server: Vec<u8>,
    #[serde(with = "serde_bytes")]
    pub client: Vec<u8>,
}

/// What players download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientPart {
    pub manifest: Manifest,
    #[serde(with = "serde_bytes")]
    pub client: Vec<u8>,
}

fn pack(magic: &[u8], value: &impl Serialize) -> Result<Vec<u8>, PackageError> {
    let mut deflate = DeflateEncoder::new(magic.to_vec(), Compression::best());
    let packed = deflate
        .write_all(&crate::encode(value))
        .and_then(|()| deflate.finish())
        .map_err(|_| PackageError::Damaged)?;
    if packed.len() > MAX_PACKED_BYTES {
        return Err(PackageError::TooLarge);
    }
    Ok(packed)
}

fn unpack<T: DeserializeOwned>(magic: &[u8], file: &[u8]) -> Result<T, PackageError> {
    if file.len() > MAX_PACKED_BYTES {
        return Err(PackageError::TooLarge);
    }
    let body = file.strip_prefix(magic).ok_or(PackageError::Damaged)?;
    let mut bytes = Vec::new();
    DeflateDecoder::new(body)
        .take(MAX_UNPACKED_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| PackageError::Damaged)?;
    if bytes.len() > MAX_UNPACKED_BYTES {
        return Err(PackageError::TooLarge);
    }
    crate::decode(&bytes).ok_or(PackageError::Damaged)
}

fn check_wasm(half: &'static str, module: &[u8]) -> Result<(), PackageError> {
    if module.starts_with(b"\0asm") {
        Ok(())
    } else {
        Err(PackageError::NotWasm(half))
    }
}

impl Package {
    /// # Errors
    /// What is wrong with it.
    pub fn check(&self) -> Result<(), PackageError> {
        self.manifest.check()?;
        if self.icon.len() > MAX_ICON_BYTES
            || !(self.icon.is_empty() || self.icon.starts_with(b"\x89PNG\r\n\x1a\n"))
        {
            return Err(PackageError::BadIcon);
        }
        check_wasm("server", &self.server)?;
        check_wasm("client", &self.client)
    }

    /// The bytes of the `.mgame` file.
    ///
    /// # Errors
    /// The game is not valid or too large.
    pub fn to_file(&self) -> Result<Vec<u8>, PackageError> {
        self.check()?;
        pack(GAME_MAGIC, self)
    }

    /// # Errors
    /// `file` is not a game this Mumina can run.
    pub fn from_file(file: &[u8]) -> Result<Self, PackageError> {
        let package: Self = unpack(GAME_MAGIC, file)?;
        package.check()?;
        Ok(package)
    }

    /// The download for players.
    ///
    /// # Errors
    /// It is too large.
    pub fn client_file(&self) -> Result<Vec<u8>, PackageError> {
        pack(
            CLIENT_MAGIC,
            &ClientPart {
                manifest: self.manifest.clone(),
                client: self.client.clone(),
            },
        )
    }
}

impl ClientPart {
    /// # Errors
    /// `file` is not a game this Mumina can run.
    pub fn from_file(file: &[u8]) -> Result<Self, PackageError> {
        let part: Self = unpack(CLIENT_MAGIC, file)?;
        part.manifest.check()?;
        check_wasm("client", &part.client)?;
        Ok(part)
    }
}

/// Names a download: apps ask for it by this and check what they got.
#[must_use]
pub fn digest(file: &[u8]) -> [u8; 32] {
    Sha256::digest(file).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::tests::manifest;

    fn package() -> Package {
        Package {
            manifest: manifest(),
            icon: Vec::new(),
            server: b"\0asm server secrets".to_vec(),
            client: b"\0asm client".to_vec(),
        }
    }

    #[test]
    fn a_game_survives_its_file_and_keeps_the_server_half_to_itself() {
        let game = package();
        assert_eq!(
            Package::from_file(&game.to_file().unwrap()),
            Ok(game.clone())
        );
        let download = game.client_file().unwrap();
        let part = ClientPart::from_file(&download).unwrap();
        assert_eq!(part.client, game.client);
        assert_eq!(Package::from_file(&download), Err(PackageError::Damaged));
    }

    #[test]
    fn broken_files_are_refused() {
        let file = package().to_file().unwrap();
        for cut in [0, 5, GAME_MAGIC.len(), file.len() / 2] {
            assert_eq!(Package::from_file(&file[..cut]), Err(PackageError::Damaged));
        }
        let mut game = package();
        game.client = b"MZ".to_vec();
        assert_eq!(game.to_file(), Err(PackageError::NotWasm("client")));
        game = package();
        game.icon = b"<svg/>".to_vec();
        assert_eq!(game.to_file(), Err(PackageError::BadIcon));
    }

    #[test]
    fn a_small_file_cannot_unpack_into_a_huge_one() {
        let mut deflate = DeflateEncoder::new(GAME_MAGIC.to_vec(), Compression::best());
        let zeros = vec![0; 1024 * 1024];
        for _ in 0..=MAX_UNPACKED_BYTES / zeros.len() {
            deflate.write_all(&zeros).unwrap();
        }
        let bomb = deflate.finish().unwrap();
        assert!(bomb.len() < 1024 * 1024);
        assert_eq!(Package::from_file(&bomb), Err(PackageError::TooLarge));
    }
}
