//! Telling imported albums and discographies apart from handmade playlists, and picking the
//! covers that stand for a playlist.

use std::collections::{HashMap, HashSet};

use mumina_protocol::{MAX_PLAYLIST_COVERS, MusicPlaylistKind};
use rusqlite::{Connection, params};

use crate::BotError;
use crate::music::cache::{MusicCache, sqlite_err};
use crate::music::thumb::has_remote_cover;

/// Songs looked at per playlist when picking covers.
const COVER_CANDIDATES: usize = 40;
/// Longest artist name stored with a playlist, in characters.
const MAX_ARTIST_CHARS: usize = 200;

pub(super) const fn kind_code(kind: MusicPlaylistKind) -> i64 {
    match kind {
        MusicPlaylistKind::Playlist => 0,
        MusicPlaylistKind::Album => 1,
        MusicPlaylistKind::Discography => 2,
    }
}

pub(super) const fn kind_from_code(code: i64) -> MusicPlaylistKind {
    match code {
        1 => MusicPlaylistKind::Album,
        2 => MusicPlaylistKind::Discography,
        _ => MusicPlaylistKind::Playlist,
    }
}

/// The artist to store for `kind`: none for handmade playlists, required for the rest.
pub(super) fn clean_artist(
    kind: MusicPlaylistKind,
    artist: Option<&str>,
) -> Result<Option<String>, BotError> {
    if kind == MusicPlaylistKind::Playlist {
        return Ok(None);
    }
    let artist: String = artist
        .unwrap_or_default()
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_ARTIST_CHARS)
        .collect();
    if artist.is_empty() {
        return Err(BotError::Rejected("say which artist it is by".into()));
    }
    Ok(Some(artist))
}

/// Add the `kind` and `artist` columns. Playlists saved before they existed are sorted once by
/// [`classify`]; people can correct it with `SetPlaylistKind`.
pub(super) fn migrate(conn: &Connection) -> Result<(), BotError> {
    let columns: HashSet<String> = {
        let mut stmt = conn
            .prepare("PRAGMA table_info(playlists)")
            .map_err(sqlite_err)?;
        stmt.query_map([], |r| r.get::<_, String>(1))
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .collect()
    };
    if columns.contains("kind") {
        return Ok(());
    }
    let tx = conn.unchecked_transaction().map_err(sqlite_err)?;
    tx.execute_batch(
        "ALTER TABLE playlists ADD COLUMN kind INTEGER NOT NULL DEFAULT 0;
         ALTER TABLE playlists ADD COLUMN artist TEXT;",
    )
    .map_err(sqlite_err)?;
    let lists: Vec<(i64, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, name FROM playlists")
            .map_err(sqlite_err)?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(sqlite_err)?
            .collect::<Result<_, _>>()
            .map_err(sqlite_err)?
    };
    for (id, name) in lists {
        let uploaders: Vec<String> = {
            let mut stmt = tx
                .prepare(
                    "SELECT COALESCE(uploader, '') FROM playlist_items
                     WHERE playlist_id = ?1 ORDER BY position, id",
                )
                .map_err(sqlite_err)?;
            stmt.query_map(params![id], |r| r.get(0))
                .map_err(sqlite_err)?
                .collect::<Result<_, _>>()
                .map_err(sqlite_err)?
        };
        if let Some((kind, artist)) = classify(&name, &uploaders) {
            tx.execute(
                "UPDATE playlists SET kind = ?1, artist = ?2 WHERE id = ?3",
                params![kind_code(kind), artist, id],
            )
            .map_err(sqlite_err)?;
        }
    }
    tx.commit().map_err(sqlite_err)
}

/// What an older playlist holds, judged by its name and its songs' uploaders. The artist import
/// named albums "Artist - Album" and combined lists after the artist, so a list counts as theirs
/// only when most of its songs were uploaded by the artist its name starts with.
fn classify(name: &str, uploaders: &[String]) -> Option<(MusicPlaylistKind, String)> {
    let mut counts: HashMap<String, (usize, &str)> = HashMap::new();
    for uploader in uploaders {
        let artist = channel_artist(uploader);
        let entry = counts.entry(fold(artist)).or_insert((0, artist));
        entry.0 += 1;
    }
    let (folded, (songs, artist)) = counts.into_iter().max_by_key(|(_, (n, _))| *n)?;
    if folded.is_empty() || songs * 2 <= uploaders.len() {
        return None;
    }
    let name = name.trim();
    if fold(name) == folded {
        return Some((MusicPlaylistKind::Discography, artist.to_string()));
    }
    // "Artist - Album", or a release whose own title starts with the artist's name.
    let prefix = name
        .split([' ', ':', '(', '-', '–', '—'])
        .scan(String::new(), |sofar, word| {
            sofar.push_str(&fold(word));
            Some(sofar.clone())
        });
    let starts_with_artist = prefix.into_iter().any(|p| p == folded);
    starts_with_artist.then(|| (MusicPlaylistKind::Album, artist.to_string()))
}

/// The artist behind a YouTube channel name ("Daft Punk - Topic" is Daft Punk's music channel,
/// "Queen Official" is Queen's).
pub(super) fn channel_artist(uploader: &str) -> &str {
    let uploader = uploader.trim();
    [" - Topic", "VEVO", " Official"]
        .iter()
        .find_map(|suffix| uploader.strip_suffix(suffix))
        .unwrap_or(uploader)
        .trim()
}

