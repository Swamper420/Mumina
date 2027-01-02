//! On-disk release layout: side-by-side versions behind one symlink.
//!
//! ```text
//! /opt/mumina-server            -> /opt/mumina-server-releases/0.6.0   (symlink, what units run)
//! /opt/mumina-server-releases/0.5.1/                                    (previous, kept for rollback)
//! /opt/mumina-server-releases/0.6.0/
//! ```
//!
//! A plain `/opt/mumina-server` directory from a manual install is moved into the releases
//! directory the first time an update is activated.

use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Component, Path, PathBuf};

use semver::Version;

use crate::{Bundle, Result, UpdateError};

/// File at the bundle root holding the bundle's version (written by the release workflow).
pub const VERSION_FILE: &str = "VERSION";

const MAX_ENTRIES: usize = 10_000;
const MAX_UNPACKED_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// The install symlink of one bundle and the directory holding its unpacked releases.
#[derive(Debug, Clone)]
pub struct Layout {
    install_dir: PathBuf,
    releases_dir: PathBuf,
}

impl Layout {
    /// `install_dir` is what the systemd units run from, e.g. `/opt/mumina-server`; releases go
    /// to a sibling `<name>-releases` directory.
    #[must_use]
    pub fn new(install_dir: PathBuf) -> Self {
        let name = install_dir
            .file_name()
            .map_or_else(|| "mumina".into(), |n| n.to_string_lossy().into_owned());
        let releases_dir = install_dir.with_file_name(format!("{name}-releases"));
        Self {
            install_dir,
            releases_dir,
        }
    }

    #[must_use]
    pub fn install_dir(&self) -> &Path {
        &self.install_dir
    }

    #[must_use]
    pub fn releases_dir(&self) -> &Path {
        &self.releases_dir
    }

    /// Whether anything (a symlink or a manually unpacked directory) is installed.
    #[must_use]
    pub fn is_installed(&self) -> bool {
        fs::symlink_metadata(&self.install_dir).is_ok()
    }

    /// Version of the installed bundle, if its `VERSION` file is present and valid. Bundles
    /// before auto-update support have none, so they always count as out of date.
    #[must_use]
    pub fn installed_version(&self) -> Option<Version> {
        read_version(&self.install_dir).ok()
    }

    /// The directory the install path currently resolves to.
    #[must_use]
    pub fn current_target(&self) -> Option<PathBuf> {
        let meta = fs::symlink_metadata(&self.install_dir).ok()?;
        if meta.file_type().is_symlink() {
            let target = fs::read_link(&self.install_dir).ok()?;
            Some(if target.is_absolute() {
                target
            } else {
                self.install_dir.parent()?.join(target)
            })
        } else if meta.is_dir() {
            Some(self.install_dir.clone())
        } else {
            None
        }
    }

    /// A fresh scratch directory inside the releases directory (same filesystem, root-only).
    pub fn scratch_dir(&self, name: &str) -> Result<PathBuf> {
        create_private_dir(&self.releases_dir)?;
        let dir = self.releases_dir.join(format!(".{name}"));
        remove_any(&dir)?;
        create_private_dir(&dir)?;
        Ok(dir)
    }

    /// Unpack a **verified** bundle tarball into `<releases>/<version>` and check it.
    pub fn stage(&self, bundle: Bundle, tarball: &Path, expected: &Version) -> Result<PathBuf> {
        create_private_dir(&self.releases_dir)?;
        let staging = self.releases_dir.join(format!(".staging-{expected}"));
        remove_any(&staging)?;
        create_private_dir(&staging)?;
        if let Err(err) =
            extract(bundle, tarball, &staging).and_then(|()| validate(bundle, &staging, expected))
        {
            let _ = fs::remove_dir_all(&staging);
            return Err(err);
        }

        let mut dest = self.releases_dir.join(expected.to_string());
        if self.current_target().as_deref() == Some(dest.as_path()) {
            dest = unique_path(&dest);
        } else {
            remove_any(&dest)?;
        }
        fs::rename(&staging, &dest).map_err(|e| UpdateError::io(&dest, e))?;
        Ok(dest)
    }

