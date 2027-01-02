//! `yt-dlp` integration for resolving URLs, playlists, YouTube searches, and downloading audio.
//!
//! Security: never invokes a shell; validates URLs strictly to `http://` / `https://`; always
//! passes `--` before untrusted URLs or search strings so arguments can never be interpreted as
//! `yt-dlp` flags.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Stdio;
use std::sync::{PoisonError, RwLock};
use std::time::Duration;

use mumina_protocol::clip_chars;
use serde_json::Value;
use tokio::process::Command;

use crate::music::cache::make_canonical_key;
use crate::music::thumb::find_downloaded_thumbnail;
use crate::music::youtube_music::{
    ResolvedChannel, ResolvedChannelReleases, ResolvedRelease, YouTubeMusic,
};

/// Result of downloading a track's audio (and optional thumbnail when `yt-dlp` provides one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedMedia {
    pub audio_path: PathBuf,
    pub thumbnail_path: Option<PathBuf>,
}

/// Metadata resolved for one audio item (before or after downloading).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTrack {
    pub canonical_key: String,
    pub source_url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_ms: Option<u64>,
    pub thumbnail_url: Option<String>,
}

/// Metadata resolved for a playlist (`!playlist <url> [offset]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPlaylist {
    pub title: Option<String>,
    pub entries: Vec<ResolvedTrack>,
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Abstraction over `yt-dlp` so integration tests can substitute a deterministic local resolver.
pub trait MediaResolver: Send + Sync {
    /// Version of the tool behind this resolver, when it has one; an error when it does not run.
    fn version(&self) -> BoxFuture<'_, Result<Option<String>, String>> {
        Box::pin(async { Ok(None) })
    }

    /// Run this copy of the tool from now on.
    fn use_tool(&self, _binary: PathBuf) {}

    /// Give the tool these cookies from now on.
    fn use_cookies(&self, _cookies: Option<PathBuf>) {}

    fn resolve_url<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<ResolvedTrack, String>>;

    fn search_youtube<'a>(
        &'a self,
        keywords: &'a str,
    ) -> BoxFuture<'a, Result<ResolvedTrack, String>>;

    /// Search YouTube and return up to `limit` matches so a user can pick one.
    fn search_youtube_many<'a>(
        &'a self,
        keywords: &'a str,
        _limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedTrack>, String>> {
        Box::pin(async move { Ok(vec![self.search_youtube(keywords).await?]) })
    }

    fn resolve_playlist<'a>(
        &'a self,
        url: &'a str,
        offset: usize,
        max_items: usize,
    ) -> BoxFuture<'a, Result<ResolvedPlaylist, String>>;

    fn download_audio<'a>(
        &'a self,
        url: &'a str,
        tmp_dir: &'a Path,
        stem: &'a str,
    ) -> BoxFuture<'a, Result<DownloadedMedia, String>>;

    /// Songs on YouTube Music, best match first.
    fn search_songs<'a>(
        &'a self,
        _query: &'a str,
        _limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedTrack>, String>> {
        Box::pin(async { Err("song search is not supported by this resolver".into()) })
    }

    /// Albums, EPs and singles on YouTube Music.
    fn search_albums<'a>(
        &'a self,
        _query: &'a str,
        _limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedRelease>, String>> {
        Box::pin(async { Err("album search is not supported by this resolver".into()) })
    }

    /// Artists on YouTube Music.
    fn search_channels<'a>(
        &'a self,
        _query: &'a str,
        _limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedChannel>, String>> {
        Box::pin(async { Err("artist search is not supported by this resolver".into()) })
    }

    /// The releases (albums, EPs, singles) of the artist with this channel.
    fn resolve_channel_releases<'a>(
        &'a self,
        _channel_url: &'a str,
        _max_releases: usize,
    ) -> BoxFuture<'a, Result<ResolvedChannelReleases, String>> {
        Box::pin(async { Err("artist releases are not supported by this resolver".into()) })
    }

    /// Best-effort standalone thumbnail fetch (used to backfill thumbnails for tracks cached
    /// before thumbnails were enabled).
    fn download_thumbnail<'a>(
        &'a self,
        _url: &'a str,
        _tmp_dir: &'a Path,
        _stem: &'a str,
    ) -> BoxFuture<'a, Option<PathBuf>> {
        Box::pin(async { None })
    }
}

