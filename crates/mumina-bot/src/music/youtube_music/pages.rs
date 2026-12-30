//! What is on YouTube Music's pages.

use mumina_protocol::{MusicReleaseInfo, MusicReleaseKind};
use serde_json::Value;

use super::{ResolvedChannel, ResolvedRelease, is_channel_id};
use crate::music::cache::make_canonical_key;
use crate::music::thumb::{MAX_THUMBNAIL_PX, is_album_cover};
use crate::music::ytdlp::{ResolvedTrack, validate_media_url};

/// Page id prefix of an artist's full list of albums, or of singles and EPs.
const DISCOGRAPHY_PREFIX: &str = "MPAD";
/// List id prefix of the playlists that are an album, EP or single.
const RELEASE_LIST_PREFIX: &str = "OLAK5uy_";
/// What stands between the facts in a line of text.
const SEPARATOR: &str = " • ";

/// An artist page's shelf of releases.
pub(super) struct Shelf {
    pub(super) releases: Vec<ResolvedRelease>,
    /// Kind of the entries that do not say theirs.
    pub(super) kind: Option<MusicReleaseKind>,
    /// Where the rest is, when the shelf does not hold everything.
    pub(super) all: Option<Value>,
}

/// Collect every value stored under `key`, at any depth, in document order.
fn collect<'a>(val: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                if k == key {
                    out.push(v);
                } else {
                    collect(v, key, out);
                }
            }
        }
        Value::Array(items) => {
            for v in items {
                collect(v, key, out);
            }
        }
        _ => {}
    }
}

fn all<'a>(val: &'a Value, key: &str) -> Vec<&'a Value> {
    let mut found = Vec::new();
    collect(val, key, &mut found);
    found
}

