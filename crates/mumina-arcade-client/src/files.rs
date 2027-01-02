//! Games that were downloaded, and what they save on this device. All of it blocks.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use mumina_arcade::Manifest;
use mumina_arcade::abi::{MAX_KEY_BYTES, MAX_KEYS, MAX_VALUE_BYTES, Reply};
use mumina_arcade::package::{ClientPart, digest};
use mumina_arcade_host::Module;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::legacy;

/// A game nobody opened for this long is downloaded again when somebody does.
const FORGET_AFTER: Duration = Duration::from_secs(60 * 24 * 3600);
/// How much one game may save on this device, per server.
const MAX_SAVED_BYTES: usize = 64 * 1024 * 1024;
/// Most keys one game may save on this device.
const MAX_SAVED_KEYS: usize = 4096;
/// Minimum quota cost charged for each saved file.
const MIN_FILE_COST: usize = 4096;
/// Compiled games to keep in memory.
const MAX_COMPILED: usize = 3;

/// A game that is ready to start. Only the manifest and compiled module stay in memory;
/// the unpacked `.wasm` bytes are dropped as soon as compilation finishes.
#[derive(Clone)]
pub(crate) struct Ready {
    pub(crate) manifest: Manifest,
    pub(crate) module: Module,
}

type Compiled = Vec<([u8; 32], Ready)>;

#[derive(Clone)]
pub(crate) struct Files {
    dir: PathBuf,
    compiled: Arc<Mutex<Compiled>>,
}

/// Replace a file in one step.
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let staged = path.with_extension("new");
    fs::write(&staged, bytes)?;
    fs::rename(&staged, path)
}

impl Files {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            compiled: Arc::default(),
        }
    }

    fn game_path(&self, digest: &[u8; 32]) -> PathBuf {
        self.dir.join("games").join(hex::encode(digest))
    }

    /// Where its machine code is kept, because compiling a large game takes a while.
    fn code_path(&self, digest: &[u8; 32]) -> PathBuf {
        self.game_path(digest).with_extension("code")
    }

    /// The compiled game with this digest, if it was downloaded before.
    pub(crate) fn load(&self, wanted: &[u8; 32]) -> Result<Option<Ready>, String> {
        let compiled = |files: &Self| {
            let compiled = files
                .compiled
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let found = compiled.iter().find(|(digest, _)| digest == wanted);
            found.map(|(_, ready)| ready.clone())
        };
        if let Some(ready) = compiled(self) {
            return Ok(Some(ready));
        }
        let path = self.game_path(wanted);
        let Ok(file) = fs::read(&path) else {
            return Ok(None);
        };
        if digest(&file) != *wanted {
            // Damaged on the disk.
            let _ = fs::remove_file(path);
            return Ok(None);
        }
        // Remember that it was used.
        for path in [path, self.code_path(wanted)] {
            let _ = fs::File::options()
                .write(true)
                .open(path)
                .and_then(|f| f.set_modified(SystemTime::now()));
        }
        self.prepare(*wanted, &file).map(Some)
    }

    fn prepare(&self, digest: [u8; 32], file: &[u8]) -> Result<Ready, String> {
        let part = ClientPart::from_file(file).map_err(|e| e.to_string())?;
        let module = Module::compile_kept(&part.client, &self.code_path(&digest))
            .map_err(|e| e.to_string())?;
        let ready = Ready {
            manifest: part.manifest,
            module,
        };
        let mut compiled = self.compiled.lock().unwrap_or_else(PoisonError::into_inner);
        if compiled.len() >= MAX_COMPILED {
            compiled.remove(0);
        }
        compiled.push((digest, ready.clone()));
        Ok(ready)
    }

    /// Drop compiled games kept in memory once nothing is playing. Their machine code stays
    /// on disk (`code_path`), so opening a game again stays quick without holding RAM.
    pub(crate) fn clear_compiled(&self) {
        self.compiled
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    /// Keep a download and make it ready.
    pub(crate) fn store(&self, wanted: &[u8; 32], file: &[u8]) -> Result<Ready, String> {
        if digest(file) != *wanted {
            return Err("The download was damaged. Try again.".into());
        }
        let path = self.game_path(wanted);
        let dir = self.dir.join("games");
        // Without it the game still runs, and is downloaded again next time.
        if let Err(e) = fs::create_dir_all(&dir).and_then(|()| write(&path, file)) {
            tracing::warn!("could not keep a game: {e}");
        }
        let ready = self.prepare(*wanted, file)?;
        sweep(&dir, SystemTime::now());
        Ok(ready)
    }

    /// What `game` saved on this device for the server with this fingerprint.
    pub(crate) fn saves(&self, server: Option<[u8; 32]>, game: &str) -> Saves {
        if !mumina_arcade::is_valid_id(game) {
            tracing::warn!(game, "refusing saves for invalid game id");
            return Saves::empty();
        }
        // The first half names it well enough, and leaves room in short paths.
        let server = server.map_or_else(|| "none".into(), |id| hex::encode(&id[..16]));
        let dir = self.dir.join("saves").join(server).join(game);
        let first = !dir.exists();
        let mut saves = Saves::open(dir);
        if first {
            legacy::carry_over(&self.dir, game, &mut saves);
        }
        saves
    }
}

