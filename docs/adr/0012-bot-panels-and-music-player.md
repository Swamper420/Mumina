# ADR 0012 — Bot panels and the music player

## Context

Bots could only talk through chat. The music bot answered `!np`, `!queue` and `!cache` with text,
so people could not see what was playing at a glance, browse the saved songs or keep playlists.
We wanted a native now-playing bar and a full player window without moving player logic into the
desktop client or making the server understand music.

## Decision

Add the additive protocol-v5 stream `StreamKind::BotPanel` (`0x0A`). Each connection opens one
long-lived bidirectional stream of CBOR `BotPanelFrame`s (`mumina-protocol::bot_panel`).

- **Publishing:** a bot sends `Publish(BotPanel)` whenever its state changes, and `Retract` to
  remove it. Only sessions that authenticated with `is_bot` may publish or respond.
- **Watching:** the server sends each subscriber a `Snapshot` of all panels, then `Updated` and
  `Removed`. Every entry carries `age_ms`, the time since the bot published it, so clients
  extrapolate the playback position without a clock exchange (`MusicPanel::position_after`).
- **Requests:** a client sends `Request { bot_session_id, request_id, request }`. The server
  forwards it to the bot as `Incoming` with the sender's *authenticated* session id and nickname,
  and routes the bot's `Respond` back to that session only as `Reply`. Requests to a session
  without a panel are answered `Failed` by the server.
- **Content-blind server:** `mumina-server::bot_panels::BotPanelHub` stores the last panel per bot
  in memory and relays frames. It never inspects panel or request contents. A bot's panel is
  removed when it disconnects.
- **Typed panels:** `BotPanel` and `BotPanelRequest` are enums with one variant today, `Music`.
  New panel kinds are new variants; clients skip kinds they do not draw.

The music bot (`mumina-music-bot`) publishes a `MusicPanel`:
- status, current song, position and volume;
- repeat mode, up to 500 queued songs, the queue's total length and the library size;
- the cache's byte size and size limit, and `song_files` (the bot hands out saved song files);
- a transient notice and the chat command prefix.

It answers `MusicRequest`s for:
- transport, seek, volume, repeat and shuffle;
- queue editing (play, remove, move, clear);
- enqueueing from a link, a search, the library, the history, the queue or a playlist (end, next
  or now);
- history and library pages (library search and sort);
- playlist create, save-queue, rename, delete, add and remove;
- cover thumbnails (JPEG as a CBOR byte string, scaled down to the requested size);
- saved song files, read in `MAX_SONG_CHUNK` (512 KiB) pieces with `SongFile { key, offset,
  max_len }` so listeners can keep a copy (`ClientController::save_bot_song_to_downloads`).

Panel requests run through the same handlers as chat commands, so both stay consistent, and
their reply text becomes the response instead of a chat message. Playback announcements still go
to chat unless the bot runs with `--no-chat-announce`.

The bot keeps the new state in its existing `cache.db`:
- `play_history`, capped at 5,000 rows;
- `playlists`, at most 500, with case-insensitive unique names;
- `playlist_items`, at most 10,000 per playlist.

Playlist items store the source URL and metadata, not file paths, so evicted songs download again.

On the desktop, `ClientController::bot_panels()` / `bot_panel_request()` drive:
- a `NowPlayingBar` above the sidebar's voice dock;
- a frameless `MusicWindow` with Now Playing, Queue, History, Library and Playlists views (redesigned
  in v10, see `ARCHITECTURE.md`).

### Amendment (protocol v10): albums, covers and bulk edits

Imported discographies and handmade playlists shared one flat list, songs that had never played had
no cover, and moving or adding many songs took one request each.

- `MusicPlaylistSummary` has a `kind` (`Playlist`, `Album`, `Discography`), an `artist` for the last
  two, and up to `MAX_PLAYLIST_COVERS` `cover_keys`. Names stay unique per bot, so albums are still
  stored as "Artist - Album"; `title()` drops the prefix for display.
- `cache.db` gains `playlists.kind` and `playlists.artist`. Existing lists are classified once: a list
  is an album when most of its songs were uploaded by the artist its name starts with, and a
  discography when its name is that artist. `SetPlaylistKind` corrects mistakes.
- Songs from YouTube report `has_thumbnail` before they are saved. The bot derives the picture's
  address from the validated 11-character video id and keeps fetched covers in a 32 MiB memory cache.
  `Thumbnail` answers are square, cut from the middle of the 16:9 picture.
- `Enqueue`, `AddToPlaylist`, `RemoveFromPlaylist` and `MoveQueued` take lists, and `Enqueue` can
  shuffle. `MoveQueued.before` is an insertion position in the order at `revision`.
  `MovePlaylistItems` names items instead of positions, because playlists have no revision.
- `ClearQueue` has a scope, and `UndoQueue` restores the last removal (`MusicPanel.undo` says what
  that is). Only the latest removal is kept, in memory.
- Playlist links are read whole. The queue and each playlist hold 10,000 songs, which keeps the
  queue's entry ids well inside one frame, and `PlaylistItems` is read in pages.
- With `ask_duplicates`, `Enqueue` and `AddToPlaylist` answer `Duplicates` instead of adding songs
  that are already coming up or in the playlist. The bot compares, because only it knows what a link
  holds, and keeps the resolved songs for ten minutes under a ticket for `ResolveDuplicates`.
- `NewReleases` lists an artist's releases minus the saved ones. `artist_channels` remembers the
  channel an artist was imported from and `playlist_sources` the links each list was made from;
  albums saved earlier are recognized by name. Combined discographies saved earlier have neither, so
  their releases show up as new.
  An artist nobody imported yet is looked up by name, and the most followed channel of that name with
  albums on it wins.
- Releases are read from the channel's `/releases` page, up to `MAX_ARTIST_RELEASES` (500), because
  `yt-dlp` lists them without covers or song counts. `yt-dlp` remains the fallback.
- `cache.db` gains `queue_items`. While connected, the bot compares the queue's revision and current
  song every second and stores what changed, so even a crash loses at most a second of edits. A
  restarted bot has the queue back but does not start playing.
- `MusicPanel.warning` is for what the bot's owner should fix, for as long as it is so: today a `yt-dlp`
  that is older than 90 days or does not run. `notice` stays for passing events.
- The speaker glides to a new volume along the slider scale instead of jumping.

## Consequences

- The server must be updated for bot panels. On older servers the stream is reset and the client
  reports `BotPanelsStatus::Unsupported`. Chat commands keep working everywhere.
- Any client in the server can control any music bot, the same trust model as its chat commands.
- The server decodes frames with the typed enums, so a new `MusicRequest` variant needs a server
  that knows it. New capabilities are therefore announced with `#[serde(default)]` panel fields
  (`library_bytes`, `library_limit_bytes`, `song_files`): an older server drops unknown fields when
  it relays the panel, and an older bot never sets them, so clients only offer song downloads
  when the bot and the server both support them.
- A panel is at most a few hundred KiB (500 queue entries). Thumbnails are fetched on demand and
  cached by the client, so panels stay small.
- Third-party Rust bots can publish panels via `Bot::publish_panel` / `respond_panel` and
  `BotEvent::PanelRequest`. The JSON bridge does not expose panels yet.
