//! Album discovery on YouTube artist channels, read from the channel pages themselves.
//!
//! Ordinary artist channels list their albums on a `/releases` tab. `yt-dlp` reads that tab too,
//! but without covers or song counts, so it is only the fallback.
//!
//! Auto-generated "Artist - Topic" channels have no `/releases` or `/playlists` tab, and their home page lists albums in an
//! "Albums & Singles" shelf built from `lockupViewModel` items that `yt-dlp --flat-playlist`
//! does not extract (it returns zero entries). This module reads the page's `ytInitialData`
//! directly, takes the album lockups from its shelves, and follows the shelf's "see all"
//! continuation through the innertube `browse` endpoint to list the full discography.

use std::collections::HashSet;
use std::time::Duration;

use serde_json::{Value, json};

use crate::music::ytdlp::pick_thumbnail_url;
use crate::music::ytdlp_channels::{
    ResolvedChannelReleases, ResolvedRelease, clean_channel_name, youtube_channel_featured_url,
    youtube_channel_releases_url,
};

const YOUTUBE_ORIGIN: &str = "https://www.youtube.com";
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";
/// Pre-answers the EU cookie consent interstitial so the real page is served.
const CONSENT_COOKIE: &str = "SOCS=CAI";
/// Used when the page does not expose `INNERTUBE_CLIENT_VERSION`.
const FALLBACK_CLIENT_VERSION: &str = "2.20261216.00.00";
const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;
/// A `/releases` page holds 30 releases.
const MAX_CONTINUATION_PAGES: usize = 20;
const FETCH_TIMEOUT: Duration = Duration::from_secs(20);
/// Every album, EP, and single playlist that YouTube generates for an artist has this prefix.
const ALBUM_PLAYLIST_PREFIX: &str = "OLAK5uy_";

/// Albums found on a channel page, plus the continuation tokens that list the rest (of a home page
/// shelf: its full "see all" list).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PageAlbums {
    pub channel_name: Option<String>,
    pub releases: Vec<ResolvedRelease>,
    pub continuations: Vec<String>,
}

/// Fetch the albums on a Topic channel: the home page shelves first, then their full lists.
pub async fn fetch_topic_releases(
    http: &reqwest::Client,
    channel_url: &str,
    max_releases: usize,
) -> Result<ResolvedChannelReleases, String> {
    let page = youtube_channel_featured_url(channel_url)?;
    fetch_releases(http, &page, parse_home_page_albums, max_releases).await
}

/// Fetch the albums, EPs and singles on an artist channel's `/releases` tab.
pub async fn fetch_release_tab(
    http: &reqwest::Client,
    channel_url: &str,
    max_releases: usize,
) -> Result<ResolvedChannelReleases, String> {
    let page = youtube_channel_releases_url(channel_url)?;
    fetch_releases(http, &page, parse_release_tab, max_releases).await
}

async fn fetch_releases(
    http: &reqwest::Client,
    page_url: &str,
    parse: fn(&Value) -> PageAlbums,
    max_releases: usize,
) -> Result<ResolvedChannelReleases, String> {
    let page_url = www_youtube_url(page_url);
    let html = fetch_text(
        http.get(format!("{page_url}?hl=en&gl=US"))
            .header("Accept-Language", "en-US,en;q=0.9"),
    )
    .await
    .map_err(|e| format!("channel page: {e}"))?;
    let data = extract_initial_data(&html).ok_or("channel page has no ytInitialData")?;
    let first = parse(&data);
    let client_version = extract_ytcfg_string(&html, "INNERTUBE_CLIENT_VERSION")
        .unwrap_or_else(|| FALLBACK_CLIENT_VERSION.to_string());

    let mut seen: HashSet<String> = first.releases.iter().map(|r| r.url.clone()).collect();
    let mut releases = first.releases;
    let mut tokens = first.continuations;
    let mut pages = 0;
    while let Some(token) = tokens.pop() {
        if pages >= MAX_CONTINUATION_PAGES || releases.len() >= max_releases {
            break;
        }
        pages += 1;
        // A failed request for more still leaves the first items, so it is not fatal.
        let Ok(resp) = fetch_browse_continuation(http, &token, &client_version).await else {
            break;
        };
        let (more, next) = parse_browse_continuation(&resp);
        for rel in more {
            if seen.insert(rel.url.clone()) {
                releases.push(rel);
            }
        }
        tokens.extend(next);
    }
    releases.truncate(max_releases);
    let channel_name = first
        .channel_name
        .map(|n| clean_channel_name(&n))
        .unwrap_or_else(|| "Artist".to_string());
    Ok(ResolvedChannelReleases {
        channel_name,
        releases,
    })
}