/// Maximum stdout or stderr captured from a single `yt-dlp` invocation (1 MiB).
const MAX_YTDLP_OUTPUT_BYTES: usize = 1024 * 1024;

/// Validate that a user-supplied URL is a safe `http://` or `https://` URL before passing it to
/// `yt-dlp`. Rejects `localhost` and loopback/private/link-local/unspecified/multicast IPs.
pub fn validate_media_url(raw: &str) -> Result<String, String> {
    let url = raw.trim();
    if url.is_empty() {
        return Err("URL cannot be empty".into());
    }
    if url.len() > 2048 {
        return Err("URL is too long".into());
    }
    if url.starts_with('-') || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("URL contains invalid characters".into());
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(|| "only http:// and https:// URLs are allowed".to_string())?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);
    let host = if let Some(inner) = host_port.strip_prefix('[') {
        let Some((addr, _)) = inner.split_once(']') else {
            return Err("URL has an invalid IPv6 host".into());
        };
        addr
    } else {
        host_port.split_once(':').map_or(host_port, |(h, _)| h)
    };
    if host.is_empty() {
        return Err("URL has no valid host".into());
    }
    let host_lower = host.trim_end_matches('.').to_ascii_lowercase();
    if host_lower == "localhost" || host_lower.ends_with(".localhost") {
        return Err("URL host is not allowed".into());
    }
    if let Ok(ip) = host_lower.parse::<std::net::IpAddr>() {
        if is_disallowed_ip(ip) {
            return Err("URL IP address is not allowed".into());
        }
    } else if !host_lower.contains('.') {
        return Err("URL has no valid host".into());
    }
    Ok(url.to_string())
}

fn is_disallowed_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
        }
        std::net::IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_disallowed_ip(std::net::IpAddr::V4(v4));
            }
            let seg0 = v6.segments()[0];
            let is_unique_local = (seg0 & 0xfe00) == 0xfc00;
            let is_link_local = (seg0 & 0xffc0) == 0xfe80;
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || is_unique_local
                || is_link_local
        }
    }
}

async fn read_capped<R: tokio::io::AsyncRead + Unpin>(
    mut reader: R,
    cap: usize,
    drain_excess: bool,
) -> Result<(Vec<u8>, bool), std::io::Error> {
    use tokio::io::AsyncReadExt;
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    let mut truncated = false;
    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        if out.len() < cap {
            let take = (cap - out.len()).min(n);
            out.extend_from_slice(&buf[..take]);
            if take < n {
                truncated = true;
                if !drain_excess {
                    break;
                }
            }
        } else {
            truncated = true;
            if !drain_excess {
                break;
            }
        }
    }
    Ok((out, truncated))
}

/// How often `yt-dlp` tries a failed download, or a piece of one, again.
const RETRIES: u8 = 2;

/// Configuration for the real `yt-dlp` subprocess resolver.
#[derive(Debug, Clone)]
pub struct YtDlpConfig {
    pub binary: PathBuf,
    pub cookies_file: Option<PathBuf>,
    pub probe_timeout: Duration,
    /// Reading a playlist link (YouTube hands out about 100 songs per request).
    pub playlist_timeout: Duration,
    pub download_timeout: Duration,
}

impl Default for YtDlpConfig {
    fn default() -> Self {
        Self {
            binary: PathBuf::from("yt-dlp"),
            cookies_file: None,
            probe_timeout: Duration::from_secs(45),
            playlist_timeout: Duration::from_secs(300),
            download_timeout: Duration::from_secs(300),
        }
    }
}

/// Real `yt-dlp` backend invoking the configured binary directly without a shell.
#[derive(Debug)]
pub struct YtDlpResolver {
    config: YtDlpConfig,
    /// `binary` and `cookies_file` of `config`, which may change while the bot runs.
    tool: RwLock<(PathBuf, Option<PathBuf>)>,
    music: YouTubeMusic,
}

impl YtDlpResolver {
    #[must_use]
    pub fn new(config: YtDlpConfig) -> Self {
        mumina_session::install_tls_crypto_provider();
        let http = reqwest::Client::builder().build().unwrap_or_default();
        Self {
            tool: RwLock::new((config.binary.clone(), config.cookies_file.clone())),
            config,
            music: YouTubeMusic::new(http),
        }
    }

