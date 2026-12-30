//! Bot panels: structured, interactive UI that bots publish for clients, carried on
//! `StreamKind::BotPanel`.
//!
//! A bot publishes its current panel (today: a music player) and the server keeps the latest one
//! per bot session and pushes it to every open BotPanel stream. Clients send typed requests to a
//! bot (play, skip, list history, fetch a thumbnail ...); the server forwards each one to the bot
//! together with the authenticated sender, and routes the bot's answer back to that sender only.
//!
//! The server never interprets panels, requests or responses: it is a relay, like it is for voice.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{MusicReleaseInfo, MusicSettingsReply, MusicSettingsRequest, SessionId};

/// Longest queue a music panel carries (`MusicPanel::queue_total` counts the rest).
pub const MAX_PANEL_QUEUE: usize = 16;
/// Largest page a bot answers for history / library listings.
pub const MAX_PANEL_PAGE: u16 = 200;
/// Longest text field (titles, names) a bot puts in a panel, in characters.
pub const MAX_PANEL_TEXT: usize = 300;
/// Longest saved-playlist name, in characters.
pub const MAX_PLAYLIST_NAME: usize = 80;
/// Largest piece of a song file a bot sends in one `MusicResponse::SongFile`.
pub const MAX_SONG_CHUNK: u32 = 512 * 1024;
/// Most songs, albums and artists each that a bot returns in one `MusicResponse::SearchResults`.
pub const MAX_SEARCH_RESULTS: u8 = 10;
/// Most artists a bot returns in one `MusicResponse::Channels`.
pub const MAX_CHANNEL_RESULTS: u8 = 10;
/// Most releases of one artist a bot returns in `MusicResponse::ChannelReleases`.
pub const MAX_ARTIST_RELEASES: usize = 500;
/// Most songs whose covers stand for a playlist (`MusicPlaylistSummary::cover_keys`).
pub const MAX_PLAYLIST_COVERS: usize = 4;
/// Most sources or item ids in one request.
pub const MAX_MUSIC_BATCH: usize = 10_000;

/// What a bot shows. Clients ignore panel kinds they do not know how to draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotPanel {
    Music(MusicPanel),
}

/// A request from a client to one bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotPanelRequest {
    Music(MusicRequest),
    /// Only for bots whose panel has [`MusicPanel::settings`]; older ones do not know it.
    Settings(MusicSettingsRequest),
}

/// A bot's answer to one request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotPanelResponse {
    /// The request was carried out; `message` is a short human-readable result.
    Done {
        message: Option<String>,
    },
    /// The request was refused or failed.
    Failed {
        message: String,
    },
    Music(MusicResponse),
    Settings(Box<MusicSettingsReply>),
}

/// One bot's published panel as the server hands it out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotPanelEntry {
    pub bot_session_id: SessionId,
    /// How long the server held this panel before sending it (time-based fields such as
    /// `MusicPanel::position_ms` are this much older than "now").
    pub age_ms: u32,
    pub panel: BotPanel,
}

/// Frames on `StreamKind::BotPanel`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotPanelFrame {
    /// Bot -> server: set or replace this bot's panel.
    Publish(BotPanel),
    /// Bot -> server: take this bot's panel down.
    Retract,
    /// Bot -> server: answer request `request_id` of session `to_session_id`.
    Respond {
        to_session_id: SessionId,
        request_id: u64,
        response: BotPanelResponse,
    },

    /// Client -> server: ask bot `bot_session_id` to do something.
    Request {
        bot_session_id: SessionId,
        request_id: u64,
        request: BotPanelRequest,
    },

    /// Server -> client: every published panel, sent once when the stream opens.
    Snapshot { panels: Vec<BotPanelEntry> },
    /// Server -> client: a bot published a new panel.
    Updated(BotPanelEntry),
    /// Server -> client: a bot's panel is gone (retracted, or the bot left).
    Removed { bot_session_id: SessionId },
    /// Server -> client: a bot answered one of our requests.
    Reply {
        bot_session_id: SessionId,
        request_id: u64,
        response: BotPanelResponse,
    },

    /// Server -> bot: an authenticated session asks for something.
    Incoming {
        from_session_id: SessionId,
        from_nickname: String,
        request_id: u64,
        request: BotPanelRequest,
    },
    /// Server -> either side: a frame was refused.
    Error {
        request_id: Option<u64>,
        message: String,
    },
}

