//! What the bot's saved playlists become: handmade playlists on one side, artists with their
//! albums on the other. Pure, unit-tested.

use mumina_protocol::{MusicPlaylistKind, MusicPlaylistSummary, MusicSource, MusicTrack};

use super::rows;
use crate::MusicCard;

/// `MusicCard.kind` of an artist.
pub const ARTIST: i32 = 3;

/// Everything the bot has by one artist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artist {
    pub name: String,
    pub lists: Vec<MusicPlaylistSummary>,
}

/// YouTube's generated channels are called "Artist - Topic".
#[must_use]
pub fn clean_artist(name: &str) -> &str {
    const SUFFIX: &str = " - Topic";
    let name = name.trim();
    let at = name.len().saturating_sub(SUFFIX.len());
    match name.split_at_checked(at) {
        Some((artist, end)) if end.eq_ignore_ascii_case(SUFFIX) => artist.trim_end(),
        _ => name,
    }
}

fn same(a: &str, b: &str) -> bool {
    clean_artist(a).to_lowercase() == clean_artist(b).to_lowercase()
}

#[must_use]
pub fn is_handmade(p: &MusicPlaylistSummary) -> bool {
    p.kind == MusicPlaylistKind::Playlist
}

fn owner(p: &MusicPlaylistSummary) -> &str {
    let name = clean_artist(p.artist.as_deref().unwrap_or_default());
    if name.is_empty() {
        "Unknown artist"
    } else {
        name
    }
}

/// Albums and discographies by artist, whatever the case of the name, in name order.
#[must_use]
pub fn artists(lists: &[MusicPlaylistSummary]) -> Vec<Artist> {
    let mut out: Vec<Artist> = Vec::new();
    for p in lists.iter().filter(|p| !is_handmade(p)) {
        match out.iter_mut().find(|a| same(&a.name, owner(p))) {
            Some(artist) => artist.lists.push(p.clone()),
            None => out.push(Artist {
                name: owner(p).to_string(),
                lists: vec![p.clone()],
            }),
        }
    }
    for artist in &mut out {
        artist
            .lists
            .sort_by_cached_key(|p| (p.kind as u8, p.title().to_lowercase()));
    }
    out.sort_by_cached_key(|a| a.name.to_lowercase());
    out
}

#[must_use]
pub fn find_artist<'a>(artists: &'a [Artist], name: &str) -> Option<&'a Artist> {
    artists
        .iter()
        .find(|a| !name.trim().is_empty() && same(&a.name, name))
}

/// The artist of `track` when we have albums of theirs.
#[must_use]
pub fn library_artist(artists: &[Artist], track: Option<&MusicTrack>) -> String {
    track
        .and_then(|t| t.artist.as_deref())
        .and_then(|name| find_artist(artists, name))
        .map(|a| a.name.clone())
        .unwrap_or_default()
}

impl Artist {
    fn albums(&self) -> impl Iterator<Item = &MusicPlaylistSummary> {
        self.lists
            .iter()
            .filter(|p| p.kind == MusicPlaylistKind::Album)
    }

    /// Everything by them once: a discography repeats the albums, so it counts only alone.
    #[must_use]
    pub fn sources(&self) -> Vec<MusicSource> {
        let some = |p: &MusicPlaylistSummary| MusicSource::Playlist { playlist_id: p.id };
        let albums: Vec<_> = self.albums().map(some).collect();
        if albums.is_empty() {
            self.lists.iter().map(some).collect()
        } else {
            albums
        }
    }

    #[must_use]
    pub fn card(&self) -> MusicCard {
        let albums = self.albums().count();
        let counted: Vec<_> = if albums > 0 {
            self.albums().collect()
        } else {
            self.lists.iter().collect()
        };
        let songs = counted.iter().map(|p| p.track_count).sum();
        let what = match albums {
            0 => "Discography".to_string(),
            1 => "1 album".to_string(),
            n => format!("{n} albums"),
        };
        // One cover per album, so an artist does not look like their first album.
        let mut keys: Vec<&String> = counted
            .iter()
            .filter_map(|p| p.cover_keys.first())
            .collect();
        if keys.len() < 4 {
            keys.extend(counted.iter().flat_map(|p| p.cover_keys.iter().skip(1)));
        }
        card(
            -1,
            &self.name,
            format!("{what} · {}", rows::songs(songs)),
            ARTIST,
            &keys,
        )
    }
}

/// `by`: show whose album it is instead of its length.
#[must_use]
pub fn list_card(p: &MusicPlaylistSummary, by: bool) -> MusicCard {
    let kind = match p.kind {
        MusicPlaylistKind::Playlist => 0,
        MusicPlaylistKind::Album => 1,
        MusicPlaylistKind::Discography => 2,
    };
    let detail = if by && kind != 0 {
        owner(p).to_string()
    } else {
        rows::playlist_detail(p)
    };
    let keys: Vec<&String> = p.cover_keys.iter().collect();
    // An album has one cover, whatever its songs carry.
    let keys = if kind == 1 {
        &keys[..keys.len().min(1)]
    } else {
        &keys[..]
    };
    card(rows::to_int(p.id), p.title(), detail, kind, keys)
}

