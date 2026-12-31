//! What a running game wants from the app. The calls come from the game's own thread.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use mumina_arcade_client::{Request, Shell};

/// The link from a game's thread to its [`super::GameUi`].
#[derive(Default)]
pub(super) struct AppShell {
    pub(super) number: u64,
    /// The UI thread has been told, and has not looked yet.
    told: AtomicBool,
}

impl AppShell {
    pub(super) fn new(number: u64) -> Self {
        let told = AtomicBool::new(false);
        Self { number, told }
    }

    /// From here on, changes are told again.
    pub(super) fn look(&self) {
        self.told.store(false, Ordering::Release);
    }
}

impl Shell for AppShell {
    fn changed(&self) {
        if !self.told.swap(true, Ordering::AcqRel) {
            let number = self.number;
            let _ = slint::invoke_from_event_loop(move || super::game::changed(number));
        }
    }

    fn request(&self, request: Request) {
        let number = self.number;
        let _ = slint::invoke_from_event_loop(move || super::game::request(number, request));
    }

    #[cfg(target_os = "android")]
    fn save_picture(&self, name: &str, png: &[u8]) -> Result<(), String> {
        crate::android::save_picture(name, png)
    }

    #[cfg(not(target_os = "android"))]
    fn save_picture(&self, name: &str, png: &[u8]) -> Result<(), String> {
        let dir = pictures_dir().ok_or("There is no folder for pictures.")?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        write_new(&dir, name, png).map_err(|e| e.to_string())
    }
}

/// `Pictures/Mumina`, else `Downloads/Mumina`.
#[cfg(not(target_os = "android"))]
fn pictures_dir() -> Option<std::path::PathBuf> {
    let dirs = directories::UserDirs::new()?;
    let base = dirs.picture_dir().or_else(|| dirs.download_dir())?;
    Some(base.join("Mumina"))
}

/// Write `<name>.png`, or with a number behind the name if there is one already.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn write_new(dir: &Path, name: &str, png: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    for n in 1..1000 {
        let name = match n {
            1 => format!("{name}.png"),
            n => format!("{name}-{n}.png"),
        };
        match std::fs::File::create_new(dir.join(name)) {
            Ok(mut file) => return file.write_all(png),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other(
        "there are too many pictures of this name",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_never_replace_each_other() {
        let dir = tempfile::tempdir().unwrap();
        write_new(dir.path(), "race", b"1").unwrap();
        write_new(dir.path(), "race", b"2").unwrap();
        let read = |name: &str| std::fs::read(dir.path().join(name)).unwrap();
        assert_eq!(
            (read("race.png"), read("race-2.png")),
            (b"1".to_vec(), b"2".to_vec())
        );
    }
}
