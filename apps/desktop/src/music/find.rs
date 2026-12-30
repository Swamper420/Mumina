//! Searching the bot's artists, albums and playlists from the top box, best match first. Songs
//! are searched by the bot with the same matcher. Pure, unit-tested.

use mumina_protocol::search::match_token;
use mumina_protocol::{MusicPlaylistKind, MusicPlaylistSummary};

use super::cards::Artist;

/// What a search found, in the order to show it.
#[derive(Debug, Default)]
pub struct Found<'a> {
    pub artists: Vec<&'a Artist>,
    pub albums: Vec<&'a MusicPlaylistSummary>,
    pub playlists: Vec<&'a MusicPlaylistSummary>,
}

/// How well every word of the query fits `name` or (less) `other`.
fn score(tokens: &[Vec<char>], name: &str, other: &str) -> Option<i32> {
    let mut total = 0;
    for token in tokens {
        let by_name = match_token(name, token).map(|s| s * 2);
        total += by_name.max(match_token(other, token))?;
    }
    let whole: String = tokens
        .iter()
        .map(|t| t.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ");
    let name = name.to_lowercase();
    if name == whole {
        total += 400;
    } else if name.starts_with(&whole) {
        total += 100;
    }
    Some(total)
}

fn best<'a, T>(
    items: impl Iterator<Item = &'a T>,
    score: impl Fn(&T) -> Option<i32>,
    name: impl Fn(&T) -> String,
) -> Vec<&'a T> {
    let mut found: Vec<_> = items
        .filter_map(|item| Some((std::cmp::Reverse(score(item)?), name(item), item)))
        .collect();
    found.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    found.into_iter().map(|(_, _, item)| item).collect()
}

#[must_use]
pub fn find<'a>(
    query: &str,
    artists: &'a [Artist],
    lists: &'a [MusicPlaylistSummary],
) -> Found<'a> {
    let tokens: Vec<Vec<char>> = query
        .to_lowercase()
        .split_whitespace()
        .map(|t| t.chars().collect())
        .collect();
    if tokens.is_empty() {
        return Found::default();
    }
    let by_kind = |handmade: bool| {
        best(
            lists
                .iter()
                .filter(move |p| (p.kind == MusicPlaylistKind::Playlist) == handmade),
            |p| score(&tokens, p.title(), p.artist.as_deref().unwrap_or_default()),
            |p| p.title().to_lowercase(),
        )
    };
    Found {
        artists: best(
            artists.iter(),
            |a| score(&tokens, &a.name, ""),
            |a| a.name.to_lowercase(),
        ),
        albums: by_kind(false),
        playlists: by_kind(true),
    }
}

#[cfg(test)]
mod tests {
    use super::super::cards;
    use super::*;

    fn list(name: &str, artist: Option<&str>) -> MusicPlaylistSummary {
        MusicPlaylistSummary {
            id: 0,
            name: name.into(),
            created_by: String::new(),
            track_count: 1,
            total_duration_ms: 0,
            updated_at_unix_ms: 0,
            kind: match artist {
                Some(_) => MusicPlaylistKind::Album,
                None => MusicPlaylistKind::Playlist,
            },
            artist: artist.map(Into::into),
            cover_keys: Vec::new(),
            release: Default::default(),
            artist_key: None,
        }
    }

    #[test]
    fn the_best_match_of_every_kind_comes_first() {
        let lists = [
            list("Muse - The Resistance", Some("Muse")),
            list("Muse - Absolution", Some("Muse")),
            list("The Band - Muse Tales", Some("The Band")),
            list("amusement park", None),
            list("Muse", None),
            list("Cooking", None),
        ];
        let artists = cards::artists(&lists);
        let titles = |query: &str| {
            let found = find(query, &artists, &lists);
            (
                found.artists.iter().map(|a| a.name.clone()).collect(),
                found.albums.iter().map(|p| p.title().to_string()).collect(),
                found.playlists.iter().map(|p| p.name.clone()).collect(),
            )
        };
        let (a, b, c): (Vec<_>, Vec<_>, Vec<_>) = titles("Muse");
        assert_eq!(a, ["Muse"]);
        assert_eq!(b, ["Muse Tales", "Absolution", "The Resistance"]);
        assert_eq!(c, ["Muse", "amusement park"]);
        // Every word has to fit, in the title or the artist; one typo is fine.
        let (a, b, c) = titles("muse resistence");
        assert_eq!(
            (a.len(), b.as_slice(), c.len()),
            (0, &["The Resistance".to_string()][..], 0)
        );
        let (a, b, c) = titles("  ");
        assert_eq!((a.len(), b.len(), c.len()), (0, 0, 0));
    }
}
