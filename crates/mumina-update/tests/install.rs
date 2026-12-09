//! Staging, activating, migrating, rolling back and pruning bundle releases on a temp dir.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;
use mumina_update::{Bundle, Layout};
use semver::Version;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "mumina-update-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

enum Item<'a> {
    File(&'a str, &'a [u8], u32),
    Dir(&'a str),
    /// Raw name written straight into the header, bypassing the builder's path checks.
    RawName(&'a str),
    Symlink(&'a str, &'a str),
}

fn tarball(dir: &Path, items: &[Item<'_>]) -> PathBuf {
    let path = dir.join("bundle.tar.gz");
    let mut builder = tar::Builder::new(GzEncoder::new(
        fs::File::create(&path).unwrap(),
        Compression::fast(),
    ));
    for item in items {
        let mut header = tar::Header::new_gnu();
        match item {
            Item::File(name, data, mode) => {
                header.set_size(data.len() as u64);
                header.set_mode(*mode);
                header.set_entry_type(tar::EntryType::Regular);
                header.set_path(name).unwrap();
                header.set_cksum();
                builder.append(&header, *data).unwrap();
            }
            Item::Dir(name) => {
                header.set_size(0);
                header.set_mode(0o755);
                header.set_entry_type(tar::EntryType::Directory);
                header.set_path(name).unwrap();
                header.set_cksum();
                builder.append(&header, &[][..]).unwrap();
            }
            Item::RawName(name) => {
                header.set_size(1);
                header.set_mode(0o644);
                header.set_entry_type(tar::EntryType::Regular);
                let raw = &mut header.as_gnu_mut().unwrap().name;
                raw[..name.len()].copy_from_slice(name.as_bytes());
                header.set_cksum();
                builder.append(&header, &b"x"[..]).unwrap();
            }
            Item::Symlink(name, target) => {
                header.set_size(0);
                header.set_mode(0o777);
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_path(name).unwrap();
                header.set_link_name(target).unwrap();
                header.set_cksum();
                builder.append(&header, &[][..]).unwrap();
            }
        }
    }
    builder.into_inner().unwrap().finish().unwrap();
    path
}

fn server_bundle(dir: &Path, version: &str) -> PathBuf {
    tarball(
        dir,
        &[
            Item::Dir("mumina-server/"),
            Item::File(
                "mumina-server/VERSION",
                format!("{version}\n").as_bytes(),
                0o644,
            ),
            Item::File("mumina-server/mumina-server", b"#!/bin/sh\n", 0o755),
            Item::File("mumina-server/mumina-update", b"#!/bin/sh\n", 0o755),
            Item::File(
                "mumina-server/deploy/mumina-server.service",
                b"[Unit]\n",
                0o644,
            ),
        ],
    )
}

fn v(s: &str) -> Version {
    Version::parse(s).unwrap()
}

#[test]
fn migrates_a_manual_install_then_updates_and_rolls_back() {
    let tmp = TempDir::new("cycle");
    let opt = tmp.0.join("opt");
    let install = opt.join("mumina-server");

    // A manual pre-auto-update install: a real directory without a VERSION file.
    fs::create_dir_all(&install).unwrap();
    fs::write(install.join("mumina-server"), b"old").unwrap();
    let layout = Layout::new(install.clone());
    assert!(layout.is_installed());
    assert_eq!(layout.installed_version(), None);
    assert_eq!(layout.releases_dir(), opt.join("mumina-server-releases"));

    let work = tmp.0.join("work-a");
    fs::create_dir_all(&work).unwrap();
    let release = layout
        .stage(Bundle::Server, &server_bundle(&work, "0.6.0"), &v("0.6.0"))
        .expect("stage 0.6.0");
    assert_eq!(release, opt.join("mumina-server-releases/0.6.0"));
    let mode = fs::metadata(release.join("mumina-server"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o111, 0o111, "binaries stay executable");
    assert!(release.join("deploy/mumina-server.service").is_file());

    let previous = layout
        .activate(&release)
        .expect("activate")
        .expect("had a previous install");
    assert_eq!(previous, opt.join("mumina-server-releases/previous"));
    assert_eq!(fs::read(previous.join("mumina-server")).unwrap(), b"old");
    assert!(
        fs::symlink_metadata(&install)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(layout.installed_version(), Some(v("0.6.0")));
    assert_eq!(layout.current_target(), Some(release.clone()));

    // Next release, then roll back to 0.6.0.
    let work = tmp.0.join("work-b");
    fs::create_dir_all(&work).unwrap();
    let newer = layout
        .stage(Bundle::Server, &server_bundle(&work, "0.6.1"), &v("0.6.1"))
        .expect("stage 0.6.1");
    let before = layout.activate(&newer).unwrap();
    assert_eq!(before.as_deref(), Some(release.as_path()));
    assert_eq!(layout.installed_version(), Some(v("0.6.1")));
    layout.activate(&release).unwrap();
    assert_eq!(layout.installed_version(), Some(v("0.6.0")));

    // Back on 0.6.1, prune keeps only it and 0.6.0.
    layout.activate(&newer).unwrap();
    fs::create_dir_all(layout.releases_dir().join(".staging-leftover")).unwrap();
    layout.prune(&[&newer, &release]).unwrap();
    let mut left: Vec<String> = fs::read_dir(layout.releases_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["0.6.0", "0.6.1"]);
    assert_eq!(layout.installed_version(), Some(v("0.6.1")));
}

#[test]
fn fresh_install_creates_the_symlink() {
    let tmp = TempDir::new("fresh");
    let layout = Layout::new(tmp.0.join("opt/mumina-server"));
    assert!(!layout.is_installed());
    let release = layout
        .stage(Bundle::Server, &server_bundle(&tmp.0, "1.0.0"), &v("1.0.0"))
        .unwrap();
    assert_eq!(layout.activate(&release).unwrap(), None);
    assert_eq!(layout.installed_version(), Some(v("1.0.0")));
}

fn stage_err(items: &[Item<'_>], expected: &str) -> String {
    let tmp = TempDir::new("bad");
    let layout = Layout::new(tmp.0.join("opt/mumina-server"));
    let err = layout
        .stage(Bundle::Server, &tarball(&tmp.0, items), &v(expected))
        .expect_err("bundle must be refused");
    let leftovers: Vec<_> = fs::read_dir(layout.releases_dir())
        .map(|it| it.collect())
        .unwrap_or_default();
    assert!(
        leftovers.is_empty(),
        "a refused bundle leaves nothing behind"
    );
    err.to_string()
}

#[test]
fn refuses_a_bundle_with_another_version() {
    let tmp = TempDir::new("replay");
    let layout = Layout::new(tmp.0.join("opt/mumina-server"));
    let err = layout
        .stage(Bundle::Server, &server_bundle(&tmp.0, "0.5.9"), &v("0.6.0"))
        .expect_err("replayed old bundle");
    assert!(err.to_string().contains("0.5.9"), "{err}");
}

#[test]
fn refuses_unsafe_or_incomplete_bundles() {
    let traversal = stage_err(
        &[
            Item::File("mumina-server/VERSION", b"1.0.0", 0o644),
            Item::RawName("mumina-server/../evil"),
        ],
        "1.0.0",
    );
    assert!(traversal.contains("outside"), "{traversal}");

    let other_top = stage_err(
        &[Item::File("mumina-bot/VERSION", b"1.0.0", 0o644)],
        "1.0.0",
    );
    assert!(other_top.contains("outside"), "{other_top}");

    let symlink = stage_err(
        &[
            Item::File("mumina-server/VERSION", b"1.0.0", 0o644),
            Item::Symlink("mumina-server/mumina-server", "/bin/sh"),
        ],
        "1.0.0",
    );
    assert!(symlink.contains("Symlink"), "{symlink}");

    let missing = stage_err(
        &[
            Item::File("mumina-server/VERSION", b"1.0.0", 0o644),
            Item::File("mumina-server/mumina-server", b"x", 0o755),
        ],
        "1.0.0",
    );
    assert!(missing.contains("mumina-update"), "{missing}");

    let not_exec = stage_err(
        &[
            Item::File("mumina-server/VERSION", b"1.0.0", 0o644),
            Item::File("mumina-server/mumina-server", b"x", 0o644),
            Item::File("mumina-server/mumina-update", b"x", 0o755),
        ],
        "1.0.0",
    );
    assert!(not_exec.contains("not executable"), "{not_exec}");
}
