//! The folder with the server's games. Every `.mgame` file in it is a game the server offers,
//! and one that ends in `.mgame.off` is there but switched off.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use mumina_arcade::Manifest;
use mumina_arcade::package::{EXTENSION, MAX_PACKED_BYTES, Package, digest};
use mumina_arcade_host::Module;
use tracing::{info, warn};

/// What a game's file is called while it is switched off.
const OFF: &str = "off";

/// A game that is ready to run.
pub(crate) struct Loaded {
    pub(crate) manifest: Manifest,
    pub(crate) icon: Vec<u8>,
    pub(crate) server: Module,
    /// The file for players.
    pub(crate) download: Vec<u8>,
    pub(crate) digest: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: SystemTime,
    len: u64,
}

pub(crate) struct File {
    stamp: Stamp,
    /// Known even when it is off.
    pub(crate) manifest: Option<Manifest>,
    /// `None` when it is off.
    pub(crate) game: Option<std::sync::Arc<Loaded>>,
    /// Why it can't be used.
    pub(crate) problem: Option<String>,
}

#[derive(Default)]
pub(crate) struct Folder {
    pub(crate) files: BTreeMap<PathBuf, File>,
    /// Files that changed since the last look. They may still be on their way here.
    fresh: BTreeMap<PathBuf, Stamp>,
}

/// Whether the file is a switched on game, or `None` when it is no game at all.
fn is_on(path: &Path) -> Option<bool> {
    let name = path.file_name()?.to_str()?;
    // Hidden files are half-written ones, by us and by many copying programs.
    if name.starts_with('.') {
        return None;
    }
    let (rest, on) = match name.strip_suffix(OFF).and_then(|n| n.strip_suffix('.')) {
        Some(rest) => (rest, false),
        None => (name, true),
    };
    let (stem, extension) = rest.rsplit_once('.')?;
    (!stem.is_empty() && extension.eq_ignore_ascii_case(EXTENSION)).then_some(on)
}

pub(crate) fn read(path: &Path) -> Result<Package, String> {
    let len = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if len > MAX_PACKED_BYTES as u64 {
        return Err("the file is too large for a game".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    Package::from_file(&bytes).map_err(|e| e.to_string())
}

fn load(package: Package) -> Result<Loaded, String> {
    let server = Module::compile(&package.server).map_err(|e| e.to_string())?;
    let download = package.client_file().map_err(|e| e.to_string())?;
    Ok(Loaded {
        digest: digest(&download),
        manifest: package.manifest,
        icon: package.icon,
        server,
        download,
    })
}

fn open(path: &Path, stamp: Stamp, on: bool) -> File {
    let mut file = File {
        stamp,
        manifest: None,
        game: None,
        problem: None,
    };
    let result = read(path).and_then(|package| {
        file.manifest = Some(package.manifest.clone());
        if on {
            file.game = Some(std::sync::Arc::new(load(package)?));
        }
        Ok(())
    });
    if let Err(e) = result {
        warn!(file = %path.display(), "this game can't be used: {e}");
        file.problem = Some(e);
    }
    file
}

impl Folder {
    /// Look for new, changed and missing files. With `patient`, a file that just appeared or
    /// changed waits for the next look, by when it should be complete. Returns whether anything
    /// is different. Blocking, and slow when there are new games.
    pub(crate) fn scan(&mut self, dir: &Path, patient: bool) -> bool {
        let mut seen: BTreeMap<PathBuf, (Stamp, bool)> = BTreeMap::new();
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Some(on) = is_on(&path) else { continue };
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if meta.is_file() {
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                let len = meta.len();
                seen.insert(path, (Stamp { modified, len }, on));
            }
        }
        let before = self.files.len();
        self.files.retain(|path, _| seen.contains_key(path));
        let mut changed = self.files.len() != before;
        let waited = std::mem::take(&mut self.fresh);
        for (path, (stamp, on)) in seen {
            if self.files.get(&path).is_some_and(|f| f.stamp == stamp) {
                continue;
            }
            if patient && waited.get(&path) != Some(&stamp) {
                self.fresh.insert(path, stamp);
                continue;
            }
            let file = open(&path, stamp, on);
            if let Some(m) = file.manifest.as_ref().filter(|_| file.game.is_some()) {
                info!(game = m.id, version = m.version, "game loaded");
            }
            self.files.insert(path, file);
            changed = true;
        }
        changed
    }

    /// The games to offer. Of several files with the same game, the newest counts.
    pub(crate) fn games(&self) -> BTreeMap<String, std::sync::Arc<Loaded>> {
        let mut games: BTreeMap<String, (SystemTime, std::sync::Arc<Loaded>)> = BTreeMap::new();
        for file in self.files.values() {
            let Some(game) = &file.game else { continue };
            let id = &game.manifest.id;
            if games
                .get(id)
                .is_none_or(|(time, _)| *time < file.stamp.modified)
            {
                games.insert(
                    id.clone(),
                    (file.stamp.modified, std::sync::Arc::clone(game)),
                );
            }
        }
        games
            .into_iter()
            .map(|(id, (_, game))| (id, game))
            .collect()
    }
}

/// Files of the game `id`.
fn files_of(dir: &Path, id: &str) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .map(|e| e.path())
        .filter(|path| is_on(path).is_some())
        .filter(|path| read(path).is_ok_and(|package| package.manifest.id == id))
        .collect()
}