    /// Atomically point the install path at `release`. Returns what it pointed at before, for
    /// [`Layout::activate`] to roll back to.
    pub fn activate(&self, release: &Path) -> Result<Option<PathBuf>> {
        let mut migrated = None;
        let previous = match fs::symlink_metadata(&self.install_dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(UpdateError::io(&self.install_dir, e)),
            Ok(meta) if meta.file_type().is_symlink() => self.current_target(),
            Ok(meta) if meta.is_dir() => {
                // First auto-update of a manual install: keep it as a release for rollback.
                let name = read_version(&self.install_dir)
                    .map_or_else(|_| "previous".to_owned(), |v| v.to_string());
                create_private_dir(&self.releases_dir)?;
                let dest = unique_path(&self.releases_dir.join(name));
                fs::rename(&self.install_dir, &dest).map_err(|e| UpdateError::io(&dest, e))?;
                migrated = Some(dest.clone());
                Some(dest)
            }
            Ok(_) => {
                return Err(UpdateError::Bundle(format!(
                    "{} is a file, expected a directory or symlink",
                    self.install_dir.display()
                )));
            }
        };

        if let Err(err) = self.swap_link(release) {
            if let Some(dest) = migrated {
                let _ = fs::rename(dest, &self.install_dir);
            }
            return Err(err);
        }
        Ok(previous)
    }

    fn swap_link(&self, target: &Path) -> Result<()> {
        let name = self
            .install_dir
            .file_name()
            .map_or_else(|| "mumina".into(), |n| n.to_string_lossy().into_owned());
        let tmp = self.install_dir.with_file_name(format!(".{name}.link-tmp"));
        remove_any(&tmp)?;
        make_symlink(target, &tmp)?;
        fs::rename(&tmp, &self.install_dir).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            UpdateError::io(&self.install_dir, e)
        })
    }

    /// Delete every release except `keep` (and leftover scratch directories).
    pub fn prune(&self, keep: &[&Path]) -> Result<()> {
        let entries = match fs::read_dir(&self.releases_dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(UpdateError::io(&self.releases_dir, e)),
        };
        let normalize = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let keep_norm: Vec<PathBuf> = keep.iter().map(|k| normalize(k)).collect();
        for entry in entries {
            let path = entry
                .map_err(|e| UpdateError::io(&self.releases_dir, e))?
                .path();
            let norm = normalize(&path);
            if keep_norm.iter().any(|k| k == &norm) {
                continue;
            }
            remove_any(&path)?;
        }
        Ok(())
    }
}

/// Read and parse `<dir>/VERSION`.
pub fn read_version(dir: &Path) -> Result<Version> {
    let path = dir.join(VERSION_FILE);
    let text = fs::read_to_string(&path).map_err(|e| UpdateError::io(&path, e))?;
    let raw = text.trim();
    Version::parse(raw.strip_prefix('v').unwrap_or(raw))
        .map_err(|e| UpdateError::Bundle(format!("bad {VERSION_FILE} '{raw}': {e}")))
}

