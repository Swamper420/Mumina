//! What YouTube Music says about the artists and albums in the library: pictures, covers, kinds
//! of release and years.

use std::collections::HashSet;

use mumina_protocol::{MusicPlaylistKind, MusicReleaseInfo, MusicReleaseKind};
use rusqlite::{Connection, OptionalExtension, params};

use super::playlist_kinds::{channel_artist, fold};
use super::releases::{release_id, title_key};
use crate::BotError;
use crate::music::cache::{MusicCache, sqlite_err, unix_now};
use crate::music::thumb::is_album_cover;
use crate::music::youtube_music::ResolvedRelease;

/// What the thumbnail keys of artists start with; their folded name follows.
const PICTURE_KEY: &str = "artist:";
/// What the thumbnail keys of album covers start with; the album's id and a part of the picture's
/// address follow (clients keep pictures by key, so another cover needs another one).
const COVER_KEY: &str = "album:";
const COVER_TAG_CHARS: usize = 12;

pub(super) const fn release_kind_code(kind: MusicReleaseKind) -> i64 {
    match kind {
        MusicReleaseKind::Album => 1,
        MusicReleaseKind::Ep => 2,
        MusicReleaseKind::Single => 3,
    }
}

pub(super) const fn release_kind_from_code(code: i64) -> Option<MusicReleaseKind> {
    match code {
        1 => Some(MusicReleaseKind::Album),
        2 => Some(MusicReleaseKind::Ep),
        3 => Some(MusicReleaseKind::Single),
        _ => None,
    }
}

pub(super) fn create_tables(conn: &Connection) -> Result<(), BotError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS artist_info (
             artist TEXT PRIMARY KEY,
             picture_url TEXT,
             check_after_unix INTEGER NOT NULL DEFAULT 0
         ) WITHOUT ROWID;",
    )
    .map_err(sqlite_err)?;
    let known = conn
        .prepare("PRAGMA table_info(playlists)")
        .and_then(|mut stmt| {
            stmt.query_map([], |r| r.get::<_, String>(1))?
                .collect::<Result<HashSet<_>, _>>()
        })
        .map_err(sqlite_err)?;
    for (column, kind) in [
        ("release_kind", "INTEGER"),
        ("release_year", "INTEGER"),
        ("cover_url", "TEXT"),
    ] {
        if !known.contains(column) {
            // Whoever was looked up before is looked up again for this.
            conn.execute_batch(&format!(
                "ALTER TABLE playlists ADD COLUMN {column} {kind};
                 UPDATE artist_info SET check_after_unix = 0;"
            ))
            .map_err(sqlite_err)?;
        }
    }
    Ok(())
}

/// The artist whose picture a thumbnail key asks for.
#[must_use]
pub fn picture_key_artist(key: &str) -> Option<&str> {
    key.strip_prefix(PICTURE_KEY)
}

/// The album whose cover a thumbnail key asks for.
#[must_use]
pub fn cover_key_album(key: &str) -> Option<i64> {
    let (id, _) = key.strip_prefix(COVER_KEY)?.split_once(':')?;
    id.parse().ok()
}

/// Thumbnail key of the cover at `url` of album `id`.
pub(super) fn cover_key(id: i64, url: &str) -> String {
    let name = url.rsplit_once('/').map_or(url, |(_, name)| name);
    let name = name.split('=').next().unwrap_or_default();
    let tag = name.chars().filter(char::is_ascii_alphanumeric);
    let tag: String = tag.take(COVER_TAG_CHARS).collect();
    format!("{COVER_KEY}{id}:{tag}")
}