async fn fetch_browse_continuation(
    http: &reqwest::Client,
    token: &str,
    client_version: &str,
) -> Result<Value, String> {
    let body = json!({
        "context": {
            "client": {
                "clientName": "WEB",
                "clientVersion": client_version,
                "hl": "en",
                "gl": "US",
            }
        },
        "continuation": token,
    });
    let text = fetch_text(
        http.post(format!(
            "{YOUTUBE_ORIGIN}/youtubei/v1/browse?prettyPrint=false"
        ))
        .header("Content-Type", "application/json")
        .header("Origin", YOUTUBE_ORIGIN)
        .header("X-YouTube-Client-Name", "1")
        .header("X-YouTube-Client-Version", client_version)
        .body(body.to_string()),
    )
    .await?;
    serde_json::from_str(&text).map_err(|e| format!("invalid browse JSON: {e}"))
}

async fn fetch_text(req: reqwest::RequestBuilder) -> Result<String, String> {
    let mut resp = req
        .header("User-Agent", BROWSER_USER_AGENT)
        .header("Cookie", CONSENT_COOKIE)
        .timeout(FETCH_TIMEOUT)
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("request failed: {e}"))?;
    let mut raw = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("read failed: {e}"))?
    {
        if raw.len().saturating_add(chunk.len()) > MAX_PAGE_BYTES {
            return Err("response is too large".into());
        }
        raw.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

/// Point `m.`, `music.` and bare `youtube.com` channel URLs at `www.youtube.com`, whose pages
/// carry the `ytInitialData` this module parses.
fn www_youtube_url(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    match rest.split_once('/') {
        Some((_, path)) => format!("{YOUTUBE_ORIGIN}/{path}"),
        None => YOUTUBE_ORIGIN.to_string(),
    }
}

/// Parse the `ytInitialData` JSON object embedded in a YouTube HTML page.
#[must_use]
pub fn extract_initial_data(html: &str) -> Option<Value> {
    let marker = "ytInitialData";
    let mut from = 0;
    while let Some(pos) = html[from..].find(marker) {
        let after = from + pos + marker.len();
        // Accept `var ytInitialData = {` and `window["ytInitialData"] = {`.
        let rest = html[after..].trim_start_matches(['"', ']', ' ']);
        if let Some(obj) = rest.strip_prefix('=').map(str::trim_start)
            && obj.starts_with('{')
            && let Some(Ok(val)) = serde_json::Deserializer::from_str(obj)
                .into_iter::<Value>()
                .next()
        {
            return Some(val);
        }
        from = after;
    }
    None
}

/// Read a string value such as `"INNERTUBE_CLIENT_VERSION":"2.2026..."` from the page's ytcfg.
fn extract_ytcfg_string(html: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = html.find(&needle)? + needle.len();
    let len = html[start..].find('"')?;
    let val = &html[start..start + len];
    let valid = !val.is_empty()
        && val.len() <= 64
        && val
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-');
    valid.then(|| val.to_string())
}

/// Collect the album lockups from every shelf on a channel home page, and the "see all"
/// continuation token of each shelf that holds albums.
#[must_use]
pub fn parse_home_page_albums(data: &Value) -> PageAlbums {
    let channel_name = text_at(data, "/metadata/channelMetadataRenderer/title");
    let mut shelves = Vec::new();
    collect_named(data, "shelfRenderer", &mut shelves);

    let mut out = PageAlbums {
        channel_name,
        ..PageAlbums::default()
    };
    let mut seen = HashSet::new();
    for shelf in shelves {
        let mut albums = Vec::new();
        if let Some(content) = shelf.get("content") {
            collect_albums(content, &mut albums);
        }
        if albums.is_empty() {
            continue;
        }
        for rel in albums {
            if seen.insert(rel.url.clone()) {
                out.releases.push(rel);
            }
        }
        // The shelf title (or its endpoint) opens an engagement panel whose body is a
        // continuation that loads the shelf's full list.
        let mut tokens = Vec::new();
        for key in ["title", "endpoint"] {
            if let Some(v) = shelf.get(key) {
                collect_continuation_tokens(v, &mut tokens);
            }
        }
        for token in tokens {
            if !out.continuations.contains(&token) {
                out.continuations.push(token);
            }
        }
    }
    out
}

/// Collect the releases in the grid of a `/releases` tab and the token for its next page. Channels
/// without that tab answer with another page, which has no album grid.
#[must_use]
pub fn parse_release_tab(data: &Value) -> PageAlbums {
    let mut out = PageAlbums {
        channel_name: text_at(data, "/metadata/channelMetadataRenderer/title"),
        ..PageAlbums::default()
    };
    // Only the grid: the page header has continuations of its own.
    let mut grids = Vec::new();
    collect_named(data, "richGridRenderer", &mut grids);
    for grid in grids {
        let before = out.releases.len();
        collect_albums(grid, &mut out.releases);
        if out.releases.len() > before {
            collect_continuation_tokens(grid, &mut out.continuations);
        }
    }
    out
}

/// Whether a link is an album, EP or single YouTube made for an artist, not somebody's playlist.
#[must_use]
pub fn is_album_link(url: &str) -> bool {
    url.contains(&format!("list={ALBUM_PLAYLIST_PREFIX}"))
}

/// Parse an innertube `browse` continuation response: the albums it lists and the token for
/// its next page, if any.
#[must_use]
pub fn parse_browse_continuation(resp: &Value) -> (Vec<ResolvedRelease>, Vec<String>) {
    let mut albums = Vec::new();
    let mut tokens = Vec::new();
    if let Some(actions) = resp.get("onResponseReceivedActions") {
        collect_albums(actions, &mut albums);
        collect_continuation_tokens(actions, &mut tokens);
    }
    if let Some(endpoints) = resp.get("onResponseReceivedEndpoints") {
        collect_albums(endpoints, &mut albums);
        collect_continuation_tokens(endpoints, &mut tokens);
    }
    (albums, tokens)
}

/// Walk `val` and push every object stored under `key`.
fn collect_named<'a>(val: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                if k == key {
                    out.push(v);
                } else {
                    collect_named(v, key, out);
                }
            }
        }
        Value::Array(items) => {
            for v in items {
                collect_named(v, key, out);
            }
        }
        _ => {}
    }
}

