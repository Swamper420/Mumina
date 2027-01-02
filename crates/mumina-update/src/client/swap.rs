//! Replacing a program that is still running (Windows).

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

const RENAME_ATTEMPTS: u32 = 5;
const RENAME_RETRY_DELAY: Duration = Duration::from_millis(50);

/// Where the replaced program waits until it has exited: `Mumina.exe.old`.
fn retired(program: &Path) -> PathBuf {
    let mut name = program.as_os_str().to_owned();
    name.push(".old");
    name.into()
}

fn retry_fs(mut op: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let mut attempt = 1;
    loop {
        match op() {
            Ok(()) => return Ok(()),
            Err(e) if attempt < RENAME_ATTEMPTS && e.kind() == io::ErrorKind::PermissionDenied => {
                std::thread::sleep(RENAME_RETRY_DELAY);
                attempt += 1;
            }
            Err(e) => return Err(e),
        }
    }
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
    match retry_fs(|| match std::fs::remove_file(&old) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }) {
        Ok(()) => {}
        Err(e) => {
            tracing::warn!(
                old = %old.display(),
                error = %e,
                "previous executable is still in use and could not be removed"
            );
            return Err(io::Error::new(
                e.kind(),
                format!(
                    "previous executable {} could not be removed (it may still be running): {e}",
                    old.display()
                ),
            ));
        }
    }
    retry_fs(|| std::fs::rename(program, &old))?;
    let result = retry_fs(|| std::fs::rename(new, program)).and_then(|()| {
        start(program).inspect_err(|_| {
            let _ = retry_fs(|| std::fs::rename(program, new));
        })
    });
    if let Err(err) = result {
        if let Err(restore_err) = retry_fs(|| std::fs::rename(&old, program)) {
            tracing::error!(
                old = %old.display(),
                program = %program.display(),
                error = %restore_err,
                "failed to restore previous executable after update failure"
            );
            return Err(io::Error::new(
                restore_err.kind(),
                format!(
                    "update failed ({err}) and restoring {} from {} also failed: {restore_err}",
                    program.display(),
                    old.display()
                ),
            ));
        }
        let _ = std::fs::remove_file(new);
        return Err(err);
    }
    Ok(())
}

/// Delete the program that `program` has replaced. `false` while it is still running.
pub fn remove_retired(program: &Path) -> bool {
    let old = retired(program);
    match std::fs::remove_file(&old) {
        Ok(()) => true,
        Err(e) if e.kind() == io::ErrorKind::NotFound => true,
        Err(e) => {
            tracing::debug!(
                old = %old.display(),
                error = %e,
                "retired executable is still present; will retry on next launch"
            );
            false
        }
    }
}