/// A text, which comes in pieces ("runs").
fn text_of(val: &Value) -> Option<String> {
    let runs = val.get("runs")?.as_array()?;
    let text: String = runs
        .iter()
        .filter_map(|r| r.get("text").and_then(Value::as_str))
        .collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// A search result: its title, and the facts in the line below.
fn result_texts(row: &Value) -> Option<(String, Vec<String>)> {
    let columns = row.get("flexColumns")?.as_array()?;
    let text = |i: usize| {
        columns
            .get(i)
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
            .and_then(text_of)
    };
    let facts = text(1).unwrap_or_default();
    let facts = facts.split(SEPARATOR).map(|f| f.trim().to_string());
    Some((text(0)?, facts.collect()))
}

fn largest_picture(item: &Value) -> Option<String> {
    all(item, "thumbnails")
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .max_by_key(|t| t.get("width").and_then(Value::as_u64))
        .and_then(|t| t.get("url")?.as_str())
        .map(str::to_string)
}

/// The link that plays a whole release.
fn release_url(item: &Value) -> Option<String> {
    all(item, "playlistId")
        .into_iter()
        .filter_map(Value::as_str)
        .find(|id| id.starts_with(RELEASE_LIST_PREFIX))
        .map(|id| format!("https://www.youtube.com/playlist?list={id}"))
}

/// Read facts like "Album", "Single" and "1998"; returns the others.
fn release_facts(facts: Vec<String>) -> (MusicReleaseInfo, Vec<String>) {
    let mut info = MusicReleaseInfo::default();
    let mut others = Vec::new();
    for fact in facts {
        match fact.as_str() {
            "Album" => info.kind = Some(MusicReleaseKind::Album),
            "EP" => info.kind = Some(MusicReleaseKind::Ep),
            "Single" => info.kind = Some(MusicReleaseKind::Single),
            _ => match fact.parse().ok().filter(|y| (1900..=2200).contains(y)) {
                Some(year) => info.year = Some(year),
                None if fact.is_empty() => {}
                None => others.push(fact),
            },
        }
    }
    (info, others)
}

/// "1:02:03" or "3:25" in milliseconds.
fn parse_duration(text: &str) -> Option<u64> {
    if !text.contains(':') {
        return None;
    }
    let mut secs: u64 = 0;
    for part in text.split(':') {
        secs = secs.checked_mul(60)?.checked_add(part.parse().ok()?)?;
    }
    secs.checked_mul(1000)
}

pub(super) fn parse_songs(page: &Value) -> Vec<ResolvedTrack> {
    let song = |row: &Value| {
        let id = row.pointer("/playlistItemData/videoId")?.as_str()?;
        let url = validate_media_url(&format!("https://www.youtube.com/watch?v={id}")).ok()?;
        let (title, facts) = result_texts(row)?;
        Some(ResolvedTrack {
            canonical_key: make_canonical_key(Some("youtube"), Some(id), &url),
            source_url: url,
            title,
            uploader: facts.first().filter(|a| !a.is_empty()).cloned(),
            duration_ms: facts.last().and_then(|d| parse_duration(d)),
            thumbnail_url: largest_picture(row),
        })
    };
    let rows = all(page, "musicResponsiveListItemRenderer");
    rows.into_iter().filter_map(song).collect()
}

pub(super) fn parse_albums(page: &Value) -> Vec<ResolvedRelease> {
    let album = |row: &Value| {
        let (title, facts) = result_texts(row)?;
        let (info, others) = release_facts(facts);
        Some(ResolvedRelease {
            title,
            url: release_url(row)?,
            thumbnail_url: largest_picture(row).filter(|u| is_album_cover(u)),
            info,
            artist: others.into_iter().next(),
        })
    };
    let rows = all(page, "musicResponsiveListItemRenderer");
    rows.into_iter().filter_map(album).collect()
}

pub(super) fn parse_artists(page: &Value) -> Vec<ResolvedChannel> {
    let artist = |row: &Value| {
        let id = row
            .pointer("/navigationEndpoint/browseEndpoint/browseId")?
            .as_str()
            .filter(|id| is_channel_id(id))?;
        let (name, facts) = result_texts(row)?;
        Some(ResolvedChannel {
            id: id.to_string(),
            name,
            url: format!("https://www.youtube.com/channel/{id}"),
            // After "Artist".
            description: facts.into_iter().nth(1),
            thumbnail_url: largest_picture(row),
        })
    };
    let rows = all(page, "musicResponsiveListItemRenderer");
    rows.into_iter().filter_map(artist).collect()
}

/// Whose page this is. Artists' pages have one of several kinds of header.
pub(super) fn parse_artist_name(page: &Value) -> Option<String> {
    let headers = page.get("header")?.as_object()?;
    headers.values().find_map(|h| text_of(h.get("title")?))
}

/// The shelves of an artist page that hold their releases (others have videos, playlists and
/// other artists).
pub(super) fn parse_shelves(page: &Value) -> Vec<Shelf> {
    let shelf = |shelf: &Value| {
        let title = shelf.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title")?;
        let kind = match text_of(title)?.as_str() {
            "Albums" => Some(MusicReleaseKind::Album),
            "EPs" => Some(MusicReleaseKind::Ep),
            "Singles" => Some(MusicReleaseKind::Single),
            "Singles & EPs" => None,
            _ => return None,
        };
        let all_of_them = all(title, "browseEndpoint").into_iter().find(|link| {
            link.get("browseId")
                .and_then(Value::as_str)
                .is_some_and(|id| id.starts_with(DISCOGRAPHY_PREFIX))
        });
        Some(Shelf {
            releases: parse_cards(shelf, kind),
            kind,
            all: all_of_them.cloned(),
        })
    };
    let shelves = all(page, "musicCarouselShelfRenderer");
    shelves.into_iter().filter_map(shelf).collect()
}

/// Every release card below `page`.
pub(super) fn parse_cards(
    page: &Value,
    shelf_kind: Option<MusicReleaseKind>,
) -> Vec<ResolvedRelease> {
    let release = |card: &Value| {
        let subtitle = card.get("subtitle").and_then(text_of).unwrap_or_default();
        let (mut info, _) = release_facts(subtitle.split(SEPARATOR).map(str::to_string).collect());
        info.kind = info.kind.or(shelf_kind);
        Some(ResolvedRelease {
            title: text_of(card.get("title")?)?,
            url: release_url(card)?,
            thumbnail_url: largest_picture(card).filter(|u| is_album_cover(u)),
            info,
            artist: None,
        })
    };
    let cards = all(page, "musicTwoRowItemRenderer");
    cards.into_iter().filter_map(release).collect()
}

/// The artist's picture, which their page has as a wide banner: ask for a square part of it, in the
/// size covers have at most.
pub(super) fn parse_artist_picture(page: &Value) -> Option<String> {
    let url = largest_picture(page.get("header")?).filter(|u| is_album_cover(u))?;
    let (base, _) = url.rsplit_once("=w")?;
    Some(format!(
        "{base}=w{MAX_THUMBNAIL_PX}-h{MAX_THUMBNAIL_PX}-p-l90-rj"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use MusicReleaseKind::{Album, Ep, Single};
    use serde_json::json;

    const COVER: &str = "https://yt3.googleusercontent.com/";

    fn runs(texts: &[&str]) -> Value {
        let runs: Vec<Value> = texts.iter().map(|t| json!({ "text": t })).collect();
        json!({ "runs": runs })
    }

    fn pictures(name: &str) -> Value {
        json!({"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [
            {"url": format!("{COVER}{name}=w60-h60-l90-rj"), "width": 60, "height": 60},
            {"url": format!("{COVER}{name}=w120-h120-l90-rj"), "width": 120, "height": 120},
        ]}}})
    }

    fn row(title: &str, facts: &[&str], more: Value) -> Value {
        let column =
            |text: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": text}});
        let mut row = json!({
            "thumbnail": pictures(title),
            "flexColumns": [column(runs(&[title])), column(runs(facts)), column(runs(&["9M plays"]))],
        });
        for (key, value) in more.as_object().expect("object") {
            row[key] = value.clone();
        }
        json!({"contents": [{"musicResponsiveListItemRenderer": row}]})
    }

    fn card(title: &str, subtitle: &[&str], list: Option<&str>) -> Value {
        json!({"musicTwoRowItemRenderer": {
            "title": runs(&[title]),
            "subtitle": runs(subtitle),
            "thumbnailRenderer": pictures(title),
            "menu": {"items": [
                {"queueTarget": {"playlistId": "RDAMPLother"}},
                {"watchPlaylistEndpoint": {"playlistId": list}},
            ]},
        }})
    }

    fn shelf(title: &str, link: Option<&str>, cards: Vec<Value>) -> Value {
        let mut run = json!({ "text": title });
        if let Some(id) = link {
            run["navigationEndpoint"] =
                json!({"browseEndpoint": {"browseId": id, "params": "ggMI"}});
        }
        json!({"musicCarouselShelfRenderer": {
            "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [run]}}},
            "contents": cards,
        }})
    }

    #[test]
    fn songs_have_an_artist_a_length_and_a_link() {
        let page = json!([
            row(
                "One More Time",
                &[
                    "Daft Punk",
                    " & ",
                    "Romanthony",
                    " • ",
                    "Discovery",
                    " • ",
                    "5:21"
                ],
                json!({"playlistItemData": {"videoId": "FGBhQbmPwH8"}}),
            ),
            row(
                "Not playable",
                &["Nobody", " • ", "Nothing", " • ", "1:00"],
                json!({})
            ),
        ]);
        let songs = parse_songs(&page);
        assert_eq!(
            songs,
            [ResolvedTrack {
                canonical_key: "youtube:FGBhQbmPwH8".into(),
                source_url: "https://www.youtube.com/watch?v=FGBhQbmPwH8".into(),
                title: "One More Time".into(),
                uploader: Some("Daft Punk & Romanthony".into()),
                duration_ms: Some(321_000),
                thumbnail_url: Some(format!("{COVER}One More Time=w120-h120-l90-rj")),
            }]
        );
        assert_eq!(parse_duration("1:02:03"), Some(3_723_000));
        assert_eq!(parse_duration("1999"), None);
        assert_eq!(parse_duration("a:b"), None);
    }

    #[test]
    fn found_albums_say_whose_they_are() {
        let list = json!({"menu": {"playlistId": "OLAK5uy_1"}});
        let page = json!([
            row(
                "Discovery",
                &["Album", " • ", "Daft Punk", " • ", "2001"],
                list.clone()
            ),
            row("1989", &["EP", " • ", "1975"], list),
            row("Not out yet", &["Album", " • ", "Daft Punk"], json!({})),
        ]);
        let albums = parse_albums(&page);
        assert_eq!(albums.len(), 2);
        assert_eq!(albums[0].title, "Discovery");
        assert_eq!(albums[0].artist.as_deref(), Some("Daft Punk"));
        assert_eq!(albums[0].info.kind, Some(Album));
        assert_eq!(albums[0].info.year, Some(2001));
        assert_eq!(
            albums[0].url,
            "https://www.youtube.com/playlist?list=OLAK5uy_1"
        );
        assert_eq!(albums[1].title, "1989");
        assert_eq!(albums[1].info.kind, Some(Ep));
    }

    #[test]
    fn found_artists_link_to_their_channel() {
        let open = |id: &str| json!({"navigationEndpoint": {"browseEndpoint": {"browseId": id}}});
        let page = json!([
            row(
                "Daft Punk",
                &["Artist", " • ", "72.2M monthly audience"],
                open("UC1")
            ),
            row("Small Band", &["Artist"], open("UC2")),
            row("Not an artist", &["Album"], open("MPREb_1")),
        ]);
        let artists = parse_artists(&page);
        assert_eq!(artists.len(), 2);
        assert_eq!(artists[0].name, "Daft Punk");
        assert_eq!(artists[0].url, "https://www.youtube.com/channel/UC1");
        assert_eq!(
            artists[0].description.as_deref(),
            Some("72.2M monthly audience")
        );
        assert_eq!(artists[1].description, None);
    }

    #[test]
    fn an_artist_page_lists_albums_eps_and_singles() {
        let page = json!({
            "header": {"musicImmersiveHeaderRenderer": {
                "title": runs(&["Daft Punk"]),
                "thumbnail": pictures("Banner"),
            }},
            "contents": [
                shelf("Videos", None, vec![card("One More Time", &["Daft Punk"], Some("OLAK5uy_0"))]),
                shelf("Albums", Some("MPADUC1"), vec![
                    card("Discovery", &["2001"], Some("OLAK5uy_1")),
                    card("Announced", &["2027"], None),
                ]),
                shelf("Singles & EPs", None, vec![
                    card("Get Lucky", &["Single", " • ", "2013"], Some("OLAK5uy_2")),
                    card("Alive", &["EP", " • ", "1997"], Some("OLAK5uy_3")),
                ]),
            ],
        });
        assert_eq!(parse_artist_name(&page).as_deref(), Some("Daft Punk"));
        assert_eq!(
            parse_artist_picture(&page),
            Some(format!("{COVER}Banner=w512-h512-p-l90-rj"))
        );
        let shelves = parse_shelves(&page);
        assert_eq!(shelves.len(), 2);
        assert_eq!(shelves[0].kind, Some(Album));
        let link = shelves[0].all.as_ref().expect("the full list");
        assert_eq!(link["browseId"], "MPADUC1");
        assert!(shelves[1].all.is_none());
        let found: Vec<_> = shelves
            .iter()
            .flat_map(|s| &s.releases)
            .map(|r| (r.title.as_str(), r.info.kind, r.info.year, r.url.as_str()))
            .collect();
        let url = |n: u8| format!("https://www.youtube.com/playlist?list=OLAK5uy_{n}");
        assert_eq!(
            found,
            [
                ("Discovery", Some(Album), Some(2001), url(1).as_str()),
                ("Get Lucky", Some(Single), Some(2013), url(2).as_str()),
                ("Alive", Some(Ep), Some(1997), url(3).as_str()),
            ]
        );
        let cover = shelves[0].releases[0].thumbnail_url.as_deref();
        assert_eq!(
            cover,
            Some(format!("{COVER}Discovery=w120-h120-l90-rj").as_str())
        );
        assert!(parse_shelves(&json!({})).is_empty());
        assert_eq!(parse_artist_name(&json!({})), None);
    }
}
