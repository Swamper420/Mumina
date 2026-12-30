//! YouTube Music, where artists, their albums, EPs and singles, and songs come from. Everything it
//! lists is played from YouTube by `yt-dlp`, like any other link.
//!
//! This reads what the site's own pages are made of (there is no official interface for it), asked
//! for in English and for the country the bot runs in.

mod pages;

use std::collections::HashSet;
use std::time::Duration;

use mumina_protocol::MusicReleaseInfo;
use serde_json::{Value, json};
use tracing::debug;

use self::pages::{
    parse_albums, parse_artist_name, parse_artist_picture, parse_artists, parse_cards,
    parse_shelves, parse_songs,
};
use crate::music::ytdlp::{ResolvedTrack, validate_media_url};

const MUSIC_ORIGIN: &str = "https://music.youtube.com";
const CLIENT_VERSION: &str = "1.20261216.01.00";
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";
/// Skips the consent page shown to visitors from the EU.
const CONSENT_COOKIE: &str = "SOCS=CAI";
const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(20);

/// What the site sends along to search only one kind of thing.
const ONLY_SONGS: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA==";
const ONLY_ALBUMS: &str = "EgWKAQIYAWoKEAkQChAFEAMQBA==";
const ONLY_ARTISTS: &str = "EgWKAQIgAWoKEAkQChAFEAMQBA==";

/// An artist found by a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedChannel {
    pub id: String,
    pub name: String,
    pub url: String,
    /// What is said about them ("72.2M monthly audience").
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
}

/// An album, EP or single.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResolvedRelease {
    pub title: String,
    /// A playlist link `yt-dlp` can read.
    pub url: String,
    /// The album cover, square.
    pub thumbnail_url: Option<String>,
    pub info: MusicReleaseInfo,
    /// Whose it is, among search results.
    pub artist: Option<String>,
}

/// An artist and everything they released.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResolvedChannelReleases {
    pub channel_name: String,
    /// A photo of them, square.
    pub picture_url: Option<String>,
    pub releases: Vec<ResolvedRelease>,
}