// ---- Music player panel -------------------------------------------------------------------------

/// Transport state of a music bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MusicStatus {
    #[default]
    Stopped,
    /// Downloading or opening the current track.
    Loading,
    Playing,
    Paused,
}

/// Queue repeat mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MusicRepeat {
    #[default]
    Off,
    One,
    All,
}

/// One song as a music bot describes it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MusicTrack {
    /// Stable identity of the song (canonical media key, else its URL); also the thumbnail key.
    pub key: String,
    pub title: String,
    pub artist: Option<String>,
    pub duration_ms: Option<u64>,
    /// Public `http(s)` link to the song, when it has one.
    pub url: Option<String>,
    /// Who queued it (empty when unknown).
    pub requested_by: String,
    /// Saved in the bot's local song cache.
    pub cached: bool,
    /// The bot has cover art for it (`MusicRequest::Thumbnail`).
    pub has_thumbnail: bool,
}

/// A music bot's player state.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MusicPanel {
    pub status: MusicStatus,
    /// 0-based queue index of the current (or selected) track.
    pub current_index: Option<u32>,
    pub current: Option<MusicTrack>,
    /// Playback position when the bot published this panel.
    pub position_ms: u64,
    pub volume_pct: u8,
    pub repeat: MusicRepeat,
    /// The queue from the start (at most `MAX_PANEL_QUEUE` entries).
    pub queue: Vec<MusicTrack>,
    /// Length of the whole queue.
    pub queue_total: u32,
    /// Stable occurrence IDs in playback order. Track metadata after the preview is read in pages.
    pub queue_ids: Vec<u64>,
    pub queue_revision: u64,
    /// Remaining duration at publication, absent for queues with unknown durations.
    pub remaining_ms: Option<u64>,
    /// Songs in the bot's local cache.
    pub library_count: u32,
    /// Bytes the bot's local cache holds.
    pub library_bytes: u64,
    /// Size limit of the bot's local cache, when it has one.
    pub library_limit_bytes: Option<u64>,
    /// What `MusicRequest::UndoQueue` would bring back ("3 songs"), if anything.
    pub undo: Option<String>,
    /// Latest notable event the bot wants people to see (a failed track ...).
    pub notice: Option<String>,
    /// Something its owner should fix (an outdated `yt-dlp` ...), shown for as long as it is so.
    pub warning: Option<String>,
    /// Chat command prefix (`!`), for help texts.
    pub command_prefix: String,
    /// SuperUsers can change this bot's settings ([`BotPanelRequest::Settings`]). An older server
    /// drops this field, and could not pass on the requests either.
    #[serde(default)]
    pub settings: bool,
}

impl MusicPanel {
    /// Playback position `elapsed` after this panel was produced (frozen unless playing, clamped
    /// to the current track's duration when known).
    #[must_use]
    pub fn position_after(&self, elapsed: Duration) -> u64 {
        let advanced = if self.status == MusicStatus::Playing {
            self.position_ms
                .saturating_add(u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        } else {
            self.position_ms
        };
        match self.current.as_ref().and_then(|t| t.duration_ms) {
            Some(duration) => advanced.min(duration),
            None => advanced,
        }
    }
}

/// Where enqueued songs go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MusicPlacement {
    /// After the last queued song.
    #[default]
    End,
    /// Right after the current song.
    Next,
    /// Right after the current song, and start playing it now.
    Now,
}

/// A song (or a set of songs) a client points a music bot at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicSource {
    /// A song or playlist link (`http(s)` only).
    Link { url: String },
    /// Search YouTube and take the best match.
    Search { query: String },
    /// A song in the bot's local cache.
    Library { track_id: i64 },
    /// A song from the play history.
    History { entry_id: i64 },
    /// A song in the current queue (0-based).
    Queue { entry_id: u64 },
    /// Every song of a saved playlist.
    Playlist { playlist_id: i64 },
    /// One song of a saved playlist.
    PlaylistItem { playlist_id: i64, item_id: i64 },
}

/// What to do with songs that are already there (`MusicRequest::ResolveDuplicates`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MusicDuplicates {
    /// Add only the songs that are not there yet.
    #[default]
    Skip,
    AddAll,
}

