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

use crate::SessionId;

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
/// Most YouTube search results a bot returns in one `MusicResponse::SearchResults`.
pub const MAX_SEARCH_RESULTS: u8 = 10;
/// Most YouTube artist channels a bot returns in one `MusicResponse::Channels`.
pub const MAX_CHANNEL_RESULTS: u8 = 10;
/// Most releases a bot returns from one artist channel in `MusicResponse::ChannelReleases`.
pub const MAX_ARTIST_RELEASES: usize = 100;

/// What a bot shows. Clients ignore panel kinds they do not know how to draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotPanel {
    Music(MusicPanel),
}

/// A request from a client to one bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotPanelRequest {
    Music(MusicRequest),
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
    /// Latest notable event the bot wants people to see (a failed track ...).
    pub notice: Option<String>,
    /// Chat command prefix (`!`), for help texts.
    pub command_prefix: String,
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
    MoveQueued {
        entry_id: u64,
        to: u32,
        revision: u64,
    },
    ClearQueue {
        revision: u64,
    },
    Enqueue {
        source: MusicSource,
        placement: MusicPlacement,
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
    PlaylistItems {
        playlist_id: i64,
    },
    /// Create a saved playlist, optionally filled with the current queue.
    CreatePlaylist {
        name: String,
        from_queue: bool,
    },
    RenamePlaylist {
        playlist_id: i64,
        name: String,
    },
    DeletePlaylist {
        playlist_id: i64,
    },
    AddToPlaylist {
        playlist_id: i64,
        source: MusicSource,
    },
    RemoveFromPlaylist {
        playlist_id: i64,
        item_id: i64,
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
    /// Search YouTube and return up to `limit` (clamped to `1..=MAX_SEARCH_RESULTS`) matches so
    /// the listener can pick one to queue.
    Search {
        query: String,
        limit: u8,
    },
    /// Search YouTube channels by artist name (up to `MAX_CHANNEL_RESULTS`).
    SearchChannels {
        query: String,
        limit: u8,
    },
    /// List releases (albums, EPs, singles) on a YouTube artist channel.
    ChannelReleases {
        channel_url: String,
    },
    /// Create a new saved playlist named `name` and populate it from a playlist `url`.
    CreatePlaylistFromLink {
        name: String,
        url: String,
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
}

/// One song of a saved playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicPlaylistItem {
    pub id: i64,
    pub track: MusicTrack,
}

/// One YouTube channel returned by `MusicRequest::SearchChannels`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicChannel {
    pub id: String,
    pub name: String,
    pub url: String,
    pub subscribers: Option<u64>,
    pub description: Option<String>,
}

/// One release (album, EP, or single playlist) on an artist channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicRelease {
    pub title: String,
    pub url: String,
    pub track_count: Option<u32>,
    /// The bot has cover art for this release (`MusicRequest::Thumbnail` keyed by `url`).
    #[serde(default)]
    pub has_thumbnail: bool,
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
        items: Vec<MusicPlaylistItem>,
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
    /// YouTube search matches for `query`.
    SearchResults {
        query: String,
        tracks: Vec<MusicTrack>,
    },
    /// YouTube channels matching `query`.
    Channels {
        query: String,
        channels: Vec<MusicChannel>,
    },
    /// Releases (albums, EPs, singles) found on a YouTube artist channel.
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
    use crate::{decode_cbor_payload, encode_cbor_frame};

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

    fn round_trip(frame: &BotPanelFrame) {
        let encoded = encode_cbor_frame(frame).expect("encode");
        let decoded: BotPanelFrame = decode_cbor_payload(&encoded[4..]).expect("decode");
        assert_eq!(&decoded, frame);
    }

    #[test]
    fn frames_cbor_round_trip() {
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
            notice: Some("Skipped a track".into()),
            command_prefix: "!".into(),
        });
        let frames = [
            BotPanelFrame::Publish(panel.clone()),
            BotPanelFrame::Retract,
            BotPanelFrame::Request {
                bot_session_id: 3,
                request_id: 9,
                request: BotPanelRequest::Music(MusicRequest::Enqueue {
                    source: MusicSource::Link {
                        url: "https://youtu.be/x".into(),
                    },
                    placement: MusicPlacement::Next,
                }),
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
                }),
            },
            BotPanelFrame::Reply {
                bot_session_id: 7,
                request_id: 9,
                response: BotPanelResponse::Music(MusicResponse::SearchResults {
                    query: "never gonna give you up".into(),
                    tracks: vec![track(0), track(1)],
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
                    channels: vec![MusicChannel {
                        id: "UC_kRDKYrUlrbtrSiyu5Tflg".into(),
                        name: "Daft Punk".into(),
                        url: "https://www.youtube.com/channel/UC_kRDKYrUlrbtrSiyu5Tflg".into(),
                        subscribers: Some(4_200_000),
                        description: Some("Official channel".into()),
                    }],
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
                    }],
                }),
            },
            BotPanelFrame::Request {
                bot_session_id: 7,
                request_id: 12,
                request: BotPanelRequest::Music(MusicRequest::CreatePlaylistFromLink {
                    name: "Daft Punk - Discovery".into(),
                    url: "https://www.youtube.com/playlist?list=OLAK5uy_123".into(),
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
                ..MusicPanel::default()
            }),
        });
        assert!(encode_cbor_frame(&frame).is_ok());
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