    fn tool(&self) -> (PathBuf, Option<PathBuf>) {
        let tool = self.tool.read();
        tool.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Verify `yt-dlp` is runnable and return its version string.
    pub async fn check_version(&self) -> Result<String, String> {
        let out = self
            .run_ytdlp(&["--version".to_string()], Duration::from_secs(10))
            .await?;
        Ok(out.trim().to_string())
    }

    fn base_args(&self) -> Vec<String> {
        let mut args = vec![
            "--ignore-config".to_string(),
            "--no-warnings".to_string(),
            "--no-progress".to_string(),
            "--max-filesize".to_string(),
            "256M".to_string(),
            "--proto".to_string(),
            "http,https".to_string(),
            // A song that fails is skipped soon instead of holding up the queue (default: 10).
            "--retries".to_string(),
            RETRIES.to_string(),
            "--fragment-retries".to_string(),
            RETRIES.to_string(),
        ];
        if let Some(cookies) = self.tool().1 {
            args.push("--cookies".to_string());
            args.push(cookies.to_string_lossy().into_owned());
        }
        args
    }

    async fn run_ytdlp(&self, args: &[String], timeout: Duration) -> Result<String, String> {
        let (binary, _) = self.tool();
        let mut cmd = Command::new(&binary);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd.spawn().map_err(|e| {
            format!(
                "failed to launch '{}': {e} (is yt-dlp installed and in PATH?)",
                binary.display()
            )
        })?;

        let stdout_pipe = child
            .stdout
            .take()
            .ok_or_else(|| "yt-dlp stdout pipe unavailable".to_string())?;
        let stderr_pipe = child
            .stderr
            .take()
            .ok_or_else(|| "yt-dlp stderr pipe unavailable".to_string())?;

        let result = tokio::time::timeout(timeout, async {
            let stdout_fut = read_capped(stdout_pipe, MAX_YTDLP_OUTPUT_BYTES, false);
            let stderr_fut = read_capped(stderr_pipe, MAX_YTDLP_OUTPUT_BYTES, true);
            let (stdout_res, stderr_res, status_res) =
                tokio::join!(stdout_fut, stderr_fut, child.wait());
            (stdout_res, stderr_res, status_res)
        })
        .await
        .map_err(|_| format!("yt-dlp timed out after {}s", timeout.as_secs()))?;

        let (stdout, stdout_truncated) = result
            .0
            .map_err(|e| format!("yt-dlp stdout read error: {e}"))?;
        let (stderr, _) = result
            .1
            .map_err(|e| format!("yt-dlp stderr read error: {e}"))?;
        let status = result.2.map_err(|e| format!("yt-dlp process error: {e}"))?;

        if !status.success() {
            let stderr = String::from_utf8_lossy(&stderr);
            let msg = summarize_stderr(&stderr);
            return Err(format!("yt-dlp failed: {msg}"));
        }
        if stdout_truncated {
            return Err(format!(
                "yt-dlp output exceeded {} bytes limit",
                MAX_YTDLP_OUTPUT_BYTES
            ));
        }
        Ok(String::from_utf8_lossy(&stdout).into_owned())
    }
}

impl MediaResolver for YtDlpResolver {
    fn version(&self) -> BoxFuture<'_, Result<Option<String>, String>> {
        Box::pin(async { self.check_version().await.map(Some) })
    }

    fn use_tool(&self, binary: PathBuf) {
        let mut tool = self.tool.write().unwrap_or_else(PoisonError::into_inner);
        tool.0 = binary;
    }

    fn use_cookies(&self, cookies: Option<PathBuf>) {
        let mut tool = self.tool.write().unwrap_or_else(PoisonError::into_inner);
        tool.1 = cookies;
    }

    fn resolve_url<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<ResolvedTrack, String>> {
        Box::pin(async move {
            let clean = validate_media_url(url)?;
            let mut args = self.base_args();
            args.extend([
                "--no-playlist".to_string(),
                "--dump-single-json".to_string(),
                "--skip-download".to_string(),
                "--".to_string(),
                clean.clone(),
            ]);
            let stdout = self.run_ytdlp(&args, self.config.probe_timeout).await?;
            parse_single_track_json(&stdout, &clean)
        })
    }

