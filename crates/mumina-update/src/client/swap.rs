//! Replacing a program that is still running (Windows).

use std::io;
use std::path::{Path, PathBuf};

/// Where the replaced program waits until it has exited: `Mumina.exe.old`.
fn retired(program: &Path) -> PathBuf {
    let mut name = program.as_os_str().to_owned();
    name.push(".old");
    name.into()
}

/// Put `new` in the place of `program` and `start` it. If any of that fails, `program` is back.
///
/// Windows does not let a running program be deleted or overwritten, but it can be renamed.
/// [`remove_retired`] deletes it when the new one runs.
pub fn swap_program(
    new: &Path,
    program: &Path,
    start: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let old = retired(program);
    match std::fs::remove_file(&old) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    std::fs::rename(program, &old)?;
    let result = std::fs::rename(new, program).and_then(|()| {
        start(program).inspect_err(|_| {
            let _ = std::fs::rename(program, new);
        })
    });
    if result.is_err() {
        std::fs::rename(&old, program)?;
        let _ = std::fs::remove_file(new);
    }
    result
}

/// Delete the program that `program` has replaced. `false` while it is still running.
pub fn remove_retired(program: &Path) -> bool {
    match std::fs::remove_file(retired(program)) {
        Ok(()) => true,
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}