/// Which queued songs `MusicRequest::ClearQueue` drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MusicClear {
    /// Everything; playback stops.
    #[default]
    All,
    /// The songs before the current one.
    Played,
    /// The songs after the current one.
    Upcoming,
}

/// What a saved playlist holds, so clients can keep albums apart from handmade lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub enum MusicPlaylistKind {
    /// Put together by someone.
    #[default]
    Playlist,
    /// One release of `MusicPlaylistSummary::artist`: an album, EP or single
    /// (`MusicPlaylistSummary::release`).
    Album,
    /// Several releases of `MusicPlaylistSummary::artist` in one list.
    Discography,
}

/// Order of a library listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MusicLibrarySort {
    /// Most recently played first.
    #[default]
    Recent,
    MostPlayed,
    Title,
    /// Most recently downloaded first.
    Added,
}

/// What a client can ask a music bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicRequest {
    Pause,
    /// Resume when paused; start the queue when stopped.
    Resume,
    Stop,
    Next,
    Previous,
    Seek {
        position_ms: u64,
    },
    SetVolume {
        pct: u8,
    },
    SetRepeat(MusicRepeat),
    /// Shuffle the songs after the current one.
    Shuffle,

    QueuePage {
        revision: u64,
        offset: u32,
        limit: u16,
    },
    PlayQueued {
        entry_id: u64,
    },
    RemoveQueued {
        entry_ids: Vec<u64>,
        revision: u64,
    },
    /// Move songs, kept in queue order, in front of the song at 0-based `before` (the queue
    /// length moves them to the end). `before` counts positions as they are at `revision`.
    MoveQueued {
        entry_ids: Vec<u64>,
        before: u32,
        revision: u64,
    },
    ClearQueue {
        scope: MusicClear,
        revision: u64,
    },
    /// Bring back the songs the last `RemoveQueued` or `ClearQueue` took out
    /// (`MusicPanel::undo`).
    UndoQueue,
    /// Queue everything in `sources`, in order or (`shuffle`) mixed.
    Enqueue {
        sources: Vec<MusicSource>,
        placement: MusicPlacement,
        shuffle: bool,
        /// Add nothing yet and answer `MusicResponse::Duplicates` when some of the songs are
        /// already playing or coming up. Ignored for `MusicPlacement::Now`.
        ask_duplicates: bool,
    },
    /// Finish the addition a `MusicResponse::Duplicates` held back. Not sending this drops it.
    ResolveDuplicates {
        ticket: u64,
        choice: MusicDuplicates,
    },

    /// Recently played songs, newest first.
    History {
        offset: u32,
        limit: u16,
    },
    /// Songs in the local cache (`query` filters title, artist and link).
    Library {
        query: String,
        sort: MusicLibrarySort,
        offset: u32,
        limit: u16,
    },
    Playlists,
    /// A page of a playlist's songs in order.
    PlaylistItems {
        playlist_id: i64,
        offset: u32,
        limit: u16,
    },
    /// Create a saved playlist, optionally filled with the current queue.
    CreatePlaylist {
        name: String,
        from_queue: bool,
        kind: MusicPlaylistKind,
        artist: Option<String>,
    },
    RenamePlaylist {
        playlist_id: i64,
        name: String,
    },
    DeletePlaylist {
        playlist_id: i64,
    },
    /// File a playlist under another kind (`artist` is required for albums and discographies).
    SetPlaylistKind {
        playlist_id: i64,
        kind: MusicPlaylistKind,
        artist: Option<String>,
        /// Corrects what is known about an album; what is `None` stays as it was.
        #[serde(default)]
        release: MusicReleaseInfo,
    },
    AddToPlaylist {
        playlist_id: i64,
        sources: Vec<MusicSource>,
        /// As in `Enqueue`, for songs the playlist already has.
        ask_duplicates: bool,
    },
    RemoveFromPlaylist {
        playlist_id: i64,
        item_ids: Vec<i64>,
    },
    /// Move songs, kept in playlist order, in front of item `before` (`None`: to the end).
    MovePlaylistItems {
        playlist_id: i64,
        item_ids: Vec<i64>,
        before: Option<i64>,
    },

    /// Cover art of `key` as a JPEG at most `max_px` on its longer side.
    Thumbnail {
        key: String,
        max_px: u16,
    },
    /// Up to `max_len` bytes (at most `MAX_SONG_CHUNK`) of the saved audio file of `key`,
    /// starting at `offset`, so a listener can keep a copy.
    SongFile {
        key: String,
        offset: u64,
        max_len: u32,
    },
    /// Search for something to queue, up to `limit` (clamped to `1..=MAX_SEARCH_RESULTS`) of each
    /// kind: on YouTube Music (songs, albums and artists), or YouTube (videos).
    Search {
        query: String,
        limit: u8,
        /// YouTube Music. Older bots search YouTube whatever this says.
        #[serde(default)]
        music: bool,
    },
    /// Search YouTube Music for artists (up to `MAX_CHANNEL_RESULTS`).
    SearchChannels {
        query: String,
        limit: u8,
    },
    /// List an artist's releases (albums, EPs, singles) by a link to their channel.
    ChannelReleases {
        channel_url: String,
    },
    /// Releases of `artist` on YouTube Music that no saved album or discography of theirs came
    /// from. Answered with `MusicResponse::ChannelReleases`.
    NewReleases {
        artist: String,
    },
    /// Create a new saved playlist named `name` and populate it from a playlist `url`.
    CreatePlaylistFromLink {
        name: String,
        url: String,
        kind: MusicPlaylistKind,
        artist: Option<String>,
        /// As the bot listed it (`MusicRelease::release`).
        #[serde(default)]
        release: MusicReleaseInfo,
    },
}

