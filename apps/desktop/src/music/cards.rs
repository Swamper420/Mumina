//! What the bot's saved playlists become: handmade playlists on one side, artists with their
//! releases on the other. Pure, unit-tested.

use std::cmp::Reverse;

use mumina_protocol::{
    MusicPlaylistKind, MusicPlaylistSummary, MusicReleaseKind, MusicSource, MusicTrack,
};

use super::rows;
use crate::{MusicCard, MusicSection};

/// `MusicCard.kind` of an artist.
pub const ARTIST: i32 = 3;
/// `MusicCard.kind` of what was found on YouTube Music.
pub const ONLINE_ALBUM: i32 = 4;
pub const ONLINE_ARTIST: i32 = 5;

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

/// Kinds of release, in the order they are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shelf {
    Album,
    Ep,
    Single,
    Discography,
}

impl Shelf {
    #[must_use]
    pub fn of(p: &MusicPlaylistSummary) -> Self {
        if p.kind == MusicPlaylistKind::Discography {
            Self::Discography
        } else {
            p.release.kind_or_guess(p.track_count).into()
        }
    }

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Album => "Albums",
            Self::Ep => "EPs",
            Self::Single => "Singles",
            Self::Discography => "Discographies",
        }
    }

    /// One of them, in a sentence.
    #[must_use]
    pub const fn noun(self) -> &'static str {
        match self {
            Self::Album => "album",
            Self::Ep => "EP",
            Self::Single => "single",
            Self::Discography => "discography",
        }
    }

    fn counted(self, n: usize) -> String {
        match (self, n) {
            (_, 1) => format!("1 {}", self.noun()),
            (Self::Discography, _) => format!("{n} discographies"),
            _ => format!("{n} {}s", self.noun()),
        }
    }
}

impl From<MusicReleaseKind> for Shelf {
    fn from(kind: MusicReleaseKind) -> Self {
        match kind {
            MusicReleaseKind::Album => Self::Album,
            MusicReleaseKind::Ep => Self::Ep,
            MusicReleaseKind::Single => Self::Single,
        }
    }
}

/// The headings of `lists`, which are in shelf order: none when all are albums.
#[must_use]
pub fn sections(lists: &[&MusicPlaylistSummary]) -> Vec<MusicSection> {
    let mut out: Vec<(Shelf, i32)> = Vec::new();
    for p in lists {
        let shelf = Shelf::of(p);
        match out.last_mut() {
            Some((last, count)) if *last == shelf => *count += 1,
            _ => out.push((shelf, 1)),
        }
    }
    if matches!(out[..], [(Shelf::Album, _)]) {
        return Vec::new();
    }
    out.into_iter()
        .map(|(shelf, count)| MusicSection {
            title: shelf.title().into(),
            count,
        })
        .collect()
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
            .sort_by_cached_key(|p| (Shelf::of(p), newest(p), p.title().to_lowercase()));
    }
    out.sort_by_cached_key(|a| a.name.to_lowercase());
    out
}

/// Sorts by year, the latest first and unknown ones last.
fn newest(p: &MusicPlaylistSummary) -> Reverse<Option<u16>> {
    Reverse(p.release.year)
}

/// Releases whose name or artist holds `query`, kind by kind, by title or the latest first.
#[must_use]
pub fn pick_releases<'a>(
    lists: impl Iterator<Item = &'a MusicPlaylistSummary>,
    query: &str,
    by_year: bool,
) -> Vec<&'a MusicPlaylistSummary> {
    let mut out = pick(lists.filter(|p| !is_handmade(p)), query, false);
    // Stable: titles stay in order.
    out.sort_by_key(|p| (Shelf::of(p), by_year.then(|| newest(p))));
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

    /// What `sources` plays.
    fn counted(&self) -> Vec<&MusicPlaylistSummary> {
        let albums: Vec<_> = self.albums().collect();
        if albums.is_empty() {
            self.lists.iter().collect()
        } else {
            albums
        }
    }

    fn songs(&self) -> String {
        rows::songs(self.counted().iter().map(|p| p.track_count).sum())
    }

    /// "11 albums · 1 EP · 25 singles · 190 songs".
    #[must_use]
    pub fn facts(&self) -> String {
        let shelves = [Shelf::Album, Shelf::Ep, Shelf::Single, Shelf::Discography];
        let mut facts: Vec<String> = shelves
            .into_iter()
            .map(|s| (s, self.lists.iter().filter(|p| Shelf::of(p) == s).count()))
            .filter(|(_, n)| *n > 0)
            .map(|(s, n)| s.counted(n))
            .collect();
        facts.push(self.songs());
        facts.join(" · ")
    }

    /// Their picture, else the covers of their albums.
    #[must_use]
    pub fn card(&self) -> MusicCard {
        let counted = self.counted();
        let first = counted.first().map_or(Shelf::Album, |p| Shelf::of(p));
        // A small card names the kind that matters most.
        let same = counted.iter().filter(|p| Shelf::of(p) == first).count();
        let detail = format!("{} · {}", first.counted(same), self.songs());
        if let Some(picture) = self.lists.iter().find_map(|p| p.artist_key.as_ref()) {
            return card(-1, &self.name, detail, ARTIST, &[picture]);
        }
        // One cover per album, so an artist does not look like their first album.
        let mut keys: Vec<&String> = counted
            .iter()
            .filter_map(|p| p.cover_keys.first())
            .collect();
        if keys.len() < 4 {
            keys.extend(counted.iter().flat_map(|p| p.cover_keys.iter().skip(1)));
        }
        card(-1, &self.name, detail, ARTIST, &keys)
    }
}

