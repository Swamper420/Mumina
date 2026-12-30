//! Which releases of an artist are already saved, for "check for new releases".

use std::collections::HashSet;

use mumina_protocol::{MAX_PLAYLIST_NAME, MusicPlaylistKind, clip_chars};
use rusqlite::{Connection, OptionalExtension, params};

use super::playlist_kinds::{channel_artist, fold};
use crate::BotError;
use crate::music::cache::{MusicCache, sqlite_err};

pub(super) fn create_tables(conn: &Connection) -> Result<(), BotError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS playlist_sources (
             playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
             release TEXT NOT NULL,
             PRIMARY KEY (playlist_id, release)
         ) WITHOUT ROWID;
         CREATE TABLE IF NOT EXISTS artist_channels (
             artist TEXT PRIMARY KEY,
             url TEXT NOT NULL
         ) WITHOUT ROWID;",
    )
    .map_err(sqlite_err)
}

/// Identity of a release link: its YouTube list id, else the link itself.
pub(super) fn release_id(url: &str) -> &str {
    url.split(['?', '&', '#'])
        .find_map(|part| part.strip_prefix("list="))
        .filter(|id| !id.is_empty())
        .unwrap_or(url.trim())
}

/// What two titles of the same release have in common: letters and digits, without the guests that
/// only some sites name ("Get Lucky (feat. Pharrell Williams)").
pub(super) fn title_key(title: &str) -> String {
    let title = title.to_lowercase();
    for (open, close) in [
        ("(feat", ')'),
        ("[feat", ']'),
        ("(ft.", ')'),
        ("(with ", ')'),
    ] {
        if let Some(from) = title.find(open) {
            // A name that was cut short has no end to it.
            let after = title[from..].find(close).map(|len| from + len + 1);
            let rest = after.map_or("", |at| &title[at..]);
            return fold(&format!("{}{rest}", &title[..from]));
        }
    }
    fold(&title)
}

/// What the bot has of one artist.
#[derive(Debug, Default)]
pub struct SavedReleases {
    artist: String,
    links: HashSet<String>,
    /// Album names, as `title_key` has them.
    names: HashSet<String>,
}

impl SavedReleases {
    /// Whether a release was imported. Lists saved before links were remembered are recognized by
    /// name, with or without the "Artist - " the import puts in front.
    #[must_use]
    pub fn has(&self, title: &str, url: &str) -> bool {
        let title = title.trim();
        let full = clip_chars(&format!("{} - {title}", self.artist), MAX_PLAYLIST_NAME);
        self.links.contains(release_id(url))
            || self.names.contains(&title_key(title))
            || self.names.contains(&title_key(&full))
    }
}

/// Whether two names mean the same artist ("Daft Punk - Topic" and "daft punk").
#[must_use]
pub fn same_artist(a: &str, b: &str) -> bool {
    let a = fold(channel_artist(a));
    !a.is_empty() && a == fold(channel_artist(b))
}

