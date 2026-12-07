# Mumina Bots & Watch Parties

A **bot** is an automated Mumina client. It authenticates like everyone else (Ed25519 identity + the
server password, certificate pinned) but announces itself as a bot, so every client shows a blue
**BOT** badge next to it in the channel tree and on its chat messages.

Bots can:

| Ability | How |
|---|---|
| **Hear** | Every voice packet in the bot's channel arrives decoded to 48 kHz mono PCM, per speaker. |
| **Speak** | Queue PCM or a sound file; it is Opus-encoded and sent in real time. |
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
  25 MiB) caps it. Raise it in `mumina-server.toml` to play full-length films.
- Each client downloads and decrypts the whole file before playing. Expect a short
  "Downloading & decrypting..." wait for large files.
- Playback needs the native media player, which uses the FFmpeg that Mumina ships with the
  desktop app.

---

## 2. Running the party bot (`mumina-bot`)

Release tarballs: `mumina-bot-linux-x86_64.tar.gz` contains the binary, the pinned LGPL FFmpeg
libraries in `ffmpeg/` (loaded at runtime), a systemd unit and this guide.

The binary links the system ALSA and D-Bus libraries. Minimal servers may need them installed
first: `sudo apt install libasound2 libdbus-1-3` on Debian/Ubuntu (`libasound2t64` on Ubuntu
24.04+), or `sudo dnf install alsa-lib dbus-libs` on Fedora. No sound card is needed.

To build from source (needs `libasound2-dev`, `libdbus-1-dev`, `libopus-dev`, `cmake` and
`pkg-config`):

```bash
cargo build --release -p mumina-bot
```

Run it:

```bash
export MUMINA_BOT_PASSWORD='the shared server password'
./mumina-bot \
  --server 'mumina://chat.example.org:7474#sha256:AB:CD:...' \
  --nickname PartyBot \
  --channel "Movie night" \
  --media-dir ~/party-videos
```

| Option | Meaning |
|---|---|
| `--server` | `host[:port]` or the invite URI printed by `mumina-server init` (the URI also pins the certificate). |
| `--password` | Server password. Prefer the `MUMINA_BOT_PASSWORD` environment variable, which `ps` does not show. |
| `--fingerprint sha256:...` | Pin the server certificate explicitly. |
| `--trust-on-first-use` | Pin an unknown certificate on first connect (SSH-style), stored in `<data-dir>/known_servers.txt`. Without a pin or this flag the bot refuses to connect and prints the fingerprint it saw. A changed certificate is always refused. |
| `--data-dir` | Holds `identity.key`, the bot's stable Ed25519 identity, which admins can add to `admin_pubkeys`. Default `./mumina-bot-data`. |
| `--channel` | Voice channel to sit in (name or id). Default: the server's default channel. |
| `--media-dir` | Folder of videos and sounds the bot may play. Chat can only choose files listed in this folder, never arbitrary paths. |
| `--play FILE` | Start a watch party with `FILE` as soon as the bot joins. |
| `--greeting TEXT` | Message to post after joining. |
| `--prefix` | Chat command prefix (default `!`). |
| `--deaf` | Do not decode incoming voice. This saves CPU and disables `!echo`. |
| `--log` | `error` / `warn` / `info` / `debug` / `trace`. |

The bot reconnects with backoff (1 s up to 15 s) when the connection drops. It exits on
configuration, authentication and certificate errors. Use `deploy/mumina-bot.service` to run it
under systemd.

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

## 3. Writing your own bot (Rust SDK)

The `mumina-bot` crate is also a library:

```rust
use mumina_bot::{Bot, BotConfig, BotEvent};

let mut config = BotConfig::new("mumina://host#sha256:...", "Greeter", "greeter-data".into());
config.password = std::env::var("MUMINA_BOT_PASSWORD").ok();
let bot = Bot::connect(config).await?;
bot.join_channel(Some(1)).await?;

while let Some(event) = bot.next_event().await {
    match event {
        BotEvent::PeerJoined(peer) => bot.send_message(format!("Welcome, {}!", peer.nickname)).await?,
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
| `speak(Vec<f32>)`, `play_audio_file(path)`, `stop_speaking()`, `finish_speaking()` | Speech is paced in real time on a dedicated OS thread (20 ms Opus frames, no DTX). |
| `send_message`, `send_message_to`, `send_file`, `edit_message`, `delete_message`, `history`, `download` | Chat and attachments. |
| `host_watch_party(path, caption)`, `start_watch_party(media_id, probe)`, `control_watch_party(Play \| Pause \| Seek)`, `stop_watch_party()`, `watch_party()` | Watch parties. The start calls return once the server has confirmed the party, so `watch_party()` shows it straight away. |
| `peers()`, `channels()`, `find_channel(name)`, `join_channel(id)`, `set_voice_state(muted, deafened)` | Roster and channel presence. A deafened bot receives no voice. |
| `session()` | The underlying `ClientSession`, for anything else. |

Incoming voice is decoded per speaker in arrival order. Late or duplicate packets are dropped, and
there is no jitter buffering or packet-loss concealment. That suits recording, transcription and
voice commands. A bot that needs smooth playback can feed the packets into
`mumina_audio::VoiceMixer` through `session()`.
