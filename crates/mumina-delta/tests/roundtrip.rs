//! Patches between made-up files, applied like the client does.

use std::path::{Path, PathBuf};

use mumina_delta::{DeltaError, Release, apply, create, patch_file_name};

/// A temporary directory, removed at the end of the test.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mumina-delta-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, data).unwrap();
        path
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn release() -> Release {
    Release {
        platform: "android-aarch64".into(),
        from: "1.0.0".into(),
        to: "1.1.0".into(),
    }
}

/// Bytes that look like code: varied, but the same for the same seed.
fn noise(len: usize, mut seed: u32) -> Vec<u8> {
    (0..len)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8 & 0x3f
        })
        .collect()
}

/// `old` with a few bytes changed and some inserted in the middle.
fn edited(old: &[u8]) -> Vec<u8> {
    let mut new = old.to_vec();
    new[100] ^= 1;
    let middle = new.len() / 2;
    new.splice(middle..middle, noise(77, 9));
    new
}

fn patched(dir: &Dir, old: &Path, new: &Path) -> (PathBuf, u64) {
    let patch = dir.path("update.mupatch");
    let size = create(old, new, &patch, &release()).expect("create");
    assert_eq!(size, std::fs::metadata(&patch).unwrap().len());
    (patch, size)
}

#[test]
fn turns_the_old_file_into_the_new_one() {
    let dir = Dir::new("plain");
    let old = noise(300_000, 1);
    let new = edited(&old);
    let (old, new_path) = (dir.file("old", &old), dir.file("new", &new));
    let (patch, size) = patched(&dir, &old, &new_path);
    assert!(size < 2_000, "{size}");
    let out = dir.path("out");
    apply(&patch, &old, &out, &release()).expect("apply");
    assert_eq!(std::fs::read(&out).unwrap(), new);
}

#[test]
fn refuses_what_does_not_fit_and_leaves_nothing_behind() {
    let dir = Dir::new("refuse");
    let old = noise(50_000, 1);
    let new = dir.file("new", &edited(&old));
    let old_path = dir.file("old", &old);
    let (patch, _) = patched(&dir, &old_path, &new);
    let good = std::fs::read(&patch).unwrap();
    let out = dir.path("out");

    let mut other = old.clone();
    other[0] ^= 1;
    let other = dir.file("other", &other);
    let err = apply(&patch, &other, &out, &release()).unwrap_err();
    assert!(matches!(err, DeltaError::WrongSource), "{err}");

    for wrong in [
        Release {
            platform: "linux-x86_64".into(),
            ..release()
        },
        Release {
            from: "0.9.0".into(),
            ..release()
        },
        Release {
            to: "1.2.0".into(),
            ..release()
        },
    ] {
        let err = apply(&patch, &old_path, &out, &wrong).unwrap_err();
        assert!(matches!(err, DeltaError::WrongRelease { .. }), "{err}");
    }

    // Cut off anywhere, or with a damaged byte anywhere, it never yields a wrong file. A few
    // bytes, such as those after the last bsdiff block, do not matter for the result.
    let mut survived = 0;
    let mut check = |bad: &[u8]| {
        let bad = dir.file("bad", bad);
        if apply(&bad, &old_path, &out, &release()).is_ok() {
            survived += 1;
            assert_eq!(std::fs::read(&out).unwrap(), std::fs::read(&new).unwrap());
            std::fs::remove_file(&out).unwrap();
        }
        assert!(!out.exists());
    };
    for len in (0..good.len()).step_by(7) {
        check(&good[..len]);
    }
    for at in 0..good.len() {
        let mut bad = good.clone();
        bad[at] ^= 0x10;
        check(&bad);
    }
    assert!(survived < 40, "{survived}");
}

#[test]
fn patch_names() {
    assert_eq!(
        patch_file_name(&release()),
        "Mumina_1.0.0_to_1.1.0_android-aarch64.mupatch"
    );
}

/// Something with the outline of an AppImage: a runtime, then blocks at zstd level `level`.
#[cfg(target_os = "linux")]
fn appimage(program: &[u8], library: &[u8], level: i32) -> Vec<u8> {
    let mut file = b"\x7fELF\x02\x01\x01\x00AI\x02".to_vec();
    file.extend(noise(5_000, 3));
    for block in program.chunks(131_072).chain(library.chunks(131_072)) {
        file.extend(zstd::bulk::compress(block, level).unwrap());
    }
    file.extend(noise(900, 4));
    file
}

#[cfg(target_os = "linux")]
#[test]
fn appimage_blocks_are_patched_unpacked() {
    let dir = Dir::new("appimage");
    let program = noise(900_000, 5);
    let library = noise(600_000, 6);
    let old = dir.file("old", &appimage(&program, &library, 15));
    let new_data = appimage(&edited(&program), &library, 15);
    let new = dir.file("new", &new_data);
    let (patch, size) = patched(&dir, &old, &new);
    assert!(size < 4_000, "{size}");
    let out = dir.path("out");
    apply(&patch, &old, &out, &release()).expect("apply");
    assert_eq!(std::fs::read(&out).unwrap(), new_data);
}

#[cfg(target_os = "linux")]
#[test]
fn blocks_that_cannot_be_reproduced_still_arrive() {
    let dir = Dir::new("other-level");
    let program = noise(400_000, 5);
    let old = dir.file("old", &appimage(&program, &[], 15));
    let new_data = appimage(&edited(&program), &[], 3);
    let new = dir.file("new", &new_data);
    let (patch, _) = patched(&dir, &old, &new);
    let out = dir.path("out");
    apply(&patch, &old, &out, &release()).expect("apply");
    assert_eq!(std::fs::read(&out).unwrap(), new_data);
}

/// Another version would still work, but make every AppImage patch several times larger.
#[cfg(target_os = "linux")]
#[test]
fn zstd_is_the_one_that_packs_the_appimage() {
    let script = include_str!("../../../apps/desktop/packaging/linux/build-mksquashfs.sh");
    let pin = format!("ZSTD_VERSION={}", zstd::zstd_safe::version_string());
    assert!(script.lines().any(|line| line == pin), "{pin}");
}