impl MusicCache {
    pub fn set_album_cover(&self, id: i64, url: &str) -> Result<(), BotError> {
        self.conn
            .execute(
                "UPDATE playlists SET cover_url = ?1 WHERE id = ?2",
                params![url, id],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// Where the cover of album `id` is.
    pub fn album_cover(&self, id: i64) -> Result<Option<String>, BotError> {
        let found: Option<Option<String>> = self
            .conn
            .query_row(
                "SELECT cover_url FROM playlists WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .map_err(sqlite_err)?;
        Ok(found.flatten())
    }

    /// Correct what is known about an album; what `info` lacks stays.
    pub fn set_release_info(&self, id: i64, info: MusicReleaseInfo) -> Result<(), BotError> {
        self.conn
            .execute(
                "UPDATE playlists SET release_kind = COALESCE(?1, release_kind),
                     release_year = COALESCE(?2, release_year) WHERE id = ?3",
                params![info.kind.map(release_kind_code), info.year, id],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// Fill in what was not known about the saved albums of `artist` from their channel's
    /// `releases`; returns how many of the albums are among those.
    pub fn learn_releases(
        &self,
        artist: &str,
        releases: &[ResolvedRelease],
    ) -> Result<usize, BotError> {
        let artist = fold(channel_artist(artist));
        let mut recognized = 0;
        for list in self.list_playlists()? {
            let theirs = list
                .artist
                .as_deref()
                .is_some_and(|a| fold(channel_artist(a)) == artist);
            if !theirs || list.kind != MusicPlaylistKind::Album {
                continue;
            }
            let links = self.playlist_sources(list.id)?;
            let name = title_key(&list.name);
            let title = name.strip_prefix(&artist).filter(|t| !t.is_empty());
            let found = releases
                .iter()
                .find(|r| links.contains(release_id(&r.url)))
                .or_else(|| {
                    // Artists reuse titles (an album and its first single): take what this looks
                    // like by its length.
                    let guess = MusicReleaseKind::guess(list.track_count);
                    releases
                        .iter()
                        .filter(|r| {
                            let other = title_key(&r.title);
                            !other.is_empty() && (other == name || Some(other.as_str()) == title)
                        })
                        .min_by_key(|r| r.info.kind != Some(guess))
                });
            let Some(release) = found else {
                continue;
            };
            recognized += 1;
            // What somebody corrected here wins.
            let info = MusicReleaseInfo {
                kind: list.release.kind.or(release.info.kind),
                year: list.release.year.or(release.info.year),
            };
            if info != list.release {
                self.set_release_info(list.id, info)?;
            }
            if let Some(url) = release
                .thumbnail_url
                .as_deref()
                .filter(|u| is_album_cover(u))
                && self.album_cover(list.id)?.as_deref() != Some(url)
            {
                self.set_album_cover(list.id, url)?;
            }
        }
        Ok(recognized)
    }

    pub fn set_artist_picture(&self, artist: &str, url: &str) -> Result<(), BotError> {
        let artist = fold(channel_artist(artist));
        if artist.is_empty() {
            return Ok(());
        }
        let previous: Option<Option<String>> = self
            .conn
            .query_row(
                "SELECT picture_url FROM artist_info WHERE artist = ?1",
                params![artist],
                |r| r.get(0),
            )
            .optional()
            .map_err(sqlite_err)?;
        self.conn
            .execute(
                "INSERT INTO artist_info (artist, picture_url) VALUES (?1, ?2)
                 ON CONFLICT(artist) DO UPDATE SET picture_url = excluded.picture_url",
                params![artist, url],
            )
            .map_err(sqlite_err)?;
        if previous.flatten().as_deref() != Some(url) {
            self.delete_preview_thumbs(&format!("{PICTURE_KEY}{artist}"))?;
        }
        Ok(())
    }

    pub fn artist_picture(&self, artist: &str) -> Result<Option<String>, BotError> {
        let found: Option<Option<String>> = self
            .conn
            .query_row(
                "SELECT picture_url FROM artist_info WHERE artist = ?1",
                params![fold(channel_artist(artist))],
                |r| r.get(0),
            )
            .optional()
            .map_err(sqlite_err)?;
        Ok(found.flatten())
    }

    /// Thumbnail keys of the artists with a picture.
    pub(super) fn picture_keys(&self) -> Result<HashSet<String>, BotError> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT artist FROM artist_info WHERE picture_url IS NOT NULL")
            .map_err(sqlite_err)?;
        stmt.query_map([], |r| {
            Ok(format!("{PICTURE_KEY}{}", r.get::<_, String>(0)?))
        })
        .map_err(sqlite_err)?
        .collect::<Result<_, _>>()
        .map_err(sqlite_err)
    }

    /// Look `artist` up again in `secs` seconds (0: with the next check).
    pub fn check_artist_in(&self, artist: &str, secs: i64) -> Result<(), BotError> {
        let artist = fold(channel_artist(artist));
        if artist.is_empty() {
            return Ok(());
        }
        let after = if secs == 0 { 0 } else { unix_now() + secs };
        self.conn
            .execute(
                "INSERT INTO artist_info (artist, check_after_unix) VALUES (?1, ?2)
                 ON CONFLICT(artist) DO UPDATE SET check_after_unix = excluded.check_after_unix",
                params![artist, after],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// An artist with albums here whose turn it is to be looked up.
    pub fn artist_to_check(&self) -> Result<Option<String>, BotError> {
        let resting = self
            .conn
            .prepare_cached("SELECT artist FROM artist_info WHERE check_after_unix > ?1")
            .and_then(|mut stmt| {
                stmt.query_map(params![unix_now()], |r| r.get::<_, String>(0))?
                    .collect::<Result<HashSet<_>, _>>()
            })
            .map_err(sqlite_err)?;
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT DISTINCT artist FROM playlists
                 WHERE kind <> 0 AND artist IS NOT NULL ORDER BY artist",
            )
            .map_err(sqlite_err)?;
        let artists = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(sqlite_err)?;
        Ok(artists.filter_map(Result::ok).find(|artist| {
            let folded = fold(channel_artist(artist));
            !folded.is_empty() && !resting.contains(&folded)
        }))
    }
}

/// Thumbnail key of `artist`'s picture.
pub(super) fn picture_key(artist: &str) -> String {
    format!("{PICTURE_KEY}{}", fold(channel_artist(artist)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::library::test_support::{open, song};

    fn release(title: &str, id: &str, kind: MusicReleaseKind, year: u16) -> ResolvedRelease {
        ResolvedRelease {
            title: title.into(),
            url: format!("https://www.youtube.com/playlist?list={id}"),
            thumbnail_url: Some(format!(
                "https://yt3.googleusercontent.com/{id}{id}-_=w544-h544-l90-rj"
            )),
            info: MusicReleaseInfo {
                kind: Some(kind),
                year: Some(year),
            },
            artist: None,
        }
    }

    #[test]
    fn saved_albums_learn_their_kind_and_year() {
        use MusicReleaseKind::{Album, Ep, Single};
        let (_dir, cache) = open("release-info");
        let album = |name: &str, songs: u32| {
            let id = cache.create_playlist(name, "A").expect("create");
            let songs: Vec<_> = (0..songs).map(song).collect();
            cache.add_playlist_items(id, &songs, "A").expect("add");
            cache
                .set_playlist_kind(id, MusicPlaylistKind::Album, Some("Daft Punk"))
                .expect("file");
            id
        };
        let after_all = album("Daft Punk - Human After All", 10);
        let renamed = album("Robots", 14);
        cache
            .add_playlist_source(renamed, "https://www.youtube.com/playlist?list=D")
            .expect("source");
        let corrected = album("Daft Punk - Alive", 4);
        let said = MusicReleaseInfo {
            kind: Some(Ep),
            year: None,
        };
        cache.set_release_info(corrected, said).expect("correct");
        let unknown = album("Daft Punk - Bootleg", 9);

        let releases = [
            release("Human After All", "S", Single, 2006),
            release("Human After All", "H", Album, 2005),
            release("Discovery", "D", Album, 2001),
            release("Alive", "A", Album, 1997),
        ];
        let found = cache.learn_releases("Daft Punk - Topic", &releases);
        assert_eq!(found.expect("learn"), 3);
        let info = |id| {
            let release = cache.playlist(id).expect("read").expect("there").release;
            (release.kind, release.year)
        };
        assert_eq!(info(after_all), (Some(Album), Some(2005)));
        assert_eq!(info(renamed), (Some(Album), Some(2001)));
        assert_eq!(info(corrected), (Some(Ep), Some(1997)));
        assert_eq!(info(unknown), (None, None));
        // Their own covers, and none is made up where YouTube has none.
        let covers = |id| cache.playlist(id).expect("read").expect("there").cover_keys;
        assert_eq!(covers(after_all), [format!("album:{after_all}:HH")]);
        assert_eq!(cover_key_album(&covers(renamed)[0]), Some(renamed));
        let borrowed = covers(unknown);
        assert!(borrowed.iter().all(|key| cover_key_album(key).is_none()));
        assert_eq!(cover_key_album("artist:x"), None);
        assert_eq!(cache.learn_releases("Justice", &releases).expect("none"), 0);

        // Filed as a playlist it is no release, and it is one again when it comes back.
        let file = |kind| cache.set_playlist_kind(renamed, kind, Some("Daft Punk"));
        file(MusicPlaylistKind::Playlist).expect("out");
        assert_eq!(info(renamed), (None, None));
        file(MusicPlaylistKind::Album).expect("back");
        assert_eq!(info(renamed), (Some(Album), Some(2001)));
    }

    #[test]
    fn artists_get_a_picture_and_are_checked_in_turn() {
        let (_dir, cache) = open("artist-pictures");
        assert_eq!(cache.artist_to_check().expect("nobody"), None);
        for (name, artist) in [("One", "Air"), ("Two", "Daft Punk"), ("Three", "daft punk")] {
            let id = cache.create_playlist(name, "A").expect("create");
            cache
                .set_playlist_kind(id, MusicPlaylistKind::Album, Some(artist))
                .expect("file");
        }
        cache.create_playlist("Handmade", "A").expect("handmade");
        assert_eq!(
            cache.artist_to_check().expect("due").as_deref(),
            Some("Air")
        );
        cache.check_artist_in("Air", 60).expect("later");
        let next = cache.artist_to_check().expect("due").expect("another");
        assert!(super::super::same_artist(&next, "Daft Punk"));
        cache
            .set_artist_picture("Daft Punk - Topic", "https://yt3.ggpht.com/a")
            .expect("picture");
        assert!(cache.artist_to_check().expect("due").is_some());
        cache.check_artist_in(&next, 60).expect("later");
        assert_eq!(cache.artist_to_check().expect("all done"), None);
        cache.check_artist_in("AIR", 0).expect("again");
        assert_eq!(
            cache.artist_to_check().expect("due").as_deref(),
            Some("Air")
        );

        let lists = cache.list_playlists().expect("lists");
        let key = |name: &str| {
            let list = lists.iter().find(|l| l.name == name).expect("list");
            list.artist_key.clone()
        };
        assert_eq!(key("Two").as_deref(), Some("artist:daftpunk"));
        assert_eq!(key("Three"), key("Two"));
        assert_eq!((key("One"), key("Handmade")), (None, None));
        let artist = picture_key_artist("artist:daftpunk").expect("an artist's");
        assert_eq!(
            cache.artist_picture(artist).expect("read").as_deref(),
            Some("https://yt3.ggpht.com/a")
        );
        assert_eq!(cache.artist_picture("Air").expect("read"), None);
        assert_eq!(picture_key_artist("youtube:abc"), None);
    }

    #[test]
    fn changing_artist_picture_url_invalidates_saved_preview() {
        let (_dir, cache) = open("artist-preview-invalidation");
        cache
            .set_artist_picture("Daft Punk", "https://yt3.googleusercontent.com/old")
            .expect("set old");
        cache
            .store_preview_thumb("artist:daftpunk", 96, &[1u8; 16])
            .expect("store preview");

        // Same URL keeps the saved thumbnail.
        cache
            .set_artist_picture("Daft Punk", "https://yt3.googleusercontent.com/old")
            .expect("set same");
        assert_eq!(
            cache
                .load_preview_thumb("artist:daftpunk", 96)
                .expect("load"),
            Some(vec![1u8; 16])
        );

        // New URL clears the stale thumbnail so it is fetched again.
        cache
            .set_artist_picture("Daft Punk", "https://yt3.googleusercontent.com/new")
            .expect("set new");
        assert_eq!(
            cache
                .load_preview_thumb("artist:daftpunk", 96)
                .expect("load"),
            None
        );
    }
}