/// A song in the play history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicHistoryEntry {
    pub id: i64,
    pub track: MusicTrack,
    pub played_at_unix_ms: i64,
}

/// A song in the bot's local cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicLibraryEntry {
    pub id: i64,
    pub track: MusicTrack,
    pub play_count: u64,
    pub size_bytes: u64,
    pub last_played_unix_ms: i64,
}

/// A saved playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicPlaylistSummary {
    pub id: i64,
    pub name: String,
    pub created_by: String,
    pub track_count: u32,
    pub total_duration_ms: u64,
    pub updated_at_unix_ms: i64,
    pub kind: MusicPlaylistKind,
    /// Whose album or discography it is (`None` for handmade playlists).
    pub artist: Option<String>,
    /// Keys of the first songs with different cover art (`MusicRequest::Thumbnail`), at most
    /// `MAX_PLAYLIST_COVERS`.
    pub cover_keys: Vec<String>,
    /// What is known about an album.
    #[serde(default)]
    pub release: MusicReleaseInfo,
    /// Key of the artist's picture (`MusicRequest::Thumbnail`), when the bot has one.
    #[serde(default)]
    pub artist_key: Option<String>,
}

impl MusicPlaylistSummary {
    /// The name without a leading "Artist - " (imported albums are named that way because
    /// playlist names are unique per bot).
    #[must_use]
    pub fn title(&self) -> &str {
        let Some(artist) = self.artist.as_deref().map(str::trim) else {
            return &self.name;
        };
        self.name
            .get(..artist.len())
            .filter(|head| !artist.is_empty() && head.to_lowercase() == artist.to_lowercase())
            .and_then(|_| {
                self.name[artist.len()..]
                    .trim_start()
                    .strip_prefix(['-', '–', '—'])
            })
            .map(str::trim)
            .filter(|rest| !rest.is_empty())
            .unwrap_or(&self.name)
    }
}

/// One song of a saved playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicPlaylistItem {
    pub id: i64,
    pub track: MusicTrack,
}

/// An artist on YouTube Music.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicChannel {
    pub id: String,
    pub name: String,
    pub url: String,
    pub subscribers: Option<u64>,
    pub description: Option<String>,
    /// The bot has the artist's picture (`MusicRequest::Thumbnail` keyed by `url`).
    #[serde(default)]
    pub has_thumbnail: bool,
}

/// An album, EP or single on YouTube Music.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicRelease {
    pub title: String,
    pub url: String,
    pub track_count: Option<u32>,
    /// The bot has cover art for this release (`MusicRequest::Thumbnail` keyed by `url`).
    #[serde(default)]
    pub has_thumbnail: bool,
    #[serde(default)]
    pub release: MusicReleaseInfo,
    /// Whose it is, where that does not go without saying (search results).
    #[serde(default)]
    pub artist: Option<String>,
}