/// Letters and digits only, lowercase, for comparing names.
pub(super) fn fold(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

impl MusicCache {
    /// Keys of the songs whose covers stand for playlist `id`: one for an album without a
    /// cover of its own, else the first songs by different uploaders (songs of one album share their cover).
    pub fn playlist_covers(
        &self,
        id: i64,
        kind: MusicPlaylistKind,
    ) -> Result<Vec<String>, BotError> {
        let wanted = match kind {
            MusicPlaylistKind::Album => 1,
            _ => MAX_PLAYLIST_COVERS,
        };
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT i.canonical_key, COALESCE(i.uploader, ''), t.thumb_file_name IS NOT NULL
                 FROM playlist_items i LEFT JOIN tracks t ON t.canonical_key = i.canonical_key
                 WHERE i.playlist_id = ?1 AND i.canonical_key IS NOT NULL
                 ORDER BY i.position, i.id LIMIT ?2",
            )
            .map_err(sqlite_err)?;
        let limit = i64::try_from(COVER_CANDIDATES).unwrap_or(i64::MAX);
        let songs: Vec<(String, String)> = stmt
            .query_map(params![id, limit], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, bool>(2)?,
                ))
            })
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .filter(|(key, _, saved)| *saved || has_remote_cover(key))
            .map(|(key, uploader, _)| (key, fold(channel_artist(&uploader))))
            .collect();
        let mut covers: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        for (key, uploader) in &songs {
            if covers.len() < wanted && seen.insert(uploader.as_str()) {
                covers.push(key.clone());
            }
        }
        Ok(covers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::library::test_support::{open, song};

    fn by(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_string()).collect()
    }

    #[test]
    fn imports_are_told_apart_from_handmade_playlists() {
        let album = |artist: &str| Some((MusicPlaylistKind::Album, artist.to_string()));
        let daft = by(&["Daft Punk - Topic", "Daft Punk", "Daft Punk - Topic", ""]);
        assert_eq!(classify("Daft Punk - Discovery", &daft), album("Daft Punk"));
        assert_eq!(
            classify("DAFT PUNK", &daft),
            Some((MusicPlaylistKind::Discography, "Daft Punk".into()))
        );
        assert_eq!(
            classify("Weezer (Blue Album)", &by(&["weezerVEVO", "Weezer"])).map(|c| c.0),
            Some(MusicPlaylistKind::Album)
        );
        assert_eq!(
            classify("AC/DC - Back In Black", &by(&["AC/DC"])),
            album("AC/DC")
        );
        // Handmade: other names, mixed artists, or names that only start alike.
        assert_eq!(classify("Road Trip", &daft), None);
        assert_eq!(
            classify(
                "Daft Punk - and friends",
                &by(&["Daft Punk", "Justice", "Air"])
            ),
            None
        );
        assert_eq!(classify("Airport songs", &by(&["Air", "Air"])), None);
        assert_eq!(classify("Summer - 2024", &by(&["", ""])), None);
        assert_eq!(classify("Empty", &[]), None);
    }

    #[test]
    fn old_databases_are_sorted_once() {
        let (_dir, cache) = open("kinds-migration");
        let id = cache.create_playlist("Artist - First", "A").expect("album");
        cache
            .add_playlist_items(id, &[song(1), song(2)], "A")
            .expect("add");
        let mine = cache.create_playlist("Mine", "A").expect("handmade");
        cache
            .conn
            .execute_batch(
                "ALTER TABLE playlists DROP COLUMN kind; ALTER TABLE playlists DROP COLUMN artist;",
            )
            .expect("an older schema");
        migrate(&cache.conn).expect("migrate");
        let row = |id| cache.playlist(id).expect("read").expect("exists");
        assert_eq!(row(id).kind, MusicPlaylistKind::Album);
        assert_eq!(row(id).artist.as_deref(), Some("Artist"));
        assert_eq!(row(mine).kind, MusicPlaylistKind::Playlist);
        // A correction survives the next start.
        cache
            .set_playlist_kind(id, MusicPlaylistKind::Playlist, Some("ignored"))
            .expect("refile");
        migrate(&cache.conn).expect("again");
        assert_eq!(row(id).kind, MusicPlaylistKind::Playlist);
        assert_eq!(row(id).artist, None);
        assert!(
            cache
                .set_playlist_kind(id, MusicPlaylistKind::Album, Some("  "))
                .is_err()
        );
    }

    #[test]
    fn covers_come_from_different_artists() {
        let (_dir, cache) = open("covers");
        let id = cache.create_playlist("Mix", "A").expect("create");
        let songs: Vec<_> = (0..8)
            .map(|n| {
                let mut s = song(n);
                s.canonical_key = Some(format!("youtube:video-id-0{n}"));
                s.uploader = Some(format!("Artist {}", n / 2));
                s
            })
            .collect();
        cache.add_playlist_items(id, &songs, "A").expect("add");
        let covers = |kind| cache.playlist_covers(id, kind).expect("covers");
        assert_eq!(
            covers(MusicPlaylistKind::Playlist),
            [0, 2, 4, 6].map(|n| format!("youtube:video-id-0{n}"))
        );
        assert_eq!(covers(MusicPlaylistKind::Album), ["youtube:video-id-00"]);
    }
}