/// `by`: show whose release it is instead of its length.
#[must_use]
pub fn list_card(p: &MusicPlaylistSummary, by: bool) -> MusicCard {
    let kind = match p.kind {
        MusicPlaylistKind::Playlist => 0,
        MusicPlaylistKind::Album => 1,
        MusicPlaylistKind::Discography => 2,
    };
    let shelf = Shelf::of(p);
    let year = p.release.year.map(|y| y.to_string());
    let detail = match (by && kind != 0, year) {
        (true, year) => {
            let mut parts = vec![owner(p).to_string()];
            if matches!(shelf, Shelf::Ep | Shelf::Single) {
                parts.push(shelf.noun().into());
            }
            parts.extend(year);
            parts.join(" · ")
        }
        (false, Some(year)) => format!("{year} · {}", rows::songs(p.track_count)),
        (false, None) => rows::playlist_detail(p),
    };
    let keys: Vec<&String> = p.cover_keys.iter().collect();
    // An album has one cover, whatever its songs carry.
    let keys = if kind == 1 {
        &keys[..keys.len().min(1)]
    } else {
        &keys[..]
    };
    MusicCard {
        release: match shelf {
            Shelf::Ep if kind == 1 => 1,
            Shelf::Single if kind == 1 => 2,
            _ => 0,
        },
        ..card(rows::to_int(p.id), p.title(), detail, kind, keys)
    }
}

pub(super) fn card(id: i32, title: &str, detail: String, kind: i32, keys: &[&String]) -> MusicCard {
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
        out.sort_by_key(|p| Reverse(p.updated_at_unix_ms));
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
    use mumina_protocol::MusicReleaseInfo;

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
            release: MusicReleaseInfo::default(),
            artist_key: None,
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
    fn releases_are_shelved_by_kind_with_the_newest_first() {
        let album = |id, title: &str, songs, year| MusicPlaylistSummary {
            track_count: songs,
            release: MusicReleaseInfo { kind: None, year },
            ..list(id, title, MusicPlaylistKind::Album, "Muse")
        };
        let mut lists = [
            album(1, "Absolution", 14, Some(2003)),
            album(2, "Drones", 12, Some(2015)),
            album(3, "Bootleg", 11, None),
            album(4, "Uno", 2, Some(1999)),
            album(5, "Dead Star", 5, Some(2002)),
            album(6, "Black Holes", 11, Some(2006)),
            album(7, "Isolated System", 9, Some(2016)),
            list(8, "Muse", MusicPlaylistKind::Discography, "Muse"),
        ];
        // Known better than its length suggests.
        lists[6].release.kind = Some(MusicReleaseKind::Single);
        let ids = |lists: &[&MusicPlaylistSummary]| lists.iter().map(|p| p.id).collect::<Vec<_>>();
        let all = artists(&lists);
        let muse = &all[0];
        let page: Vec<_> = muse.lists.iter().collect();
        assert_eq!(ids(&page), [2, 6, 1, 3, 5, 7, 4, 8]);
        let heads: Vec<_> = sections(&page)
            .into_iter()
            .map(|s| (s.title.to_string(), s.count))
            .collect();
        let wanted = [
            ("Albums", 4),
            ("EPs", 1),
            ("Singles", 2),
            ("Discographies", 1),
        ];
        assert_eq!(heads, wanted.map(|(t, n)| (t.to_string(), n)));
        assert!(sections(&page[..4]).is_empty(), "nothing but albums");
        assert_eq!(sections(&page[5..7]).len(), 1);
        assert_eq!(
            muse.facts(),
            "4 albums · 1 EP · 2 singles · 1 discography · 64 songs"
        );
        assert_eq!(muse.card().detail, "4 albums · 64 songs");

        let picked = |by_year| ids(&pick_releases(lists.iter(), "", by_year));
        assert_eq!(picked(false), [1, 6, 3, 2, 5, 7, 4, 8]);
        assert_eq!(picked(true), [2, 6, 1, 3, 5, 7, 4, 8]);

        let detail = |i: usize, by| list_card(&lists[i], by).detail.to_string();
        assert_eq!(detail(0, false), "2003 · 14 songs");
        assert_eq!(detail(2, false), "11 songs");
        assert_eq!(detail(0, true), "Muse · 2003");
        assert_eq!(detail(4, true), "Muse · EP · 2002");
        let kinds = lists.iter().map(|p| list_card(p, false).release);
        assert_eq!(kinds.collect::<Vec<_>>(), [0, 0, 0, 2, 1, 0, 2, 0]);
    }

    #[test]
    fn artists_show_their_channel_picture() {
        let mut lists = [
            list(1, "Muse - Showbiz", MusicPlaylistKind::Album, "Muse"),
            list(2, "Muse - Drones", MusicPlaylistKind::Album, "Muse"),
        ];
        assert_eq!(artists(&lists)[0].card().covers, 4);
        lists[1].artist_key = Some("artist:muse".into());
        let card = artists(&lists)[0].card();
        assert_eq!((card.covers, card.key_a.as_str()), (1, "artist:muse"));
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