impl MusicCache {
    /// Remember that a playlist holds the release behind `url`.
    pub fn add_playlist_source(&self, playlist_id: i64, url: &str) -> Result<(), BotError> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO playlist_sources (playlist_id, release) VALUES (?1, ?2)",
                params![playlist_id, release_id(url)],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// Identities of the releases a playlist holds.
    pub(super) fn playlist_sources(&self, playlist_id: i64) -> Result<HashSet<String>, BotError> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT release FROM playlist_sources WHERE playlist_id = ?1")
            .map_err(sqlite_err)?;
        stmt.query_map(params![playlist_id], |r| r.get(0))
            .map_err(sqlite_err)?
            .collect::<Result<_, _>>()
            .map_err(sqlite_err)
    }

    /// Remember which channel an artist's releases came from.
    pub fn set_artist_channel(&self, artist: &str, url: &str) -> Result<(), BotError> {
        let artist = fold(channel_artist(artist));
        if artist.is_empty() {
            return Ok(());
        }
        self.conn
            .execute(
                "INSERT INTO artist_channels (artist, url) VALUES (?1, ?2)
                 ON CONFLICT(artist) DO UPDATE SET url = excluded.url",
                params![artist, url],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    pub fn artist_channel(&self, artist: &str) -> Result<Option<String>, BotError> {
        self.conn
            .query_row(
                "SELECT url FROM artist_channels WHERE artist = ?1",
                params![fold(channel_artist(artist))],
                |r| r.get(0),
            )
            .optional()
            .map_err(sqlite_err)
    }

    /// Everything saved of `artist` (albums and discographies).
    pub fn saved_releases(&self, artist: &str) -> Result<SavedReleases, BotError> {
        let mut saved = SavedReleases {
            artist: channel_artist(artist).to_string(),
            ..SavedReleases::default()
        };
        for list in self.list_playlists()? {
            let theirs = list
                .artist
                .as_deref()
                .is_some_and(|a| same_artist(a, artist));
            if !theirs {
                continue;
            }
            if list.kind == MusicPlaylistKind::Album {
                saved.names.insert(title_key(&list.name));
            }
            saved.links.extend(self.playlist_sources(list.id)?);
        }
        Ok(saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::library::test_support::open;

    #[test]
    fn saved_releases_are_known_by_link_or_name() {
        let (_dir, cache) = open("releases");
        let file = |name: &str, kind, artist: &str| {
            let id = cache.create_playlist(name, "A").expect("create");
            cache
                .set_playlist_kind(id, kind, Some(artist))
                .expect("file");
            id
        };
        let link = |id: &str| format!("https://www.youtube.com/playlist?list={id}");
        // Renamed since the import, so only its link tells.
        let renamed = file("Robots", MusicPlaylistKind::Album, "Daft Punk");
        cache
            .add_playlist_source(renamed, &link("OLA1"))
            .expect("source");
        file(
            "Daft Punk - Discovery",
            MusicPlaylistKind::Album,
            "daft punk",
        );
        file("Homework", MusicPlaylistKind::Album, "Daft Punk");
        let all = file("Daft Punk", MusicPlaylistKind::Discography, "Daft Punk");
        cache
            .add_playlist_source(all, &link("OLA2"))
            .expect("source");
        file("Cross", MusicPlaylistKind::Album, "Justice");
        cache.create_playlist("Tron", "A").expect("handmade");

        let saved = cache.saved_releases("Daft Punk - Topic").expect("read");
        assert!(saved.has("Human After All", &link("OLA1")));
        assert!(saved.has("Human", "https://music.youtube.com/browse?x=1&list=OLA1"));
        assert!(saved.has("Alive 2007", &link("OLA2")));
        assert!(saved.has("Discovery", &link("other")));
        assert!(saved.has("HOMEWORK", &link("other")));
        file(
            "Daft Punk - Get Lucky",
            MusicPlaylistKind::Album,
            "Daft Punk",
        );
        let saved_later = cache.saved_releases("Daft Punk").expect("read");
        assert!(saved_later.has("Get Lucky (feat. Pharrell Williams)", &link("other")));
        for missing in ["Cross", "Tron", "Daft Punk", "Random Access Memories"] {
            assert!(!saved.has(missing, &link("other")), "{missing}");
        }
        // A deleted album is missing again.
        cache.delete_playlist(renamed).expect("delete");
        let saved = cache.saved_releases("Daft Punk").expect("read");
        assert!(!saved.has("Human After All", &link("OLA1")));

        cache
            .set_artist_channel("Daft Punk", "https://a")
            .expect("set");
        cache
            .set_artist_channel("daft punk - Topic", "https://b")
            .expect("set");
        assert_eq!(
            cache.artist_channel("DAFT PUNK").expect("get").as_deref(),
            Some("https://b")
        );
        assert_eq!(cache.artist_channel("Justice").expect("get"), None);
    }
}