fn sweep(dir: &Path, now: SystemTime) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let used = entry.metadata().and_then(|meta| meta.modified());
        let old = used.is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > FORGET_AFTER));
        if old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// One file per value, named after its key's hash, because keys may hold anything.
#[derive(Serialize, Deserialize)]
struct Saved {
    key: String,
    #[serde(with = "serde_bytes")]
    value: Vec<u8>,
}

/// Everything one game saved here. It is read at once and written as it changes.
pub(crate) struct Saves {
    dir: Option<PathBuf>,
    values: BTreeMap<String, Vec<u8>>,
}

impl Saves {
    fn empty() -> Self {
        Self {
            dir: None,
            values: BTreeMap::new(),
        }
    }

    fn open(dir: PathBuf) -> Self {
        let mut values = BTreeMap::new();
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if entry.path().extension().is_some() {
                continue;
            }
            let bytes = fs::read(entry.path()).ok();
            if let Some(saved) = bytes.and_then(|b| mumina_arcade::decode::<Saved>(&b)) {
                values.insert(saved.key, saved.value);
            }
        }
        Self {
            dir: Some(dir),
            values,
        }
    }

    fn path(dir: &Path, key: &str) -> PathBuf {
        dir.join(hex::encode(Sha256::digest(key.as_bytes())))
    }

    pub(crate) fn get(&self, key: &str) -> Reply {
        Reply::Value(self.values.get(key).map(|value| value.clone().into()))
    }

    pub(crate) fn put(&mut self, key: String, value: Vec<u8>) -> Reply {
        let Some(dir) = self.dir.as_ref() else {
            return Reply::Error("invalid game id".into());
        };
        if !(1..=MAX_KEY_BYTES).contains(&key.len()) || value.len() > MAX_VALUE_BYTES {
            return Reply::Error("that key or value is too long".into());
        }
        if !self.values.contains_key(&key) && self.values.len() >= MAX_SAVED_KEYS {
            return Reply::Error("this game has saved as many keys as it may".into());
        }
        let cost = |k: usize, v: usize| k.saturating_add(v).max(MIN_FILE_COST);
        let others = self.values.iter().filter(|(k, _)| **k != key);
        let used: usize = others.map(|(k, v)| cost(k.len(), v.len())).sum();
        if used.saturating_add(cost(key.len(), value.len())) > MAX_SAVED_BYTES {
            return Reply::Error("this game has saved as much as it may".into());
        }
        let bytes = mumina_arcade::encode(&Saved {
            key: key.clone(),
            value: value.clone(),
        });
        let written = fs::create_dir_all(dir).and_then(|()| write(&Self::path(dir, &key), &bytes));
        match written {
            Ok(()) => {
                self.values.insert(key, value);
                Reply::Done
            }
            Err(e) => Reply::Error(e.to_string()),
        }
    }

    pub(crate) fn delete(&mut self, key: &str) -> Reply {
        if self.values.remove(key).is_some()
            && let Some(dir) = self.dir.as_ref()
        {
            let _ = fs::remove_file(Self::path(dir, key));
        }
        Reply::Done
    }

    pub(crate) fn keys(&self, prefix: &str, after: Option<&str>) -> Reply {
        let keys = self.values.keys();
        let wanted = |k: &&String| k.starts_with(prefix) && after.is_none_or(|a| k.as_str() > a);
        Reply::Keys(keys.filter(wanted).take(MAX_KEYS).cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_survive_and_stay_apart() {
        let dir = tempfile::tempdir().unwrap();
        let files = Files::new(dir.path().into());
        let mut saves = files.saves(Some([1; 32]), "pong");
        assert_eq!(
            saves.put("a/../b \u{1F414}".into(), b"7".to_vec()),
            Reply::Done
        );
        assert_eq!(saves.put("x".into(), b"8".to_vec()), Reply::Done);
        saves.delete("x");
        assert!(matches!(
            saves.put(String::new(), Vec::new()),
            Reply::Error(_)
        ));
        let saves = files.saves(Some([1; 32]), "pong");
        assert_eq!(
            saves.get("a/../b \u{1F414}"),
            Reply::Value(Some(b"7".to_vec().into()))
        );
        assert_eq!(
            saves.keys("a/", None),
            Reply::Keys(vec!["a/../b \u{1F414}".into()])
        );
        for (server, game) in [
            (Some([2; 32]), "pong"),
            (Some([1; 32]), "golf"),
            (None, "pong"),
        ] {
            assert_eq!(
                files.saves(server, game).keys("", None),
                Reply::Keys(Vec::new())
            );
        }
    }

    #[test]
    fn a_damaged_download_is_refused_and_a_damaged_file_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let files = Files::new(dir.path().into());
        assert!(files.store(&[0; 32], b"x").is_err());
        fs::create_dir_all(dir.path().join("games")).unwrap();
        fs::write(files.game_path(&[0; 32]), b"x").unwrap();
        assert!(files.load(&[0; 32]).unwrap().is_none());
        assert!(!files.game_path(&[0; 32]).exists());
    }

    #[test]
    fn clear_compiled_drops_in_memory_cache_while_keeping_disk_cache() {
        let dir = tempfile::tempdir().unwrap();
        let files = Files::new(dir.path().into());
        let package = mumina_arcade::package::Package {
            manifest: Manifest {
                api: mumina_arcade::ARCADE_API,
                id: "pong".into(),
                name: "Pong".into(),
                version: "1.0.0".into(),
                summary: "Test".into(),
                author: String::new(),
                rooms: mumina_arcade::Rooms::Rooms,
                max_players: 2,
                gpu: false,
                touch: true,
                landscape: false,
                permissions: Vec::new(),
                listens: Vec::new(),
            },
            icon: Vec::new(),
            server: b"\0asm\x01\0\0\0".to_vec(),
            client: b"\0asm\x01\0\0\0".to_vec(),
        };
        let download = package.client_file().unwrap();
        let wanted = digest(&download);
        let ready = files.store(&wanted, &download).unwrap();
        assert_eq!(ready.manifest.id, "pong");
        assert_eq!(files.compiled.lock().unwrap().len(), 1);
        files.clear_compiled();
        assert!(files.compiled.lock().unwrap().is_empty());
        // Still reloads cleanly from the on-disk copy.
        let reloaded = files.load(&wanted).unwrap().unwrap();
        assert_eq!(reloaded.manifest.id, "pong");
    }
}