fn card(id: i32, title: &str, detail: String, kind: i32, keys: &[&String]) -> MusicCard {
    let mut unique: Vec<&String> = Vec::new();
    for key in keys {
        if !unique.contains(key) {
            unique.push(key);
        }
    }
    let key = |i: usize| unique.get(i).map(|k| k.as_str().into()).unwrap_or_default();
    MusicCard {
        id,
        title: title.into(),
        detail: detail.into(),
        kind,
        covers: match unique.len() {
            0 => 0,
            1..=3 => 1,
            _ => 4,
        },
        initial: title
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "♪".into())
            .into(),
        tone: tone(title),
        key_a: key(0),
        key_b: key(1),
        key_c: key(2),
        key_d: key(3),
        ..MusicCard::default()
    }
}

/// A steady, muted colour for a name.
fn tone(name: &str) -> slint::Color {
    let hash = name.bytes().fold(2_166_136_261_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    slint::Color::from_hsva((hash % 360) as f32, 0.42, 0.46, 1.0)
}

/// Lists whose name or artist holds `query`, by title or (`recent`) last change.
#[must_use]
pub fn pick<'a>(
    lists: impl Iterator<Item = &'a MusicPlaylistSummary>,
    query: &str,
    recent: bool,
) -> Vec<&'a MusicPlaylistSummary> {
    let query = query.trim().to_lowercase();
    let mut out: Vec<_> = lists
        .filter(|p| {
            p.name.to_lowercase().contains(&query)
                || p.artist
                    .as_deref()
                    .is_some_and(|a| a.to_lowercase().contains(&query))
        })
        .collect();
    out.sort_by_cached_key(|p| p.title().to_lowercase());
    if recent {
        out.sort_by_key(|p| std::cmp::Reverse(p.updated_at_unix_ms));
    }
    out
}

/// The artist a playlist called "Artist - Title" is probably by.
#[must_use]
pub fn guess_artist(p: &MusicPlaylistSummary) -> String {
    p.artist.clone().unwrap_or_else(|| {
        p.name
            .split_once(" - ")
            .map(|(artist, _)| artist.trim().to_string())
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(id: i64, name: &str, kind: MusicPlaylistKind, artist: &str) -> MusicPlaylistSummary {
        MusicPlaylistSummary {
            id,
            name: name.into(),
            created_by: String::new(),
            track_count: 10,
            total_duration_ms: 0,
            updated_at_unix_ms: id,
            kind,
            artist: (!artist.is_empty()).then(|| artist.to_string()),
            cover_keys: vec![format!("c{id}"), format!("d{id}")],
        }
    }

    #[test]
    fn albums_gather_under_their_artist_and_playlists_stay_out() {
        use MusicPlaylistKind::{Album, Discography, Playlist};
        let lists = [
            list(1, "Friday", Playlist, ""),
            list(2, "Muse - Showbiz", Album, "Muse"),
            list(3, "muse - Absolution", Album, "MUSE - Topic"),
            list(4, "Muse", Discography, "Muse"),
            list(5, "ABBA", Discography, "ABBA"),
        ];
        let all = artists(&lists);
        let names: Vec<_> = all.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["ABBA", "Muse"]);
        let titles: Vec<_> = all[1]
            .lists
            .iter()
            .map(MusicPlaylistSummary::title)
            .collect();
        assert_eq!(titles, ["muse - Absolution", "Showbiz", "Muse"]);
        // Playing an artist does not play the albums and the discography.
        let ids = |a: &Artist| -> Vec<i64> {
            a.sources()
                .iter()
                .map(|s| match s {
                    MusicSource::Playlist { playlist_id } => *playlist_id,
                    _ => unreachable!(),
                })
                .collect()
        };
        assert_eq!(ids(&all[1]), [3, 2]);
        assert_eq!(ids(&all[0]), [5]);
        let card = all[1].card();
        assert_eq!(card.detail, "2 albums · 20 songs");
        assert_eq!((card.covers, card.key_a.as_str()), (4, "c3"));
        assert_eq!(find_artist(&all, "muse - topic").unwrap().name, "Muse");
        assert!(find_artist(&all, " ").is_none());
    }

    #[test]
    fn cards_show_what_there_is() {
        let mut p = list(9, "♥ late night", MusicPlaylistKind::Playlist, "");
        p.cover_keys = vec!["a".into(), "b".into(), "a".into()];
        let card = list_card(&p, false);
        assert_eq!((card.covers, card.initial.as_str()), (1, "L"));
        p.cover_keys = ["a", "b", "c", "d"].map(String::from).to_vec();
        assert_eq!(list_card(&p, false).covers, 4);
        p.cover_keys.clear();
        assert_eq!(list_card(&p, false).covers, 0);
        let album = list(2, "Muse - Showbiz", MusicPlaylistKind::Album, "Muse");
        let card = list_card(&album, true);
        assert_eq!(
            (card.title.as_str(), card.detail.as_str()),
            ("Showbiz", "Muse")
        );
        assert_eq!((card.covers, card.kind), (1, 1));
    }

    #[test]
    fn playlists_sort_and_filter() {
        let lists = [
            list(1, "beta", MusicPlaylistKind::Playlist, ""),
            list(2, "Alpha", MusicPlaylistKind::Playlist, ""),
        ];
        let ids = |query, recent| -> Vec<i64> {
            pick(lists.iter(), query, recent)
                .iter()
                .map(|p| p.id)
                .collect()
        };
        assert_eq!(ids("", false), [2, 1]);
        assert_eq!(ids("", true), [2, 1]);
        assert_eq!(ids("BET", false), [1]);
        assert_eq!(
            guess_artist(&list(1, "Muse - Showbiz", MusicPlaylistKind::Playlist, "")),
            "Muse"
        );
        assert_eq!(guess_artist(&lists[0]), "");
    }
}