    fn search_youtube<'a>(
        &'a self,
        keywords: &'a str,
    ) -> BoxFuture<'a, Result<ResolvedTrack, String>> {
        Box::pin(async move {
            let query = keywords.trim();
            if query.is_empty() {
                return Err("search keywords cannot be empty".into());
            }
            let target = format!("ytsearch1:{query}");
            let mut args = self.base_args();
            args.extend([
                "--no-playlist".to_string(),
                "--dump-single-json".to_string(),
                "--skip-download".to_string(),
                "--".to_string(),
                target,
            ]);
            let stdout = self.run_ytdlp(&args, self.config.probe_timeout).await?;
            parse_single_track_json(&stdout, "")
        })
    }

    fn search_youtube_many<'a>(
        &'a self,
        keywords: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedTrack>, String>> {
        Box::pin(async move {
            let query = keywords.trim();
            if query.is_empty() {
                return Err("search keywords cannot be empty".into());
            }
            let count = limit.clamp(1, 10);
            let target = format!("ytsearch{count}:{query}");
            let mut args = self.base_args();
            args.extend([
                "--flat-playlist".to_string(),
                "--dump-single-json".to_string(),
                "--skip-download".to_string(),
                "--".to_string(),
                target,
            ]);
            let stdout = self.run_ytdlp(&args, self.config.probe_timeout).await?;
            parse_search_results_json(&stdout)
        })
    }

    fn search_songs<'a>(
        &'a self,
        query: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedTrack>, String>> {
        Box::pin(self.music.search_songs(query, limit))
    }

    fn search_albums<'a>(
        &'a self,
        query: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedRelease>, String>> {
        Box::pin(self.music.search_albums(query, limit))
    }

    fn search_channels<'a>(
        &'a self,
        query: &'a str,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ResolvedChannel>, String>> {
        Box::pin(self.music.search_artists(query, limit))
    }

    fn resolve_channel_releases<'a>(
        &'a self,
        channel_url: &'a str,
        max_releases: usize,
    ) -> BoxFuture<'a, Result<ResolvedChannelReleases, String>> {
        Box::pin(self.music.artist(channel_url, max_releases))
    }

    fn resolve_playlist<'a>(
        &'a self,
        url: &'a str,
        offset: usize,
        max_items: usize,
    ) -> BoxFuture<'a, Result<ResolvedPlaylist, String>> {
        Box::pin(async move {
            let clean = validate_media_url(url)?;
            let start = offset.max(1);
            let end = start.saturating_add(max_items.max(1)).saturating_sub(1);
            let mut args = self.base_args();
            args.extend([
                "--flat-playlist".to_string(),
                "--dump-single-json".to_string(),
                "--skip-download".to_string(),
                "--playlist-start".to_string(),
                start.to_string(),
                "--playlist-end".to_string(),
                end.to_string(),
                "--".to_string(),
                clean.clone(),
            ]);
            let stdout = self.run_ytdlp(&args, self.config.playlist_timeout).await?;
            parse_playlist_json(&stdout, &clean)
        })
    }

    fn download_audio<'a>(
        &'a self,
        url: &'a str,
        tmp_dir: &'a Path,
        stem: &'a str,
    ) -> BoxFuture<'a, Result<DownloadedMedia, String>> {
        Box::pin(async move {
            let clean = validate_media_url(url)?;
            let template = tmp_dir.join(format!("{stem}.%(ext)s"));
            let mut args = self.base_args();
            args.extend([
                "--no-playlist".to_string(),
                "--no-part".to_string(),
                "--no-mtime".to_string(),
                "--write-thumbnail".to_string(),
                "-f".to_string(),
                "bestaudio[ext=webm]/bestaudio[ext=m4a]/bestaudio[ext=opus]/bestaudio/best"
                    .to_string(),
                "-o".to_string(),
                template.to_string_lossy().into_owned(),
                "--print".to_string(),
                "after_move:filepath".to_string(),
                "--".to_string(),
                clean,
            ]);
            let stdout = self.run_ytdlp(&args, self.config.download_timeout).await?;
            let path_line = stdout
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .ok_or_else(|| "yt-dlp did not report a downloaded file path".to_string())?;
            let audio_path = PathBuf::from(path_line);
            if !audio_path.is_file() {
                return Err(format!(
                    "yt-dlp reported '{}', which does not exist",
                    audio_path.display()
                ));
            }
            let canon_dir = tmp_dir
                .canonicalize()
                .map_err(|e| format!("cannot canonicalize download dir: {e}"))?;
            let canon_audio = audio_path
                .canonicalize()
                .map_err(|e| format!("cannot canonicalize downloaded file: {e}"))?;
            if !canon_audio.starts_with(&canon_dir) {
                return Err("yt-dlp returned a path outside the download directory".to_string());
            }
            let thumbnail_path = find_downloaded_thumbnail(tmp_dir, stem, Some(&canon_audio));
            Ok(DownloadedMedia {
                audio_path: canon_audio,
                thumbnail_path,
            })
        })
    }

    fn download_thumbnail<'a>(
        &'a self,
        url: &'a str,
        tmp_dir: &'a Path,
        stem: &'a str,
    ) -> BoxFuture<'a, Option<PathBuf>> {
        Box::pin(async move {
            let clean = validate_media_url(url).ok()?;
            let template = tmp_dir.join(format!("{stem}.%(ext)s"));
            let mut args = self.base_args();
            args.extend([
                "--no-playlist".to_string(),
                "--skip-download".to_string(),
                "--write-thumbnail".to_string(),
                "-o".to_string(),
                template.to_string_lossy().into_owned(),
                "--".to_string(),
                clean,
            ]);
            self.run_ytdlp(&args, self.config.probe_timeout)
                .await
                .ok()?;
            find_downloaded_thumbnail(tmp_dir, stem, None)
        })
    }
}

