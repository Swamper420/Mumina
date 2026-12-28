//! Library pages: cached tracks plus uncached playlist songs, fuzzy-searched and sorted.

use std::cmp::Ordering;
use std::collections::HashSet;

use mumina_protocol::MusicLibrarySort;
use mumina_protocol::search::match_token;

use super::{LibraryPage, LibraryRow, SavedSong};
use crate::BotError;
use crate::music::cache::{CachedTrack, MusicCache, sqlite_err};

const LIBRARY_COLUMNS: &str = "id, canonical_key, source_url, title, uploader, duration_ms,
     file_name, file_size_bytes, play_count, thumb_file_name, gain_db, last_played_at_unix,
     added_at_unix";

/// Score a song against whitespace-separated lowercased `tokens` using multi-token fuzzy matching.
/// Every token must match at least one of title, artist, playlist name, or link.
fn fuzzy_score_song(
    title: &str,
    uploader: Option<&str>,
    source_url: &str,
    playlist_name: Option<&str>,
    tokens: &[Vec<char>],
) -> Option<i32> {
    let mut total = 0i32;
    for token in tokens {
        let mut best: Option<i32> = None;
        if let Some(s) = match_token(title, token) {
            best = Some(best.map_or(s + 20, |b| b.max(s + 20)));
        }
        if let Some(artist) = uploader
            && let Some(s) = match_token(artist, token)
        {
            best = Some(best.map_or(s + 10, |b| b.max(s + 10)));
        }
        if let Some(pl) = playlist_name
            && let Some(s) = match_token(pl, token)
        {
            best = Some(best.map_or(s, |b| b.max(s)));
        }
        if let Some(s) = match_token(source_url, token) {
            best = Some(best.map_or(s, |b| b.max(s)));
        }
        total = total.saturating_add(best?);
    }
    Some(total)
}

struct LibraryCandidate {
    row: LibraryRow,
    score: i32,
    cached: bool,
    play_count: u64,
    size_bytes: u64,
    last_played_unix: i64,
    added_at_unix: i64,
    title_lower: String,
    sort_id: i64,
}

