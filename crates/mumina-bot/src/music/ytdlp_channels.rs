//! YouTube artist channel search and release/album tab parsing for `yt-dlp`.

use std::collections::HashSet;

use serde_json::Value;

use crate::music::ytdlp::{pick_thumbnail_url, validate_media_url};

/// A YouTube channel returned from an artist channel search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedChannel {
    pub id: String,
    pub name: String,
    pub url: String,
    pub subscribers: Option<u64>,
    pub description: Option<String>,
}

/// One release (album, EP, or single playlist) on an artist channel's `/releases` or `/playlists` tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRelease {
    pub title: String,
    pub url: String,
    pub track_count: Option<u32>,
    pub thumbnail_url: Option<String>,
}

/// All releases found on a YouTube artist channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedChannelReleases {
    pub channel_name: String,
    pub releases: Vec<ResolvedRelease>,
}

/// Build YouTube's channel-filtered search URL (`sp=EgIQAg==` filters to Type: Channel).
#[must_use]
pub fn youtube_channel_search_url(query: &str) -> String {
    let encoded = percent_encode_query(query.trim());
    format!("https://www.youtube.com/results?search_query={encoded}&sp=EgIQAg%3D%3D")
}

/// Normalize a YouTube channel URL to its base URL (without any tab suffix).
pub fn youtube_channel_base_url(raw: &str) -> Result<String, String> {
    let clean = validate_media_url(raw)?;
    let without_query = clean.split(['?', '#']).next().unwrap_or(&clean);
    let trimmed = without_query.trim_end_matches('/');
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or_else(|| "only http:// and https:// URLs are allowed".to_string())?;
    let host = rest.split('/').next().unwrap_or("").to_ascii_lowercase();
    let is_youtube = matches!(
        host.as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com"
    );
    if !is_youtube {
        return Err("only YouTube channel URLs are supported".into());
    }
    let base = strip_channel_tab(trimmed);
    // Reject watch/playlist/results URLs that are not channels.
    let lower = base.to_ascii_lowercase();
    if lower.ends_with("/watch")
        || lower.ends_with("/playlist")
        || lower.ends_with("/results")
        || lower.contains("/shorts/")
    {
        return Err("URL does not look like a YouTube channel".into());
    }
    let path_part = base
        .strip_prefix("https://")
        .or_else(|| base.strip_prefix("http://"))
        .and_then(|s| s.split_once('/'))
        .map(|(_, p)| p)
        .unwrap_or("");
    if path_part.is_empty() {
        return Err("URL has no channel path".into());
    }
    Ok(base.to_string())
}

/// Normalize a YouTube channel URL to its `/releases` tab URL.
pub fn youtube_channel_releases_url(raw: &str) -> Result<String, String> {
    Ok(format!("{}/releases", youtube_channel_base_url(raw)?))
}

/// Normalize a YouTube channel URL to its `/playlists` tab URL (used for Topic channels).
pub fn youtube_channel_playlists_url(raw: &str) -> Result<String, String> {
    Ok(format!("{}/playlists", youtube_channel_base_url(raw)?))
}

/// Normalize a YouTube channel URL to its `/featured` (home) tab URL, read for Topic channel shelves.
pub fn youtube_channel_featured_url(raw: &str) -> Result<String, String> {
    Ok(format!("{}/featured", youtube_channel_base_url(raw)?))
}

fn strip_channel_tab(url: &str) -> &str {
    const TABS: &[&str] = &[
        "/releases",
        "/videos",
        "/shorts",
        "/streams",
        "/playlists",
        "/community",
        "/featured",
        "/about",
        "/channels",
        "/podcasts",
        "/courses",
        "/store",
    ];
    let lower = url.to_ascii_lowercase();
    for tab in TABS {
        if lower.ends_with(tab) {
            return &url[..url.len() - tab.len()];
        }
    }
    url
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            b => {
                use std::fmt::Write;
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// Parse yt-dlp `--flat-playlist --dump-single-json` output from a YouTube channel search.
pub fn parse_channel_search_json(raw: &str) -> Result<Vec<ResolvedChannel>, String> {
    let val: Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("invalid yt-dlp JSON: {e}"))?;
    let Some(entries) = val.get("entries").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut channels = Vec::with_capacity(entries.len());
    for entry in entries {
        if entry.is_null() {
            continue;
        }
        if let Some(ch) = json_entry_to_channel(entry) {
            channels.push(ch);
        }
    }
    Ok(channels)
}

fn json_entry_to_channel(entry: &Value) -> Option<ResolvedChannel> {
    let id = str_field(entry, "channel_id")
        .or_else(|| str_field(entry, "id"))
        .unwrap_or_default();
    let raw_url = str_field(entry, "channel_url")
        .or_else(|| str_field(entry, "webpage_url"))
        .or_else(|| str_field(entry, "url"))
        .or_else(|| {
            if id.starts_with("UC") {
                Some(format!("https://www.youtube.com/channel/{id}"))
            } else if id.starts_with('@') {
                Some(format!("https://www.youtube.com/{id}"))
            } else {
                None
            }
        })?;
    let url = normalize_youtube_url(&raw_url)?;
    // Skip video or playlist results that occasionally appear alongside channel hits.
    if url.contains("/watch?") || url.contains("/playlist?") || url.contains("/shorts/") {
        return None;
    }
    let name = str_field(entry, "channel")
        .or_else(|| str_field(entry, "title"))
        .or_else(|| str_field(entry, "uploader"))?;
    let subscribers = entry.get("channel_follower_count").and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f.round() as u64))
    });
    let description = str_field(entry, "description");
    let final_id = if id.is_empty() { url.clone() } else { id };
    Some(ResolvedChannel {
        id: final_id,
        name,
        url,
        subscribers,
        description,
    })
}

