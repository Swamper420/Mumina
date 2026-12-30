//! The music bot's settings file. The command line gives the settings a bot starts with; once a
//! SuperUser saved others in the app, those count.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use mumina_protocol::{MAX_COOKIES_BYTES, MusicBotSettings};
use tracing::warn;

use crate::BotError;

const SETTINGS_FILE: &str = "music-settings.json";
const COOKIES_FILE: &str = "youtube-cookies.txt";

/// Where a bot keeps its settings and cookies.
#[derive(Debug, Clone)]
pub struct SettingsFiles {
    dir: PathBuf,
}

impl SettingsFiles {
    #[must_use]
    pub fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.to_path_buf(),
        }
    }

    /// The saved settings, or `None` while the command line still decides.
    #[must_use]
    pub fn load(&self) -> Option<MusicBotSettings> {
        let path = self.dir.join(SETTINGS_FILE);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return None,
            Err(err) => {
                warn!(error = %err, "cannot read the saved settings; using the command line");
                return None;
            }
        };
        let settings = serde_json::from_str::<MusicBotSettings>(&text)
            .map_err(|e| e.to_string())
            .and_then(|settings| settings.check().map(|()| settings));
        match settings {
            Ok(settings) => Some(settings),
            Err(err) => {
                warn!(error = %err, "the saved settings are damaged; using the command line");
                None
            }
        }
    }

    pub fn save(&self, settings: &MusicBotSettings) -> Result<(), BotError> {
        let json =
            serde_json::to_string_pretty(settings).map_err(|e| BotError::Config(e.to_string()))?;
        self.replace(SETTINGS_FILE, json.as_bytes())
    }

    /// Cookies that were sent from the app.
    #[must_use]
    pub fn cookies(&self) -> Option<PathBuf> {
        let path = self.dir.join(COOKIES_FILE);
        path.is_file().then_some(path)
    }

    pub fn set_cookies(&self, cookies: Option<&str>) -> Result<(), BotError> {
        match cookies {
            Some(text) => {
                check_cookies(text).map_err(BotError::Config)?;
                self.replace(COOKIES_FILE, text.as_bytes())
            }
            None => match fs::remove_file(self.dir.join(COOKIES_FILE)) {
                Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
                _ => Ok(()),
            },
        }
    }

    /// Write a file that only the bot can read, all of it or nothing.
    fn replace(&self, name: &str, bytes: &[u8]) -> Result<(), BotError> {
        fs::create_dir_all(&self.dir)?;
        let staged = self.dir.join(format!("{name}.tmp"));
        // A leftover may have other permissions.
        let _ = fs::remove_file(&staged);
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&staged)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&staged, self.dir.join(name))?;
        Ok(())
    }
}

/// Catch the usual mistakes (another file, or cookies in another format) before `yt-dlp` does.
fn check_cookies(text: &str) -> Result<(), String> {
    if text.len() > MAX_COOKIES_BYTES {
        return Err(format!(
            "The cookies file is larger than {} KB.",
            MAX_COOKIES_BYTES / 1024
        ));
    }
    let is_cookie = |line: &str| {
        // "#HttpOnly_" marks a cookie; every other # starts a comment.
        let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        !line.starts_with('#') && line.split('\t').count() == 7
    };
    if text.lines().any(is_cookie) {
        Ok(())
    } else {
        Err("This is not a cookies.txt file in Netscape format.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(tag: &str) -> SettingsFiles {
        let dir =
            std::env::temp_dir().join(format!("mumina-bot-settings-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        SettingsFiles::new(&dir)
    }

    #[test]
    fn saved_settings_come_back_and_damaged_ones_do_not() {
        let files = files("round-trip");
        assert_eq!(files.load(), None);
        let settings = MusicBotSettings {
            prefix: "?".into(),
            channel_id: Some(4),
            ..MusicBotSettings::default()
        };
        files.save(&settings).unwrap();
        assert_eq!(files.load(), Some(settings));

        let path = files.dir.join(SETTINGS_FILE);
        fs::write(&path, r#"{"prefix":"?"}"#).unwrap();
        assert_eq!(files.load().unwrap().bitrate_kbps, 192, "from an older bot");
        fs::write(&path, r#"{"bitrate_kbps":9000}"#).unwrap();
        assert_eq!(files.load(), None);
        fs::write(&path, "{").unwrap();
        assert_eq!(files.load(), None);
        let _ = fs::remove_dir_all(&files.dir);
    }

    #[test]
    fn cookies_are_checked_private_and_removable() {
        let files = files("cookies");
        assert_eq!(files.cookies(), None);
        assert!(files.set_cookies(Some("hello")).is_err());
        assert!(files.set_cookies(Some("# a\tb\tc\td\te\tf\tg")).is_err());
        let jar = "# Netscape HTTP Cookie File\n#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t0\tA\tb\n";
        files.set_cookies(Some(jar)).unwrap();
        let path = files.cookies().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), jar);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        files.set_cookies(None).unwrap();
        files.set_cookies(None).unwrap();
        assert_eq!(files.cookies(), None);
        let _ = fs::remove_dir_all(&files.dir);
    }
}
