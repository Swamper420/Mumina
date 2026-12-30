//! Starting the server program again after a SuperUser asked for a restart.
//!
//! The process replaces itself, so it works the same under systemd, in a container and in a
//! terminal, and none of them notices.

use std::path::PathBuf;

use mumina_server::ServerError;

/// The program to start again. An update moves a symlink in its path to the new release, so the
/// path it was started with is better than the file that runs now.
#[cfg(unix)]
fn program() -> std::io::Result<PathBuf> {
    let started_as = std::env::args_os().next().map(PathBuf::from);
    match started_as {
        Some(path) if path.components().count() > 1 && path.is_file() => Ok(path),
        _ => std::env::current_exe(),
    }
}

/// Only returns if that is not possible.
#[cfg(unix)]
pub(crate) fn restart() -> ServerError {
    use std::os::unix::process::CommandExt;
    match program() {
        Ok(program) => std::process::Command::new(program)
            .args(std::env::args_os().skip(1))
            .exec()
            .into(),
        Err(err) => err.into(),
    }
}

#[cfg(not(unix))]
pub(crate) fn restart() -> ServerError {
    ServerError::Store("this system cannot restart the server; start it again".into())
}
