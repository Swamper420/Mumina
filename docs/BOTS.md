# Mumina Bots & Watch Parties

A **bot** is an automated Mumina client. It signs in like everyone else (its own
Ed25519 key, certificate pinned) to an account with the bot role, so every client shows a
bot badge (a small robot) next to it in the channel tree and on its chat messages.

Bots can:

| Ability | How |
|---|---|
| **Hear** | Every voice packet in the bot's channel arrives decoded to 48 kHz mono PCM, per speaker. |
| **Speak / play music** | Queue mono or **48 kHz stereo** PCM, or stream audio files in real time (mono VoIP Opus or stereo Music Opus up to 256 kbps). |
| **Read & send messages** | Live chat events, history pages, messages, edits and file attachments. |
| **Host watch parties** | Upload a video and play it **in step for everyone** in the channel, in a small floating window. |

Watch parties are not bot-only. Anyone in a voice channel can press **Watch together** on a video
or audio attachment in chat.

---

## 1. Watch parties

A watch party plays one chat attachment at the same moment for everyone in a voice channel.

- **Start:** press **Watch together** on a video or audio attachment, or have a bot start one.
  Starting a new party replaces the channel's current one.
- **Where it plays:** everyone in the channel gets a small floating **PARTY** window over the main
  screen. You can drag it, enlarge it, or leave it (a "Join" pill brings it back).
- **Controls:** Play, Pause and Seek apply to everybody in the channel. The volume slider only
  changes what you hear.
- **Status:** the window footer says who made the last change ("Paused · by Bob").
- **Ending:** a party ends when someone presses **End for everyone**, when its channel is deleted,
  or when the last person leaves the channel. Channels with a running party show a **PARTY** badge.

### How the sync works

- **Server:** it never decodes the video. It keeps one clock per party: whether it is playing, the
  position, and the moment that position was set (its own monotonic clock). Every party update it
  sends carries the position at the moment of sending.
- **Clients:** each client anchors that position to its own monotonic clock, minus half the QUIC
  round-trip time. Machines therefore never need to agree on the time of day.
- **Drift correction:** a controller task in `mumina-client-core` checks the local native player
  (bundled FFmpeg) five times a second.
  - It pauses or plays the player to match the party.
  - It seeks when the player drifts more than 400 ms from the party clock.
  - It waits 2 s after each corrective seek before checking drift again. A new party action (for
    example someone seeking) always applies at once.

### Limits

- The party file is a normal encrypted attachment, so the server's `max_upload_bytes` (default
  5 GiB) caps it. Raise it in `mumina-server.toml` if needed.
- Playback streams chunked encrypted media on demand (~16 MiB RAM) via the native FFmpeg player
  bundled with the desktop and Android clients.

---

## 2. Running the party bot (`mumina-bot`)

Release tarballs: `mumina-bot-linux-x86_64.tar.gz` (Intel/AMD) and `mumina-bot-linux-aarch64.tar.gz`
(ARM64, e.g. Oracle Ampere or Raspberry Pi 5 with a 64-bit OS) contain the binary, the pinned
LGPL FFmpeg libraries in `ffmpeg/` (loaded at runtime), a systemd unit and this guide. Pick the one
matching `uname -m`; the wrong one fails with `Exec format error`.

The binary needs the system Opus library (`libopus.so.0`). Minimal servers may need it installed
first: `sudo apt install libopus0` on Debian/Ubuntu, or `sudo dnf install opus` on Fedora. No
sound card is needed.

To build from source (needs `libasound2-dev`, `libdbus-1-dev`, `libopus-dev`, `cmake` and
`pkg-config`):

```bash
cargo build --release -p mumina-bot
```

Run it:

```bash
# From Settings → Members & Invites, or: mumina-server invite create --role bot
export MUMINA_BOT_INVITE='mumina://chat.example.org:7474?invite=...#sha256:...'
./mumina-bot \
  --nickname PartyBot \
  --channel "Movie night" \
  --media-dir ~/party-videos
```