fn summarize_stderr(stderr: &str) -> String {
    let picked = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| l.starts_with("ERROR:") || !l.is_empty())
        .unwrap_or("unknown error");
    let cleaned = picked.strip_prefix("ERROR:").map_or(picked, str::trim);
    if cleaned.chars().count() > 220 {
        format!("{}...", clip_chars(cleaned, 220))
    } else {
        cleaned.to_string()
    }
}

/// Parse yt-dlp `--dump-single-json` output for a single URL or `ytsearch1:` query.
pub fn parse_single_track_json(raw: &str, fallback_url: &str) -> Result<ResolvedTrack, String> {
    let val: Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("invalid yt-dlp JSON: {e}"))?;
    // `ytsearch1:` wraps its result inside `{ "_type": "playlist", "entries": [ { ... } ] }`.
    let target = if let Some(entries) = val.get("entries").and_then(Value::as_array) {
        entries
            .iter()
            .find(|e| !e.is_null())
            .ok_or_else(|| "no matching results found".to_string())?
    } else {
        &val
    };
    json_entry_to_track(target, fallback_url)
}

/// Parse yt-dlp `--flat-playlist --dump-single-json` output for a `ytsearchN:` query.
pub fn parse_search_results_json(raw: &str) -> Result<Vec<ResolvedTrack>, String> {
    let val: Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("invalid yt-dlp JSON: {e}"))?;
    if let Some(entries_arr) = val.get("entries").and_then(Value::as_array) {
        let mut entries = Vec::with_capacity(entries_arr.len());
        for entry in entries_arr {
            if entry.is_null() {
                continue;
            }
            if let Ok(track) = json_entry_to_track(entry, "") {
                entries.push(track);
            }
        }
        Ok(entries)
    } else if val.is_null() {
        Ok(Vec::new())
    } else {
        Ok(vec![json_entry_to_track(&val, "")?])
    }
}

/// Parse yt-dlp `--flat-playlist --dump-single-json` output into a playlist of tracks.
pub fn parse_playlist_json(raw: &str, fallback_url: &str) -> Result<ResolvedPlaylist, String> {
    let val: Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("invalid yt-dlp JSON: {e}"))?;
    let title = str_field(&val, "title");
    if let Some(entries_arr) = val.get("entries").and_then(Value::as_array) {
        let mut entries = Vec::with_capacity(entries_arr.len());
        for entry in entries_arr {
            if entry.is_null() {
                continue;
            }
            if let Ok(track) = json_entry_to_track(entry, "") {
                entries.push(track);
            }
        }
        if entries.is_empty() {
            return Err("playlist contains no playable items at that offset".into());
        }
        Ok(ResolvedPlaylist { title, entries })
    } else {
        // URL turned out to be a single video rather than a playlist.
        let one = json_entry_to_track(&val, fallback_url)?;
        Ok(ResolvedPlaylist {
            title,
            entries: vec![one],
        })
    }
}