impl MusicCache {
    /// One page of library songs (cached tracks plus uncached playlist items) matching `query`
    /// with multi-token fuzzy search, ordered by relevance (when searching) and `sort`.
    pub fn library_page(
        &self,
        query: &str,
        sort: MusicLibrarySort,
        offset: u32,
        limit: u16,
    ) -> Result<LibraryPage, BotError> {
        let tokens: Vec<Vec<char>> = query
            .to_lowercase()
            .split_whitespace()
            .map(|t| t.chars().collect())
            .collect();
        let searching = !tokens.is_empty();

        let cached_raw: Vec<(CachedTrack, i64, i64)> = {
            let mut stmt = self
                .conn
                .prepare(&format!("SELECT {LIBRARY_COLUMNS} FROM tracks"))
                .map_err(sqlite_err)?;
            stmt.query_map([], |r| {
                Ok((
                    self.row_to_track(r)?,
                    r.get::<_, i64>(11)?,
                    r.get::<_, i64>(12)?,
                ))
            })
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .collect()
        };

        let mut seen_keys = HashSet::with_capacity(cached_raw.len());
        let mut seen_urls = HashSet::with_capacity(cached_raw.len());
        let mut candidates = Vec::with_capacity(cached_raw.len());

        for (track, last_played_unix, added_at_unix) in cached_raw {
            seen_keys.insert(track.canonical_key.clone());
            seen_urls.insert(track.source_url.clone());
            let score = if searching {
                let Some(s) = fuzzy_score_song(
                    &track.title,
                    track.uploader.as_deref(),
                    &track.source_url,
                    None,
                    &tokens,
                ) else {
                    continue;
                };
                s
            } else {
                0
            };
            let play_count = track.play_count;
            let size_bytes = track.file_size_bytes;
            let title_lower = track.title.to_lowercase();
            let sort_id = track.id;
            candidates.push(LibraryCandidate {
                row: LibraryRow::Cached {
                    track,
                    last_played_unix_ms: last_played_unix.saturating_mul(1000),
                },
                score,
                cached: true,
                play_count,
                size_bytes,
                last_played_unix,
                added_at_unix,
                title_lower,
                sort_id,
            });
        }

        // Also include deduplicated uncached songs from saved playlists.
        let playlist_raw: Vec<(i64, SavedSong, String)> = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT i.id, i.canonical_key, i.source_url, i.title, i.uploader,
                            i.duration_ms, p.name
                     FROM playlist_items i
                     JOIN playlists p ON p.id = i.playlist_id
                     ORDER BY i.id DESC",
                )
                .map_err(sqlite_err)?;
            stmt.query_map([], |r| {
                Ok((r.get(0)?, SavedSong::from_row(r, 1)?, r.get(6)?))
            })
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .collect()
        };

        for (item_id, song, playlist_name) in playlist_raw {
            let already_seen = song
                .canonical_key
                .as_ref()
                .is_some_and(|k| seen_keys.contains(k))
                || seen_urls.contains(&song.source_url);
            if already_seen {
                continue;
            }
            if let Some(k) = &song.canonical_key {
                seen_keys.insert(k.clone());
            }
            seen_urls.insert(song.source_url.clone());

            let score = if searching {
                let Some(s) = fuzzy_score_song(
                    &song.title,
                    song.uploader.as_deref(),
                    &song.source_url,
                    Some(&playlist_name),
                    &tokens,
                ) else {
                    continue;
                };
                s
            } else {
                0
            };
            let title_lower = song.title.to_lowercase();
            candidates.push(LibraryCandidate {
                row: LibraryRow::PlaylistItem { item_id, song },
                score,
                cached: false,
                play_count: 0,
                size_bytes: 0,
                last_played_unix: 0,
                added_at_unix: 0,
                title_lower,
                sort_id: -item_id,
            });
        }

        candidates.sort_by(|a, b| {
            let by_score = if searching {
                b.score.cmp(&a.score).then_with(|| b.cached.cmp(&a.cached))
            } else {
                Ordering::Equal
            };
            by_score.then_with(|| match sort {
                MusicLibrarySort::Recent => b
                    .last_played_unix
                    .cmp(&a.last_played_unix)
                    .then_with(|| b.cached.cmp(&a.cached))
                    .then_with(|| b.sort_id.cmp(&a.sort_id)),
                MusicLibrarySort::MostPlayed => b
                    .play_count
                    .cmp(&a.play_count)
                    .then_with(|| b.last_played_unix.cmp(&a.last_played_unix))
                    .then_with(|| b.cached.cmp(&a.cached))
                    .then_with(|| b.sort_id.cmp(&a.sort_id)),
                MusicLibrarySort::Title => a
                    .title_lower
                    .cmp(&b.title_lower)
                    .then_with(|| a.sort_id.cmp(&b.sort_id)),
                MusicLibrarySort::Added => b
                    .added_at_unix
                    .cmp(&a.added_at_unix)
                    .then_with(|| b.cached.cmp(&a.cached))
                    .then_with(|| b.sort_id.cmp(&a.sort_id)),
            })
        });

        let total = u32::try_from(candidates.len()).unwrap_or(u32::MAX);
        let total_bytes: u64 = candidates
            .iter()
            .fold(0u64, |acc, c| acc.saturating_add(c.size_bytes));

        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let take = usize::from(limit.max(1));
        let mut rows = Vec::new();
        for cand in candidates.into_iter().skip(start).take(take) {
            match cand.row {
                LibraryRow::Cached {
                    track,
                    last_played_unix_ms,
                } => {
                    if let Some(track) = self.verify_or_prune(Some(track))? {
                        rows.push(LibraryRow::Cached {
                            track,
                            last_played_unix_ms,
                        });
                    }
                }
                other @ LibraryRow::PlaylistItem { .. } => rows.push(other),
            }
        }
        Ok(LibraryPage {
            rows,
            total,
            total_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::library::test_support::open;

    #[test]
    fn library_fuzzy_search_includes_uncached_playlist_items() {
        let (_dir, cache) = open("library-fuzzy");
        let pl = cache.create_playlist("Synthwave", "Alice").expect("create");
        let uncached_a = SavedSong {
            canonical_key: Some("youtube:uncached1".into()),
            source_url: "https://youtu.be/uncached1".into(),
            title: "Midnight City".into(),
            uploader: Some("M83".into()),
            duration_ms: Some(244_000),
        };
        let uncached_b = SavedSong {
            canonical_key: Some("youtube:uncached2".into()),
            source_url: "https://youtu.be/uncached2".into(),
            title: "Nightcall".into(),
            uploader: Some("Kavinsky".into()),
            duration_ms: Some(258_000),
        };
        // Duplicate of uncached_a in another playlist should only appear once in library.
        let pl2 = cache.create_playlist("Favorites", "Bob").expect("create 2");
        cache
            .add_playlist_items(pl, &[uncached_a.clone(), uncached_b], "Alice")
            .expect("add");
        cache
            .add_playlist_items(pl2, &[uncached_a], "Bob")
            .expect("add dup");

        // Empty query returns both unique uncached playlist items.
        let all = cache
            .library_page("", MusicLibrarySort::Title, 0, 10)
            .expect("all");
        assert_eq!(all.total, 2);
        assert_eq!(all.rows.len(), 2);

        // Fuzzy typo query ("mdnght" / "midnght") matches "Midnight City".
        let typo = cache
            .library_page("midnght m83", MusicLibrarySort::Recent, 0, 10)
            .expect("typo");
        assert_eq!(typo.total, 1);
        match &typo.rows[0] {
            LibraryRow::PlaylistItem { item_id, song } => {
                assert_eq!(song.title, "Midnight City");
                let fetched = cache
                    .playlist_item_by_id(*item_id)
                    .expect("lookup")
                    .expect("present");
                assert_eq!(fetched.song.title, "Midnight City");
            }
            LibraryRow::Cached { .. } => panic!("expected uncached playlist item"),
        }

        // Subsequence / playlist name query also matches.
        let by_pl = cache
            .library_page("synthwave kavnsky", MusicLibrarySort::Recent, 0, 10)
            .expect("playlist + artist typo");
        assert_eq!(by_pl.total, 1);

        // Non-matching query returns empty.
        let none = cache
            .library_page("50% zebra", MusicLibrarySort::Title, 0, 10)
            .expect("none");
        assert_eq!(none.total, 0);
        assert!(none.rows.is_empty());
    }
}