/// Answers to the music listing requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicResponse {
    QueuePage {
        revision: u64,
        offset: u32,
        tracks: Vec<MusicTrack>,
    },
    History {
        entries: Vec<MusicHistoryEntry>,
        total: u32,
    },
    Library {
        entries: Vec<MusicLibraryEntry>,
        total: u32,
        total_bytes: u64,
    },
    Playlists(Vec<MusicPlaylistSummary>),
    PlaylistItems {
        playlist_id: i64,
        offset: u32,
        /// Songs in the whole playlist.
        total: u32,
        items: Vec<MusicPlaylistItem>,
    },
    /// Nothing was added: `duplicates` of the `total` songs are already there. The bot holds them
    /// for a few minutes for `MusicRequest::ResolveDuplicates`.
    Duplicates {
        ticket: u64,
        duplicates: u32,
        total: u32,
        /// Titles of the first few duplicates.
        titles: Vec<String>,
    },
    Thumbnail {
        key: String,
        #[serde(with = "crate::cbor_bytes")]
        jpeg: Vec<u8>,
    },
    /// A piece of a saved song file (empty at or past its end).
    SongFile {
        key: String,
        /// Suggested name for the saved file, with its extension.
        file_name: String,
        total_bytes: u64,
        offset: u64,
        #[serde(with = "crate::cbor_bytes")]
        bytes: Vec<u8>,
    },
    /// What matches `query`, best first. Only YouTube Music has artists and albums.
    SearchResults {
        query: String,
        tracks: Vec<MusicTrack>,
        #[serde(default)]
        artists: Vec<MusicChannel>,
        #[serde(default)]
        albums: Vec<MusicRelease>,
    },
    /// Artists matching `query`.
    Channels {
        query: String,
        channels: Vec<MusicChannel>,
    },
    /// Releases (albums, EPs, singles) of an artist.
    ChannelReleases {
        channel_name: String,
        releases: Vec<MusicRelease>,
    },
}

/// Cut `text` to at most `MAX_PANEL_TEXT` characters (on a character boundary).
#[must_use]
pub fn clip_panel_text(text: &str) -> String {
    clip_chars(text, MAX_PANEL_TEXT)
}