fn collect_continuation_tokens(val: &Value, out: &mut Vec<String>) {
    let mut cmds = Vec::new();
    collect_named(val, "continuationCommand", &mut cmds);
    for cmd in cmds {
        if let Some(token) = cmd.get("token").and_then(Value::as_str)
            && !token.is_empty()
        {
            out.push(token.to_string());
        }
    }
}

/// Collect album playlists from `lockupViewModel` (home page shelves) and
/// `gridPlaylistRenderer` / `playlistRenderer` (continuation grids) items, in page order.
fn collect_albums(val: &Value, out: &mut Vec<ResolvedRelease>) {
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                let rel = match k.as_str() {
                    "lockupViewModel" => lockup_to_release(v),
                    "gridPlaylistRenderer" | "playlistRenderer" => playlist_renderer_to_release(v),
                    _ => {
                        collect_albums(v, out);
                        continue;
                    }
                };
                out.extend(rel);
            }
        }
        Value::Array(items) => {
            for v in items {
                collect_albums(v, out);
            }
        }
        _ => {}
    }
}

fn album_url(playlist_id: &str) -> Option<String> {
    let valid = playlist_id.starts_with(ALBUM_PLAYLIST_PREFIX)
        && playlist_id.len() <= 64
        && playlist_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    valid.then(|| format!("{YOUTUBE_ORIGIN}/playlist?list={playlist_id}"))
}

fn lockup_to_release(lockup: &Value) -> Option<ResolvedRelease> {
    let url = album_url(lockup.get("contentId")?.as_str()?)?;
    let title = text_at(lockup, "/metadata/lockupMetadataViewModel/title/content")?;
    let thumb = lockup
        .pointer("/contentImage/collectionThumbnailViewModel/primaryThumbnail/thumbnailViewModel");
    let thumbnail_url = thumb
        .and_then(|t| t.pointer("/image/sources"))
        .and_then(|sources| pick_thumbnail_url(&json!({ "thumbnails": sources })));
    // The track count is the overlay badge text, e.g. "18 songs".
    let mut badges = Vec::new();
    if let Some(t) = thumb {
        collect_named(t, "thumbnailBadgeViewModel", &mut badges);
    }
    let track_count = badges
        .iter()
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .find_map(leading_number);
    Some(ResolvedRelease {
        title,
        url,
        track_count,
        thumbnail_url,
    })
}

fn playlist_renderer_to_release(renderer: &Value) -> Option<ResolvedRelease> {
    let url = album_url(renderer.get("playlistId")?.as_str()?)?;
    let title = renderer.get("title").and_then(runs_text)?;
    let track_count = ["videoCountText", "videoCountShortText", "videoCount"]
        .iter()
        .filter_map(|k| renderer.get(*k))
        .find_map(|v| v.as_str().map(ToString::to_string).or_else(|| runs_text(v)))
        .as_deref()
        .and_then(leading_number);
    // Prefer the square album cover over the 16:9 first-video thumbnail.
    let thumbnail_url = renderer
        .pointer("/thumbnailRenderer/playlistCustomThumbnailRenderer/thumbnail")
        .or_else(|| renderer.get("thumbnail"))
        .and_then(pick_thumbnail_url);
    Some(ResolvedRelease {
        title,
        url,
        track_count,
        thumbnail_url,
    })
}

fn text_at(val: &Value, pointer: &str) -> Option<String> {
    val.pointer(pointer)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

/// Text of a `{"simpleText": ...}` or `{"runs": [{"text": ...}]}` object.
fn runs_text(val: &Value) -> Option<String> {
    let text = if let Some(s) = val.get("simpleText").and_then(Value::as_str) {
        s.to_string()
    } else {
        val.get("runs")?
            .as_array()?
            .iter()
            .filter_map(|r| r.get("text").and_then(Value::as_str))
            .collect()
    };
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Parse the leading integer in text such as "18 songs", "1,024 videos" or "6".
fn leading_number(text: &str) -> Option<u32> {
    let digits: String = text
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.' || *c == '\u{a0}')
        .filter(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests;
