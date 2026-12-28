# Mumina Architecture

Mumina is a private, self-hosted VoIP and persistent messaging application built for small trusted groups. It prioritizes **low voice latency**, **effortless Linux self-hosting**, **lightweight native clients (Linux & Windows desktops, Android phones)**, **modern client-side neural noise cancellation (DPDFNet)**, and a **responsive Windows 7 Aero interface** with an exhaustive Advanced Settings mode.

---

## 1. Design Principles & Explicit Non-Goals

### Core Principles
1. **Small-group simplicity beats enterprise scale.** Optimize for small groups on a single modest Linux host (even a 1-vCPU VPS or home mini-PC). No microservices, no Redis, no external database server, no TURN/STUN/ICE WebRTC circus.
2. **Lowest possible voice latency.** Client-side DPDFNet denoising + single Opus encode → QUIC Datagram → server packet forwarding (SFU) → client Opus decode + jitter buffer. Zero server-side audio transcoding.
3. **Single-port self-hosting.** One UDP port (`7474/udp` default) carries TLS 1.3 encrypted control, chat, media, voice datagrams, and screen sharing via QUIC. Works directly on a raw IP using Trust-On-First-Use (TOFU) certificate pinning.
4. **Thin UI, thick Rust core.** All audio DSP, networking, cryptography, hotkeys, and state live in testable headless Rust crates (`mumina-*`). The native Slint client (`apps/desktop`, also built into the Android app by `apps/android`) is a strictly thin presentation layer.
5. **Zero visual fluff.** Classic Windows 7 Aero styling—instant feedback, low idle CPU/GPU, crisp information density. Short, purposeful animations are allowed; nothing may slow input down.

### Explicit Non-Goals
- Federation, multi-tenant cloud hosting, or public server directories.
- Account registration flows, email verification, OAuth/OIDC, or complex RBAC hierarchies.
- Full Signal/MLS end-to-end encryption (ratchets, multi-device key sync, safety numbers). Transport TLS 1.3 + server-side encryption at rest ("slight encryption") is the intentional security boundary.
- Native App Store iOS builds or WebView-wrapped desktop clients (Electron/Tauri/React). A self-hosted browser/iOS PWA served by `mumina-server --features web` is permitted per [ADR 0017](docs/adr/0017-web-ios-pwa-client.md).
- Full WebRTC stack.

---

## 2. Technology Stack