/// Unpack only regular files and directories, all inside the bundle's single top directory.
fn extract(bundle: Bundle, tarball: &Path, dest: &Path) -> Result<()> {
    let file = File::open(tarball).map_err(|e| UpdateError::io(tarball, e))?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(BufReader::new(file)));
    archive.set_preserve_permissions(false);
    archive.set_preserve_mtime(true);

    let tar_err = |e: io::Error| UpdateError::Bundle(format!("unreadable tarball: {e}"));
    let mut count = 0usize;
    let mut unpacked: u64 = 0;
    for entry in archive.entries().map_err(tar_err)? {
        let mut entry = entry.map_err(tar_err)?;
        count += 1;
        if count > MAX_ENTRIES {
            return Err(UpdateError::Bundle(format!(
                "more than {MAX_ENTRIES} entries"
            )));
        }
        let raw = entry.path().map_err(tar_err)?.into_owned();
        let entry_type = entry.header().entry_type();
        if entry_type == tar::EntryType::XGlobalHeader {
            continue;
        }
        let Some(rel) = bundle_relative(bundle, &raw)? else {
            continue;
        };
        let target = dest.join(&rel);
        match entry_type {
            tar::EntryType::Directory => {
                fs::create_dir_all(&target).map_err(|e| UpdateError::io(&target, e))?;
            }
            tar::EntryType::Regular | tar::EntryType::Continuous => {
                unpacked = unpacked
                    .checked_add(entry.header().size().map_err(tar_err)?)
                    .ok_or_else(|| UpdateError::Bundle("unpacks to more than 4 GiB".into()))?;
                if unpacked > MAX_UNPACKED_BYTES {
                    return Err(UpdateError::Bundle("unpacks to more than 4 GiB".into()));
                }
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|e| UpdateError::io(parent, e))?;
                }
                entry
                    .unpack(&target)
                    .map_err(|e| UpdateError::io(&target, e))?;
            }
            other => {
                return Err(UpdateError::Bundle(format!(
                    "unexpected {other:?} entry '{}'",
                    raw.display()
                )));
            }
        }
    }
    Ok(())
}

/// Path inside the bundle for a tarball entry; `None` for the top directory itself.
fn bundle_relative(bundle: Bundle, raw: &Path) -> Result<Option<PathBuf>> {
    let reject = || {
        UpdateError::Bundle(format!(
            "entry '{}' is outside '{}/'",
            raw.display(),
            bundle.top_dir()
        ))
    };
    let mut comps = raw.components().filter(|c| *c != Component::CurDir);
    match comps.next() {
        Some(Component::Normal(top)) if top == bundle.top_dir() => {}
        _ => return Err(reject()),
    }
    let mut rel = PathBuf::new();
    for comp in comps {
        match comp {
            Component::Normal(part) => rel.push(part),
            _ => return Err(reject()),
        }
    }
    Ok((!rel.as_os_str().is_empty()).then_some(rel))
}

fn validate(bundle: Bundle, dir: &Path, expected: &Version) -> Result<()> {
    let found = read_version(dir)
        .map_err(|e| UpdateError::Bundle(format!("missing or bad {VERSION_FILE}: {e}")))?;
    if &found != expected {
        return Err(UpdateError::Bundle(format!(
            "bundle says version {found}, but {expected} was requested"
        )));
    }
    for bin in bundle.required_binaries() {
        let path = dir.join(bin);
        if !is_executable_file(&path) {
            return Err(UpdateError::Bundle(format!(
                "'{bin}' is missing or not executable"
            )));
        }
    }
    Ok(())
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

fn make_symlink(target: &Path, link: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).map_err(|e| UpdateError::io(link, e))
    }
    #[cfg(not(unix))]
    {
        let _ = target;
        Err(UpdateError::io(
            link,
            io::Error::new(io::ErrorKind::Unsupported, "symlinks need a Unix system"),
        ))
    }
}

/// `base`, or `base-2`, `base-3`, … whichever does not exist yet.
fn unique_path(base: &Path) -> PathBuf {
    if fs::symlink_metadata(base).is_err() {
        return base.to_path_buf();
    }
    let name = base
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    (2u32..)
        .map(|n| base.with_file_name(format!("{name}-{n}")))
        .find(|p| fs::symlink_metadata(p).is_err())
        .expect("an unused suffix exists")
}

fn create_private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|e| UpdateError::io(path, e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))
            .map_err(|e| UpdateError::io(path, e))?;
    }
    Ok(())
}

fn remove_any(path: &Path) -> Result<()> {
    let result = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => Err(e),
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
    };
    result.map_err(|e| UpdateError::io(path, e))
}
