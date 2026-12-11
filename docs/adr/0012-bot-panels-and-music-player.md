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
- `playlists`, at most 200, with case-insensitive unique names;
- `playlist_items`, at most 1,000 per playlist.

Playlist items store the source URL and metadata, not file paths, so evicted songs download again.

On the desktop, `ClientController::bot_panels()` / `bot_panel_request()` drive:
- a `NowPlayingBar` above the sidebar's voice dock;
- a frameless `MusicWindow` with Now Playing, Queue, History, Library and Playlists views.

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
