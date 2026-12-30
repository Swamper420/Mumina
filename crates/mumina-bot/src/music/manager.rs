//! What a SuperUser can change about a music bot from the app: its settings, its YouTube cookies
//! and its `yt-dlp`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use mumina_protocol::{ChannelId, MusicBotSettings};

use super::settings::SettingsFiles;
use super::tool_update::ToolUpdater;
use crate::BotError;

pub struct Manager {
    files: SettingsFiles,
    updater: ToolUpdater,
    settings: Mutex<MusicBotSettings>,
    /// Used until the bot has downloaded a copy of its own.
    system_tool: PathBuf,
    /// Used unless the app sent cookies.
    system_cookies: Option<PathBuf>,
}

impl Manager {
    /// `defaults` count until a SuperUser saves others.
    #[must_use]
    pub fn new(
        data_dir: &Path,
        defaults: MusicBotSettings,
        system_tool: PathBuf,
        system_cookies: Option<PathBuf>,
    ) -> Self {
        let files = SettingsFiles::new(data_dir);
        Self {
            settings: Mutex::new(files.load().unwrap_or(defaults)),
            updater: ToolUpdater::new(data_dir),
            files,
            system_tool,
            system_cookies,
        }
    }

    /// Get `yt-dlp` from `updater` instead of its own releases.
    #[must_use]
    pub fn with_updater(self, updater: ToolUpdater) -> Self {
        Self { updater, ..self }
    }

    fn lock(&self) -> MutexGuard<'_, MusicBotSettings> {
        self.settings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[must_use]
    pub fn settings(&self) -> MusicBotSettings {
        self.lock().clone()
    }

    /// The most the saved songs may take.
    #[must_use]
    pub fn cache_limit_bytes(&self) -> Option<u64> {
        cache_limit_bytes(&self.settings())
    }

    /// Whether a SuperUser has saved settings, so that the command line no longer counts.
    #[must_use]
    pub fn has_saved(&self) -> bool {
        self.files.load().is_some()
    }

    /// The channel the command line named, now that the server told us its number.
    pub fn found_channel(&self, channel_id: ChannelId) {
        self.lock().channel_id = Some(channel_id);
    }

    /// Writes files: call it on a blocking thread.
    pub(super) fn save(&self, settings: MusicBotSettings) -> Result<(), BotError> {
        self.files.save(&settings)?;
        *self.lock() = settings;
        Ok(())
    }

    /// Writes files: call it on a blocking thread.
    pub(super) fn set_cookies(&self, cookies: Option<&str>) -> Result<(), BotError> {
        self.files.set_cookies(cookies)
    }

    pub(super) fn has_cookies(&self) -> bool {
        self.files.cookies().is_some()
    }

    /// The `yt-dlp` to run.
    #[must_use]
    pub fn tool(&self) -> PathBuf {
        self.updater
            .installed()
            .unwrap_or_else(|| self.system_tool.clone())
    }

    #[must_use]
    pub fn cookies(&self) -> Option<PathBuf> {
        self.files.cookies().or_else(|| self.system_cookies.clone())
    }

    pub(super) const fn updater(&self) -> &ToolUpdater {
        &self.updater
    }
}

pub(super) fn cache_limit_bytes(settings: &MusicBotSettings) -> Option<u64> {
    (settings.cache_limit_mb > 0).then(|| u64::from(settings.cache_limit_mb) * 1024 * 1024)
}