fn json_entry_to_track(entry: &Value, fallback_url: &str) -> Result<ResolvedTrack, String> {
    let extractor = str_field(entry, "extractor_key")
        .or_else(|| str_field(entry, "ie_key"))
        .or_else(|| str_field(entry, "extractor"));
    let id = str_field(entry, "id");
    let source_url = str_field(entry, "webpage_url")
        .or_else(|| str_field(entry, "original_url"))
        .or_else(|| {
            str_field(entry, "url")
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        })
        .or_else(|| {
            // Flat YouTube playlist entries often provide only `id` + `ie_key: "Youtube"`.
            let ext = extractor.as_deref().unwrap_or("");
            if ext.to_ascii_lowercase().starts_with("youtube")
                && let Some(vid) = &id
            {
                return Some(format!("https://www.youtube.com/watch?v={vid}"));
            }
            None
        })
        .or_else(|| (!fallback_url.is_empty()).then(|| fallback_url.to_string()))
        .ok_or_else(|| "yt-dlp entry has no playable URL".to_string())?;

    let title = str_field(entry, "title")
        .or_else(|| str_field(entry, "fulltitle"))
        .unwrap_or_else(|| source_url.clone());
    // Skip deleted/private YouTube placeholder entries in flat playlists.
    if matches!(title.as_str(), "[Deleted video]" | "[Private video]") {
        return Err(format!("unavailable item: {title}"));
    }

    let uploader = str_field(entry, "uploader")
        .or_else(|| str_field(entry, "channel"))
        .or_else(|| str_field(entry, "artist"));
    let duration_ms = entry
        .get("duration")
        .and_then(Value::as_f64)
        .filter(|&d| d.is_finite() && d > 0.0)
        .map(|d| (d * 1000.0).round() as u64);

    let canonical_key = make_canonical_key(extractor.as_deref(), id.as_deref(), &source_url);
    let thumbnail_url = pick_thumbnail_url(entry).or_else(|| {
        canonical_key
            .strip_prefix("youtube:")
            .filter(|vid| !vid.is_empty())
            .map(|vid| format!("https://i.ytimg.com/vi/{vid}/mqdefault.jpg"))
    });
    Ok(ResolvedTrack {
        canonical_key,
        source_url,
        title,
        uploader,
        duration_ms,
        thumbnail_url,
    })
}

