//! Settings of a music bot, which only a SuperUser may see and change. They travel like every
//! other panel request (`BotPanelRequest::Settings`); the bot itself checks who is asking.

use serde::{Deserialize, Serialize};

use crate::{ChannelId, MAX_MUSIC_BATCH};

/// Largest `cookies.txt` a bot takes.
pub const MAX_COOKIES_BYTES: usize = 256 * 1024;
/// Longest chat command prefix, in characters.
pub const MAX_COMMAND_PREFIX: usize = 5;
/// Longest bot nickname, in characters.
pub const MAX_BOT_NICKNAME: usize = 32;
pub const MUSIC_BITRATE_KBPS: std::ops::RangeInclusive<u16> = 32..=256;

/// What a music bot can be told to do differently.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicBotSettings {
    /// The voice channel it sits in; `None` is the server's default channel.
    pub channel_id: Option<ChannelId>,
    pub nickname: String,
    pub prefix: String,
    pub bitrate_kbps: u16,
    /// Most disk space for saved songs (0 = no limit).
    pub cache_limit_mb: u32,
    /// Most songs read from one playlist link.
    pub max_playlist_items: u32,
    pub normalize_loudness: bool,
    pub autostop_when_empty: bool,
    pub announce_tracks: bool,
    pub thumbnails: bool,
    /// Look for a new `yt-dlp` every day and install it.
    pub update_ytdlp: bool,
}

impl Default for MusicBotSettings {
    fn default() -> Self {
        Self {
            channel_id: None,
            nickname: "MusicBot".into(),
            prefix: "!".into(),
            bitrate_kbps: 192,
            cache_limit_mb: 0,
            max_playlist_items: u32::try_from(MAX_MUSIC_BATCH).unwrap_or(u32::MAX),
            normalize_loudness: true,
            autostop_when_empty: true,
            announce_tracks: true,
            thumbnails: true,
            update_ytdlp: false,
        }
    }
}

impl MusicBotSettings {
    /// Why these settings cannot be used, in words for the person who chose them.
    pub fn check(&self) -> Result<(), String> {
        let nickname = self.nickname.trim();
        if nickname.is_empty() || nickname.chars().count() > MAX_BOT_NICKNAME {
            return Err(format!(
                "The name must have 1 to {MAX_BOT_NICKNAME} characters."
            ));
        }
        if self.nickname.chars().any(char::is_control) {
            return Err("The name has characters that can't be shown.".into());
        }
        if self.prefix.is_empty()
            || self.prefix.chars().count() > MAX_COMMAND_PREFIX
            || self
                .prefix
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(format!(
                "The command prefix must have 1 to {MAX_COMMAND_PREFIX} characters and no spaces."
            ));
        }
        if !MUSIC_BITRATE_KBPS.contains(&self.bitrate_kbps) {
            return Err(format!(
                "The bitrate must be {} to {} kbps.",
                MUSIC_BITRATE_KBPS.start(),
                MUSIC_BITRATE_KBPS.end()
            ));
        }
        if self.max_playlist_items == 0
            || usize::try_from(self.max_playlist_items).unwrap_or(usize::MAX) > MAX_MUSIC_BATCH
        {
            return Err(format!(
                "A playlist link can add 1 to {MAX_MUSIC_BATCH} songs."
            ));
        }
        Ok(())
    }
}

/// The `yt-dlp` a bot loads songs with.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct YtDlpStatus {
    /// `None` when it does not run.
    pub version: Option<String>,
    /// The bot downloaded this copy itself, so it can also replace it.
    pub managed: bool,
    /// The newest release, once the bot has looked.
    pub latest: Option<String>,
    /// YouTube needs a JavaScript runtime (Deno) next to `yt-dlp`.
    pub has_js_runtime: bool,
    /// What went wrong last.
    pub error: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicSettingsRequest {
    Get,
    Save(Box<MusicBotSettings>),
    /// Use this `cookies.txt` for downloads from now on; `None` removes it. A bot never sends
    /// cookies back.
    SetCookies(Option<String>),
    /// Ask which `yt-dlp` release is the newest.
    CheckYtDlp,
    /// Download the newest `yt-dlp` and use it.
    UpdateYtDlp,
}

impl std::fmt::Debug for MusicSettingsRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Get => f.write_str("Get"),
            Self::Save(settings) => f.debug_tuple("Save").field(settings).finish(),
            Self::SetCookies(cookies) => f
                .debug_tuple("SetCookies")
                .field(&cookies.as_ref().map(|_| format_args!("[redacted]")))
                .finish(),
            Self::CheckYtDlp => f.write_str("CheckYtDlp"),
            Self::UpdateYtDlp => f.write_str("UpdateYtDlp"),
        }
    }
}

/// A bot's answer to every [`MusicSettingsRequest`] it carried out: how things are now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicSettingsReply {
    pub settings: MusicBotSettings,
    pub bot_version: String,
    pub has_cookies: bool,
    pub ytdlp: YtDlpStatus,
    pub library_bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_fine_and_odd_values_are_explained() {
        let fine = MusicBotSettings::default();
        assert_eq!(fine.check(), Ok(()));
        let changed = |change: fn(&mut MusicBotSettings)| {
            let mut settings = MusicBotSettings::default();
            change(&mut settings);
            settings.check()
        };
        assert!(changed(|s| s.nickname = "  ".into()).is_err());
        assert!(changed(|s| s.nickname = "x".repeat(33)).is_err());
        assert!(changed(|s| s.nickname = "a\nb".into()).is_err());
        assert!(changed(|s| s.prefix = String::new()).is_err());
        assert!(changed(|s| s.prefix = "! ".into()).is_err());
        assert!(changed(|s| s.bitrate_kbps = 512).is_err());
        assert!(changed(|s| s.max_playlist_items = 0).is_err());
        assert!(changed(|s| s.prefix = "m!".into()).is_ok());
    }

    #[test]
    fn debug_redacts_cookies() {
        let req = MusicSettingsRequest::SetCookies(Some("SECRET_COOKIE_VALUE".into()));
        let dbg = format!("{req:?}");
        assert!(dbg.contains("[redacted]"));
        assert!(!dbg.contains("SECRET_COOKIE_VALUE"));

        let cleared = MusicSettingsRequest::SetCookies(None);
        assert_eq!(format!("{cleared:?}"), "SetCookies(None)");
    }
}