/// Put a game into the folder, in place of any older version of it.
///
/// # Errors
/// It is not a game this server can run, or can't be written.
pub fn install(dir: &Path, bytes: &[u8]) -> Result<Manifest, String> {
    let package = Package::from_file(bytes).map_err(|e| e.to_string())?;
    // Better to hear it now than when somebody wants to play.
    let manifest = load(package)?.manifest;
    let old = files_of(dir, &manifest.id);
    if old.is_empty() {
        let existing_ids: std::collections::BTreeSet<String> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|path| is_on(path) == Some(true))
            .filter_map(|path| read(&path).ok().map(|p| p.manifest.id))
            .collect();
        if existing_ids.len() >= mumina_arcade::wire::MAX_GAMES {
            return Err(format!(
                "there are already {} games installed",
                mumina_arcade::wire::MAX_GAMES
            ));
        }
    }
    let write = || -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join(format!("{}.{EXTENSION}", manifest.id));
        let staged = dir.join(format!(".{}.{EXTENSION}", manifest.id));
        fs::write(&staged, bytes)?;
        fs::rename(&staged, &path)?;
        for file in old {
            if file != path {
                fs::remove_file(file)?;
            }
        }
        Ok(())
    };
    write().map_err(|e| format!("could not write to {}: {e}", dir.display()))?;
    Ok(manifest)
}

/// Take a game out of the folder. What it saved stays. Returns whether it was there.
///
/// # Errors
/// It can't be deleted.
pub fn remove(dir: &Path, id: &str) -> io::Result<bool> {
    let files = files_of(dir, id);
    for file in &files {
        fs::remove_file(file)?;
    }
    Ok(!files.is_empty())
}

/// Switch a game on or off. Returns whether it is there.
///
/// # Errors
/// Its file can't be renamed.
pub fn switch(dir: &Path, id: &str, on: bool) -> io::Result<bool> {
    let files = files_of(dir, id);
    for file in &files {
        if is_on(file) == Some(on) {
            continue;
        }
        let renamed = if on {
            file.with_extension("")
        } else {
            let mut name = file.clone().into_os_string();
            name.push(format!(".{OFF}"));
            PathBuf::from(name)
        };
        fs::rename(file, renamed)?;
    }
    Ok(!files.is_empty())
}

/// What is in the folder, for people: each file with its game, or with what is wrong with it.
#[must_use]
pub fn list(dir: &Path) -> Vec<(PathBuf, bool, Result<Manifest, String>)> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut paths: Vec<_> = entries.map(|e| e.path()).collect();
    paths.sort();
    let files = paths.into_iter().filter_map(|path| {
        let on = is_on(&path)?;
        let game = read(&path).map(|package| package.manifest);
        Some((path, on, game))
    });
    files.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{game, temp_dir};

    #[test]
    fn games_come_and_go_with_their_files() {
        let dir = temp_dir("folder");
        let mut folder = Folder::default();
        assert!(!folder.scan(&dir, true), "an empty folder is nothing new");
        fs::write(
            dir.join("any name.mgame"),
            game("pong", "1").to_file().unwrap(),
        )
        .unwrap();
        fs::write(dir.join("notes.txt"), "hello").unwrap();
        assert!(!folder.scan(&dir, true), "it may still be on its way");
        assert!(folder.scan(&dir, true));
        assert!(!folder.scan(&dir, true));
        assert_eq!(folder.games().keys().collect::<Vec<_>>(), ["pong"]);

        install(&dir, &game("pong", "2").to_file().unwrap()).unwrap();
        folder.scan(&dir, false);
        assert_eq!(folder.files.len(), 1, "the old version is gone");
        assert_eq!(folder.games()["pong"].manifest.version, "2");

        assert!(switch(&dir, "pong", false).unwrap());
        folder.scan(&dir, false);
        assert!(folder.games().is_empty());
        let file = folder.files.values().next().unwrap();
        assert!(file.manifest.is_some());
        assert!(switch(&dir, "pong", true).unwrap());
        folder.scan(&dir, false);
        assert_eq!(folder.games().len(), 1);

        assert!(remove(&dir, "pong").unwrap() && !remove(&dir, "pong").unwrap());
        assert!(folder.scan(&dir, false) && folder.files.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_broken_file_says_what_is_wrong() {
        let dir = temp_dir("broken");
        assert!(install(&dir, b"MZ").is_err());
        fs::write(dir.join("x.mgame"), "nonsense").unwrap();
        let mut folder = Folder::default();
        assert!(folder.scan(&dir, false));
        assert!(folder.files.values().all(|f| f.problem.is_some()));
        assert!(folder.games().is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