/// Parse yt-dlp `--flat-playlist --dump-single-json` output from a channel's `/releases`,
/// `/playlists`, or `/featured` tab (including nested Topic channel album shelves).
pub fn parse_channel_releases_json(raw: &str) -> Result<ResolvedChannelReleases, String> {
    let val: Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("invalid yt-dlp JSON: {e}"))?;
    let raw_name = str_field(&val, "channel")
        .or_else(|| str_field(&val, "uploader"))
        .or_else(|| str_field(&val, "title"))
        .unwrap_or_else(|| "Artist".to_string());
    let channel_name = clean_channel_name(&raw_name);

    let mut releases = Vec::new();
    let mut seen_urls = HashSet::new();
    if let Some(entries) = val.get("entries").and_then(Value::as_array) {
        collect_release_entries(entries, &mut seen_urls, &mut releases);
    }
    Ok(ResolvedChannelReleases {
        channel_name,
        releases,
    })
}

pub(crate) fn clean_channel_name(raw: &str) -> String {
    let mut name = raw.trim();
    for suffix in [" - Releases", " - Playlists", " - Featured", " - Home"] {
        if let Some(stripped) = name.strip_suffix(suffix) {
            name = stripped.trim();
            break;
        }
    }
    if let Some(stripped) = name.strip_suffix(" - Topic") {
        name = stripped.trim();
    }
    name.to_string()
}

fn collect_release_entries(
    entries: &[Value],
    seen_urls: &mut HashSet<String>,
    out: &mut Vec<ResolvedRelease>,
) {
    for entry in entries {
        if entry.is_null() {
            continue;
        }
        // Topic channel `/featured` tabs return nested shelf objects whose `entries` hold the
        // actual album playlists (and sometimes video shelves, which `json_entry_to_release` skips).
        if let Some(nested) = entry.get("entries").and_then(Value::as_array) {
            collect_release_entries(nested, seen_urls, out);
            continue;
        }
        if let Some(rel) = json_entry_to_release(entry)
            && seen_urls.insert(rel.url.clone())
        {
            out.push(rel);
        }
    }
}

fn json_entry_to_release(entry: &Value) -> Option<ResolvedRelease> {
    let id = str_field(entry, "id");
    let raw_url = str_field(entry, "webpage_url")
        .or_else(|| str_field(entry, "url"))
        .or_else(|| {
            id.as_deref()
                .filter(|pid| pid.starts_with("OLAK") || pid.starts_with("PL"))
                .map(|pid| format!("https://www.youtube.com/playlist?list={pid}"))
        })?;
    let url = normalize_youtube_url(&raw_url)?;
    // Skip single videos, shorts, or channel links that appear on `/featured` shelves.
    if url.contains("/watch?") || url.contains("/shorts/") || !url.contains("list=") {
        return None;
    }
    let title = str_field(entry, "title")?;
    if matches!(title.as_str(), "[Deleted video]" | "[Private video]") {
        return None;
    }
    let track_count = entry
        .get("playlist_count")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    let thumbnail_url = pick_thumbnail_url(entry);
    Some(ResolvedRelease {
        title,
        url,
        track_count,
        thumbnail_url,
    })
}

fn normalize_youtube_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Some(trimmed.to_string())
    } else if trimmed.starts_with('/') {
        Some(format!("https://www.youtube.com{trimmed}"))
    } else {
        None
    }
}