/// Cut `text` to at most `max` characters (on a character boundary).
#[must_use]
pub fn clip_chars(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => text[..end].to_string(),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MusicReleaseKind, decode_cbor_payload, encode_cbor_frame};

    fn track(n: usize) -> MusicTrack {
        MusicTrack {
            key: format!("youtube:{n:011}"),
            title: "é".repeat(MAX_PANEL_TEXT),
            artist: Some("ü".repeat(MAX_PANEL_TEXT)),
            duration_ms: Some(215_000),
            url: Some(format!("https://www.youtube.com/watch?v={n:011}")),
            requested_by: "n".repeat(64),
            cached: true,
            has_thumbnail: true,
        }
    }

    fn summary(name: &str, artist: Option<&str>) -> MusicPlaylistSummary {
        MusicPlaylistSummary {
            id: 1,
            name: name.into(),
            created_by: "Alice".into(),
            track_count: 14,
            total_duration_ms: 3_600_000,
            updated_at_unix_ms: 1,
            kind: if artist.is_some() {
                MusicPlaylistKind::Album
            } else {
                MusicPlaylistKind::Playlist
            },
            artist: artist.map(Into::into),
            cover_keys: vec!["youtube:x".into()],
            release: MusicReleaseInfo::default(),
            artist_key: artist.map(|_| "artist:x".into()),
        }
    }

    #[test]
    fn album_titles_drop_the_artist_prefix() {
        let title = |name, artist| summary(name, artist).title().to_string();
        assert_eq!(
            title("Daft Punk - Discovery", Some("daft punk")),
            "Discovery"
        );
        assert_eq!(title("Björk – Post", Some("Björk")), "Post");
        assert_eq!(title("Daft Punk", Some("Daft Punk")), "Daft Punk");
        assert_eq!(title("Daft Punk -", Some("Daft Punk")), "Daft Punk -");
        assert_eq!(title("Weezer Live", Some("Weezer")), "Weezer Live");
        assert_eq!(title("é", Some("abc")), "é");
        assert_eq!(title("Road - Trip", None), "Road - Trip");
    }

    fn round_trip(frame: &BotPanelFrame) {
        let encoded = encode_cbor_frame(frame).expect("encode");
        let decoded: BotPanelFrame = decode_cbor_payload(&encoded[4..]).expect("decode");
        assert_eq!(&decoded, frame);
    }

    /// v10.0.0 peers know neither release details nor pictures.
    #[test]
    fn peers_without_release_details_are_understood() {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        struct OldRelease {
            title: String,
            url: String,
            track_count: Option<u32>,
            has_thumbnail: bool,
        }
        let old = OldRelease {
            title: "Discovery".into(),
            url: "https://example.com".into(),
            track_count: Some(14),
            has_thumbnail: true,
        };
        let sent = encode_cbor_frame(&old).expect("encode");
        let mut new: MusicRelease = decode_cbor_payload(&sent[4..]).expect("from an old peer");
        assert_eq!(new.release, MusicReleaseInfo::default());
        new.release.year = Some(2001);
        new.release.kind = Some(MusicReleaseKind::Album);
        let sent = encode_cbor_frame(&new).expect("encode");
        let read: OldRelease = decode_cbor_payload(&sent[4..]).expect("by an old peer");
        assert_eq!(read, old);
    }

    #[test]
    fn frames_cbor_round_trip() {
        let discovery = MusicReleaseInfo {
            kind: Some(MusicReleaseKind::Album),
            year: Some(2001),
        };
        let daft_punk = MusicChannel {
            id: "UC_kRDKYrUlrbtrSiyu5Tflg".into(),
            name: "Daft Punk".into(),
            url: "https://www.youtube.com/channel/UC_kRDKYrUlrbtrSiyu5Tflg".into(),
            subscribers: Some(4_200_000),
            description: Some("Official channel".into()),
            has_thumbnail: true,
        };
        let panel = BotPanel::Music(MusicPanel {
            status: MusicStatus::Playing,
            current_index: Some(1),
            current: Some(track(1)),
            position_ms: 61_000,
            volume_pct: 40,
            repeat: MusicRepeat::All,
            queue: vec![track(0), track(1)],
            queue_total: 2,
            queue_ids: vec![1, 2],
            queue_revision: 2,
            remaining_ms: None,
            library_count: 12,
            library_bytes: 48 << 20,
            library_limit_bytes: Some(1 << 30),
            undo: Some("3 songs".into()),
            notice: Some("Skipped a track".into()),
            warning: Some("Update something".into()),
            command_prefix: "!".into(),
            settings: true,
        });
        let frames = [
            BotPanelFrame::Publish(panel.clone()),
            BotPanelFrame::Retract,
            BotPanelFrame::Request {
                bot_session_id: 3,
                request_id: 9,
                request: BotPanelRequest::Music(MusicRequest::Enqueue {
                    sources: vec![MusicSource::Link {
                        url: "https://youtu.be/x".into(),
                    }],
                    placement: MusicPlacement::Next,
                    shuffle: true,
                    ask_duplicates: true,
                }),
            },
            BotPanelFrame::Reply {
                bot_session_id: 3,
                request_id: 9,
                response: BotPanelResponse::Music(MusicResponse::Duplicates {
                    ticket: 1,
                    duplicates: 12,
                    total: 14,
                    titles: vec!["One More Time".into()],
                }),
            },
            BotPanelFrame::Request {
                bot_session_id: 3,
                request_id: 9,
                request: BotPanelRequest::Music(MusicRequest::ResolveDuplicates {
                    ticket: 1,
                    choice: MusicDuplicates::Skip,
                }),
            },
            BotPanelFrame::Request {
                bot_session_id: 3,
                request_id: 9,
                request: BotPanelRequest::Music(MusicRequest::MoveQueued {
                    entry_ids: vec![4, 5],
                    before: 0,
                    revision: 7,
                }),
            },
            BotPanelFrame::Request {
                bot_session_id: 3,
                request_id: 9,
                request: BotPanelRequest::Music(MusicRequest::MovePlaylistItems {
                    playlist_id: 1,
                    item_ids: vec![4, 5],
                    before: None,
                }),
            },
            BotPanelFrame::Reply {
                bot_session_id: 3,
                request_id: 9,
                response: BotPanelResponse::Music(MusicResponse::Playlists(vec![summary(
                    "Daft Punk - Discovery",
                    Some("Daft Punk"),
                )])),
            },
            BotPanelFrame::Incoming {
                from_session_id: 4,
                from_nickname: "Alice".into(),
                request_id: 9,
                request: BotPanelRequest::Music(MusicRequest::Library {
                    query: "daft".into(),
                    sort: MusicLibrarySort::MostPlayed,
                    offset: 0,
                    limit: 50,
                }),
            },
            BotPanelFrame::Respond {
                to_session_id: 4,
                request_id: 9,
                response: BotPanelResponse::Music(MusicResponse::Thumbnail {
                    key: "youtube:x".into(),
                    jpeg: (0..=255u8).collect(),
                }),
            },
            BotPanelFrame::Snapshot {
                panels: vec![BotPanelEntry {
                    bot_session_id: 3,
                    age_ms: 1500,
                    panel,
                }],
            },
            BotPanelFrame::Removed { bot_session_id: 3 },
            BotPanelFrame::Request {
                bot_session_id: 3,
                request_id: 10,
                request: BotPanelRequest::Music(MusicRequest::SongFile {
                    key: "youtube:x".into(),
                    offset: 1 << 20,
                    max_len: MAX_SONG_CHUNK,
                }),
            },
            BotPanelFrame::Reply {
                bot_session_id: 3,
                request_id: 10,
                response: BotPanelResponse::Music(MusicResponse::SongFile {
                    key: "youtube:x".into(),
                    file_name: "Artist - Song.opus".into(),
                    total_bytes: 3 << 20,
                    offset: 1 << 20,
                    bytes: vec![7; 64],
                }),
            },
            BotPanelFrame::Reply {
                bot_session_id: 3,
                request_id: 9,
                response: BotPanelResponse::Failed {
                    message: "nope".into(),
                },
            },
            BotPanelFrame::Request {
                bot_session_id: 7,
                request_id: 9,
                request: BotPanelRequest::Music(MusicRequest::Search {
                    query: "never gonna give you up".into(),
                    limit: 5,
                    music: true,
                }),
            },
            BotPanelFrame::Reply {
                bot_session_id: 7,
                request_id: 9,
                response: BotPanelResponse::Music(MusicResponse::SearchResults {
                    query: "never gonna give you up".into(),
                    tracks: vec![track(0), track(1)],
                    artists: vec![daft_punk.clone()],
                    albums: vec![MusicRelease {
                        title: "Discovery".into(),
                        url: "https://www.youtube.com/playlist?list=OLAK5uy_123".into(),
                        track_count: None,
                        has_thumbnail: true,
                        release: discovery,
                        artist: Some("Daft Punk".into()),
                    }],
                }),
            },
            BotPanelFrame::Request {
                bot_session_id: 7,
                request_id: 10,
                request: BotPanelRequest::Music(MusicRequest::SearchChannels {
                    query: "daft punk".into(),
                    limit: 5,
                }),
            },
            BotPanelFrame::Reply {
                bot_session_id: 7,
                request_id: 10,
                response: BotPanelResponse::Music(MusicResponse::Channels {
                    query: "daft punk".into(),
                    channels: vec![daft_punk],
                }),
            },
            BotPanelFrame::Request {
                bot_session_id: 7,
                request_id: 11,
                request: BotPanelRequest::Music(MusicRequest::ChannelReleases {
                    channel_url: "https://www.youtube.com/channel/UC_kRDKYrUlrbtrSiyu5Tflg".into(),
                }),
            },
            BotPanelFrame::Reply {
                bot_session_id: 7,
                request_id: 11,
                response: BotPanelResponse::Music(MusicResponse::ChannelReleases {
                    channel_name: "Daft Punk".into(),
                    releases: vec![MusicRelease {
                        title: "Discovery".into(),
                        url: "https://www.youtube.com/playlist?list=OLAK5uy_123".into(),
                        track_count: Some(14),
                        has_thumbnail: true,
                        release: discovery,
                        artist: None,
                    }],
                }),
            },
            BotPanelFrame::Request {
                bot_session_id: 7,
                request_id: 12,
                request: BotPanelRequest::Music(MusicRequest::CreatePlaylistFromLink {
                    name: "Daft Punk - Discovery".into(),
                    url: "https://www.youtube.com/playlist?list=OLAK5uy_123".into(),
                    kind: MusicPlaylistKind::Album,
                    artist: Some("Daft Punk".into()),
                    release: discovery,
                }),
            },
            BotPanelFrame::Error {
                request_id: None,
                message: "only bots publish panels".into(),
            },
        ];
        for frame in &frames {
            round_trip(frame);
        }
    }

    #[test]
    fn thumbnails_are_cbor_byte_strings() {
        let frame = BotPanelFrame::Reply {
            bot_session_id: 1,
            request_id: 1,
            response: BotPanelResponse::Music(MusicResponse::Thumbnail {
                key: "k".into(),
                jpeg: vec![0xff; 100_000],
            }),
        };
        let encoded = encode_cbor_frame(&frame).expect("encode");
        // A byte string costs one byte per byte; an array of integers would cost two.
        assert!(encoded.len() < 100_200, "{} bytes", encoded.len());
        round_trip(&frame);
    }

    #[test]
    fn a_full_queue_fits_in_one_frame() {
        let queue: Vec<MusicTrack> = (0..MAX_PANEL_QUEUE).map(track).collect();
        let frame = BotPanelFrame::Updated(BotPanelEntry {
            bot_session_id: 1,
            age_ms: 0,
            panel: BotPanel::Music(MusicPanel {
                current: Some(track(0)),
                queue,
                queue_total: u32::MAX,
                notice: Some("x".repeat(MAX_PANEL_TEXT)),
                warning: Some("x".repeat(MAX_PANEL_TEXT)),
                ..MusicPanel::default()
            }),
        });
        assert!(encode_cbor_frame(&frame).is_ok());
    }

    #[test]
    fn the_longest_queue_and_a_full_playlist_page_fit_in_one_frame() {
        let songs = MAX_MUSIC_BATCH as u64;
        let panel = BotPanelFrame::Publish(BotPanel::Music(MusicPanel {
            queue: (0..MAX_PANEL_QUEUE).map(track).collect(),
            queue_ids: (0..songs).map(|n| u64::from(u32::MAX) + n).collect(),
            ..MusicPanel::default()
        }));
        assert!(encode_cbor_frame(&panel).is_ok());
        let page = BotPanelFrame::Reply {
            bot_session_id: 1,
            request_id: 1,
            response: BotPanelResponse::Music(MusicResponse::PlaylistItems {
                playlist_id: 1,
                offset: 0,
                total: MAX_MUSIC_BATCH as u32,
                items: (0..usize::from(MAX_PANEL_PAGE))
                    .map(|n| MusicPlaylistItem {
                        id: n as i64,
                        track: track(n),
                    })
                    .collect(),
            }),
        };
        assert!(encode_cbor_frame(&page).is_ok());
    }

    #[test]
    fn a_full_song_chunk_fits_in_one_frame() {
        let frame = BotPanelFrame::Reply {
            bot_session_id: 1,
            request_id: u64::MAX,
            response: BotPanelResponse::Music(MusicResponse::SongFile {
                key: "k".repeat(MAX_PANEL_TEXT),
                file_name: "n".repeat(MAX_PANEL_TEXT),
                total_bytes: u64::MAX,
                offset: u64::MAX,
                bytes: vec![0xff; MAX_SONG_CHUNK as usize],
            }),
        };
        assert!(encode_cbor_frame(&frame).is_ok());
    }

    #[test]
    fn position_advances_only_while_playing() {
        let mut panel = MusicPanel {
            status: MusicStatus::Playing,
            current: Some(MusicTrack {
                duration_ms: Some(10_000),
                ..MusicTrack::default()
            }),
            position_ms: 4_000,
            ..MusicPanel::default()
        };
        assert_eq!(panel.position_after(Duration::from_millis(1_500)), 5_500);
        assert_eq!(panel.position_after(Duration::from_secs(60)), 10_000);
        panel.status = MusicStatus::Paused;
        assert_eq!(panel.position_after(Duration::from_secs(60)), 4_000);
    }

    #[test]
    fn clipping_respects_char_boundaries() {
        assert_eq!(clip_chars("héllo", 2), "hé");
        assert_eq!(clip_chars("hi", 5), "hi");
    }
}
