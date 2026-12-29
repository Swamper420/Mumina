//! Stereo music bot engine: `yt-dlp` resolver, persistent SQLite local song cache,
//! playlist/queue manager, and chat command controller.

pub mod cache;
pub mod commands;
pub mod controller;
pub mod downloader;
pub mod library;
pub mod playlist;
pub mod thumb;
pub mod youtube_topic;
pub mod ytdlp;
pub mod ytdlp_channels;

/// Most songs in the queue, in one playlist, and read from one link. Far beyond real use; it keeps
/// one runaway link from filling the bot's memory.
pub const MAX_SONGS: usize = mumina_protocol::MAX_MUSIC_BATCH;

pub use cache::{CacheStats, CachedTrack, MusicCache, NewCachedTrack};
pub use commands::{MUSIC_HELP_TEXT, MusicCommand, RepeatMode, parse_music_command};
pub use controller::{MusicBotCore, MusicBotEngine, MusicEngineConfig};
pub use downloader::AsyncMusicCache;
pub use library::{HistoryRow, LibraryRow, PlaylistItemRow, PlaylistRow, SavedSong};
pub use playlist::{PlaybackStatus, Playlist, TrackEntry, format_progress_bar};
pub use thumb::{MAX_THUMBNAIL_PX, decode_and_scale_to_jpeg, normalize_thumbnail_512};
pub use ytdlp::{
    DownloadedMedia, MediaResolver, ResolvedPlaylist, ResolvedTrack, YtDlpConfig, YtDlpResolver,
};
pub use ytdlp_channels::{ResolvedChannel, ResolvedChannelReleases, ResolvedRelease};