| Option | Meaning |
|---|---|
| `--invite` | Bot invite link. Only used until the bot has its account, so it can stay set. Prefer the `MUMINA_BOT_INVITE` environment variable, which `ps` does not show. |
| `--server` | `host[:port]` or a `mumina://` link without an invite. Needed on later starts if `--invite` is not set. |
| `--fingerprint sha256:...` | Pin the server certificate explicitly. |
| `--trust-on-first-use` | Pin an unknown certificate on first connect (SSH-style), stored in `<data-dir>/known_servers.txt`. Without a pin or this flag the bot refuses to connect and prints the fingerprint it saw. A changed certificate is always refused. |
| `--data-dir` | Holds `identity.key`, the key the bot signs in with. Keep it: without it the bot needs a new invite. Default `./mumina-bot-data`. |
| `--channel` | Voice channel to sit in (name or id). Default: the server's default channel. |
| `--media-dir` | Folder of videos and sounds the bot may play. Chat can only choose files listed in this folder, never arbitrary paths. |
| `--play FILE` | Start a watch party with `FILE` as soon as the bot joins. |
| `--greeting TEXT` | Message to post after joining. |
| `--prefix` | Chat command prefix (default `!`). |
| `--deaf` | Do not decode incoming voice. This saves CPU and disables `!echo`. |
| `--log` | `error` / `warn` / `info` / `debug` / `trace`. |

The bot reconnects with backoff (1 s up to 15 s) when the connection drops. It exits on
configuration, authentication and certificate errors. Use `deploy/mumina-bot.service` to run it
under systemd, with the bundle unpacked to `/opt` (`/opt/mumina-bot/`).

