//! Changing the bot itself from the app (`BotPanelRequest::Settings`), for SuperUsers only.

use std::sync::Arc;

use mumina_protocol::{
    BotPanelResponse, MusicBotSettings, MusicSettingsReply, MusicSettingsRequest, SessionId,
};
use tracing::{info, warn};

use super::panel::failed;
use super::{MusicBotEngine, MusicEngineConfig};
use crate::BotError;
use crate::music::manager::{Manager, cache_limit_bytes};

impl MusicEngineConfig {
    /// Take over what the app can change.
    pub(super) fn follow(&mut self, settings: &MusicBotSettings) {
        self.prefix.clone_from(&settings.prefix);
        self.max_playlist_items =
            usize::try_from(settings.max_playlist_items).unwrap_or(crate::music::MAX_SONGS);
        self.thumbnails = settings.thumbnails;
        self.normalize_loudness = settings.normalize_loudness;
        self.autostop_when_empty = settings.autostop_when_empty;
        self.announce_tracks = settings.announce_tracks;
    }
}

/// Files are written on a blocking thread.
async fn write(
    manager: &Arc<Manager>,
    action: impl FnOnce(&Manager) -> Result<(), BotError> + Send + 'static,
) -> Result<(), String> {
    let manager = Arc::clone(manager);
    tokio::task::spawn_blocking(move || action(&manager))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

impl MusicBotEngine {
    pub(super) async fn answer_settings(
        &self,
        request: MusicSettingsRequest,
        from: SessionId,
    ) -> BotPanelResponse {
        // The server fills in who is asking and what the roster says about them.
        let peers = self.bot.peers().await;
        if !peers.iter().any(|p| p.session_id == from && p.is_superuser) {
            return failed("Only a SuperUser can do that.");
        }
        let Some(manager) = self.core.manager.clone() else {
            return failed("This bot has no settings to change.");
        };
        let result = match request {
            MusicSettingsRequest::Get => Ok(()),
            MusicSettingsRequest::Save(settings) => self.save_settings(&manager, *settings).await,
            MusicSettingsRequest::SetCookies(cookies) => {
                let saved = write(&manager, move |m| m.set_cookies(cookies.as_deref())).await;
                self.core.resolver.use_cookies(manager.cookies());
                saved
            }
            MusicSettingsRequest::CheckYtDlp => self.core.look_for_update().await.map(|_| ()),
            MusicSettingsRequest::UpdateYtDlp => self.core.update_tool().await,
        };
        match result {
            Ok(()) => BotPanelResponse::Settings(Box::new(self.settings_reply(&manager).await)),
            Err(message) => failed(message),
        }
    }

    async fn settings_reply(&self, manager: &Manager) -> MusicSettingsReply {
        MusicSettingsReply {
            settings: manager.settings(),
            bot_version: env!("CARGO_PKG_VERSION").to_owned(),
            has_cookies: manager.has_cookies(),
            ytdlp: self.core.tool_status().await,
            library_bytes: self
                .core
                .cache
                .stats()
                .await
                .unwrap_or_default()
                .total_bytes,
        }
    }

    async fn save_settings(
        &self,
        manager: &Arc<Manager>,
        mut new: MusicBotSettings,
    ) -> Result<(), String> {
        new.check()?;
        new.nickname = new.nickname.trim().to_owned();
        let channels = self.bot.channels().await;
        let channel = match new.channel_id {
            Some(id) => channels.iter().find(|c| c.id == id),
            None => channels.iter().find(|c| c.is_default).or(channels.first()),
        };
        let channel = channel.ok_or("That channel is gone.")?.id;

        let saved = new.clone();
        write(manager, move |m| m.save(saved)).await?;
        info!("a SuperUser changed the settings");

        self.bot.set_voice_bitrate(new.bitrate_kbps);
        self.core
            .cache
            .set_limit(cache_limit_bytes(&new), self.core.songs_in_queue().await)
            .await
            .map_err(|e| e.to_string())?;
        self.core.change_config(|config| config.follow(&new));
        self.bot
            .set_display_name(&new.nickname)
            .await
            .map_err(|e| e.to_string())?;
        if self.bot.current_channel().await != Some(channel) {
            if let Err(err) = self.bot.join_channel(Some(channel)).await {
                warn!(error = %err, "could not go to the chosen channel");
                return Err(
                    "The settings are saved, but the bot could not join its channel. \
                     It tries again when it restarts."
                        .into(),
                );
            }
            self.core.state.lock().await.reply_channel = channel;
        }
        Ok(())
    }
}