/// A channel link, by what it names the channel with.
#[derive(Debug, PartialEq, Eq)]
enum ChannelLink<'a> {
    Id(&'a str),
    /// "@name"
    Handle(&'a str),
}

#[derive(Debug, Clone)]
pub struct YouTubeMusic {
    http: reqwest::Client,
}

impl YouTubeMusic {
    #[must_use]
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn search_songs(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ResolvedTrack>, String> {
        let page = self.search(query, ONLY_SONGS).await?;
        Ok(first(parse_songs(&page), limit))
    }

    pub async fn search_albums(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ResolvedRelease>, String> {
        let page = self.search(query, ONLY_ALBUMS).await?;
        Ok(first(parse_albums(&page), limit))
    }

    pub async fn search_artists(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ResolvedChannel>, String> {
        let page = self.search(query, ONLY_ARTISTS).await?;
        Ok(first(parse_artists(&page), limit))
    }

    /// The artist whose channel `url` links to, with up to `limit` releases.
    pub async fn artist(&self, url: &str, limit: usize) -> Result<ResolvedChannelReleases, String> {
        let clean = validate_media_url(url)?;
        let id = match channel_link(&clean)? {
            ChannelLink::Id(id) => id.to_string(),
            ChannelLink::Handle(handle) => self.channel_id(handle).await?,
        };
        let page = self.browse(json!({ "browseId": id })).await?;
        let channel_name =
            parse_artist_name(&page).ok_or("YouTube Music has no artist page for this channel")?;
        Ok(ResolvedChannelReleases {
            channel_name,
            picture_url: parse_artist_picture(&page),
            releases: first(self.releases(&page).await, limit),
        })
    }

    /// Every release on an artist's page. YouTube Music lists 100 per kind at most.
    async fn releases(&self, page: &Value) -> Vec<ResolvedRelease> {
        let mut releases = Vec::new();
        for mut shelf in parse_shelves(page) {
            if let Some(target) = shelf.all {
                match self.browse(target).await {
                    Ok(page) => {
                        let all = parse_cards(&page, shelf.kind);
                        if all.len() > shelf.releases.len() {
                            shelf.releases = all;
                        }
                    }
                    Err(err) => debug!(error = %err, "only part of a discography could be read"),
                }
            }
            releases.append(&mut shelf.releases);
        }
        let mut seen = HashSet::new();
        releases.retain(|r| seen.insert(r.url.clone()));
        releases
    }

    async fn channel_id(&self, handle: &str) -> Result<String, String> {
        let url = format!("{MUSIC_ORIGIN}/{handle}");
        let found = self
            .ask("navigation/resolve_url", json!({ "url": url }))
            .await?;
        found
            .pointer("/endpoint/browseEndpoint/browseId")
            .and_then(Value::as_str)
            .filter(|id| is_channel_id(id))
            .map(str::to_string)
            .ok_or_else(|| format!("no channel called {handle} was found"))
    }

    async fn search(&self, query: &str, only: &str) -> Result<Value, String> {
        let query = query.trim();
        if query.is_empty() {
            return Err("type something to search for".into());
        }
        self.ask("search", json!({ "query": query, "params": only }))
            .await
    }

    /// Open a page: `target` is the link to it as another page has it.
    async fn browse(&self, target: Value) -> Result<Value, String> {
        let mut body = json!({});
        for key in ["browseId", "params"] {
            if let Some(value) = target.get(key) {
                body[key] = value.clone();
            }
        }
        self.ask("browse", body).await
    }

    async fn ask(&self, what: &str, mut body: Value) -> Result<Value, String> {
        body["context"] = json!({"client": {
            "clientName": "WEB_REMIX",
            "clientVersion": CLIENT_VERSION,
            "hl": "en",
        }});
        let request = self
            .http
            .post(format!(
                "{MUSIC_ORIGIN}/youtubei/v1/{what}?prettyPrint=false"
            ))
            .header("Content-Type", "application/json")
            .header("Origin", MUSIC_ORIGIN)
            .body(body.to_string());
        let text = fetch_text(request).await?;
        serde_json::from_str(&text).map_err(|e| format!("unreadable answer: {e}"))
    }
}

fn first<T>(mut found: Vec<T>, limit: usize) -> Vec<T> {
    found.truncate(limit);
    found
}

fn is_channel_id(id: &str) -> bool {
    id.starts_with("UC")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

/// Which channel a link is to; any page of the channel will do.
fn channel_link(url: &str) -> Result<ChannelLink<'_>, String> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let mut parts = rest.split(['/', '?', '#']);
    let host = parts.next().unwrap_or_default().to_ascii_lowercase();
    if host != "youtube.com" && !host.ends_with(".youtube.com") {
        return Err("only links to YouTube channels work here".into());
    }
    match (parts.next().unwrap_or_default(), parts.next()) {
        ("channel", Some(id)) if is_channel_id(id) => Ok(ChannelLink::Id(id)),
        (handle, _) if handle.len() > 1 && handle.starts_with('@') => {
            Ok(ChannelLink::Handle(handle))
        }
        ("c" | "user", Some(_)) => {
            Err("that kind of channel link is not supported; search for the artist by name".into())
        }
        _ => Err("this is not a link to a YouTube channel".into()),
    }
}

async fn fetch_text(request: reqwest::RequestBuilder) -> Result<String, String> {
    let mut resp = request
        .header("User-Agent", BROWSER_USER_AGENT)
        .header("Cookie", CONSENT_COOKIE)
        .timeout(FETCH_TIMEOUT)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_links_name_an_id_or_a_handle() {
        let id = "UCRr1xG_2WIDs18a6cIiCxeA";
        for link in [
            format!("https://www.youtube.com/channel/{id}"),
            format!("https://music.youtube.com/channel/{id}?si=abc"),
            format!("https://m.youtube.com/channel/{id}/releases"),
        ] {
            assert_eq!(channel_link(&link), Ok(ChannelLink::Id(id)), "{link}");
        }
        for link in [
            "https://www.youtube.com/@DaftPunk",
            "https://youtube.com/@DaftPunk/videos",
        ] {
            assert_eq!(channel_link(link), Ok(ChannelLink::Handle("@DaftPunk")));
        }
        for link in [
            "https://www.youtube.com/watch?v=aaaaaaaaaaa",
            "https://www.youtube.com/playlist?list=PL1",
            "https://www.youtube.com/channel/evil",
            "https://www.youtube.com/@",
            "https://www.youtube.com/user/daftpunk",
            "https://notyoutube.com/@DaftPunk",
            "https://www.youtube.com",
        ] {
            assert!(channel_link(link).is_err(), "{link}");
        }
    }
}