**Updates.** The bundle includes `mumina-update`. Enable its timer (see
[DEPLOYMENT.md §4.1](DEPLOYMENT.md#41-automatic-updates-on-by-default)) and the bots follow new
releases on their own. When the server speaks a newer protocol than the bot, `mumina-bot` and
`mumina-music-bot` exit with status **75**. The systemd units react to that status by starting
`mumina-update.service` immediately, so bots catch up with a server update within seconds.

### Chat commands

| Command | Effect |
|---|---|
| `!videos` | List the media folder (numbered). |
| `!watch 2` / `!watch big buck` | Upload that file and start a watch party with it. |
| `!watch last` | Start a party with the newest video or audio posted in the channel. |
| `!pause` / `!resume` | Pause or resume the party for everyone. |
| `!seek 1:30` / `!seek +30` / `!seek -10` | Jump to a time, or skip forward or back. |
| `!stop` | End the party. |
| `!say 3` | Play a media-folder file's sound into the voice channel. |
| `!hush` | Stop talking. |
| `!echo on` / `!echo off` | Repeat back what each person says, which shows the bot can hear. |
| `!who` | List who is in the channel. |
| `!ping`, `!help` | Health check and help. |

Formats:

- **WAV** always works.
- **Everything else** (MP3, Ogg, FLAC, and the sound of MP4/MKV/WebM videos) needs FFmpeg. The
  release tarball ships it.
  - Bundled libraries are found in `ffmpeg/` next to the binary.
  - Point to other libraries with `MUMINA_FFMPEG_LIB_DIR`.

### Server side

Bots are allowed by default. To refuse them, set this in `mumina-server.toml`:

```toml
allow_bots = false
```

Bots count towards `max_users`.

---

## 3. Running the stereo music bot (`mumina-music-bot`)

`mumina-music-bot` is a dedicated stereo music bot powered by `yt-dlp`. It transmits 48 kHz
stereo Opus (`Application::Audio`, `Signal::Music`, 192 kbps by default) into a voice channel,
streams long tracks incrementally with low RAM, **saves every downloaded song locally** so repeat
requests play straight from disk, and pre-fetches the next queued song for gapless transitions.

Install `yt-dlp` on the host (e.g. `sudo apt install yt-dlp` or the standalone `yt-dlp` release
binary on `PATH`). Both `mumina-bot` and `mumina-music-bot` ship together in
`mumina-bot-linux-x86_64.tar.gz` / `mumina-bot-linux-aarch64.tar.gz` along with the bundled FFmpeg
libraries.

Keep `yt-dlp` up to date, because YouTube changes break old versions. The bot checks the version
every hour. When it is more than 90 days old or does not run, the player shows a warning. A failed
download is retried twice before the song is skipped.

- **Update it from the app:** a SuperUser can do that under **Settings → Server → Music Bot**, or let
  the bot look for a new version every day. The bot then downloads the official program into its data
  directory, compares it with the checksums of the release and uses that copy from then on. The
  `yt-dlp` of the system, or the one given with `--yt-dlp`, is not changed and no longer used.
- **Install [Deno](https://deno.com) too.** `yt-dlp` needs it for some songs from YouTube. The app
  tells the SuperUser if it is missing.

To build from source:

```bash
cargo build --release -p mumina-bot --bin mumina-music-bot
```

Run it:

```bash
export MUMINA_BOT_INVITE='mumina://chat.example.org:7474?invite=...#sha256:...'
./mumina-music-bot \
  --nickname MusicBot \
  --channel "Music" \
  --volume 50 \
  --bitrate 192
```

A SuperUser can change the channel, nickname, prefix, bitrate, cache limit and the switches below in
the app, under **Settings → Server → Music Bot**, and set YouTube cookies there. Once saved, these
settings live in `<data-dir>/music-settings.json` and **replace the options of the command line**.
Delete that file and restart the bot to go back to them.

| Option | Meaning |
|---|---|
| `--invite` | Bot invite link (prefer `MUMINA_BOT_INVITE`), needed until the bot has its account. |
| `--server` | `host[:port]` or a `mumina://` link. Not needed with an invite link. |
| `--fingerprint` / `--trust-on-first-use` | Explicit certificate pin or SSH-style TOFU in `<data-dir>/known_servers.txt`. |
| `--data-dir` | Holds `identity.key`, `known_servers.txt`, saved settings, the bot's own `yt-dlp`, and default `music-cache/`. Default `./mumina-music-bot-data`. |
| `--cache-dir` | Override where `cache.db` and saved audio files (`tracks/`) are stored. |
| `--max-cache-mb` | Optional cache size cap in MiB (`0` = unlimited, default). Oldest-played tracks are evicted LRU when exceeded. |
| `--channel` | Voice channel to sit in (name or id). Default: server's default channel. |
| `--volume` | Initial playback volume `0–100` (default `50`; persisted in `cache.db` once changed with `!volume`). |
| `--bitrate` | Stereo Opus bitrate in kbps (`32–256`, default `192`). |
| `--yt-dlp` | Path to the `yt-dlp` binary (default `yt-dlp`). |
| `--cookies` | Optional Netscape `cookies.txt` passed to `yt-dlp --cookies`. |
| `--max-playlist-items` | Read at most this many songs from one playlist link. By default all of them are added (the queue and each playlist hold up to 10,000 songs). |
| `--no-thumbnails` | Disable attaching 512px `yt-dlp` thumbnails to Playing / `!now` chat messages. |
| `--no-normalize` | Disable automatic loudness normalization (default: on, leveled toward −14 dBFS with peak protection). |
| `--no-autostop` | Keep playing even after every human leaves the voice channel (default: stops automatically). |
| `--prefix` | Chat command prefix (default `!`). |
| `--greeting` | Optional message posted after joining. |
| `--no-chat-announce` | Do not post a "Playing …" chat message for each song (the desktop player shows it anyway). |

Use `deploy/mumina-music-bot.service` to run it under systemd. The queue, volume and repeat mode
are kept in `cache.db` and survive reconnects, restarts and updates. A restarted bot waits on the
song it was at; `!play` starts that song again from the beginning.

### Music chat commands

| Command | Effect |
|---|---|
| `!url <url>` | Add a YouTube, SoundCloud, Bandcamp, etc. song (replays from local cache if already saved). |
| `!playlist <url> [offset]` | Add items from a YouTube or SoundCloud playlist starting from the `{offset}`-th item (1-based, default `1`). |
| `!play <keywords>` / `!p <keywords>` | Add the best match for `{keywords}` on YouTube Music. |
| `!yplay <keywords>` | Add the first video YouTube finds for `{keywords}`. |
| `!play [num]` / `!p [num]` | Resume from pause, start playing, or jump to song `#{num}` in the playlist. |
| `!pause` | Pause playback at the current position. |
| `!stop` | Stop playback (keeps the playlist intact). |
| `!skip` | Jump to the next song in the playlist. |
| `!prev` | Jump to the previous song. |
| `!volume [0-100]` | Show or change the playback volume (glides to the new level within about a second, persisted across restarts). |
| `!now` / `!np` | Show the current song, progress bar, position, volume, and cache status. |
| `!queue [page]` / `!q [page]` | Display items in the playlist. |
| `!seek <1:30 \| +15 \| -10>` | Seek inside the current song. |
| `!remove <num>` / `!clear` / `!shuffle` | Manage items in the playlist. |
| `!repeat [off\|one\|all]` | Show or change repeat mode. |
| `!cache [query]` / `!local <id\|query>` | Browse saved songs or queue directly from local disk without hitting the network. |
| `!who`, `!ping`, `!help` | Channel roster, health check, and command reference. |

### Local song cache, thumbnails & loudness leveling

Every downloaded song is stored under `<cache-dir>/tracks/` and indexed in `<cache-dir>/cache.db`
(SQLite WAL) by canonical `(extractor, id)` and normalized URL aliases. Repeat requests for the
same YouTube video — even through different URL forms (`youtu.be/...`, `youtube.com/watch?v=...`,
`music.youtube.com/...`, `shorts/...`) — hit the cache offline without invoking `yt-dlp`.

- **512px thumbnails:** when `yt-dlp` provides a thumbnail (YouTube, SoundCloud, etc.), it is
  aspect-fit scaled to `<= 512×512` JPEG, saved in `<cache-dir>/thumbs/`, and attached to Playing
  and `!now` chat messages (reusing the server's `media_id` on `!now` and replays so it never
  re-uploads duplicates). Desktop clients render bot thumbnails at up to 512px while keeping
  regular user image previews unchanged.
- **Loudness normalization:** each cached track's gated active RMS and peak are measured once and
  saved in `cache.db`, leveling playback toward −14 dBFS with peak protection so loud and quiet
  tracks play at consistent volume.
- **Empty-channel auto-stop:** when the last human listener leaves the bot's voice channel,
  playback stops automatically while keeping the playlist intact for `!play`.

### Music player (desktop and Android)

The app shows the music bot in a **now-playing bar**. It follows the music bot in your voice
channel, else the one in the chat channel you read, else any music bot. Click the bar to open the
**Music** page. On the desktop, *Detach* moves it to its own window.

- **Player:** cover, seek bar, previous / play-pause / next, shuffle, repeat and the bot's volume,
  always at the bottom. On a phone, tap the small player to open the full one.
- **Search box:** type to search your artists, albums, playlists, songs and the queue at once.
  Press *Search YouTube Music* (or `Ctrl+Enter`) for new songs, artists and albums. Click an album to
  play it or save it to your albums, and an artist to see all their releases. For what YouTube Music
  does not have, *Search videos on YouTube* is a plain video search. Paste a link to add it.
- **Queue:** opens at the current song. After scrolling away, *Jump to now playing* (`Ctrl+J`)
  brings you back. Drag songs to reorder them; near the top or bottom edge the list scrolls by
  itself. *Undo* brings back songs you removed or cleared.
- **Playlists:** the ones people made by hand.
- **Artists & albums:** imported albums and discographies, grouped by artist. *Import artist* adds an
  artist's albums, EPs and singles from YouTube Music, and *New releases* on an artist's page lists what is
  missing here. Artists show their picture, albums their own cover, and releases are
  listed by kind with the newest first. If a release is filed as the wrong kind, change it from its menu.
  Use a playlist's "…" menu if it ended up in the wrong place.
- **Songs:** everything saved on the bot's disk.
- **History:** every song the bot played, newest first, with who queued it.

Right-click a song (or tap its row on a phone) for everything you can do with it. Hold Ctrl or Shift
while clicking to pick several songs; on a phone, hold one. If songs you add are already coming up, or already in the
playlist, the app asks whether to skip them. Everyone on the server can control the bot, just as with
chat commands. The queue, history and playlists live in the bot's `cache.db`.

---

## 4. Writing your own bot (Rust SDK)

The `mumina-bot` crate is also a library:

```rust
use mumina_bot::{Bot, BotConfig, BotEvent};

let mut config = BotConfig::new("mumina://host#sha256:...", "Greeter", "greeter-data".into());
// Needed until the bot has its account.
config.invite_uri = std::env::var("MUMINA_BOT_INVITE").ok();
let bot = Bot::connect(config).await?;
bot.join_channel(Some(1)).await?;

while let Some(event) = bot.next_event().await {
    match event {
        BotEvent::PeerJoined(peer) => bot.send_message(format!("Welcome, {}!", peer.display_name)).await?,
        BotEvent::Chat(msg) if msg.body == "!party" => {
            bot.host_watch_party("movie.mp4".as_ref(), "Movie time").await?;
        }
        BotEvent::Voice(chunk) => { /* chunk.samples: 48 kHz mono f32 from chunk.session_id */ }
        BotEvent::VoiceEnded { session_id } => { /* that speaker finished a sentence */ }
        BotEvent::Disconnected { .. } => break,
        _ => {}
    }
}
```

| API | Notes |
|---|---|
| `BotConfig::new_music(...)`, `BotAudioMode::MusicStereo` | 48 kHz stereo Music Opus (`Application::Audio`, `Signal::Music`, up to 256 kbps). |
| `speak(Vec<f32>)`, `speak_stereo(Vec<f32>)`, `play_audio_file(path)`, `start_track(id, path)`, `pause_playback()`, `resume_playback()`, `seek_playback(ms)`, `set_volume_pct(0..=100)`, `stop_speaking()`, `finish_speaking()` | Paced in real time on a dedicated OS thread (20 ms Opus frames, no DTX). `start_track` streams incrementally with no RAM duration cap and emits `BotEvent::TrackFinished` / `BotEvent::TrackError`. |
| `send_message`, `send_message_to`, `send_file`, `edit_message`, `delete_message`, `history`, `download` | Chat and attachments. |
| `host_watch_party(path, caption)`, `start_watch_party(media_id, probe)`, `control_watch_party(Play \| Pause \| Seek)`, `stop_watch_party()`, `watch_party()` | Watch parties. The start calls return once the server has confirmed the party, so `watch_party()` shows it straight away. |
| `peers()`, `channels()`, `find_channel(name)`, `join_channel(id)`, `set_voice_state(muted, deafened)` | Roster and channel presence. A deafened bot receives no voice. |
| `session()` | The underlying `ClientSession`, for anything else. |
| `publish_panel(BotPanel)`, `retract_panel()`, `respond_panel(&request, BotPanelResponse)` | Publish a structured panel (today `BotPanel::Music`) that desktop clients draw natively. Requests from users arrive as `BotEvent::PanelRequest` with the sender's authenticated session and nickname. See ADR 0012. |

Incoming voice is decoded per speaker in arrival order. Late or duplicate packets are dropped, and
there is no jitter buffering or packet-loss concealment. That suits recording, transcription and
voice commands. A bot that needs smooth playback can feed the packets into
`mumina_audio::VoiceMixer` through `session()`.

## 5. Bots in other languages (`mumina-bot-bridge`)

`mumina-bot-bridge` (in the bot tarball) lets a program written in any language run a Mumina bot
without reimplementing QUIC, TOFU, Ed25519 auth or Opus. The program starts the bridge as a
child process and exchanges one JSON object per line over the bridge's stdin and stdout. The
bridge writes its logs to stderr only.
[Mumina Butler](https://github.com/Swamper420/Mumina-Butler), a Python voice assistant
(wake word → STT → LLM → TTS), connects to Mumina this way.

```bash
MUMINA_BOT_INVITE='mumina://host:7474?invite=...#sha256:...' mumina-bot-bridge \
  --nickname Butler --channel General [--data-dir butler-data] [--bitrate-kbps 64] [--deaf]
```

The `--fingerprint`, `--trust-on-first-use` and `--data-dir` options, the `identity.key` file and
the `known_servers.txt` file work exactly as they do for `mumina-bot`. One process is one
connection. Exit codes:

| Code | Meaning | What the parent should do |
|---|---|---|
| `0` | The parent sent `quit` or closed stdin. | Nothing. |
| `1` | The connection dropped or timed out. | Start a new bridge. |
| `2` | The certificate pin, invite or channel is wrong, or the bot has no account. | Fix the configuration first. |

Account IDs are hex strings. One person can be connected from several devices, each with its own
`session_id`; use `account_id` to recognise the person.

**Audio** is 48 kHz mono signed 16-bit little-endian PCM, base64-encoded, in both directions.

Events (bridge → parent, `type` field):

| `type` | Fields |
|---|---|
| `ready` | `protocol` (currently `1`), `session_id`, `account_id`, `nickname`, `server_name`, `identity_fingerprint`, `channel_id`, `channels`, `peers` (includes the bot itself). Always first on success. |
| `connect_failed` | `message`, `retryable`. The bridge exits right after. |
| `chat` | `message_id`, `channel_id`, `sender_session` (null if they left), `sender_account`, `sender_nickname`, `is_own`, `body` (plain text), `attachment` |
| `voice` / `voice_ended` | `session_id`, `channel_id`, `seq`, `pcm` / `session_id`. Voice is dropped, not queued, if the parent reads too slowly. |
| `peer_joined` / `peer_updated` | `peer`: `session_id`, `account_id`, `username`, `nickname` (display name), `device_label`, `channel_id`, `self_muted`, `self_deafened`, `is_bot` |
| `peer_left` | `session_id` |
| `channels` | `channels`: `id`, `name`, `description`, `is_default` |
| `result` | `id`, `ok`, `error`: the outcome of a command that carried an `id` |
| `error` | `message`: malformed input, or a failed command that carried no `id` |
| `disconnected` | `reason`. The bridge exits right after. |

Commands (parent → bridge, `cmd` field; `id` is optional and asks for a `result`):

| `cmd` | Fields |
|---|---|
| `send_message` | `body`, optional `channel_id` (default: the bot's channel), `id` |
| `send_file` | `path`, optional `caption`, `channel_id`, `id`. Uploads the file as a chat attachment. |
| `speak` | `pcm`. Queued after earlier speech and paced in real time. |
| `stop_speaking` | Drops all queued speech immediately. |
| `join_channel` | `channel` (id or case-insensitive name), `id` |
| `set_voice_state` | `muted`, `deafened`, `id` |
| `quit` | Disconnects and exits. |

```text
→ {"cmd":"send_message","id":1,"body":"Hello!"}
← {"type":"result","id":1,"ok":true,"error":null}
← {"type":"chat","message_id":42,"channel_id":1,"sender_session":3,"sender_nickname":"Alice","is_own":false,"body":"?ping","attachment":null}
```