/// Pick a compact preview thumbnail URL from a `yt-dlp` JSON entry (`thumbnails` array or
/// `thumbnail` string). Prefers the smallest image at least 120 px on its longer side.
pub(crate) fn pick_thumbnail_url(entry: &Value) -> Option<String> {
    if let Some(thumbs) = entry.get("thumbnails").and_then(Value::as_array) {
        let mut best_ge: Option<(u64, String)> = None;
        let mut best_lt: Option<(u64, String)> = None;
        let mut fallback: Option<String> = None;
        for t in thumbs {
            let Some(raw) = str_field(t, "url") else {
                continue;
            };
            let url = if raw.starts_with("//") {
                format!("https:{raw}")
            } else if raw.starts_with("https://") || raw.starts_with("http://") {
                raw
            } else {
                continue;
            };
            let w = t.get("width").and_then(Value::as_u64).unwrap_or(0);
            let h = t.get("height").and_then(Value::as_u64).unwrap_or(0);
            let dim = w.max(h);
            if dim >= 120 {
                if best_ge.as_ref().is_none_or(|(d, _)| dim < *d) {
                    best_ge = Some((dim, url));
                }
            } else if dim > 0 {
                if best_lt.as_ref().is_none_or(|(d, _)| dim > *d) {
                    best_lt = Some((dim, url));
                }
            } else {
                fallback = Some(url);
            }
        }
        if let Some((_, url)) = best_ge.or(best_lt) {
            return Some(url);
        }
        if fallback.is_some() {
            return fallback;
        }
    }
    str_field(entry, "thumbnail").and_then(|raw| {
        if raw.starts_with("//") {
            Some(format!("https:{raw}"))
        } else if raw.starts_with("https://") || raw.starts_with("http://") {
            Some(raw)
        } else {
            None
        }
    })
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
    fn long_errors_are_cut_between_characters() {
        let short = summarize_stderr("WARNING: x\nERROR: Video unavailable\n");
        assert_eq!(short, "Video unavailable");
        let long = summarize_stderr(&format!("ERROR: a{}", "ä".repeat(400)));
        assert_eq!(long.chars().count(), 223);
    }

    #[test]
    fn validates_media_urls_safely() {
        assert!(validate_media_url("https://youtu.be/dQw4w9WgXcQ").is_ok());
        assert!(validate_media_url("http://soundcloud.com/a/b").is_ok());
        assert!(validate_media_url("https://93.184.216.34/audio.mp3").is_ok());
        assert!(validate_media_url("file:///etc/passwd").is_err());
        assert!(validate_media_url("--exec=evil").is_err());
        assert!(validate_media_url("https://example.com/a b").is_err());
        assert!(validate_media_url("javascript:alert(1)").is_err());
        assert!(validate_media_url("").is_err());
        // SSRF rejections: localhost, loopback, private, link-local, unspecified, multicast.
        for bad in [
            "http://localhost/audio",
            "http://localhost:8080/audio",
            "http://LOCALHOST./audio",
            "http://sub.localhost/audio",
            "http://127.0.0.1/audio",
            "http://127.0.0.1:9000/audio",
            "http://10.0.0.1/audio",
            "http://172.16.0.1/audio",
            "http://192.168.1.1/audio",
            "http://169.254.169.254/latest/meta-data/",
            "http://0.0.0.0/audio",
            "http://224.0.0.1/audio",
            "http://[::1]/audio",
            "http://[::1]:8080/audio",
            "http://[::]/audio",
            "http://[fc00::1]/audio",
            "http://[fe80::1]/audio",
            "http://[ff02::1]/audio",
            "http://[::ffff:127.0.0.1]/audio",
            "http://user:pass@127.0.0.1/audio",
        ] {
            assert!(
                validate_media_url(bad).is_err(),
                "expected SSRF reject for {bad}"
            );
        }
    }

    #[test]
    fn parses_youtube_search_and_flat_playlist_json() {
        let search_json = r#"{
            "_type": "playlist",
            "entries": [{
                "id": "dQw4w9WgXcQ",
                "extractor_key": "Youtube",
                "title": "Rick Astley - Never Gonna Give You Up",
                "uploader": "Rick Astley",
                "duration": 212.4,
                "webpage_url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
            }]
        }"#;
        let track = parse_single_track_json(search_json, "").expect("parse search");
        assert_eq!(track.canonical_key, "youtube:dQw4w9WgXcQ");
        assert_eq!(track.title, "Rick Astley - Never Gonna Give You Up");
        assert_eq!(track.uploader.as_deref(), Some("Rick Astley"));
        assert_eq!(track.duration_ms, Some(212_400));

        let playlist_json = r#"{
            "title": "Chill Mix",
            "entries": [
                {"id": "aaaaaaaaaaa", "ie_key": "Youtube", "title": "Song A", "duration": 120},
                {"id": "deleted0000", "ie_key": "Youtube", "title": "[Deleted video]"},
                {"id": "12345", "ie_key": "Soundcloud", "title": "SC Track", "url": "https://soundcloud.com/u/t", "duration": 95.5}
            ]
        }"#;
        let pl = parse_playlist_json(playlist_json, "https://youtube.com/playlist?list=PL1")
            .expect("parse playlist");
        assert_eq!(pl.title.as_deref(), Some("Chill Mix"));
        assert_eq!(pl.entries.len(), 2);
        assert_eq!(
            pl.entries[0].source_url,
            "https://www.youtube.com/watch?v=aaaaaaaaaaa"
        );
        assert_eq!(pl.entries[0].canonical_key, "youtube:aaaaaaaaaaa");
        assert_eq!(pl.entries[1].canonical_key, "soundcloud:12345");
        assert_eq!(pl.entries[1].duration_ms, Some(95_500));

        let multi_search_json = r#"{
            "_type": "playlist",
            "entries": [
                {"id": "aaaaaaaaaaa", "ie_key": "Youtube", "title": "First Hit", "channel": "Artist A", "duration": 180},
                null,
                {"id": "deleted0000", "ie_key": "Youtube", "title": "[Private video]"},
                {"id": "bbbbbbbbbbb", "ie_key": "Youtube", "title": "Second Hit", "uploader": "Artist B", "duration": 245.2}
            ]
        }"#;
        let hits = parse_search_results_json(multi_search_json).expect("parse multi search");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].canonical_key, "youtube:aaaaaaaaaaa");
        assert_eq!(hits[0].uploader.as_deref(), Some("Artist A"));
        assert_eq!(
            hits[0].source_url,
            "https://www.youtube.com/watch?v=aaaaaaaaaaa"
        );
        assert_eq!(hits[1].canonical_key, "youtube:bbbbbbbbbbb");
        assert_eq!(hits[1].duration_ms, Some(245_200));

        let empty_search = r#"{"_type": "playlist", "entries": []}"#;
        assert!(parse_search_results_json(empty_search).unwrap().is_empty());
    }
}