| Layer | Choice | Rationale |
|---|---|---|
| Core & Server Language | **Rust** (workspace, edition 2024 / MSRV 1.91+) | Memory safety, zero-GC real-time audio, single-binary Linux server, shared protocol/crypto crates. |
| Desktop UI | **Slint 1.x** (winit backend, FemtoVG OpenGL renderer with software fallback, on Linux & Windows; `android-activity` backend with Skia on Android) | Native single-binary client with no WebView, Node toolchain or IPC layer. Declarative `.slint` markup is compiled at build time and type-checked by Cargo. The Dark Aero widget kit is hand-written, because Slint's std-widgets animate. See [ADR 0009](docs/adr/0009-slint-desktop.md). |
| Network Transport | **QUIC (`quinn`)** over single UDP port | Built-in TLS 1.3, unreliable RFC 9221 Datagrams for voice (no head-of-line blocking), multiplexed reliable streams for control/chat/media, connection migration. |
| Audio I/O | **`cpal`** + **`ringbuf`** + **Catmull-Rom resampling** | Cross-platform WASAPI (Windows) & PipeWire/ALSA/Pulse (Linux), lock-free SPSC queues, high-quality resampling to 48 kHz. |
| Voice Codec | **Opus** (`opus2` / `libopus`) | Industry-standard low-latency speech codec (10/20/40 ms frames, FEC, DTX, 48 kHz). |
| Noise Cancellation | **Client-side DPDFNet** behind a pluggable `Denoiser` trait | Targets [`fast-dpdfnet`](https://github.com/suyash-singh101/fast-dpdfnet) / [`Ceva-IP/DPDFNet`](https://github.com/ceva-ip/DPDFNet) (`dpdfnet2_48khz_hr` default, ONNX Runtime `ort` or native fast backend). Runs *before* VAD and Opus so VAD never false-triggers on keyboard/fan noise. |
| Cryptography | **RustCrypto** (`ed25519-dalek`, `chacha20poly1305`, `rcgen`) | Audited pure-Rust primitives, zero OpenSSL cross-compile pain. |
| Server Persistence | **SQLite** (`rusqlite`, bundled, WAL mode) + encrypted disk blobs | Single-file backup, zero daemon overhead, fast pagination. |
| Codebase Intelligence | **Graphify** (`graphify update .` / `graphify extract . --code-only --cargo`) + Cargo/Clippy | Cross-language (Rust + Markdown) structural graph for AI agents; Cargo verifies types/traits (including the compiled `.slint` UI). |

---

## 3. Repository & Workspace Layout

```text
/
├── Cargo.toml                     # Cargo workspace root & shared dependency versions
├── AGENTS.md                      # AI agent engineering rules, invariants, & shipping workflow
├── ARCHITECTURE.md                # System blueprint (this document)
├── .graphifyignore                # Excludes build artifacts, model weights, media blobs
├── crates/
│   ├── mumina-protocol/           # Pure wire types, binary/CBOR framing, protocol version constants (NO I/O)
│   ├── mumina-racing/             # Pure driving simulation, circuit geometry and course/car pixel renderer (`render/`)
│   ├── mumina-draw/               # Pure Draw & Guess: game engine, word matcher, canvas rasterizer, selection and input smoothing
│   ├── mumina-chicken/            # Pure pet-chicken rules: types, moves, stats, battle engine, hats, pixel-art sprites, procedural sounds (`sfx/`), roaming simulation
│   ├── mumina-crypto/             # Ed25519 identity, TOFU fingerprint utils, XChaCha20-Poly1305 AEAD
│   ├── mumina-audio/              # RT-safe audio engine: cpal, ringbuf, resampler, Denoiser trait (DPDFNet), VAD, Opus, jitter buffer, mixer
│   ├── mumina-video/              # Screen capture (Wayland portal/PipeWire, X11, DXGI/GDI, Synthetic), runtime-loaded FFmpeg H.264 HW encode/decode shim, FFmpeg media-file demux/decode for chat attachments + pure-Rust tile-delta JPEG fallback (NO net/tokio/GUI)
│   ├── mumina-net/                # QUIC client/server endpoints, TLS/TOFU verifier, stream mux & datagram framing
│   ├── mumina-server/             # Self-hosted Linux server binary: SFU router, auth, SQLite + AEAD store, media blobs
│   ├── mumina-session/            # Shared headless QUIC sessions, auth, chat, files, media transfers, panels and party clocks
│   ├── mumina-client-core/        # Headless client controller (net + audio + hotkeys + settings); fully testable without GUI
│   ├── mumina-games-server/       # Optional: race rooms, Draw & Guess and chicken hubs, plus their SQLite tables
│   ├── mumina-games-client/       # Optional: `GamesClient` on top of client-core (race driver and sound, chickens, Draw & Guess)
│   ├── mumina-bot/                # Bot SDK + `mumina-bot` CLI: hear/speak voice, chat, host watch parties, JSON-lines `mumina-bot-bridge` for other languages (see docs/BOTS.md)
│   ├── mumina-e2e-tests/          # Loopback tests of client-core against a real mumina-server (test targets only)
│   ├── mumina-update/             # Linux `mumina-update`: signed self-updater for the server & bot release bundles (systemd timer; NO protocol/net crates)
│   └── mumina-web-core/           # Pure-Rust WASM core (protocol codecs, Ed25519 identity, voice jitter/VAD/mixer) for the self-hosted Web/iOS PWA (ADR 0017)
├── apps/
│   ├── web/                       # Zero-Node Dark Aero Web / iOS PWA assets (ES modules, CSS, AudioWorklet, Service Worker); built via `scripts/build-web.sh`
│   ├── desktop/
│   │   ├── src/                   # Thin Slint view layer: maps ClientController snapshots/events onto Slint globals, forwards intents
│   │   │   └── android/           # Android glue for the same client: JNI to MuminaActivity, storage paths, picker, Back, voice service
│   │   ├── ui/                    # `.slint` markup: mumina-desktop-ui generates Slint bindings for all windows and the Dark Aero kit
│   │   ├── games-ui/              # `mumina-games-ui`: the Race, Draw & Guess and Chickens windows (feature `games`)
│   │   ├── icons/                 # App icons (window, Windows exe resource, AppImage)
│   │   └── packaging/             # AppImage (linux/) and NSIS installer (windows/) scripts used by release CI
│   └── android/                   # `mumina-android` cdylib (`android_main` -> mumina_desktop::run_android), Java NativeActivity, manifest, Gradle-free APK + FFmpeg build scripts
├── deploy/                        # systemd units (server, bots, mumina-update service + timer), example mumina-server.toml, optional Dockerfile
├── models/                        # DPDFNet model manifest & SHA-256 checksums (binary weights gitignored)
├── docs/
│   └── adr/                       # Architecture Decision Records for non-trivial changes
└── graphify-out/                  # Generated Graphify knowledge graph (refreshed by git hooks)
```

### Strict Dependency DAG

```text
mumina-protocol  (leaf: serde, bytes, thiserror — NO tokio, NO I/O)
mumina-crypto    (leaf: RustCrypto crates — NO tokio, NO net)

Production dependencies (A → B means A depends on B)
mumina-net → mumina-protocol, mumina-crypto
mumina-session → mumina-net, mumina-protocol, mumina-crypto
mumina-server → mumina-net, mumina-protocol, mumina-crypto
mumina-audio, mumina-video → mumina-protocol
mumina-client-core → mumina-session, mumina-audio (devices), mumina-video, net, crypto, protocol
mumina-bot → mumina-session, mumina-audio (no default features), mumina-video, net, crypto, protocol
apps/desktop → mumina-client-core, mumina-protocol, mumina-update, mumina-desktop-ui, Slint
apps/android → apps/desktop, Slint's android-activity backend

apps/desktop/ui  (mumina-desktop-ui depends only on Slint and slint-build)

Optional Arcade (feature `games`, on by default in mumina-server and apps/desktop):
mumina-racing, mumina-chicken, mumina-draw → mumina-protocol
mumina-server → mumina-games-server → mumina-racing, mumina-chicken, mumina-draw
apps/desktop → mumina-games-client → mumina-client-core, mumina-racing, mumina-chicken
apps/desktop → mumina-draw, and mumina-games-ui (Slint only)
apps/android builds apps/desktop without `games`

mumina-update  (standalone: reqwest, minisign-verify, tar/flate2, semver — no Mumina crates)
```

`mumina-session` has no audio or video dependency. It carries compressed frames and accepts an optional media probe for uploads. Both native clients and bots supply the FFmpeg probe. The default `devices` feature of `mumina-audio` enables device I/O and DSP. Bots use Opus without that feature. See [ADR 0019](docs/adr/0019-session-boundary.md).

`mumina-client-core` re-exports the session APIs and translates `ClientSettings` to `SessionOptions`. Its `ControllerState` groups voice, screen sharing, social state, transfers and model installation in `VoiceRuntime`, `ScreenShareRuntime`, `SocialState`, `TransferHandles` and `ModelRuntime`.

**No circular dependencies. No skipping layers.** `mumina-server` forwards live voice and screen-share packets without decoding them and has no dependency on `mumina-audio` or `mumina-video`. A separate FFmpeg process generates thumbnails from stored video attachments. `mumina-audio` and `mumina-video` must never depend on `quinn` or a GUI toolkit (`slint`).

### Desktop compilation

`mumina-desktop-ui` (`apps/desktop/ui`) holds the main window and has no games. `mumina-games-ui` (`apps/desktop/games-ui`) holds the game windows and imports the same widget kit and theme. Slint globals are generated per crate, so `src/arcade.rs` (`dress`) passes touch mode and UI sounds on to each game window. `cargo dev-ui` interprets the `.slint` files at run time instead of compiling them.

`apps/desktop/ui/build.rs` compiles `app.slint` and its imports. The private workspace library `mumina-desktop-ui` exports the generated types through `slint::include_modules!()`. Changes to client-core or desktop Rust handlers can reuse this library. The dev profile disables incremental compilation and debug information only for the generated bindings among workspace crates.

`apps/desktop/build.rs` generates the property copies for detachable pages and embeds Windows executable resources. Keep the handwritten view logic and its tests in the desktop binary. See the [build and test guide](README.md) for focused checks.

---

## 4. Networking, Transport & Wire Protocol

### 4.1 Single-Port QUIC Transport
- **Default Port:** `7474/udp` (configurable in `mumina-server.toml`).
- **TLS 1.3 & Certificate Model (TOFU):**
  - On first boot, `mumina-server` auto-generates a self-signed Ed25519/ECDSA X.509 certificate (`server.crt` / `server.key.pem`) and prints its **SHA-256 fingerprint** (`mumina://host:7474#<fingerprint>`).
  - Clients validate the server certificate via **Trust-On-First-Use (TOFU)** pinning (Mumble/SSH model). On first connect, the UI displays the fingerprint for confirmation (or auto-verifies if pasted via an invite URI) and pins it locally per `host:port`. A mismatch blocks the connection and displays both fingerprints. **Trust New Certificate & Connect** retries using the displayed new fingerprint and replaces the bookmark's saved pin after authentication succeeds.
  - Optional `tls_cert_path` / `tls_key_path` allow standard CA/Let's Encrypt certificates for operators with a domain.
- **Keepalive & Migration:** The server sets a 6 s idle timeout and sends keepalives every 2 s. The client also defaults to a 2 s keepalive. Client handles reconnect with bounded exponential backoff (`1s` → `15s`) and re-joins its previous voice channel automatically unless manually disconnected.

### 4.2 Voice Datagrams (Unreliable, Low-Latency)
Voice audio travels over **QUIC Unreliable Datagrams (RFC 9221)**—never over reliable streams—to avoid TCP-style head-of-line blocking.

Each voice datagram starts with an 18-byte big-endian header.
```text
Version  Flags  ChannelId  SenderId  Generation  Seq  Timestamp  Opus payload
u8       u8     u16        u16       u32         u32  u32        [u8; N]
```
- The sender increments `Generation` on each encoder restart in the same session. Receivers reset the decoder and buffered audio when the generation advances, using wrapping comparisons to discard delayed packets from older generations. Sequence numbers track loss and reordering within a generation.
- `SenderId`: Ephemeral `u16` assigned by server on handshake (client sends `0` or its assigned ID; server overwrites/validates before forwarding to prevent spoofing).
- `Flags`: Bit 0 = end-of-talkspurt (`EOS`, triggers clean jitter-buffer drain and speaking-LED off), Bit 1 = DTX/silence frame, Bits 2–7 reserved.
- `Timestamp`: Monotonic 48 kHz sample counter (`u32`, wrapping).
- **Server SFU Forwarding:** On receiving a voice datagram from authenticated session `S` in channel `C`, the server validates `S` is not server-muted, checks `ChannelId == C`, stamps `SenderId = S`, and immediately calls `send_datagram()` to every other active session in channel `C`. Zero decoding, zero mixing, sub-millisecond forwarding.

### 4.3 Reliable Multiplexed Streams
Protocol v9 requires matching clients, bots and servers. Keep the ServerHello format stable for version diagnostics. Each QUIC stream opens with a one-byte StreamKind tag.
- `0x01` **`Control`** (long-lived bidirectional): Auth handshake, channel list/CRUD/reordering (`ReorderChannels` / `ChannelsReordered`, ordered by persisted `position`), presence (join/leave/mute/deafen), admin moderation (`ServerMutePeer`, `MovePeer`, `KickPeer` / `Kicked`), server config caps, ping/stats. An authenticated `SetNickname` updates the roster, active games and watch parties in the same session. Historical messages keep their original author labels. Framed with `u32` big-endian length prefix + CBOR (`ciborium`) payload.
- `0x02` **Chat** carries live messages (with up to 8 attachments per message), edits, deletes and bounded `FetchHistory` requests. `HistoryQuery` supports Before, After, Around, Pinned and Search. The server reads indexed channel windows and runs the shared fuzzy matcher on decrypted batches without persisting a plaintext index. Results arrive in chronological order. History pages contain at most 32 messages.
  - Each post has a random 128-bit client ID. The server acknowledges the committed message ID and only broadcasts new inserts. The client retries once after five seconds without a receipt. The desktop keeps unconfirmed posts in memory for manual retry on the same server and identity, reusing any uploaded attachment.
  - Replies reference a live message in the same channel. History and broadcasts include a short preview of the current original. After deletion the preview retains only the author and ID. Any authenticated member can pin or unpin a live message for the channel. The server broadcasts changes and removes pins on deletion.
  - Mentions carry an account ID and display label. A selection from a message or roster takes priority. The server resolves typed `@username` tags case-insensitively, then unique online display names, and preserves existing targets on edits. Clients check their identity against the saved targets.
  - Members can add and remove reactions by identity using server-defined emojis (no premade emojis, no per-server emoji limit). The server broadcasts counts, identities and last known nicknames (`Reaction.names`, so people who are offline still have a name in the tooltip) grouped by emoji, with up to eight distinct emoji and 64 reactions per message. On connect, the server sends a hash-indexed `EmojiCatalog` manifest so clients load cached emojis from disk and fetch only missing/changed ones via `FetchEmojis`. Video/GIF emojis are uploaded via `MediaUploadChunked`, converted server-side via FFmpeg in an anonymous `memfd` (up to 5 s at 10 fps, evenly frame-skipping videos up to 2 min long), and the original uploaded video is deleted immediately after conversion.
  - Chat streams also carry ephemeral typing indicators (`SetTyping` / `SocialEvent::Typing`), AEAD-encrypted message edit history (`FetchEditHistory` / `EditHistory`), and persisted per-channel unread/mention read cursors (`MarkRead` / `SocialEvent::ReadState`).
  - Chat streams receive the server’s avatars at connection and subsequent changes by identity. The client crops an image to 48 × 48 RGBA pixels before sending it. Empty bytes remove it. Only the authenticated owner can change an avatar.
- Tags `0x03` and `0x04` are retired. All transfers use chunked streams.

- `0x05` **`Files`** (*Shared Files library, see `docs/adr/0010-shared-files-library.md`*; client-initiated bidirectional, CBOR `FilesFrame`s):
  - Lists every file on the server, newest first: library uploads and attachments of live chat messages. Each `SharedFileDto` carries its channel (the file's folder), uploader pubkey/nickname/bot flag, `in_library` and the newest chat `message_id`.
  - Requests carry a `request_id`: `List` (answered by `Listing` pages of up to 256 files, `done` on the last), `AddToLibrary { media_id }` (publish an existing attachment), `Rename` and `Remove`. They are answered by `Done` or `Error`. Only the uploader or an admin may publish, rename or remove (`can_manage_shared_file`).
  - The server pushes `Upsert`, `Removed` and `Resync` to every open Files stream from one change feed (`tokio::sync::broadcast`). A lagging stream, or a deleted channel, gets `Resync`, and the client lists again.
  - A closed stream reports the actual failure. The next request opens a fresh stream and lists again.
- `0x06` **`MediaThumbnail`** (see `docs/adr/0011-video-thumbnails.md`): a client requests a stored image or video by `media_id`. The server replies with `Jpeg` followed by at most 128 KiB of JPEG bytes, or `Unavailable`.
- `0x07` **`MediaUploadChunked`**: client sends `ChunkedUploadInit` (metadata, `byte_len`, `content_sha256`, chunk size, optional `resume_upload_id`). If an identical `(content_sha256, byte_len)` blob is already stored, the server deduplicates immediately (`Deduplicated(AttachmentMetaDto)`) with zero wire payload and zero extra disk space. Otherwise the client streams pipelined verified chunks (`ChunkUploadHeader` + raw bytes) and receives per-chunk `ChunkUploadAck`s (`Accepted` / `Complete`), allowing progress reporting and automatic resume. The server discovers abandoned staging data by uploader, channel, destination, name, MIME type, length and digest. An explicit cancellation reset discards staging. Library publication is part of the attachment transaction, including both deduplication paths. Optional source modification time, dimensions and duration travel in encrypted attachment metadata with defaults for existing records.
- `0x08` **`MediaDownloadChunked`**: supports one or more sequential `ChunkedDownloadRequest { media_id, offset, max_len, chunk_size }` frames on one bidirectional stream. The server seeks in O(1) directly into the 64 KiB AEAD-chunked `.enc` blob, decrypts and streams SHA-256-verified chunks (`DownloadChunkHeader` + raw bytes), enabling resumable multi-GiB downloads and instant streaming playback/seeking (`RemoteMediaReader` + `MediaDecoder::open_reader`) with bounded ~16 MiB RAM. A failed initial stream can be retried once without buffering the file.
- `0x09` **`DrawWordLists`**: one authenticated `DrawWordListRequest` and `DrawWordListResponse` per bidirectional stream. Clients can list metadata, load an editable draft, save, or remove a word list.
- `0x0A` **`BotPanel`** (see `docs/adr/0012-bot-panels-and-music-player.md`): one long-lived bidirectional stream per connection carrying CBOR `BotPanelFrame`s.
  - Bots (`is_bot` only) `Publish`/`Retract` a typed `BotPanel` (today `Music(MusicPanel)`) and `Respond` to requests.
  - Clients receive a `Snapshot`, then `Updated`/`Removed`, each entry stamped with `age_ms` so the playback position can be extrapolated. They send `Request { bot_session_id, request_id, BotPanelRequest }`.
  - Music bots serve saved files through `SongFile` requests of at most 512 KiB. Panels carry an ordered list of stable queue entry IDs, a revision, the first 16 tracks and remaining time when known. The desktop reuses metadata by ID and requests missing `QueuePage` ranges of up to 200 tracks. Move, clear and batch removal validate the revision under the playlist lock.
  - The server (`bot_panels::BotPanelHub`) keeps the last panel per bot in memory and stays content-blind. It forwards requests to the bot as `Incoming` with the authenticated sender session and nickname, and returns `Reply` to that session only. A panel is dropped when its bot disconnects.
- `0x0D` **`Racing`** opens an optional bidirectional CBOR race stream after authentication (§4.6). This replaces tags 0x0B and 0x0C. The new track layout, 16-bit coordinates, 15° headings, sinking timer, impact data, spectators (`Prop::Spectator`, `Car.stained`, `Standings.downed`) require matching race clients and servers. Newer fields (`Track.hills`, `Car.damage`, `Car.line_grip`, `Paint.tires`, `LobbySummary.host_id`) have serde defaults, and `WatchLobbies` as the opening frame streams the list of open rooms instead of answering once. Clients up to 8.4 cannot decode the `Huge` layout and ignore circuits with more than 768 objects or 24 checkpoints. Existing v7 handshakes, voice, chat and control frames are unchanged.
- `0x0F` **`Coop`** opens an optional bidirectional CBOR pet-chicken stream after authentication (§4.7, ADR 0014): `CoopRequest` up, `CoopEvent` down. A server without it leaves the feature unavailable; nothing else in v7 changes.
- `0x0E` **`TrackLibrary`** carries one authenticated `TrackRequest` and `TrackResponse` per stream. List, save and remove return a catalog of names and ownership flags. Load returns a single validated circuit. Library operations work independently of joining the grid.
- `0x10` **`VideoTrack`** (unidirectional QUIC stream of 23-byte binary-header `VideoFrame` packets):
  - Codecs: `VideoCodec::H264` (one Annex-B access unit per frame, IDRs always carry SPS/PPS), or the fallbacks `Jpeg` and `JpegTiles`.
  - The server stays codec-blind and stamps the authenticated `sender_id`. It forwards each presenter's stream to every subscribed watcher (`ControlMessage::WatchScreenShare{presenter, watch}`; a viewer may watch many presenters at once) through bounded per-watcher queues.
  - A watcher that drops a frame is gated until the next keyframe. Keyframe requests (`RequestScreenShareKeyframe`) are coalesced and rate-limited.
  - The server reports presenter uplink queueing (`VideoUplinkReport`) for delay-based adaptive bitrate.
  - A lagging viewer can ask for a fresh watcher stream (`ResyncScreenShare`). Replaced streams are reset with `VIDEO_STREAM_RESTART_CODE`.
  - Video streams run at QUIC priority -1, below chat and voice. See ADR 0002.
  - **Share sound (ADR 0005):** a presenter may interleave `VideoCodec::Opus` frames (48 kHz stereo, 40 ms packets) with the pictures on the same track. `ScreenShareInfo.has_audio` / `StartScreenShare { has_audio }` announce it. The server forwards audio frames without keyframe gating, and a full watcher queue drops only the audio packet, never re-gating the picture.

### 4.4 Bots & Watch Parties (see `docs/adr/0004-bots-and-watch-parties.md`)
- **Bots:**
  - The server derives `PeerInfo.is_bot` from the authenticated account’s `Role::Bot`. Clients render a BOT badge.
  - Bots have accounts with the bot role, made with a bot invite on their first start, and count towards `max_users`.
  - `allow_bots = false` in `mumina-server.toml` rejects them at auth.
- **Watch parties:**
  - Each voice channel has at most one party: a stored `audio/*` or `video/*` chat attachment that everyone in the channel plays in step.
  - Client → server messages act on the sender's current channel: `StartWatchParty { media_id, duration_ms }` (start or replace), `WatchPartyControl { Play | Pause | Seek }` and `StopWatchParty`. Anyone in the channel may send them.
  - Server → all: `WatchPartyUpdated(WatchPartyState)` and `WatchPartyEnded { channel_id }`. `AuthOk.active_watch_parties` carries the running parties.
  - **Queue**. Add starts an empty party or appends atomically. Every occurrence has a distinct server-issued entry ID, including consecutive plays of one attachment. Move, PlayNow, Remove, Clear, Advance and playback controls refer to entry IDs. The queue holds up to 50 waiting clips.
- **Server clock (media-blind):**
  - `WatchPartyHub` owns the clocks and queues behind a separate mutex. Idle ticks touch only this hub. For operations involving both locks, take the roster first. Registration holds its write guard through the party snapshot. A concurrent change either appears in that snapshot or includes the new control sender in its recipients.
  - Membership changes reconcile viewers and end empty or deleted channels before releasing the roster write guard. A bounded queue preserves mutation order, including unversioned end events. Reserve capacity before locking and deliver messages after unlocking.
  - Per party, the server stores `(playing, anchor_position_ms, anchor: Instant)` and a server-wide monotonic `revision`.
  - Every `WatchPartyState` it sends has `position_ms` extrapolated to the moment of sending, clamped to the host-announced `duration_ms` when known.
  - A party ends when it is stopped, when its channel is deleted, or when the channel empties.
- **Client sync (`mumina-session::watch_party`, re-exported by `mumina-client-core`):**
  - `WatchPartyRegistry` anchors each state at `received_at - rtt/2` on the local monotonic clock and ignores stale revisions. No wall-clock comparison is involved.
  - The controller's party player (`join_watch_party`) is a `MediaPlayerHub` player (§6.6) opened paused.
  - A 200 ms task applies `plan_watch_party_sync`: it matches play/pause, and seeks when drift exceeds 400 ms, with a 2 s post-seek cooldown that a new revision bypasses.
  - Joined players report readiness and known duration. A stalled position for two seconds while playing signals buffering. The server checks known durations every 200 ms. Players can report the end of an unknown-length clip. Entry IDs prevent duplicate advances. Volume remains local and persists in `watch_party_volume_pct`.

### 4.5 Draw & Guess (see `docs/adr/0007-draw-and-guess.md`)
- **Rooms:** Draw & Guess has its own optional stream, `StreamKind::DrawGame` (`0x11`), and is independent of chat channels. The first frame is `DrawRoomOpen::{List, Watch, Create { name }, Join { room_id }}`; then `DrawGameRequest` and `DrawGameEvent` frames flow (`mumina-draw::wire`). Up to 8 named rooms exist at once. A session sits in one room, closing the stream leaves it, the host role passes on, and an empty room closes. Refused moves come back as a `Chat` entry of kind `Error`; `DrawGameEvent::Error` ends the stream. Each player has a queue of 256 events: if it fills up, that player skips ahead to a fresh state and canvas, and the others never wait.
- **Server-authoritative game (`mumina-games-server::draw`):** `DrawRoomHub` owns the rooms. The pure `mumina-draw::DrawGame` state machine (time and seeded RNG injected) owns players, host, rounds and turn rotation, the secret word, choice/draw/reveal timers, letter hints (never more than half the word), guess matching (exact, whole-word containment, and private "close" hints by bounded edit distance) and scoring. Guessers earn 50 points plus up to 350 for time remaining and up to 100 for guess order. The drawer earns up to 100 for the fraction of guessers who solved it, plus 30% of the average guess score across all guessers. A 200 ms ticker advances timers and pushes the ten-second warning. Guessers never receive the word until the reveal; chat from the drawer and players who already guessed only reaches those insiders.
- **Custom words:** each player may submit up to 200 words (validated, de-duplicated case/punctuation-insensitively). Word choices for a drawer come from other players' unused custom words first, then the selected saved list or else the built-in list (`mumina-draw`, `words.txt`); "custom words only" falls back to that source when none are left. Custom words can be submitted whether or not a list is selected. Submitters see only their own list; others see counts. In the lobby and after the game, `DrawGameState.saveable_words` gives each viewer the custom words that were already drawn plus their own (never another player's unused secret words, at most `MAX_SAVEABLE_WORDS`), which the desktop offers to save as a new word list.
- **Saved word lists:** authenticated users can create lists with a name, language label and up to 1,000 prompts. Anyone can use a list. Only its creator or a server admin may read the editable contents, change them, or remove the list. Revisions guard against overwriting concurrent edits. The host can select a list ID in `DrawGameSettings`. At each match start, the engine snapshots the selected list and draws exclusively from it, cycling only after every prompt has been drawn. The original built-in and secret word behavior is available through the default word source. Prompts are Unicode-normalized for matching and hints treat grapheme clusters as single characters.
- **Canvas model (`mumina-protocol::DrawCanvas`):** a fixed 1200×900 canvas; ops are `Stroke { color, points }`, `Extend { points }`, `Fill { x, y, color }`, `Paste { x, y, width, height, to_x, to_y, transparent, lasso, transform }` (copy a pixel rectangle; undoable; `lasso` narrows it to a polygon of at most 512 vertices, which count as points, and `transparent` leaves out its white background), `Clear`, `Undo`, `Redo`, with points as flat `[x, y, diameter]` triples in quarter pixels. The server and every client apply the same action/redo-stack rules (capped at 60 000 points per turn); `replay_ops()` rebuilds actions *and* redo stack for late joiners. Only the current drawer's ops are accepted; the server forwards accepted ops to the other players. Clients support masks and `PasteTransform`. Cut, quarter turns, horizontal reflection and nearest-neighbour scaling form a single undoable action. Polygon vertices form a closed stroke. On late join the rasterizer reconstructs history and renders the visible suffix after the last clear, retaining hidden operations for undo.
- **Client (`mumina-games-client::draw_game`):** `LocalDrawGame` mirrors our game (state, canvas, last 200 chat lines) so a game window can rebuild from `draw_game_view()`. Every forwarded event carries a sequence number; the window drops events its view already holds and refetches on a gap (also signalled when the desktop event pump lags). `DrawClock` turns the time left in a message into a deadline at the moment the message arrived, and keeps the earliest deadline of a phase, so a message handled late cannot push the clock back. The client controller plays local cues when drawing starts, at ten seconds remaining, and on reveal. The cues follow the existing sound setting and deafen state.

---

### 4.6 Desktop racing

The desktop **Race** window has a tabbed lobby (**Lobby**, **Garage**, **Rooms**), a race view and a track editor. Rust owns all state in the `RaceState` global (`games-ui/racing_state.slint`); the stage, HUD, lobby, garage and editor panels (`racing_stage/hud/dash/menu/lobby/garage/tools.slint`) only lay it out.

- **Frames.** With a GPU renderer the race is paced by the display: a `BeforeRendering` notifier polls the driver, updates the HUD and places the cars, then requests the next frame while a race is running. Nothing redraws in the lobby or editor unless something changes. The software renderer has no frame hook (`set_rendering_notifier` fails), so a 16 ms timer drives the same path and cars use sprites baked in 3° steps, because it ignores image rotation. A slower timer polls online snapshots between frames. Slint animates all windows together, so the main window's welcome animation pauses while a game window is open (`Store.game-open`).
- **Render cost.** The femtovg renderer redraws the whole window each frame, so the race view keeps per-frame work small. Each car has a look row (`RaceCar`: sprite, colour, tag) that changes only when the order or a tag does, and a pose row (`RacePose`) that changes every frame. Femtovg re-creates an image's texture whenever its `source` binding is dirtied, and a pixel-buffer image has no texture cache key. Nothing in the race view clips with rounded corners, because femtovg draws such a clip through an offscreen layer every frame its contents move. Text that changes every frame (clock, speed, fuel, tires) sits in fixed boxes outside layouts, so a new value is only drawn and never re-measured or laid out. HUD cards that rarely change, and the minimap's circuit, use `cache-rendering-hint`.
- **Interpolation.** The games client's `Driver::poses(now)` returns each car between the two authoritative states around the render time. Offline practice renders one 60 Hz step behind the simulation. Online, the client estimates the server's tick clock from the earliest snapshot arrivals, drifting up slowly, renders 4.5 ticks behind it, extrapolates at most three ticks and snaps jumps over 12 m (recoveries, resets).
- **Lap coach.** The games client's `Coach` (`mumina-games-client::racing::coach`) follows your own car through every state: offline after each step, online as snapshots arrive. It records the tick of each checkpoint and the path of each lap, and keeps the fastest lap on the current circuit until the circuit changes. `Driver::split()` returns the latest checkpoint or lap time against that best lap for three seconds. `Driver::ghost(now)` replays the best lap in step with the current one, at the same fractional tick the timeline draws, so the ghost moves as smoothly as the cars. Nothing is sent to the server.
- **Course art.** The course is a grid of 256 px tiles (`mumina-racing::render::tiles`, shown by the desktop's `racing/course.rs`). A full paint runs off the UI thread and replaces every tile at once. Only the newest request lands, and edits made meanwhile are repainted on top. Brush strokes and falling fans repaint just the pixel rectangle they touch, including art that rises above its base, through the same `render::paint` used for the full course, so a region matches a full paint pixel for pixel. Terrain grain is a positional hash, not a sequence. Car bodies are one image per paint job that the GPU rotates. Tire marks are sparse 64 × 64 px tiles that darken with every pass; at most 6 tiles upload per snapshot, and faint marks wait up to 12 snapshots. Large courses are painted by up to 6 threads, a tile at a time. `render::at_height` is the one projection from world to picture, and `render/relief.rs` shades the hills. Damage is drawn per side in stages 0–3, at 12, 40 and 70 % (`dents.rs`), and wings come off at stage 3; the sprite cache is keyed by paint and stage and is bounded. `smoke.rs` keeps a fixed pool of 40 puffs that runs only while racing. Stained tires print red on any ground but water and fade over three seconds. Knocked-down fans become red splats.
- **Race view.** The whole circuit fits the window, or the chase camera (**C**, wheel or **+/−** to zoom) follows a point ahead of your car with eased motion and may run past the board edge so the car never hides under the HUD. Grand circuits start in chase view. **F11** or the header button toggles borderless fullscreen. Fullscreen hides the header and side panels while racing, and the window reads the state back from winit after each resize so a window manager change is reflected. The HUD (`racing_hud.slint`, cards in `racing_dash.slint`) floats around the edges and scales with the window through `Dash.k`: position, lap and lap times; the next checkpoint, current ground and grip; speed, fuel, tires, slipstream and a damage silhouette; standings with gaps, which the games client's `racing/timing.rs` derives from when each car passes a checkpoint; a minimap in chase view; countdown and event banners; the latest split against your best lap, green when ahead. A translucent ghost car replays your best lap (**G** or the menu hides it). **Esc** opens a menu that pauses offline practice and offers restart, lobby, camera, ghost, fullscreen and volume. A results overlay lists finish and best-lap times. After you finish, the games client's `racing/spectate.rs` picks a car to watch: it stays with one until that car finishes or leaves, then takes the leader still racing. Camera, instruments and sound follow it. Pit buttons are read from the keyboard only.
- **Editor.** The games client's `Draft` holds 60 undo and redo steps; one pointer stroke is one step. Tools: brush, flood fill, raise, lower and smooth for hills, and small bumps for the ground; scenery including a fans brush that spaces spectators 1.6 m apart; checkpoint (a click spans the road under the pointer at its narrowest crossing, a drag draws a custom line); start (a drag aims the grid in 15° steps); move (scenery, the start or a checkpoint end) and erase. Undo stores differences (at most 24 MB). Every edit reports the world area it changed (`Repaint`) for the region repaint. The panel lists what still blocks racing (`problems`) and disables **Test drive**/**Use for everyone** until it is empty. **Close** and opening another circuit warn once about unsaved changes. Keys: B F H L K tools, C checkpoint, T start, M move, E erase, R/Shift+R rotate, [ ] radius, + − zoom, arrows pan, 0 fit, Ctrl+Z / Ctrl+Y.
- **Sound** runs entirely in the games client. A dedicated thread synthesizes stereo engine, road, skid, impact, splash and race cues from snapshots at the selected output device rate. Distance, panning and relative velocity position other cars. `MediaAudioOutput` supplies the lock-free device ring. The game has its own volume control and respects output volume and deafen.
- **Dimensions** separate the art from the simulation. Harbor Loop and new circuits use the Standard layout with 300 × 152 one-metre cells. At five pixels per metre, the eight extra rows for elevation bring the image to 1500 × 800 pixels. Coast Run and the real circuits use the Grand layout with 750 × 400 two-metre cells. Pine Bay, North Pass and old local circuits retain 192 × 128 one-metre cells. The Huge layout covers 3000 × 1600 m with 1500 × 800 two-metre cells. Only its terrain is run-length encoded (`racing/track_wire.rs`, at most 768 KiB packed), so all layouts fit the 1 MiB CBOR frame limit. Hills are separate from the bumps in the terrain: `Track.hills` is a grid of heights every 25 m in 0.25 m steps, smoothed by a cubic B-spline (`mumina-racing::track::hill`). Scenery and starting grids use 24 clockwise steps from east. Bridge rendering and collision share a rotated coordinate system. A circuit holds up to 1536 objects and 48 checkpoints. The games client saves named circuits under the local config directory in `tracks/`, hashing names for filenames. The loader converts v7.2 point gates into lines and v7.3 quarter turns into 15° steps.

- `mumina-racing` owns the pure 60 Hz simulation shared by offline practice and the server. It validates circuit size, surface indices, gates, lap count, pit presence and starting grid clearance before accepting a track. The terrain packs height and surface into one byte per cell. The car is one oriented rectangle (`CAR_LENGTH` × `CAR_WIDTH`, 5.4 × 2.9 m, `geometry/body.rs`) that the sprite, contact and checkpoints all share. A checkpoint counts when any part of that body touches or sweeps over its finite line during a tick, in sequence and in either direction. The lap counts when any part is on the finish line while the car moves in the indicated direction. A jump of more than 6 m in one tick (a recovery) never sweeps. `driving.rs` works out engine power, ground, fuel mass and tread; `chassis.rs` turns them into motion. The chassis has two axles, solved four times per tick. Each axle makes force from its own slip angle and load (peak at 0.115 rad on asphalt, more on loose ground, then fading), and nothing else turns the car, so understeer, oversteer, spins and drifts come out of the balance between the ends. Acceleration and braking move load between the axles. Thrust, braking and cornering share each tire. Thrust is limited by grip at low speed and by `P / v` above it against v² drag (stock car: 0–100 km/h in 0.9 s, 0–300 in 4.7 s, about 477 km/h flat out; the fastest build passes 500). The Nauris drives all four wheels, the others the rear. Digital keys go through `hands()`: the front wheels follow the direction of travel, so letting go of the wheel gathers up a slide, and a held key settles a drift at an angle instead of winding it up. That help fades when the wings leave the nose with much more grip than the tail. `HANDBRAKE` (`Space`) locks the rear wheels. `Motion.roll` remembers the last corner, so throwing the car the other way loosens the tail (a Scandinavian flick), and power keeps a sliding rear axle spinning until the driver lets go. A hit that turns the car sets `Motion.loose`, which takes grip and the steering help away for a moment, so crash spins last unless the driver counter-steers. Mass runs from 0.9 with an empty tank to 1.1 with a full one, so burning fuel improves acceleration, braking and cornering; only a completely empty tank limps. Tire grip falls to 55 % when worn out. Wear comes from load, sliding and wheelspin. Surfaces and the load change over crests and dips scale the grip (`GRAVITY = 38`), and slopes pull the car downhill. `aero.rs` gives each body, spoiler (7) and front wing (5) its drag and its front or rear downforce. Wings hang outside the wheelbase, so each takes `LEVER` (55 %) of its downforce off the opposite axle: a big front wing alone lifts the tail and the car spins in fast corners, a big rear wing alone lifts the nose until it hardly turns. Wings only work on air from ahead, so a car that goes sideways loses its downforce. `aero::wakes` sets `Car.draft` (a narrow tow up to 45 m behind a fast car, up to 37 % less drag) and `Car.dirty_air` (wider turbulence up to 25 m, stronger behind big wings, up to 55 % of front and 22 % of rear downforce lost). `stats(paint)` derives the garage gauges from the same numbers. Four body styles (`Korolla`, `Nauris`, `Vipera`, `Brawler`) combine with a normalized `Tune` budget of 18 points (`Engine`, `Handling`, `Drift`, up to 10 each), road or off-road `Tires` and custom `Paint` (RGB body, accent, wheel rim, 6 liveries, 7 spoilers, 5 front wings, racing number 0–99), saved locally to `garage.json` (up to 32 builds; ones from 8.4 and older are scaled to the larger budget when read). Off-road tires trade 13 % of the grip and 1.6× the wear on asphalt for 1.27–1.55× the grip on loose ground. `damage.rs` turns impacts above 3 m/s into damage on the side that was hit: under 8 % is cosmetic, more costs power, grip and downforce, and uneven damage pulls the car to one side. `rubber.rs` keeps the wear of the racing line per cell for one race: up to 8 % more grip on asphalt, 10 % on packed dirt, gravel and snow, up to 15 % less on churned grass and mud. Clients only get the result under each car (`Car.line_grip`). `CIRCUITS` lists the built-in circuits: four hand-drawn ones in `circuits.rs` and fourteen real ones on the Grand layout, one file each under `circuits/`. `scripts/gen_circuits.py` turns surveyed centrelines and elevation tiles into `circuits/survey/*.rs` (uniformly scaled and rotated to fit, close legs pushed apart). Its relief goes into `Track.hills`: real heights scaled per circuit, with grades up to about 25 % and a flat start. `circuits/kit.rs` landscapes them relative to the road (distance from the start line and metres left or right of it): run-off, pits, gates, walls, stands, fans and trees. Suzuka crosses itself on three `Bridge` decks, placed so cars below never touch a ramp. The simulation carries vertical velocity into ballistic flight, suspends tire forces and pit service in the air, and dissipates speed on landing. A rotatable 36 × 12 m bridge adds two ramps and a raised concrete deck. Cars can cross below the deck, and vertical separation prevents contact across levels. Contact with other cars, solid scenery and the map edge is resolved on the car rectangle with separating axes. Cars with something in reach are replayed in steps of at most 0.25 m so fast impacts cannot tunnel. Impulses act at the contact point with a moment of inertia, so an off-centre hit spins the car, and side contact scrubs speed. Snapshots preserve the tick and speed of significant impacts. Ground contact with water disables motion, collision and scoring for two seconds before recovery at the last safe position or starting grid. Airborne and deck traffic can cross water. Finished cars leave collision handling so they cannot block the line. Spectators (`Prop::Spectator`) are not solid: a car whose body overlaps a standing fan knocks it down, which costs 11–17 % of its speed, kicks its yaw, registers as an impact and stains its tires for `STAIN_TICKS` (3 s). The fan's object index joins `Standings.downed` for the rest of the race, and rolling over a fallen fan drags the car each tick and leaves a half stain. A 16 m grid index of solid scenery and fans (`crowd::Index`), rebuilt when the circuit changes, replaces linear scans for scenery collision and crowd checks. Validation keeps fans off the starting grid. Built-in circuits line the outside of bends, apexes and straights with fans placed off the road and clear of other scenery. A slow pit entry reserves one free crew and sets `Car.pit` to a random sequence of ten W/A/S/D buttons (`pit.rs`). `Race::apply` counts newly pressed `Input` bits in arrival order, so quick taps between two ticks and typing ahead both work, and buttons held on the way in do not count. A wrong button blocks input for 1.5 s and keeps the progress. The tenth correct button restores fuel and tires, and starts the repair of any damage, which takes up to 3 s (`PitStop.repair`); waiting never ends a stop. `Car.service` counts the ticks spent. Each bay can serve a different driver simultaneously. A car under service stays fixed and solid, and leaving its bay enables another stop.
- `mumina-games-server::racing` hosts `RacingHub` with up to 8 concurrent in-memory lobbies (`MAX_LOBBIES`). Clients send `ListLobbies`, `CreateLobby`, `JoinLobby`, or `Garage` (quick-join) as the opening stream frame. Each room holds up to 16 drivers and immediately sends the current `Circuit` and `Update` snapshot on connect. Any driver in the lobby may change their car `Paint`, toggle `Ready`, or publish a complete `Circuit`. Only the first remaining driver (the host) can `Start`, set `Laps` (1–12, clearing ready flags), `Kick` another driver, or return to `Lobby`. Closing a stream removes the driver, transfers hosting, and shuts down empty rooms. The active selection is temporary. Explicit server saves persist independently of lobby changes and restarts.
- During the countdown and race the server accepts four-bit `Input` changes and publishes authoritative `Update` snapshots at 30 Hz through a latest-value channel. The stream sends the circuit once before the first snapshot and on changes. Driving updates stay off control and audio paths. A server without the optional stream leaves offline practice available.

### 4.7 Pet chickens (see `docs/adr/0014-pet-chickens.md`)
- **Rules** live in the pure `mumina-chicken` crate (own splitmix64 RNG, no I/O): the 18-type chart, feather colour → type (HSV buckets), 62 append-only moves, species base stats with per-identity IVs and natures, move offers, the battle engine, 20 hats with rarity weights and the 64 × 64 pixel-art sprite renderer (size and features grow with level). The server runs it authoritatively and the games client re-exports it (`mumina_games_client::chicken`).
- **Progression (`mumina-games-server::coop`).** One hub per server (`tokio::sync::Mutex`, never held with the `ServerState` lock). Each human identity's connected time is credited from auth to disconnect, once that identity has a chicken: the row, the time credit and the neglect clock all start when it first opens `StreamKind::Coop`, every 60 s and at the end of the session (bots excluded). The egg hatches after 10 min (`EGG_SECS`). Levels (up to 100) come from `Career.xp` (`Chicken::career`: XP, streaks, badges, solo record, daily-bonus day), which `mumina-chicken::career` awards for battles, plus a trickle of 20 XP per connected hour. A chicken stored before careers gets one on load that keeps its level (`ensure_career`); `career: None` on the wire means an older server, where the client falls back to levels by online time and hides solo battles. Each new level queues a deterministic offer of two moves: the owner learns one, replacing a move when four are known, or skips. `Me` is pushed every 60 s, `Players` lists everyone else with an open stream.
- **Battles (`mumina-games-server::coop::{battles,solo,results}`).** Challenges between players, and solo fights started with `CoopRequest::Fight { Encounter }`: three wild chickens (easier, even, harder) or a trainer of the 12-step Coop League. Foes are derived from the `Chicken` alone (`foes.rs`, `league.rs`), so both ends agree without sending them; the wild trio re-rolls with `Career::solo_battles`. The server picks the foe's moves with `ai::pick`, which sees only public state. `career::settle` applies the result (first win of a UTC day +100 %, streak up to +25 %, a loss pays a quarter, quitting nothing, a forfeit half to the other side, first trainer win a badge and a hat, wild hat drop 12 %) and `BattleView::reward` shows it. The desktop plays the log step by step (`coop/battle_playback.rs`), each step with its own sound, before it shows the result.
- **Neglect (`mumina-games-server::coop::neglect`).** A chicken dies when its owner has not been connected for `NEGLECT_SECS` (14 days). `last_seen` (wall-clock unix seconds) is written when an identity's first session connects, every 5 min while it stays connected and when its last session leaves; a connected owner's chicken never dies. On arrival, a gap of 14 days or more replaces the chicken with a fresh egg (the same defaults as a new chicken; hats, moves, record and cluck are gone) and the owner's next coop stream gets `CoopEvent::Obituary { name, level, wins, losses, days_away }` right after its first `Me`. The desktop shows a tombstone dialog until `Coop::dismiss_obituary`.
- **Roaming (`mumina-chicken::roam`, `mumina-games-server::coop::roam`).** Only for v8 desktop clients that still opt in (`CoopRequest::SetRoaming`): the server steps one small `RoamWorld` per channel every 200 ms and broadcasts visible changes. The current desktop client never opts in, and no longer draws chickens in the main window.
- **Cosmetics.** Name, any feather colour, a 32 × 32 four-bit pattern painted over the body, a breed (`Chicken::breed`, index into the append-only `mumina_chicken::BREEDS`: 12 body styles drawn by `sprite/breed_art.rs`), an egg style (`Chicken::egg_style`, index into `EGG_STYLES`: 16 shells), a worn hat and a cluck (≤ 2 s 48 kHz mono Opus, length-prefixed packets, ≤ 16 KiB) recorded and played by the games client through `mumina-audio`'s `ClipRecorder` / `encode_clip` / `decode_clip` and the cue paths' `play_pcm`. Restyling is refused during a battle, because feather colour sets the type. Both style indices travel in `CoopRequest::Customize` and are validated by the server against the catalog lengths.
- **Sound effects.** `mumina-chicken::sfx` synthesizes ~46 short chicken sounds procedurally (no bundled files); the games client's `coop/sfx.rs` maps coop events (hatching, level-ups, hats, challenges, obituaries) and battle steps (`battle_event_sfx`, `battle_result_sfx`) to them, heard only while the Chickens page is open (`GamesClient::set_coop_page_open`, default closed). Outside it, only my own click on a chicken sounds (`play_chicken_sfx` or its cluck). Gated on `sound_cues`, window focus and deafen.
- **Hat drops.** The Draw & Guess engine reports each correct guess (`GameEffect::Solved`). After the state lock is released the hub rolls a 25 % drop, weighted by rarity, for that identity. The player gets `HatFound` and a private game chat line.
- **Battles.** A challenge expires after 60 s. Both sides pick each turn (45 s, a random move on timeout). Priority and then Speed set the order. Damage uses a Gen V-style formula with STAB, type effectiveness, 1/24 critical hits (1/8 for high-crit moves) and an 85–100 % random factor. The engine also handles stat stages, accuracy and evasion, burn, poison, paralysis, sleep, freeze, flinch, protect, drain, recoil, multi-hit, PP, Struggle and a 200-turn draw. Forfeit or disconnect loses. The winner claims one of the loser's hats within 60 s (random on timeout), and the server then sends `BattleClosed`. Battle state is in memory only.

---

## 5. Accounts, Devices & Invites (see `docs/adr/0016-accounts-and-devices.md`)

- **Accounts.** The server gives every person and bot a random 32-byte `AccountId`, a unique `username` (for `@mentions`), a display name and a role: member, admin or bot. Everything stored (messages, reactions, read cursors, files, avatars, chickens) belongs to the account and is bound to its ID in the AEAD associated data. Database columns and some wire fields are still called `sender_pubkey` or `pubkey`; since v9 they hold the account ID.
- **Devices.** On first launch, `mumina-client-core` generates an **Ed25519 keypair** in the OS config directory (`identity.key`, `0600` on Linux). An account has one or more enrolled device keys. Private keys never leave their device, unless the user exports one in Advanced Settings.
- **Sessions.** An account can be connected from any number of devices. Each connection has its own `SessionId` and roster entry (`PeerInfo.device_label`). Voice goes to every session in the channel except the sending one. A device starts out named after its system, e.g. "Windows 11" or "Arch Linux (KDE Plasma)", never its host name; the server numbers duplicates within an account ("Windows 11 #2").
- **Handshake (`Control` stream).**
  1. Server → client: `ServerHello { protocol_version, server_name, nonce, max_upload_bytes }`.
  2. Client → server: `ClientAuth { device_pubkey, signature, credential }`. The signature is over `"mumina-auth-v1" || nonce || server_cert_sha256`, so it can neither be replayed nor relayed to another server. The credential is `EnrolledDevice`, `RedeemInvite` or `PairDevice`.
  3. Server → client: `AuthOk { session_id, account_id, username, display_name, role, channels, peers, capabilities, .. }` or `AuthErr { reason, code }`.
- **Invites.** 32 random bytes, stored only as a SHA-256 digest, with a use limit and an expiry. Kinds: a new account with a role, or recovery of an existing account by someone who lost all devices. Admins make them in the app, the operator with `mumina-server invite create`; members may make member invites if `allow_member_invites` is set. Redeeming is one transaction, and a failed attempt (username taken) does not use the invite up.
- **Pairing.** A device that is signed in shows an 8-character Crockford Base32 code (40 bits, 5 minutes, one use), kept hashed in memory. Five wrong guesses kill every live code. An address gets 10 wrong invites or codes per 5 minutes.
- **Links.** `mumina://host:7474?invite=<token>#sha256:<fingerprint>` and `?pair=<code>`. The fingerprint pins the server certificate on the first connect.
- **Enforcement.** Revoking a device or disabling an account closes its connections at once, and admin rights end with the role. The last admin can be neither demoted nor disabled. A running server picks up changes made with its command line within about two seconds.
- **Upgrade from v8.** On the first start, everyone in `known_peers`, and every key that owns stored data, becomes an account whose ID is the old public key, with that key as its first device. Nothing is re-encrypted. After a rollback to v8, a repeat import skips existing account IDs and all known device keys, including revoked devices and keys of disabled accounts. This applies to both peer records and stored data owners. `admin_pubkeys` is read once to assign admins; `server_password_hash` is ignored. If no admin results, everyone may manage channels until there is one.

---

## 6. Client-Side Audio Engine & DPDFNet Pipeline

### 6.1 Threading & Real-Time Safety Contract
Audio glitches happen when real-time callbacks block. Mumina strictly isolates real-time I/O from DSP and networking:

```text
[cpal Capture Callback (RT Thread)]
   │  (LOCK-FREE SPSC ringbuf — zero allocs, zero locks)
   ▼
[Audio Capture & DSP Worker Thread (dedicated OS thread)]
   ├── 1. Resampler (device rate → 48 kHz mono via LinearCubicResampler)
   ├── 2. Optional Echo Canceller (`echo.rs`, on 10 ms frames; adds about 9 ms of delay)
   ├── 3. Input Gain + Optional High-Pass Filter (80 Hz)
   ├── 4. Noise Suppressor (Denoiser trait: DPDFNet 48kHz / Bypass)
   ├── 5. Voice Gate: Push-to-Talk (global hotkey) OR VAD (open/close dB hysteresis + hold/release ms)
   └── 6. Opus Encoder (48 kHz mono, 10ms + 128 kbps (max) default; configurable 10/20/40ms, 16–128 kbps, FEC, DTX)
   │  (bounded crossbeam/tokio channel)
   ▼
[mumina-net QUIC Datagram Sender]


[mumina-net QUIC Datagram Receiver]
   │  (bounded channel)
   ▼
[Audio Playback & Mixer Thread (dedicated OS thread)]
   ├── 1. Per-Sender Adaptive Jitter Buffer (reordering, PLC trigger, `jitter/`): the delay follows the measured lateness of each sender's packets between the configured min and max. It covers the second-worst second of the last 12 s of speech, waits for late packets instead of skipping them (grow), and cuts pitch-matched slices or silence out of the decoded audio once it has been too long (shrink, `splice.rs`)
   ├── 2. Per-Sender Stereo Opus Decoder (48 kHz; mono voice centers L==R, stereo bots keep full L/R)
   ├── 3. Per-Sender Voice Normalization (speech-gated slow AGC toward a common dBFS target, `normalizer.rs`; level tracked in dB and gated against a 0.4 s short-term level so it recovers after shouting; bot senders opted out via `set_sender_normalization`) → Per-Sender Gain (0–1000 %) / Local Mute + Stereo Summing Mixer + Stereo-Linked Soft Limiter (tanh/knee)
   └── 4. Stereo Resampler (48 kHz → output device rate, mono downmix only for 1-channel devices)
   │  Mixes 5 ms at a time, whatever frame duration anyone sends. The ring below starts at one device callback
   │  + 15 ms (Linux; 21 ms elsewhere) and grows by 5 ms each time the device runs out (`engine/playback_buffer.rs`).
   │  (LOCK-FREE SPSC ringbuf — zero allocs, zero locks)
   ▼
[cpal Playback Callback (RT Thread)] ── copy of what is played ──▶ Echo Canceller (`echo_reference.rs`)
```

**Lost devices (`engine/recovery.rs`).** The callbacks report errors and signs of life through atomics (`StreamHealth`). The thread that owns a stream asks `DeviceWatch` what to do. It drops a stream after a fatal error, or after 4 s without a callback (ALSA reports nothing when PipeWire dies), and opens a new one after 0.1 s, then less and less often up to every 5 s. If the chosen device is missing, the system default stands in, and a separate thread looks for the chosen one every 3 s or less often. Without any output, voice is still mixed and thrown away, so that it is current when sound returns. `AudioEngine::device_states` feeds `ClientSnapshot.audio_error` and `audio_notice`. Media players, share audio, races and sound cues reopen their own streams.

**Choosing devices (`devices.rs`).** `DeviceChoice` holds the id and name of a device. The id is cpal's, with ALSA card numbers replaced by card ids, because numbers change between restarts. The name is the fallback when the id is gone. Settings older than schema 6 hold only a name or ALSA id; `resolve_legacy_choice` upgrades them at startup.

**Echo cancellation (`echo.rs`, [ADR 0020](docs/adr/0020-echo-cancellation.md)).** WebRTC's AEC3 through the pure-Rust `sonora` crate. Every output stream of the process copies what it hands to its device, so videos, watch parties and races are cancelled as well as voice. It is on by default on Android and off elsewhere, and pauses while muted. The web client uses the browser's own.

### 6.2 `Denoiser` Trait & DPDFNet Integration
All noise suppression lives behind a clean trait in `mumina-audio`:

[`Denoiser`](crates/mumina-audio/src/lib.rs) processes mono 48 kHz frames in place. It exposes frame size, latency, backend status and inference timing. The capture worker can reset recurrent state and adjust attenuation and wet mix.

- **Implementations:**
  1. `BypassDenoiser`: Zero-cost pass-through (used when noise suppression is off or before weights are installed).
  2. `DpdfNetDenoiser`: Targets [`suyash-singh101/fast-dpdfnet`](https://github.com/suyash-singh101/fast-dpdfnet) (or ONNX Runtime via `ort` loading official [`Ceva-IP/DPDFNet`](https://github.com/ceva-ip/DPDFNet) streaming models such as `dpdfnet2_48khz_hr.onnx` as default, with `dpdfnet8_48khz_hr` / 16 kHz options selectable in Advanced Settings).
- **Frame Alignment:** DPDFNet uses a **10 ms hop (480 samples @ 48 kHz)**; Opus defaults to **10 ms frames (480 samples)**, bots and the web client send 20 ms frames. The DSP worker runs one DPDFNet hop per 10 ms of an Opus packet cleanly with zero extra framing delay beyond DPDFNet's inherent STFT overlap (~20–30 ms).
- **Performance Budget:** Single client stream inference must average **< 4 ms per 10 ms hop** (RTF < 0.4) on a mid-range desktop CPU. Model weights are never committed to Git; `models/manifest.json` tracks URLs and SHA-256 checksums, and weights are downloaded/verified into the app data directory (or bundled in release installers).
- **Model Auto-Install:** The desktop host opts in via `ClientController::enable_model_auto_install(<resources>/models)` (headless tests never touch the network). When DPDFNet is enabled and the selected model is not installed and verified, the controller first copies installer-bundled weights (release CI fetches `dpdfnet2_48khz_hr` from the manifest URL and checks its SHA-256 before bundling). If no bundled copy exists, it downloads from the pinned manifest URL, provided `ClientSettings::auto_install_models` is on (the default). Each path re-verifies size + SHA-256 before an atomic rename, and progress/failure is surfaced as `ClientSnapshot::model_auto_install`.

### 6.3 Push-to-Talk (PTT) Cross-Platform Abstraction
Global hotkeys differ sharply between Windows, Linux X11, and Linux Wayland. `mumina-client-core` defines a `HotkeyBackend` trait with platform implementations:
- **Windows** polls keyboard and mouse buttons through Win32 `GetAsyncKeyState` on a dedicated thread.
- **Linux** uses evdev in Auto or Evdev mode when input devices are readable. The explicit X11 and Wayland portal modes currently fall back to focused-window input, as does evdev when unavailable. The backend reports the reason through `HotkeyBackendStatus`.

---

### 6.4 Screen-Share Video Pipeline (Gameplay-Ready)

- **Capture (`mumina-video::capture`):**
  - Linux: Wayland portal + PipeWire/GStreamer, or X11. X11 sources are listed only in X11 sessions: under Wayland `DISPLAY` is rootless XWayland, whose root window cannot be read (`XGetImage` → `BadMatch`). Xlib calls run inside a scoped `XErrorTrap`, so X protocol errors become `VideoError`s instead of reaching Xlib's default handler, which calls `exit()`.
  - Windows: DXGI Desktop Duplication, falling back to GDI at runtime.
  - Cameras use the same single presenter track and watch controls. Linux uses GStreamer V4L2, Windows uses Media Foundation, and Android passes NV21 previews through a JNI bridge for rotation and conversion in `mumina-video` (`phone_camera`), which can also composite the rear and front cameras into one picture where the phone streams both at once. Camera shares leave voice controls and saved screen audio preferences unchanged.
  - Capture runs on a dedicated OS thread feeding a newest-wins frame slot.
- **Encode (`mumina-video::screen_encoder`, dedicated OS thread):**
  - `ScreenEncoder::open` never fails. It tries hardware H.264 (NVENC/AMF/QSV/VA-API/MF), then software (x264/OpenH264), then JPEG tiles, and records the outcome in `EncoderInfo` (shown in the UI).
  - FFmpeg is loaded at runtime by the C++ shim in `csrc/` (never linked). Search order: `MUMINA_FFMPEG_LIB_DIR`, the bundled `ffmpeg/` resource dir, then the OS path.
- **Rate control:** `AbrController` reacts to server `VideoUplinkReport` queue delay. It backs off bitrate quickly, recovers slowly, and halves the frame rate under heavy congestion. Static screens are re-encoded as forced IDRs when a watcher needs one.
- **Receive (`mumina-client-core::video::VideoSinkHub`):**
  - One sink per presenter. Each sink validates the chain (sequence contiguity plus keyframe entry) and ignores stale stream generations.
  - A sink resyncs when local queueing delay exceeds 900 ms. It requests keyframes only while the UI is actively pulling.
  - Optional native decoding (FFmpeg hwaccel) runs on a dedicated OS thread.
- **UI playback (`apps/desktop/src/video.rs`):**
  - One Tokio task per watched presenter (and the local preview) long-polls `ClientController::pull_video` in `VideoPullMode::Decoded { Rgba, ≤1920×1080 }`. H.264 is decoded natively by FFmpeg (hwaccel when available); JPEG-tile streams arrive as `VideoPull::Encoded` and are composited in `pixels::JpegCompositor`.
  - The newest picture goes to the UI thread through a `tokio::sync::watch` channel as a `SharedPixelBuffer`, so slow frames are skipped rather than queued, and is shown as a Slint `Image`.
  - Each watched presenter gets its own tile in a grid with focus, fit, original size, and fullscreen controls. Fullscreen uses the native desktop window and keeps the selected stream mounted.

### 6.4.1 Screen-Share Sound (see `docs/adr/0005-screen-share-audio.md`)
- **Capture (`mumina-audio::share_audio`):**
  - Windows: WASAPI *process loopback* (`ActivateAudioInterfaceAsync("VAD\Process_Loopback")`) in **exclude** mode on Mumina's own process tree, so viewers hear all system sound except Mumina (no voice echo). The C++ shim lives in `crates/mumina-audio/csrc/mumina_loopback.cpp`; it needs Windows 10 2004 or newer.
  - Linux: one chosen application. `pw-record` opens an unconnected 48 kHz stereo capture node, and a linker thread watches `pw-dump` once per second and `pw-link`s every output stream of the chosen app (keyed by `application.process.binary`) to it. Mumina's own streams are never offered. Needs `pw-record`, `pw-dump` and `pw-link` (PipeWire tools) on `PATH`.
  - `SyntheticShareAudio` (a tone) serves headless tests.
- **Send (`mumina-client-core::video::share_audio_tx`):** a dedicated `mumina-share-audio-enc` OS thread encodes 40 ms stereo Opus (`Application::Audio`, 128 kbps) and queues packets to the share's writer, which prefers audio over video. Packets are dropped (and counted) when the queue is full.
- **Receive (`share_audio_rx`):** one `mumina-share-audio-play` OS thread per watched presenter decodes and feeds its own RT-safe `MediaAudioOutput` stream. A 60 ms cushion follows each underrun, and queued audio beyond 300 ms is skipped so sound stays near the picture. Per-presenter volume (0–200 %) and mute live in the viewer tile; deafen silences shared sound too.
- **Settings:** `screen_share_audio` (default on) and `screen_share_audio_app` (last Linux app). If capture cannot open, the share starts without sound and the UI shows a notice.

### 6.5 Bot Voice & Stereo Music I/O (`mumina-bot`, see `docs/adr/0006-stereo-bot-audio-and-music-bot.md`)
- **No audio devices:** bots have none, so `cpal` is never opened.
- **Hearing:** incoming voice datagrams go to a dedicated `mumina-bot-voice-rx` OS thread. It keeps one Opus decoder per speaker, decodes in arrival order (late or duplicate packets are dropped) and emits `BotEvent::Voice` (48 kHz mono PCM) and `BotEvent::VoiceEnded`.
- **Speaking & stereo music:** `mumina-bot-voice-tx` encodes either 48 kHz mono VoIP Opus (`BotAudioMode::VoiceMono`) or 48 kHz stereo Music Opus (`BotAudioMode::MusicStereo`, `Application::Audio`, `Signal::Music`, 32–256 kbps, 20 ms frames, DTX off) paced against a deadline clock. Supports incremental file streaming (`Bot::start_track`), pause/resume, seek, and click-free real-time volume ramping.
- **Audio files:** WAV is parsed/streamed in pure Rust. Other formats (WebM/Opus, M4A/AAC, MP3, FLAC, Ogg, AIFF, MP4/MKV) are decoded through the runtime-loaded FFmpeg `MediaDecoder` (`AudioTrackStream`).
- **Other languages (`mumina-bot-bridge`):** a binary in `crates/mumina-bot` (`bridge` module) that serves one connected `Bot` to its parent process over line-delimited JSON on stdin/stdout (typed `BridgeEvent` / `BridgeCommand`, base64 48 kHz mono s16le PCM, protocol version 1; see `docs/BOTS.md` §5). Late voice is dropped when the parent is slow; chat/channel commands run in order on one worker; speech control is immediate. Used by the Python Mumina Butler fork of Mumble-Butler.
- **Music bot (`mumina-music-bot`):** dedicated binary in `crates/mumina-bot` pairing `BotAudioMode::MusicStereo` with `yt-dlp` (direct subprocess, URL-validated, no shell), a persistent SQLite + disk song cache (`cache.db` + `tracks/`), coalesced downloads with next-track pre-fetching, and playlist chat commands.
- **Music player panel (ADR 0012):** the music bot publishes a `MusicPanel` over `StreamKind::BotPanel` and answers typed `MusicRequest`s through the same handlers as its chat commands. It keeps `play_history` (≤ 5,000 rows), `playlists` (≤ 200, unique case-insensitive names) and `playlist_items` (≤ 1,000 per list, source URL + metadata) in `cache.db`. The desktop shows a sidebar now-playing bar and the music player page / `MusicWindow` (queue, history, library search/sort, playlists, cover thumbnails, Ctrl/Shift+click multi-selection, cache figures, and downloading saved songs to the Downloads folder).

### 6.6 Chat Attachment Playback (native, see `docs/adr/0003-native-attachment-playback.md`)

Attachments are played with the FFmpeg libraries Mumina already bundles, so playback never depends on OS codecs:

- **Decode (`mumina-video::media`):** `MediaDecoder` wraps `csrc/mumina_media.cpp`, which `dlopen`s libavformat + libswresample (alongside avcodec/avutil/swscale) and demuxes from the decrypted in-memory buffer through a custom `AVIOContext` (plaintext never touches disk). Demuxers are whitelisted (MP4/MOV/M4A, Matroska/WebM, Ogg, MP3, FLAC, AAC, AIFF, AVI, FLV, MPEG-TS/PS, WAV, Y4M). Output: aspect-fit even-sized I420 (BT.709 limited) or RGBA pictures, interleaved `f32` stereo audio at the output device rate.
- **Audio (`mumina-audio::media_output`):** `MediaAudioOutput` is a separate `cpal` output stream fed from a pre-allocated SPSC ring; the RT callback only pops samples and bumps atomics. Frames actually played are the master clock.
- **Session (`mumina-client-core::media_player`):** `MediaPlayerHub` runs one dedicated OS decode thread per player (≤ 4 open). The clock is audio-driven and falls back to a wall clock when there is no audio, the device fails, or audio is missing within the queue hard caps. Seeking reopens the audio stream, and so does losing the device, as soon as one opens again. Players nobody polls for 30 s shut down.
- **UI** uses a shared `MediaPump` in `apps/desktop/src/media_pump.rs` for chat attachments, watch parties and Files. A Tokio task sends the newest RGBA frame through a watch channel. A Slint timer refreshes playback status every 250 ms.

## 7. Server Persistence & "Slight" Encryption at Rest

The server stores persistent state under a single data directory (`data_dir`, e.g., `/var/lib/mumina`):

```text
/var/lib/mumina/
├── mumina-server.toml   # Operator config (port, limits, invites by members, games)
├── server.crt           # TLS cert (auto-generated self-signed or operator-provided)
├── server.key.pem       # TLS private key (0600)
├── storage.key          # 256-bit random master key for at-rest AEAD (0600), OR derived via env passphrase
├── mumina.db            # SQLite database (WAL mode)
└── media/               # Encrypted media blobs (<uuid>.enc)
```

On startup SQLite creates the `replies` and `pins` tables for message IDs. Reply previews are derived from decrypted messages on demand. The `avatars` table stores a public key, random nonce and XChaCha20-Poly1305 ciphertext. Its associated data combines the domain `mumina/avatar/1` with the owner's Ed25519 public key. The `media_thumbnails` table stores generated video preview JPEGs the same way (nonce + XChaCha20-Poly1305 ciphertext, AAD `mumina-thumb-v1` + `media_id`), with `ON DELETE CASCADE` from `attachments`.

SQLite stores `chat_receipts` keyed by sender and client ID in the same transaction as each message, and `message_attachments` for multi-attachment messages (up to 8 per message). The `mentions`, `reactions`, and `channel_reads` tables store public keys, labels, emoji keys, and per-user read cursors as operational metadata. The `message_edits` table archives previous message bodies encrypted with `XChaCha20-Poly1305` (AAD binding `channel_id`, `message_id`, `edit_id`, and `sender_pubkey`), purged on message deletion. The `server_emojis` table stores a name, owner and encrypted CBOR frame payloads (64 × 64 PNG/JPEG static or animated frames) with a fresh nonce and domain-separated associated data binding the owner and name.

### Encryption at Rest Design (`mumina-crypto`)
- **Why App-Level AEAD instead of SQLCipher:** Zero C/OpenSSL build dependencies, deterministic Rust cross-compilation, fast indexed queries on metadata, and unified encryption for both database text and filesystem media blobs.
- **Message Body Encryption:**
  - Algorithm: **`XChaCha20-Poly1305`** (random 192-bit nonce per message from the OS CSPRNG, `mumina_crypto::random_bytes`).
  - Associated Data (AAD): `b"mumina-msg-v1" || channel_id || message_id || sender_pubkey` (prevents ciphertext swapping across channels or messages).
  - SQLite stores persisted channels (`channels` table, seeded with default `Lobby` + `Voice 1`), `accounts`, `account_devices` and `invites`, plaintext operational message metadata (`id`, `channel_id`, `sender_pubkey`, `created_at`, `edited_at`, `deleted_at`, `attachment_id`), and encrypted `body_nonce` + `body_ciphertext`.
- **Media Blob Encryption & Content Deduplication:**
  - Streaming chunked `XChaCha20-Poly1305` (64 KiB plaintext chunks, fixed 65,552-byte ciphertext stride for O(1) random-access seek).
  - Physical encrypted blobs live in `media_blobs` (keyed by `content_sha256`, stored as `media/<blob_id>.enc`) with a per-blob random 256-bit DEK wrapped with `storage.key`. Multiple rows in `attachments` share `blob_id` so identical files consume zero extra disk space and quota; `media/<blob_id>.enc` is deleted only when the last referencing `attachments` row is removed.
  - Each chunk uses a deterministic nonce derived from `(file_nonce_prefix || chunk_index_u64 || is_final_u8)` and AAD = `(blob_id || chunk_index || is_final)` so files stream with O(1) RAM and detect truncation or reordering.
- **Shared Files library (ADR 0010):**
  - The native browser keeps selection and confirmation targets by media ID. It binds uploads to the chosen channel when queued and runs one upload and one download concurrently through client-core. Each attempt owns its own progress, pause and cancellation state. Bulk removal uses individual server requests and stops on the first failure.
  - Desktop layout choices (view, sort, thumbnail size and pane/column widths) live in the user config directory in `files-layout.json`. Search, transfer and recent access history stay in memory. Only server JPEG previews are cached under the user cache directory in `files/` (`src/thumb_cache.rs`, shared with chat video previews), keyed by server and media ID and trimmed to 64 MiB. Browsing never fetches originals to generate missing previews.
  - `attachments.library` (0/1) marks files published to the library. The uploader's bot badge comes from the account's role. Indexes: `idx_messages_attachment_id`, `idx_attachments_created`, `idx_attachments_blob_id`, `idx_attachments_sha256`. Columns and `media_blobs` are added by idempotent migrations (`store/library.rs`, `store/blobs.rs`).
  - A file is listed while it is in the library or a live message carries it. A rename re-encrypts the stored filename and is allowed for library files only.
  - Removing a file from the library clears `library` when a chat message still carries it. Otherwise it deletes the `attachments` row and deletes the physical `<blob_id>.enc` file only when no other attachment references that blob. Attachments of deleted messages are kept, as before, because bots reuse `media_id`s.
- **Race circuits** use the `race_tracks` table. Name and creator public key are catalog metadata. The server encrypts the validated CBOR circuit with a fresh XChaCha20-Poly1305 nonce and associated data binding the `mumina/track/1` domain, creator and name. Anyone authenticated may load a circuit. Only its creator may replace or delete it. The catalog holds up to 128 tracks.
- **Pet chickens:** `chickens` keeps the public key, `online_secs`, wins, losses and `last_seen` (unix seconds the owner was last connected) as plain operational columns. `last_seen` was added by `ALTER TABLE`; rows without it get the migration time, so no chicken dies on upgrade. The profile CBOR is encrypted with XChaCha20-Poly1305 and AAD `mumina/chicken/1` + public key, and the cluck with AAD `mumina/cluck/1` + public key. The migration is idempotent. Chickens loaded during a run stay in memory, and the hub awaits every write in order.
- **Draw & Guess lists:** `draw_word_lists` stores the list ID, owner public key, revision, name, language label and word count. Prompt contents are encrypted with XChaCha20-Poly1305 and bound to the list ID, revision and creator public key. The SQLite migration is idempotent and list edits are transactional.
- **Media Safety:** Enforce configurable `max_upload_bytes` (default `5 GiB`) and total deduplicated `max_media_storage_bytes` (default `100 GiB`), sanitize filenames, never execute uploaded content, and decode images in the client with the pure-Rust `image` crate (bounded dimensions) and save files only to the user's Downloads folder.

---

## 8. Desktop UI Architecture (Windows 7 Aero)

`MainPresenter` wires the event pump to presenters for chat, files, music, settings, accounts and invites, plus the optional Arcade menu. Each owns its view state and shares a UI-thread `UiContext` for the controller, task dispatch, window, sound and notices. Completion callbacks return to the originating presenter. The context uses a weak reference for cross-view actions.

`Store.page` is a Slint `PageId` (None, Music or Files). The touch dock renders a list of named destinations and reveals the selected item's actual bounds when it changes. The Music item appears only while its panel is available.

### Visual & Interaction Rules
- **Theme:** Classic **Windows 7 Aero** aesthetic:
  - Cool steel-blue / frosted-silver linear gradients, crisp 1px outer dark border (`#3c7fb1` / `#707070`) with 1px inner glossy specular highlight (`rgba(255,255,255,0.65)`), beveled buttons with active pressed inset state, classic sunken white text inputs, crisp Segoe UI / system sans-serif typography (`12px–13px`), classic status LEDs.
  - **Animations:** allowed when short and purposeful; they must never delay input or keep the GPU busy while idle. No std-widgets: all controls come from the in-house Dark Aero kit (`widgets.slint`, colours and metrics in `theme.slint`).
- **Main Window Layout (Simple & Focused):**
  - Top thin classic menu/toolbar strip: Server name, connection RTT badge, Quick Connect / Disconnect, Settings button.
  - Left pane (~240px resizable): Channel tree (Voice channels with nested connected users + green speaking LED + mute/deafen icons + unread badges; right-click context menus for creating/editing/deleting/joining channels, inline per-user volume 0–1000% (non-linear slider, 100% centred) + local mute + reset + copy fingerprint, and self audio toggles).
  - Bottom-left voice dock: PTT/VAD live indicator bar, a large Mute button, and below it a 2×2 grid of Deafen, Echo Cancel, Share Video and Leave Voice (`VoiceButtons` in `sidebar.slint`).
  - Floating **watch party window** (bots & watch parties, §4.4): when the current voice channel has a party, a small draggable Aero window shows the controller-synced native player. Its play, pause and seek controls drive the party for everyone; volume and "Leave" are local. A collapsed "Join" pill remains after leaving. Channels with a party show a PARTY badge, playable chat attachments offer **Watch together**, and bot peers and bot chat messages carry a BOT badge.
  - **Pages and detachable windows** (`src/pages.rs`): Music and Files open as a page over the main window (`Store.page`; `MusicView` / `FilesView` with `embedded: true` and a `PageHeader`). Back, Esc or the mouse back button (unless it is the PTT button) closes the view's top-most dialog via its state global's `escape()` function, else leaves the page. *Detach* moves the view into its own frameless window (`MusicWindow` / `FilesWindow`, which wrap the same view), and the dock button in that window's title bar brings it back. Each Slint window holds its own copy of a global, so `pages::Host<W>` hands the Rust side whichever copy is on screen, and moving a view copies every `in`/`in-out` property across with functions `build.rs` generates from the `.slint` declarations. Leaving the Files page keeps transfers running.
  - **Arcade** (`src/arcade.rs`, feature `games`): one sidebar button and menu that opens Race, Draw & Guess or Chickens, always in their own windows. Its badge counts chicken challenges and Draw & Guess games you are not in. Without the feature the button is hidden, and invite cards say that this version has no games.
  - **Draw & Guess** (§4.5): `DrawWindow` in `games-ui/draw.slint`, driven by `src/draw.rs`, opened from the *Arcade* menu or a chat invite card (`[draw-game:<id>]` marker messages). *Leave*, or closing the window, leaves the game. It renders with a deterministic pure-Rust anti-aliased rasterizer (`mumina-draw::surface`: union-of-coverage capsules along midpoint-quadratic curves, tolerance flood fill with an anti-aliased fringe, checkpointed undo; kept IEEE-exact, with no `hypot` or trig) so every client produces identical pixels. Input smoothing, shape constraints and op batching live in `mumina-draw::input`. Drawing tools include a stabilized brush with an adjustable 1–100 px diameter, eraser, fill, eyedropper (or Alt+click), Shift-constrained line/rectangle/ellipse, click-to-close polygon (P), selection move (Ctrl+X), rotate, flip and resize, undo/redo/clear and keyboard shortcuts. The 26-colour palette includes a swatch that opens a custom colour wheel with a brightness slider. The select tool (`mumina-draw::select`) drags out a rectangle; Ctrl+C copies it, Ctrl+V floats a copy that can be dragged and is dropped as one `DrawOp::Paste` (Enter or a click outside; Esc cancels). Pastes are transparent and the magic lasso tool (A) appears: a loose freehand loop, simplified to a polygon, selects only what is drawn inside it, and the selection snaps to the bounding box of those pixels (`DrawingSurface::lasso_bounds`), highlighted in blue. Masks are computed in `mumina-draw::mask`: an exact integer scanline keeps pixels whose centre is inside the lasso; with `transparent`, pure white pixels 4-connected to the edge of the copied area are left out (enclosed white such as eyes stays), and the anti-aliased pixels touching them are un-blended from white and composited over the destination with integer math, so every client gets identical pixels. The floating preview shows the same mask as straight alpha. Selection handling on the board lives in `src/draw/selection.rs`. Guesses in the game chat show the letter count of each word, e.g. `apple pie  (5 3)`.
  - **Files** (§4.3 `Files`): `FilesView` in `ui/files*.slint`, driven by `src/files/`, opened from the chat header's *Files* button. It browses the whole server's shared files:
    - a channel filter and Images/Videos/Audio/Files categories, with counts
    - search (with quick clear) and sorting (dropdown + clickable column headers in list view)
    - a thumbnail grid or a list view, with a details pane
    - in-window media playback and image viewing (`ui/files_viewer.slint`, `src/files/player.rs`): videos play in an in-window theater overlay, audio plays in a docked bottom player bar, and images open in an in-window zoom/pan lightbox with Prev/Next navigation—all streaming chunked media inside `FilesWindow` without jumping back to chat
    - actions: chunked upload with live progress/speed, pause/resume, cancel, live upload/download speed limiters (also in Settings → Network) & instant deduplication feedback, play/view in-window, **Play for everyone** (synchronized voice-channel watch party), **Go to message** (switches chat channel, fetches a window around the message, highlights & scrolls to the message), chunked save to Downloads with progress/pause/resume/cancel, post to chat, publish a chat file to the library, rename and remove
    - image and video thumbnails are downloaded lazily, a few at a time, into a bounded cache (`src/thumbs.rs`)
  - Main right pane: Selected channel's persistent text chat (timestamps, sender nickname + tooltip fingerprint, inline image and video thumbnails, native attachment player for video/audio (§6.6), clickable media attachment cards, drag-and-drop / clipboard paste upload with preview tiles above the input (pictures and the first non-black frame of local videos, decoded off the UI thread in `src/staged.rs`), `@name` completion from online peers and recent senders (`src/chat/mentions.rs`; Up/Down, Tab/Enter, Esc), multi-line input box). Chat and Shared Files request server-generated JPEGs for visible videos. The server generates them once from stored attachments up to 32 MiB and keeps them encrypted in `media_thumbnails` (plus a bounded in-memory cache); the client caches the JPEGs on disk.

### Settings Page: Basic vs. Exhaustive Advanced Mode
Backed by a single typed `ClientSettings` struct in `mumina-client-core` (serialized as TOML in OS config dir) so UI forms never drift from engine capabilities. `ClientSettings::load_or_default()` reads TOML, upgrades settings from older versions, sets `schema_version` to 6 and sanitizes the result. Explicit values within the supported ranges survive loading, including older bitrate and keepalive defaults.

The dialog batches edits over 60 ms and serializes saves. Each edit updates only changed fields against the latest controller settings. Closing flushes pending edits. Audio restarts create a fresh sender route for the current channel and keep the previous route disabled. Mute, deafen and microphone monitoring are configured before the audio workers start. Rebinding push-to-talk clears the old key state and release delay. Automatic reconnect restores mute and deafen on the server. Connection parameters apply on the next connection.

Changing the output device reopens each watched screen share’s audio on its next packet. Active attachment and watch-party players reopen output on the decode thread and refill from the current playhead, preserving volume and pause state. If the device rate changes, stereo resampling adapts the decoder’s fixed rate to the new audio clock.

- **Basic Mode (Default):**
  - **Server emoji** lets connected members upload unlimited shared 64 × 64 emoji per server (no premade emojis). Static images are scaled to a 64 × 64 transparent square; GIFs and videos (up to 2 min) are converted server-side to animated 64 × 64 emojis up to 5 s (skipping frames when longer than 5 s) and the original video is deleted. Emojis are searchable in chat (picker + `:shortcode` autocomplete) and scale to fit each chat context. The creator or an administrator can replace or remove an emoji. Removal also clears its reactions.
  - Server bookmarks. There is nothing secret to remember: a known server is joined with the device key. The settings file is written `0600` on Unix (per-user `%APPDATA%` on Windows), and invite tokens and pairing codes are masked in diagnostic bundles.
  - **Account & Devices** (display name, device label, linking a new device, revoking devices) and **Members & Invites** (for admins; members only see invite creation where it is allowed): `src/account.rs`, `src/account/`, `ui/settings_{account,members}.slint`.
  - Input & Output audio devices + Input/Output volume sliders
  - Voice normalization toggle (`voice_normalization_enabled`, on by default): evens out how loud each peer sounds
  - Voice mode: Push-to-Talk (+ keybind capture) vs. Voice Activation (+ single sensitivity slider + **VAD threshold helper**)
  - Echo Cancellation: On / Off
  - Noise Suppression: On / Off (DPDFNet) + "Automatically download the noise-cancellation model" (`auto_install_models`)
  - Desktop notifications and local sound cues. `sound_cues` enables playback. `classic_sounds` selects the original recordings instead of the default Dial-Up set. **Settings → Sounds** (ADR 0015) lists every cue with on/off, volume, preview, record, import and reset. `sounds` maps a cue to its `SoundPref` and `sound_pack` names the active pack. A cue plays your own file from the config directory’s `sounds/` folder, else the active pack’s, else the bundled one.
  - Watch party volume (`watch_party_volume_pct`, 0–100, default 20): set from the party panel's slider and remembered across parties and restarts
  - Prominent **"Advanced Mode"** checkbox in settings footer/header
- **Advanced Mode (Unlocked):**
  - **Audio I/O:** Sample rate preference, buffer size (ms), exclusive vs. shared mode (WASAPI), loopback self-test with live RMS/peak meter (pre- and post-DPDFNet), soft limiter toggle, voice normalization target (`voice_normalization_target_dbfs`, −30…−12 dBFS, default −20) and max boost (`voice_normalization_max_boost_db`, 0…30 dB, default 18).
  - **Noise Suppression (DPDFNet):** Backend (`fast-dpdfnet` / ONNX / Bypass), model selection (`dpdfnet2_48khz_hr`, `dpdfnet8_48khz_hr`, `16khz`), attenuation limit (dB), wet/dry mix, live inference ms readout.
  - **Voice Activation (VAD) & PTT:** VAD threshold helper, open threshold (dB), close threshold (dB) hysteresis, hold time (ms), release ramp (ms), PTT release delay (ms), Linux Wayland portal vs. evdev selector.
  - **VAD Threshold Helper** (Audio and VAD & PTT tabs): a live post-DPDFNet level meter (the VAD's input signal) with the open threshold marked on it, next to the raw mic level, plus sliders for open/close thresholds, hold and release. **Calibrate VAD...** samples 3 s of silence and then 4 s of speech; `mumina_client_core::suggest_vad_thresholds` derives the thresholds from the noise p90 / speech p75 levels, and **Apply Suggestion** applies and saves them immediately. The helper uses a silent mic monitor (`ClientController::set_mic_test`), so it never plays the mic through speakers. Mic self-test audio is never transmitted to the channel.
  - **Opus & Jitter Buffer:** Frame duration (`10 / 20 / 40 ms`), bitrate (`16–128 kbps`, default 128), CBR vs. VBR, In-band FEC toggle, expected packet loss %, DTX toggle, jitter buffer min/max (ms; the delay in between adapts per sender), soft limiter toggle. The Opus settings only affect what *this* client sends. Receivers read each packet's duration from its Opus TOC and buffer decoded audio per sender, so peers may use different frame durations. A jitter buffer that sees a sender's sequence numbers restart (because the peer's audio engine restarted after a settings change) resynchronises instead of dropping the new stream as late.
  - **Network & Telemetry:** QUIC keepalive, max datagram size, reconnect backoff, live stats overlay (RTT, jitter, packet loss %, tx/rx kbps, active talkers).
  - **Identity & Security:** Ed25519 fingerprint viewer, export/import `identity.key`, TOFU pinned server certificate manager (view/revoke).
  - **Diagnostics & Logs:** Log level (`error/warn/info/debug/trace`), open log folder, export diagnostic bundle (redacted).

---

## 9. Self-Hosting & Deployment

- **Server (`mumina-server`):**
  - Target: Linux (`x86_64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu`).
  - First run: `mumina-server init --data-dir /var/lib/mumina` generates the TLS cert, `storage.key` and database, and prints a one-time invite for the first admin. It refuses to run on a directory that is already set up.
  - Runtime: `mumina-server run --config /var/lib/mumina/mumina-server.toml`.
  - Ships with a hardened `deploy/mumina-server.service` systemd unit and a minimal `deploy/Dockerfile`.
- **Server & bot auto-updates (`mumina-update`, see `docs/adr/0008-server-and-bot-auto-updates.md`):**
  - Both Linux bundles carry `mumina-update`, a `VERSION` file and `deploy/mumina-update.{service,timer}`. The timer runs it as root every 15 minutes; it is enabled by the documented install, and `systemctl disable --now mumina-update.timer` turns it off.
  - It reads the latest non-pre-release version from the release's `latest.json`, downloads `mumina-{server,bot}-linux-<arch>.tar.gz` + `.sig`, and verifies the Minisign signature (trusted comment must name the asset) against the release key compiled in (`RELEASE_PUBKEY`, overridable at build time with `MUMINA_UPDATE_PUBKEY`; the desktop updater uses the same key). CI signs the tarballs with `tauri signer sign`, used only as a Minisign tool.
  - Install layout: `/opt/mumina-{server,bot}` is a symlink into `/opt/mumina-{server,bot}-releases/<version>/`. The bundle's `VERSION` must equal the requested version (no replay of older signed bundles); only regular files and directories under the bundle's top directory are unpacked. A manually unpacked directory is migrated into the releases directory on the first update.
  - Installs immediately: running units (`mumina-server.service`; `mumina-bot.service`, `mumina-music-bot.service`) are `try-restart`ed and must stay active with `NRestarts = 0` for 10 s, else the symlink flips back, the units restart on the old release and the version is recorded as bad in `/var/lib/mumina-update/state.json`. The current and previous releases are kept.
  - **Protocol-bump coordination:** `ServerHello` keeps its shape across protocol versions, so a client always learns the server's version. Clients return `ClientError::ProtocolMismatch`; bots exit with status 75 (`EXIT_SERVER_NEWER`) when the server is newer, and their units' `ExecStopPost=+…` starts `mumina-update.service` right away. The desktop sets `ClientSnapshot.server_requires_update` and runs an update check.
  - Firewall requirement: **Open 1 port: `7474/udp`.**
- **Client (`apps/desktop`):**
  - Built with `cargo build --release -p mumina-desktop`, then packaged by `apps/desktop/packaging/` (see `docs/DEPLOYMENT.md` §7).
  - Windows: NSIS `.exe` only (per-user install, no admin rights, `installer.nsi`).
  - Linux: `.AppImage` only (the single supported Linux client package, `build-appimage.sh`). Bundled resources live in `usr/lib/Mumina`, and `libopus` is shipped beside the binary.
  - Self-update (`src/updater.rs`): reads the GitHub release's `latest.json` (platforms `linux-x86_64`, `linux-aarch64`, `windows-x86_64`, `android-aarch64`), downloads the asset, and verifies its Minisign `.sig` with `mumina_update::Verifier::release()`; the trusted comment must name the file. Only then does it disconnect cleanly and either swap the running AppImage (`$APPIMAGE`, atomic rename in the same folder) and restart it, or run the installer with `/S /UPDATE`. On Android it hands the verified APK to the system installer instead (the user confirms; Android checks the signing key).
- **Android client (`apps/android`, see `docs/adr/0013-android-client.md`):**
  - The same Slint client in a `NativeActivity` (arm64-v8a, Android 8+). `apps/android/build-apk.sh` builds the `.so` with the NDK (r30 or newer), a static Opus, the Java glue (`javac` + `d8`), resources (`aapt2`), 16 KiB-aligned uncompressed native libraries, and signs with `apksigner`. No Gradle.
  - Bundles ONNX Runtime (official `onnxruntime-android` AAR, SHA-256 pinned), the default DPDFNet weights as assets, and LGPL FFmpeg 9.1 built from the signed source tarball by `apps/android/build-ffmpeg.sh` (decoders/demuxers only).
  - While connected a foreground service (`microphone|mediaPlayback`) with wake and Wi-Fi locks keeps voice running with the screen off. The touch layout is `Theme.touch` (one pane at a time below 720 px). Phones watch screen shares but cannot share their own screen yet.
  - The APK must always be signed with the same release key (kept outside Git); release CI publishes it only when that key is in its secrets.

