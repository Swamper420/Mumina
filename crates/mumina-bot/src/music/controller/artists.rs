//! Artists on YouTube Music: their releases, and keeping what the library shows of them (picture, kinds
//! of release, years) up to date.

use std::sync::{Arc, Weak};
use std::time::Duration;

use mumina_protocol::{MAX_ARTIST_RELEASES, MAX_CHANNEL_RESULTS};
use tracing::debug;

use super::MusicBotCore;
use super::panel_publish::PanelPublisher;
use crate::BotError;
use crate::music::library::same_artist;
use crate::music::youtube_music::ResolvedChannelReleases;

/// Artists of the same name looked at when nobody picked one.
const MAX_CHANNELS_TRIED: usize = 3;
/// Pause between looking up two artists, and between looking for artists to look up.
const PAUSE: Duration = Duration::from_secs(5);
const IDLE: Duration = Duration::from_secs(60);
/// Seconds until an artist is looked up again, and after it did not work.
const CHECK_AGAIN: i64 = 30 * 86_400;
const RETRY: i64 = 6 * 3_600;

/// Look up the library's artists, one after another, for as long as `session` lives.
pub(super) fn spawn_watch(core: Arc<MusicBotCore>, session: Weak<PanelPublisher>) {
    tokio::spawn(async move {
        while session.strong_count() > 0 {
            let due = core.cache.artist_to_check().await;
            let pause = match due {
                Ok(Some(artist)) => {
                    let again = match core.look_up_artist(&artist).await {
                        Ok(()) => CHECK_AGAIN,
                        Err(err) => {
                            debug!(%artist, %err, "could not look up an artist");
                            RETRY
                        }
                    };
                    match core.cache.check_artist_in(artist, again).await {
                        Ok(()) => PAUSE,
                        Err(_) => IDLE,
                    }
                }
                Ok(None) => IDLE,
                Err(err) => {
                    debug!(error = %err, "could not read the library's artists");
                    IDLE
                }
            };
            tokio::time::sleep(pause).await;
        }
    });
}

impl MusicBotCore {
    async fn look_up_artist(&self, artist: &str) -> Result<(), String> {
        let text = |err: BotError| err.to_string();
        let (found, picked) = self.artist_releases(artist).await?;
        let recognized = self.learn_releases(artist, &found).await.map_err(text)?;
        // A channel that only shares the name has none of the albums here.
        if (picked || recognized > 0)
            && let Some(url) = found.picture_url
        {
            let saved = self.cache.set_artist_picture(artist.to_string(), url);
            saved.await.map_err(text)?;
        }
        Ok(())
    }

    /// Tell the saved albums of `artist` what the channel says about them.
    pub(super) async fn learn_releases(
        &self,
        artist: &str,
        found: &ResolvedChannelReleases,
    ) -> Result<usize, BotError> {
        self.cache
            .learn_releases(artist.to_string(), found.releases.clone())
            .await
    }

    pub(super) async fn releases_of(
        &self,
        channel_url: &str,
    ) -> Result<ResolvedChannelReleases, String> {
        self.resolver
            .resolve_channel_releases(channel_url, MAX_ARTIST_RELEASES)
            .await
            .map_err(|err| format!("Could not load the artist's releases: {err}"))
    }

    /// Releases of an artist in the library, and whether somebody picked the channel they are from.
    pub(super) async fn artist_releases(
        &self,
        artist: &str,
    ) -> Result<(ResolvedChannelReleases, bool), String> {
        let known = self.cache.artist_channel(artist.to_string()).await;
        if let Some(url) = known.map_err(|err| err.to_string())? {
            match self.releases_of(&url).await {
                Ok(found) if !found.releases.is_empty() => return Ok((found, true)),
                Ok(_) => debug!(%artist, "nothing on the channel picked for an artist"),
                Err(err) => debug!(%artist, %err, "the channel picked for an artist is no use"),
            }
        }
        Ok((self.find_artist_releases(artist).await?, false))
    }

    /// Releases of an artist nobody picked a channel for: from the best match of that name.
    async fn find_artist_releases(&self, artist: &str) -> Result<ResolvedChannelReleases, String> {
        let limit = usize::from(MAX_CHANNEL_RESULTS);
        let found = self.resolver.search_channels(artist, limit).await;
        let found = found.map_err(|err| format!("YouTube Music search failed: {err}"))?;
        let mut problem = None;
        let same = found.iter().filter(|c| same_artist(&c.name, artist));
        for channel in same.take(MAX_CHANNELS_TRIED) {
            match self.releases_of(&channel.url).await {
                Ok(found) if !found.releases.is_empty() => return Ok(found),
                Ok(_) => {}
                Err(err) => problem = Some(err),
            }
        }
        Err(problem.unwrap_or_else(|| {
            format!(
                "\"{artist}\" was not found on YouTube Music; import the artist once to pick them"
            )
        }))
    }
}