fn str_field(val: &Value, key: &str) -> Option<String> {
    val.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_channel_search_and_releases_urls() {
        assert_eq!(
            youtube_channel_search_url("Daft Punk & Friends"),
            "https://www.youtube.com/results?search_query=Daft+Punk+%26+Friends&sp=EgIQAg%3D%3D"
        );
        assert_eq!(
            youtube_channel_releases_url("https://www.youtube.com/@DaftPunk/videos").unwrap(),
            "https://www.youtube.com/@DaftPunk/releases"
        );
        assert_eq!(
            youtube_channel_releases_url("https://www.youtube.com/channel/UC123/releases/")
                .unwrap(),
            "https://www.youtube.com/channel/UC123/releases"
        );
        assert!(youtube_channel_releases_url("https://www.youtube.com/watch?v=abc").is_err());
        assert!(youtube_channel_releases_url("https://example.com/@DaftPunk").is_err());
    }

    #[test]
    fn parses_channel_search_and_releases_json() {
        let search_json = r#"{
            "_type": "playlist",
            "entries": [
                {
                    "id": "UC_kRDKYrUlrbtrSiyu5Tflg",
                    "title": "Daft Punk",
                    "url": "https://www.youtube.com/@DaftPunk",
                    "channel_follower_count": 4200000,
                    "description": "Official channel"
                },
                {
                    "id": "dQw4w9WgXcQ",
                    "title": "Not a channel",
                    "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
                },
                null
            ]
        }"#;
        let channels = parse_channel_search_json(search_json).expect("parse channels");
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0].name, "Daft Punk");
        assert_eq!(channels[0].url, "https://www.youtube.com/@DaftPunk");
        assert_eq!(channels[0].subscribers, Some(4_200_000));

        let releases_json = r#"{
            "title": "Daft Punk - Releases",
            "entries": [
                {
                    "id": "OLAK5uy_111",
                    "title": "Discovery",
                    "url": "https://www.youtube.com/playlist?list=OLAK5uy_111",
                    "playlist_count": 14
                },
                {
                    "id": "OLAK5uy_222",
                    "title": "Homework"
                }
            ]
        }"#;
        let parsed = parse_channel_releases_json(releases_json).expect("parse releases");
        assert_eq!(parsed.channel_name, "Daft Punk");
        assert_eq!(parsed.releases.len(), 2);
        assert_eq!(parsed.releases[0].title, "Discovery");
        assert_eq!(parsed.releases[0].track_count, Some(14));
        assert_eq!(
            parsed.releases[1].url,
            "https://www.youtube.com/playlist?list=OLAK5uy_222"
        );
    }

    #[test]
    fn parses_topic_channel_playlists_and_featured_shelves_with_thumbnails() {
        assert_eq!(
            youtube_channel_playlists_url("https://www.youtube.com/channel/UCtopic/releases")
                .unwrap(),
            "https://www.youtube.com/channel/UCtopic/playlists"
        );
        assert_eq!(
            youtube_channel_featured_url("https://www.youtube.com/channel/UCtopic").unwrap(),
            "https://www.youtube.com/channel/UCtopic/featured"
        );

        let topic_featured_json = r#"{
            "title": "Boards of Canada - Topic - Playlists",
            "entries": [
                {
                    "_type": "playlist",
                    "title": "Albums",
                    "entries": [
                        {
                            "id": "OLAK5uy_alb1",
                            "title": "Music Has the Right to Children",
                            "url": "https://www.youtube.com/playlist?list=OLAK5uy_alb1",
                            "playlist_count": 18,
                            "thumbnails": [
                                {"url": "https://lh3.googleusercontent.com/small", "width": 60, "height": 60},
                                {"url": "https://lh3.googleusercontent.com/med", "width": 226, "height": 226},
                                {"url": "https://lh3.googleusercontent.com/big", "width": 544, "height": 544}
                            ]
                        },
                        {
                            "id": "OLAK5uy_alb1",
                            "title": "Duplicate Album",
                            "url": "https://www.youtube.com/playlist?list=OLAK5uy_alb1"
                        }
                    ]
                },
                {
                    "_type": "playlist",
                    "title": "Popular tracks",
                    "entries": [
                        {
                            "id": "dQw4w9WgXcQ",
                            "title": "Single video should be skipped",
                            "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
                        }
                    ]
                }
            ]
        }"#;
        let parsed = parse_channel_releases_json(topic_featured_json).expect("parse topic");
        assert_eq!(parsed.channel_name, "Boards of Canada");
        assert_eq!(parsed.releases.len(), 1);
        assert_eq!(parsed.releases[0].title, "Music Has the Right to Children");
        assert_eq!(parsed.releases[0].track_count, Some(18));
        assert_eq!(
            parsed.releases[0].thumbnail_url.as_deref(),
            Some("https://lh3.googleusercontent.com/med")
        );
    }
}
