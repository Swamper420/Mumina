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
| Core & Server Language | **Rust** (workspace, edition 2024 / MSRV 1.98+) | Memory safety, zero-GC real-time audio, single-binary Linux server, shared protocol/crypto crates. |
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
│   ├── mumina-photo/              # Pure photo editing: steps, painter, gestures, AVIF decoding, and removal of hidden data from photos and videos (NO tokio/GUI)
│   ├── mumina-crypto/             # Ed25519 identity, TOFU fingerprint utils, XChaCha20-Poly1305 AEAD
│   ├── mumina-audio/              # RT-safe audio engine: cpal, ringbuf, resampler, Denoiser trait (DPDFNet), VAD, Opus, jitter buffer, mixer
│   ├── mumina-video/              # Screen capture (Wayland portal/PipeWire, X11, DXGI/GDI, Synthetic), runtime-loaded FFmpeg H.264 HW encode/decode shim, FFmpeg media-file demux/decode for chat attachments, video converter (`convert/`); still-image JPEG encoder (NO net/tokio/GUI)
│   ├── mumina-net/                # QUIC client/server endpoints, TLS/TOFU verifier, stream mux & datagram framing
│   ├── mumina-server/             # Self-hosted Linux server binary: SFU router, auth, SQLite + AEAD store, media blobs
│   ├── mumina-session/            # Shared headless QUIC sessions, auth, chat, files, media transfers, panels and party clocks
│   ├── mumina-client-core/        # Headless client controller (net + audio + hotkeys + settings); fully testable without GUI
│   ├── mumina-arcade/             # What Mumina and arcade games agree on: manifest, `.mgame` files, events and calls, graphics commands, wire types (NO I/O, NO sandbox)
│   ├── mumina-arcade-host/        # The sandbox: wasmtime with memory and time limits, used by server and apps
│   ├── mumina-arcade-gpu/         # Carries out a game's graphics commands with wgpu, off the screen
│   ├── mumina-arcade-server/      # Optional: the arcade folder, rooms, saved data (SQLite), import of what the former built-in games saved
│   ├── mumina-arcade-client/      # Optional: the arcade on top of client-core: downloads, running games, sound (NO GUI)
│   ├── mumina-arcade-sdk/         # For games: traits, server and client calls, wgpu backend, sound mixer, test helpers, the Cubes example
│   ├── mumina-arcade-slint/       # For games: Slint in the sandbox with Mumina's widgets
│   ├── mumina-arcade-tool/        # `mumina-arcade`: pack, inspect and try games
│   ├── mumina-bot/                # Bot SDK + `mumina-bot` CLI: hear/speak voice, chat, host watch parties, JSON-lines `mumina-bot-bridge` for other languages (see docs/BOTS.md)
│   ├── mumina-e2e-tests/          # Loopback tests of client-core against a real mumina-server (test targets only)
│   ├── mumina-update/             # Linux `mumina-update`: signed self-updater for the server & bot release bundles (systemd timer; NO protocol/net crates)
│   ├── mumina-delta/              # Binary patches between client releases + the CI tool that makes them (NO net/tokio)
│   └── mumina-web-core/           # Pure-Rust WASM core (protocol codecs, Ed25519 identity, voice jitter/VAD/mixer) for the self-hosted Web/iOS PWA (ADR 0017)
├── apps/
│   ├── web/                       # Zero-Node Dark Aero Web / iOS PWA assets (ES modules in `js/`: app, channels, chat, delivery, panels, voice, transport; CSS, AudioWorklet, Service Worker; tests in `tests/`); built via `scripts/build-web.sh`
│   ├── desktop/
│   │   ├── src/                   # Thin Slint view layer: maps ClientController snapshots/events onto Slint globals, forwards intents
│   │   │   └── android/           # Android glue for the same client: JNI to MuminaActivity, storage paths, picker, Back, voice service
│   │   ├── ui/                    # `.slint` markup: mumina-desktop-ui generates Slint bindings for all windows and the Dark Aero kit
│   │   ├── icons/                 # App icons (window, Windows exe resource, AppImage)
│   │   └── packaging/             # AppImage (linux/) and NSIS installer (windows/) scripts used by release CI
│   └── android/                   # `mumina-android` cdylib (`android_main` -> mumina_desktop::run_android), Java NativeActivity, manifest, Gradle-free APK + FFmpeg build scripts
├── deploy/                        # systemd units (server, bots, mumina-update service + timer + path), example mumina-server.toml, optional Dockerfile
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
mumina-photo     (leaf: image, ab_glyph, rav1d — NO tokio, NO Slint)
mumina-client-core → mumina-session, mumina-audio (devices), mumina-video, mumina-photo, net, crypto, protocol
mumina-bot → mumina-session, mumina-audio (no default features), mumina-video, net, crypto, protocol
apps/desktop → mumina-client-core, mumina-protocol, mumina-update, mumina-desktop-ui, Slint
apps/android → apps/desktop, Slint's android-activity backend

apps/desktop/ui  (mumina-desktop-ui depends only on Slint and slint-build)

Optional Arcade (feature `arcade`, on by default in mumina-server, apps/desktop and apps/android):
mumina-arcade    (leaf: serde, ciborium, wgpu-types — NO tokio, NO I/O)
mumina-arcade-host, mumina-arcade-gpu → mumina-arcade
mumina-server → mumina-arcade-server → mumina-arcade-host, mumina-net, mumina-protocol
apps/desktop → mumina-arcade-client → mumina-client-core, mumina-arcade-host, mumina-arcade-gpu
For games, never used by the apps or the server:
mumina-arcade-sdk → mumina-arcade;  mumina-arcade-slint → mumina-arcade-sdk, Slint
mumina-arcade-tool → mumina-arcade-host, mumina-arcade-gpu

mumina-update  (standalone: reqwest, minisign-verify, tar/flate2, semver — no Mumina crates)
```

`mumina-session` has no audio or video dependency. It carries compressed frames and accepts an optional media probe for uploads. Both native clients and bots supply the FFmpeg probe. The default `devices` feature of `mumina-audio` enables device I/O and DSP. Bots use Opus without that feature. See [ADR 0019](docs/adr/0019-session-boundary.md).

`mumina-client-core` re-exports the session APIs and translates `ClientSettings` to `SessionOptions`. Its `ControllerState` groups voice, screen sharing, social state, transfers and model installation in `VoiceRuntime`, `ScreenShareRuntime`, `SocialState`, `TransferHandles` and `ModelRuntime`.

**No circular dependencies. No skipping layers.** `mumina-server` forwards live voice and screen-share packets without decoding them and has no dependency on `mumina-audio` or `mumina-video`. A separate FFmpeg process generates thumbnails from stored video attachments. `mumina-audio` and `mumina-video` must never depend on `quinn` or a GUI toolkit (`slint`).

### Desktop compilation

`mumina-desktop-ui` (`apps/desktop/ui`) holds all windows. `cargo dev-ui` interprets the `.slint` files at run time instead of compiling them.

`apps/desktop/ui/build.rs` compiles `app.slint` and its imports. The private workspace library `mumina-desktop-ui` exports the generated types through `slint::include_modules!()`. Changes to client-core or desktop Rust handlers can reuse this library. The dev profile disables incremental compilation and debug information only for the generated bindings among workspace crates.

`apps/desktop/build.rs` generates the property copies for detachable pages and embeds Windows executable resources. Keep the handwritten view logic and its tests in the desktop binary. See the [build and test guide](README.md) for focused checks.

---

## 4. Networking, Transport & Wire Protocol

### 4.1 Single-Port QUIC Transport
- **Default Port:** `7474/udp` (configurable in `mumina-server.toml`).
- **TLS 1.3 & Certificate Model (TOFU):**
  - On first boot, `mumina-server` auto-generates a self-signed Ed25519/ECDSA X.509 certificate (`server.crt` / `server.key.pem`) and prints its **SHA-256 fingerprint** (`mumina://host:7474#<fingerprint>`).
  - Clients validate the server certificate via **Trust-On-First-Use (TOFU)** pinning (Mumble/SSH model). On first connect, the UI displays the fingerprint for confirmation (or auto-verifies if pasted via an invite URI) and pins it locally per `host:port`. A mismatch blocks the connection and displays both fingerprints. **Trust New Certificate & Connect** retries using the displayed new fingerprint and replaces the bookmark's saved pin after authentication succeeds. If the certificate changes while the client is reconnecting, it stops retrying, keeps the saved pin and opens the same review.
  - Optional `tls_cert_path` / `tls_key_path` allow standard CA/Let's Encrypt certificates for operators with a domain.
- **Keepalive & Migration:** The server sets a 6 s idle timeout and sends keepalives every 2 s. The client also defaults to a 2 s keepalive. Client handles reconnect with bounded exponential backoff (`1s` → `15s`) and re-joins its last voice channel automatically unless manually disconnected. A move by an admin updates that channel.

### 4.2 Voice Datagrams & Dedicated Audio-Only QUIC Connection (Protocol v10)
Voice audio travels over **QUIC Unreliable Datagrams (RFC 9221)**—never over reliable streams—to avoid TCP-style head-of-line blocking (see [ADR 0021](docs/adr/0021-protocol-v10-robust-voice.md)).

- **Dedicated audio-only QUIC connection (same `7474/udp` port):** After `AuthOk` delivers a random 128-bit single-use `voice_token`, native clients and bots open a second QUIC connection to the same UDP port using BBR congestion control and an 8 KiB datagram send buffer, binding it with `StreamKind::VoiceBind (0x12)`. This isolates voice's congestion window and pacing queue from screen shares and file transfers. If the dedicated connection drops, voice transparently falls back to the main QUIC connection while re-binding in the background via `RequestVoiceToken` / `VoiceToken`.
- **Voice Datagram Header (18 bytes big-endian):**
```text
Version  Flags  ChannelId  SenderId  Generation  Seq  Timestamp  Payload (Opus or RED + Opus)
u8       u8     u16        u16       u32         u32  u32        [u8; N]
```
- The sender increments `Generation` on each encoder restart in the same session. Receivers reset the decoder and buffered audio when the generation advances, using wrapping comparisons to discard delayed packets from older generations. Sequence numbers track loss and reordering within a generation.
- `SenderId`: Ephemeral `u16` assigned by server on handshake (client sends `0` or its assigned ID; server overwrites/validates in-place before forwarding to prevent spoofing).
- `Flags`: Bit 0 = end-of-talkspurt (`EOS`, triggers clean jitter-buffer drain and speaking-LED off), Bit 1 = DTX/silence frame, Bit 2 = `HAS_RED` (payload begins with a RED redundancy header carrying up to 2 prior Opus frames before the primary frame), Bits 3–7 reserved.
- `Timestamp`: Monotonic 48 kHz sample counter (`u32`, wrapping).
- **Adaptive RED & Opus FEC:** Senders default to `VoiceRedundancyMode::Auto` (1× RED `N-1`, escalating to 2× RED `N-1, N-2` when the SFU aggregates elevated listener loss via `VoiceQualityReport` / `ChannelVoiceAdvice`, and auto-trimming on any VBR peak that would exceed MTU). Receivers unpack RED losslessly (for both speech and stereo music bots) and decode Opus in-band FEC (`decode_fec_samples`) before falling back to PLC.
- **Lock-free Server SFU Forwarding:** On receiving a voice datagram from authenticated session `S` in channel `C`, `VoiceRouter` looks up `S` in an immutable `Arc<VoiceRoutingTable>` snapshot (never acquiring `ServerState`'s async `RwLock`), checks `ChannelId == C`, stamps `SenderId = S` in-place, and immediately calls `send_datagram()` to every other non-deafened peer in channel `C` (preferring each peer's bound audio-only QUIC connection). Zero decoding, zero mixing, sub-millisecond forwarding.
- **Channel changes:** Joins and admin moves share one client path (`transition_voice`). It retires the old sender route, updates the lock-free `VoiceRxRoute`, begins a new generation with a cleared mixer, stops the local screen share and updates the reconnect target. Packets for any other channel are dropped on receipt. Someone moved into voice from outside it starts muted.
- **Packet size:** Settings whose nominal Opus packet exceeds the configured or current session's datagram limit are refused. Oversized packets and failed sends are counted separately and shown in Live Stats, and each cause raises one notice per connection.

### 4.3 Reliable Multiplexed Streams
Protocol v10 requires matching clients, bots and servers. Keep the ServerHello format stable for version diagnostics. All QUIC connections use BBR congestion control, and streams follow strict priority tiers (`Control: +10`, `Chat/BotPanel/Arcade: 0`, `VideoTrack: -1`, bulk media/files: `-10`). Each QUIC stream opens with a one-byte StreamKind tag.
- `0x01` **`Control`** (long-lived bidirectional): Auth handshake, channel list/CRUD/reordering (`ReorderChannels` / `ChannelsReordered`, ordered by persisted `position`), presence (join/leave/mute/deafen), admin moderation (`ServerMutePeer`, `MovePeer`, `KickPeer` / `Kicked`, `StopPeerScreenShare`; see §5), server config caps, ping/stats. An authenticated `SetNickname` updates the roster, arcade games and watch parties in the same session. Historical messages keep their original author labels. Framed with `u32` big-endian length prefix + CBOR (`ciborium`) payload.
- `0x02` **Chat** carries live messages (with up to 8 attachments per message), edits, deletes and bounded `FetchHistory` requests. `HistoryQuery` supports Before, After, Around, Pinned and Search. The server reads indexed channel windows without persisting a plaintext index. A search decrypts batches of 100 messages, runs the shared fuzzy matcher outside the database lock and loads reactions, mentions and replies only for the hits. Each chat stream runs one search at a time beside its other requests, and a newer search ends the older one with an error. Results arrive in chronological order. History pages contain at most 32 messages, and the desktop requests older hits on demand.
  - Each post has a random 128-bit client ID. The server acknowledges the committed message ID and only broadcasts new inserts. The client retries once after five seconds without a receipt. The desktop and web clients keep unconfirmed posts in memory for manual retry on the same server and identity, reusing any uploaded attachment. Drafts are also kept in memory per server, identity and channel. On the desktop they include the reply, mentions and staged files. All desktop uploads of one post use a single checked session (`ChatUploadBatch`).
  - Replies reference a live message in the same channel. History and broadcasts include a short preview of the current original. After deletion the preview retains only the author and ID. Any authenticated member can pin or unpin a live message for the channel. The server broadcasts changes and removes pins on deletion.
  - Mentions carry an account ID and display label. A selection from a message or roster takes priority. The server resolves typed `@username` tags case-insensitively, then unique online display names, and preserves existing targets on edits. Clients check their identity against the saved targets.
  - Members can add and remove reactions by identity using server-defined emojis (no premade emojis, no per-server emoji limit). The server broadcasts counts, identities and last known nicknames (`Reaction.names`, so people who are offline still have a name in the tooltip) grouped by emoji, with up to eight distinct emoji and 64 reactions per message. On connect, the server sends a hash-indexed `EmojiCatalog` manifest so clients load cached emojis from disk and fetch only missing/changed ones via `FetchEmojis`. Video/GIF emojis are uploaded via `MediaUploadChunked`, converted server-side via FFmpeg in an anonymous `memfd` (up to 5 s at 10 fps, evenly frame-skipping videos up to 2 min long), and the original uploaded video is deleted immediately after conversion.
  - Chat streams also carry ephemeral typing indicators (`SetTyping` / `SocialEvent::Typing`), AEAD-encrypted message edit history (`FetchEditHistory` / `EditHistory`), and persisted per-channel unread/mention read cursors (`MarkRead` / `SocialEvent::ReadState`). The client advances the read cursor only while the newest messages are on screen.
  - **Slow peers:** Broadcasts never wait for a recipient. Each session has a bounded queue for control (64) and chat (128), shared with direct replies so order holds. Bulk replies (avatars, emojis) leave half of the chat queue free for broadcasts. A full queue, or a write without progress for 15 s, closes that connection, and the client reconnects to resync. One frame may take two minutes at most. Typing events are kept apart, newest per channel and account. A client whose chat stream ends closes the connection and reconnects.
  - Chat streams receive the server’s avatars at connection and subsequent changes by identity. The client crops an image to 48 × 48 RGBA pixels before sending it. Empty bytes remove it. Only the authenticated owner can change an avatar.
- Tags `0x03` and `0x04` are retired. All transfers use chunked streams.

- `0x05` **`Files`** (*Shared Files library, see `docs/adr/0010-shared-files-library.md` and `docs/adr/0023-folders-in-shared-files.md`*; client-initiated bidirectional, CBOR `FilesFrame`s):
  - Lists every file on the server, newest first: library uploads and attachments of live chat messages. Each `SharedFileDto` carries its channel, its `folder_id` in that channel, uploader pubkey/nickname/bot flag, `in_library` and the newest chat `message_id`.
  - Requests carry a `request_id`: `List` (answered by `Folders` pages of up to 512 folders, then `Listing` pages of up to 256 files, `done` on the last), `AddToLibrary { media_id }` (publish an existing attachment), `Rename` and `Remove`. They are answered by `Done` or `Error`. Only the uploader or an admin may publish, rename or remove (`can_manage_shared_file`).
  - Folders nest below channels, up to 12 deep and 5,000 per server. `CreateFolder` is open to everyone (answered by `FolderCreated`). `RenameFolder`, `MoveFolder` and `RemoveFolder` are for the folder's creator or an admin (`can_manage_folder`). `MoveFiles` takes up to 1,000 files, all or none, and publishes files that were only posted in chat. `RemoveFolder` moves the content up, or with `delete_files` deletes the files that the requester may remove and moves the rest up. Uploads name their folder in `UploadOptions.folder_id`.
  - The server pushes `Upsert`, `FolderUpsert`, `Removed` and `Resync` to every open Files stream from one change feed (`tokio::sync::broadcast`). A lagging stream, a deleted channel or folder, or a move of many files gets `Resync`, and the client lists again.
  - A closed stream reports the actual failure. The next request opens a fresh stream and lists again.
- `0x06` **`MediaThumbnail`** (see `docs/adr/0011-video-thumbnails.md`): a client requests a stored image or video by `media_id`. The server replies with `Jpeg` followed by at most 128 KiB of JPEG bytes, or `Unavailable`.
- `0x07` **`MediaUploadChunked`**: client sends `ChunkedUploadInit` (metadata, `byte_len`, `content_sha256`, chunk size, optional `resume_upload_id`). If an identical `(content_sha256, byte_len)` blob is already stored, the server deduplicates immediately (`Deduplicated(AttachmentMetaDto)`) with zero wire payload and zero extra disk space. Otherwise the client streams pipelined verified chunks (`ChunkUploadHeader` + raw bytes) and receives per-chunk `ChunkUploadAck`s (`Accepted` / `Complete`), allowing progress reporting and automatic resume. The server discovers abandoned staging data by uploader, channel, destination, name, MIME type, length and digest. An explicit cancellation reset discards staging. Library publication is part of the attachment transaction, including both deduplication paths. Optional source modification time, dimensions and duration travel in encrypted attachment metadata with defaults for existing records.
- `0x08` **`MediaDownloadChunked`**: supports one or more sequential `ChunkedDownloadRequest { media_id, offset, max_len, chunk_size }` frames on one bidirectional stream. The server seeks in O(1) directly into the 64 KiB AEAD-chunked `.enc` blob, decrypts and streams SHA-256-verified chunks (`DownloadChunkHeader` + raw bytes), enabling resumable multi-GiB downloads and instant streaming playback/seeking (`RemoteMediaReader` + `MediaDecoder::open_reader`) with bounded ~16 MiB RAM. A failed initial stream can be retried once without buffering the file.
- `0x0A` **`BotPanel`** (see `docs/adr/0012-bot-panels-and-music-player.md`): one long-lived bidirectional stream per connection carrying CBOR `BotPanelFrame`s.
  - Bots (`is_bot` only) `Publish`/`Retract` a typed `BotPanel` (today `Music(MusicPanel)`) and `Respond` to requests.
  - Clients receive a `Snapshot`, then `Updated`/`Removed`, each entry stamped with `age_ms` so the playback position can be extrapolated. They send `Request { bot_session_id, request_id, BotPanelRequest }`.
  - Music bots serve saved files through `SongFile` requests of at most 512 KiB. Panels carry an ordered list of stable queue entry IDs, a revision, the first 16 tracks and remaining time when known. The desktop reuses metadata by ID and requests missing `QueuePage` ranges of up to 200 tracks. Block moves, clearing (all, played or upcoming) and batch removal validate the revision under the playlist lock; `UndoQueue` brings back the last removal. One request carries many sources, item ids or queue entries.
  - The server (`bot_panels::BotPanelHub`) keeps the last panel per bot in memory and stays content-blind. It forwards requests to the bot as `Incoming` with the authenticated sender session and nickname, and returns `Reply` to that session only. A panel is dropped when its bot disconnects.
- `0x16` **`Arcade`** (CBOR, §4.5): starts with one `mumina_arcade::wire::Open`. `Watch` gets the games, their icons, what there is to join and what waits for this person, now and on every change. `Download` gets the players' half of a game. `Play` carries one player's game until either side closes it. Tags `0x09`, `0x0D` to `0x0F` and `0x11` belonged to the built-in games and are retired.
- `0x10` **`VideoTrack`** (unidirectional QUIC stream of `VideoFrame`s: a 33-byte binary header and at most 4 MiB of payload; see ADR 0022):
  - The codec is always `VideoCodec::H264`: one Annex-B access unit per frame, and IDRs carry SPS/PPS. Tags 1 and 2 (the JPEG codecs up to v9) are refused.
  - The header carries the share's `generation`, a `format_rev` that goes up with every change of size or frame rate, a `seq` without gaps and the capture time in microseconds. A new `format_rev` starts with a keyframe.
  - The server stays codec-blind, validates each header and stamps the authenticated `sender_id`. It forwards each presenter's stream to every subscribed watcher (`ControlMessage::WatchScreenShare{presenter, watch}`; a viewer may watch many presenters at once).
  - Each watcher has its own picture queue, limited to 500 ms, about 8 MiB and max(2 × fps, 64) frames. On overflow it is dropped and the watcher continues at the next keyframe. Keyframe requests (`RequestScreenShareKeyframe`) are coalesced and rate-limited.
  - `StartScreenShare` with the running generation is an update and keeps the watchers. Another generation is a new share.
  - Every 250 ms in which anything arrived, the presenter gets a `VideoUplinkReport` with the queue delay (a median, so that single lost packets do not count) and the cumulative bytes of the generation.
  - `max_screen_share_bitrate_kbps` in `mumina-server.toml` is advertised in `ServerCapabilities`. A higher announced bitrate is refused, and a share that stays above 125 % of it is stopped with a reason.
  - A lagging viewer can ask for a fresh watcher stream (`ResyncScreenShare`). Replaced streams are reset with `VIDEO_STREAM_RESTART_CODE`.
  - Video streams run at QUIC priority -1, below chat and voice.
- `0x13` **`ShareAudio`** (unidirectional, priority 0): the sound of a share as `VideoFrame`s with `VideoCodec::Opus` (48 kHz stereo, 40 ms packets), on the clock and generation of the pictures. Large keyframes and resets of `VideoTrack` do not hold it up. `ScreenShareInfo.has_audio` / `StartScreenShare { has_audio }` announce it. Each watcher has a queue of 12 packets that drops the oldest.
- `VideoProbe` (bidirectional): the upload test. The client sends generated records, and the server reports every 250 ms what arrived and how late. Limits: 40 MiB, 10 s, one per account, two per server, 3 s between two tests.
- `0x15` **`ServerAdmin`** (bidirectional, CBOR; see `docs/adr/0025-superuser.md`): one `AdminRequest` and one `AdminReply` per stream, for SuperUsers only. Covers the overview and problems, settings, statistics, restarts, backups, unlisted uploads, the change log and updates. Offered when `ServerCapabilities.server_admin` is set. An announced restart reaches everyone as `ServerCapabilities.notice`.

### 4.4 Bots & Watch Parties (see `docs/adr/0004-bots-and-watch-parties.md`)
- **Bots:**
  - The server derives `PeerInfo.is_bot` from the authenticated account’s `Role::Bot`. Clients show a bot badge.
  - Bots have accounts with the bot role, made with a bot invite on their first start, and count towards `max_users`.
  - `allow_bots = false` in `mumina-server.toml` rejects them at auth.
- **Watch parties:**
  - Each voice channel has at most one party: a stored `audio/*` or `video/*` chat attachment that everyone in the channel plays in step.
  - Client → server messages act on the sender's current channel: `StartWatchParty { media_id, duration_ms }` (start or replace), `WatchPartyControl { Play | Pause | Seek }` and `StopWatchParty`. Anyone in the channel may send them.
  - Server → all: `WatchPartyUpdated(WatchPartyState)` and `WatchPartyEnded { channel_id }`. `AuthOk.active_watch_parties` carries the running parties.
  - **Queue**. Add starts an empty party or appends atomically. Every occurrence has a distinct server-issued entry ID, including consecutive plays of one attachment. Move, PlayNow, Remove, Clear, Advance and playback controls refer to entry IDs. The queue holds up to 50 waiting clips.
- **Server clock (media-blind):**
  - `WatchPartyHub` owns the clocks and queues behind a separate mutex. Idle ticks touch only this hub. For operations involving both locks, take the roster first. Registration holds its write guard through the party snapshot. A concurrent change either appears in that snapshot or includes the new control sender in its recipients.
  - Membership changes reconcile viewers and end empty or deleted channels before releasing the roster write guard. A bounded queue preserves mutation order, including unversioned end events. Reserve capacity before locking and deliver messages after unlocking, under the slow-peer rule in §4.3.
  - Per party, the server stores `(playing, anchor_position_ms, anchor: Instant)` and a server-wide monotonic `revision`.
  - Every `WatchPartyState` it sends has `position_ms` extrapolated to the moment of sending, clamped to the host-announced `duration_ms` when known.
  - A party ends when it is stopped, when its channel is deleted, or when the channel empties.
- **Client sync (`mumina-session::watch_party`, re-exported by `mumina-client-core`):**
  - `WatchPartyRegistry` anchors each state at `received_at - rtt/2` on the local monotonic clock and ignores stale revisions. No wall-clock comparison is involved.
  - The controller's party player (`join_watch_party`) is a `MediaPlayerHub` player (§6.6) opened paused.
  - A 200 ms task applies `plan_watch_party_sync`: it matches play/pause, and seeks when drift exceeds 400 ms, with a 2 s post-seek cooldown that a new revision bypasses.
  - Joined players report readiness and known duration. A stalled position for two seconds while playing signals buffering. The server checks known durations every 200 ms. Players can report the end of an unknown-length clip. Entry IDs prevent duplicate advances. Volume remains local and persists in `watch_party_volume_pct`.

### 4.5 The arcade (see `docs/adr/0027-arcade-plugins.md` and the guide `docs/ARCADE.md`)
Games are plugins of the server. This repository has none, apart from the example in `mumina-arcade-sdk`. Race, Draw & Guess and Pet Chickens have repositories of their own.

- **A game** is one `.mgame` file (`mumina_arcade::package`): a compressed CBOR value with the `Manifest`, an icon, and a WebAssembly module for each side. The players' part is a package of its own with a SHA-256 digest, which names the version everywhere.
- **The sandbox** (`mumina-arcade-host`) hands a module one event at a time and answers its calls. Memory is limited (256 MB on the server, 1 GB in the apps), and so is the time for an event, with wasmtime's epochs. `Module::compile_kept` keeps the machine code beside the download, with a checksum, because compiling takes seconds.
- **On the server** (`mumina-arcade-server`) `Folder` looks into `<data_dir>/arcade` every two seconds. `Hub` owns the rooms. Every room, and every world game that runs all the time, is an `Instance` with an OS thread of its own, so a slow game holds up nobody. `Outbox` queues what goes to a player: `latest` messages replace older ones, and a player who falls too far behind is taken out. An empty room stays for 30 seconds. `ArcadeStore` keeps saved values in SQLite, per game. `legacy.rs` hands the tables of the former built-in games to the games that took over their ids, once.
- **In the apps** (`mumina-arcade-client`) `Arcade` mirrors the `Watch` stream as a `Lobby` and starts a `Play`: a thread that runs the client half, wakes it for frames when it asks, mixes its sound into an output of its own and passes on pictures. What a game wants from the device (keyboard, clipboard, microphone, saving pictures) goes through the `Shell` trait, which `apps/desktop/src/arcade/shell.rs` implements. Saved values are files per server and game.
- **Graphics.** The SDK implements `wgpu`'s custom backend: calls become `mumina_arcade::gpu::Command`s, sent as one list after every event. `mumina-arcade-gpu` checks sizes and limits, runs them on a device for this game alone and copies the finished picture into memory. The first error ends the game.
- **The page** (`apps/desktop/src/arcade`) lists games, rooms and activities. A game plays in a window of its own, or over the main window on phones, where `GameTouch.java` passes on all fingers. Invites are chat messages with the marker `[arcade:<game>:<room>]`, shown as cards.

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
- **Moderation.** Every request is checked against the sender's role on the server (`server/moderation.rs` for people who are online, `accounts/requests.rs` for accounts).
  - Muting belongs to the account (`accounts.muted_at_ms`): it covers every device, survives a reconnect or restart, and ends when an admin undoes it. `ServerMutePeer` and `AccountRequest::SetMuted` do the same.
  - Kicking disconnects one session, with an optional reason. Banning is `SetDisabled`. `SignOutAccount` removes every device of an account and the invites it made; a recovery invite lets its owner back in.
  - Admins can also move and rename people, stop a screen share and delete messages of others.
  - `ServerCapabilities.open_channels` says that everyone may manage channels because there is no admin.
- **SuperUsers** (`docs/adr/0025-superuser.md`). A SuperUser is an admin whose account has the `superuser` flag (`PeerInfo.is_superuser`, `AccountInfo.superuser`). Only they run the server itself: settings, backups, updates, restarts and the music bot's settings. Admins cannot change a SuperUser's account, and the last SuperUser cannot be demoted. The first admin of a new server is one; on an older server, `mumina-server account set-superuser <username>` makes one.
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
   │  + 21 ms and grows by 5 ms each time the device runs out (`engine/playback_buffer.rs`). Timed waits can end
   │  15 ms late (Windows timer, busy phone), so each wake-up mixes everything that is due (`engine/mix_clock.rs`).
   │  Mixer threads run at raised priority on Windows and Android, device callbacks on Windows (`thread_priority.rs`).
   │  (LOCK-FREE SPSC ringbuf — zero allocs, zero locks)
   ▼
[cpal Playback Callback (RT Thread)] ── copy of what is played ──▶ Echo Canceller (`echo_reference.rs`)
```

**Lost devices (`engine/recovery.rs`).** The callbacks report errors and signs of life through atomics (`StreamHealth`). The thread that owns a stream asks `DeviceWatch` what to do. It drops a stream after a fatal error, or after 4 s without a callback (ALSA reports nothing when PipeWire dies), and opens a new one after 0.1 s, then less and less often up to every 5 s. If the chosen device is missing, the system default stands in, and a separate thread looks for the chosen one every 3 s or less often. Without any output, voice is still mixed and thrown away, so that it is current when sound returns. Capture and playback start independently on their own threads, which also open the devices and load the model, so a missing device never blocks the other direction. If the microphone cannot be opened on joining, the client is listen-only and muted until the user unmutes, even if a microphone appears later. Retired engines are silenced at once and joined off the controller lock. `AudioEngine::device_states` feeds `ClientSnapshot.audio_error` and `audio_notice`. Media players, share audio, races and sound cues reopen their own streams.

**Choosing devices (`devices.rs`).** `DeviceChoice` holds the id and name of a device. The id is cpal's, with ALSA card numbers replaced by card ids, because numbers change between restarts. The name is the fallback when the id is gone. Settings older than schema 6 hold only a name or ALSA id; `resolve_legacy_choice` upgrades them at startup.

**Echo cancellation (`echo.rs`, [ADR 0020](docs/adr/0020-echo-cancellation.md)).** WebRTC's AEC3 through the pure-Rust `sonora` crate. Every output stream of the process copies what it hands to its device, so videos, watch parties and races are cancelled as well as voice. Copies of closed streams are dropped whenever a new stream registers, so they don't pile up while no canceller runs. It is on by default on Android and off elsewhere, and pauses while muted. The web client uses the browser's own.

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
- **Linux** uses evdev in Auto or Evdev mode when input devices are readable. Key state is tracked per device: unplugging one, or losing events, releases only its own press, and replacements are found again automatically. The explicit Wayland portal mode uses the `GlobalShortcuts` desktop portal (`ashpd`), where the compositor asks for permission and owns the binding. It cannot request mouse buttons itself. X11 mode falls back to focused-window input, as do evdev and the portal when unavailable. The backend reports the reason through `HotkeyBackendStatus`.

---

### 6.4 Screen-Share Video Pipeline (Gameplay-Ready)

- **Capture (`mumina-video::capture`):**
  - Linux: Wayland portal + native PipeWire (`csrc/mumina_pipewire.c`, `libpipewire-0.3` loaded at runtime; hands out `GpuSurface::DmaBuf` or shared memory, preferring embedded cursor and compositing `SPA_META_Cursor` metadata otherwise), pure-Rust X11 (`x11rb` MIT-SHM + XFixes cursor + XDamage idle suppression + RandR multi-monitor refresh rates), or `grim -c` fallback. X11 sources are listed only in X11 sessions: under Wayland `DISPLAY` is rootless XWayland, whose root window cannot be read (`XGetImage` → `BadMatch`).
  - Windows: DXGI Desktop Duplication (`csrc/mumina_dxgi.cpp`, `csrc/mumina_d3d11*.cpp`) handing out `GpuSurface::D3d11` textures with GPU pointer compositing and device-lost recovery, falling back to GDI (with cursor via `GetCursorInfo`/`DrawIconEx`) at runtime.
  - Android uses a consent-gated `MediaProjection` held by the setup dialog. A separate foreground service starts after consent and before authorization. The first capture poll after Start creates one virtual display. Rotation resizes that display and swaps its RGBA `ImageReader` surface. The capture thread copies rows through a direct JNI buffer (up to 1920 × 1080 in either orientation) for the existing MediaCodec H.264 encoder. Closing setup, stopping the share or revoking permission releases the display, projection and service.
  - Cameras use the same single presenter track and watch controls. Linux negotiates V4L2 streaming formats and frame intervals directly. It decodes packed and planar pixels or UVC MJPEG in process, Windows uses Media Foundation, and Android passes NV21 previews through a JNI bridge for rotation and conversion in `mumina-video` (`phone_camera`), which can also composite the rear and front cameras into one picture where the phone streams both at once. Camera shares leave voice controls and saved screen audio preferences unchanged.
  - Capture runs on a dedicated OS thread feeding a newest-wins frame slot. Every backend draws the visible pointer into the picture.
- **Setup (`mumina-client-core::share`, `controller/share_desk.rs`):** The Share Screen dialog only renders `ShareSetup` and sends intents. Screens and windows cannot be shared before the setup is complete; cameras start at 1080p and 30 fps without it.
  - `upload_test` measures the upload to the server (`measure` decides, without I/O or a clock, so it runs against simulated links). Rates double from 1 to at most 64 Mbit/s. A rate just below the limit is then held for 2.6 s, and only a held rate counts.
  - A result is reused for 7 days for the same server and network (`upload_tests.toml`). `route` identifies the network by a hash, never by a name or an address. Where the network cannot be identified, the result lasts as long as the connection.
  - `device` opens the source and times the encoder with it. `eligible` offers the pairs of the table in `quality` that fit into 60 % of the measured upload, the server's limit, the source, and what the encoder sustains with 20 % to spare.
- **Encode (`mumina-video::screen_encoder`, dedicated OS thread):** H.264 only, hardware first (NVENC/AMF/QSV/VA-API/MF on desktop; NDK `MediaCodec` for Android screens and cameras), then software (x264/OpenH264). `open` fails when none works, and nothing is announced then. Direct GPU surfaces (`DmaBuf` via VA-API/GL, `D3d11` via D3D11 Video Processor into FFmpeg) avoid CPU staging and scaling when supported, falling back cleanly to CPU memory otherwise. Keyframes come every 2 s and live bitrate updates adjust without reopening where supported.
  - Desktop FFmpeg is loaded at runtime by the C++ shim in `csrc/` (never linked). Search order: `MUMINA_FFMPEG_LIB_DIR`, the bundled `ffmpeg/` resource dir, then the OS path.
- **Send (`mumina-client-core::video::sender`):**
  - `Pacer` books every byte of a share. No rolling second exceeds the budget, at most 175 ms of it leave at once, and part of it stays free for the sound.
  - When the queue is behind, pictures are skipped *before* they are encoded, so no reference is ever missing. A picture that would arrive too late is dropped together with everything up to the next keyframe.
  - `Adaptation` follows `VideoUplinkReport`. The time that pictures waited for our own budget is subtracted first. Under pressure it trims the bitrate of the open encoder, then lowers the resolution, then the frame rate. It goes back up in steps after 15 to 20 healthy seconds, and undoes a step that brings the queue back. Encoder overload is tracked apart from the network.
  - `share_monitor` looks at the route every 3 s. On another network the share pauses. It goes on with the stored result for that network, or ends and asks for a test.
  - `MUMINA_SHARE_VIDEO_KBPS` fixes the video bitrate for benchmarks, within the budget. It is not a setting.
- **Receive (`mumina-client-core::video::VideoSinkHub`) & GPU Display (`apps/desktop/src/video_gl`):**
  - One sink per presenter. Each sink validates the chain (sequence contiguity plus keyframe entry) and ignores older streams and generations.
  - A decoder thread per sink decodes in order (FFmpeg hardware/software on desktop; NDK `MediaCodec` hardware-first with `AvcCodecs.java` capability checks, shared session slots, background suspension via `nativeVisible`, and FFmpeg software fallback on Android). When pictures wait longer than 350 ms for it, it goes on at the next keyframe. Hardware decoding falls back to software.
  - `apps/desktop/src/video_gl` draws decoded pictures inside Slint's OpenGL context via `set_rendering_notifier`: direct GPU texture import (`EGL_EXT_image_dma_buf_import` on Linux, `WGL_NV_DX_interop2` with first-frame readback verification on Windows, `EGL_ANDROID_image_native_buffer` + native sync fences on Android), falling back to PBO-staged NV12 BT.709 shaders and then CPU RGBA. Output textures match each tile's physical viewport size, and `AfterRendering` reports presented frame counters (`VideoSinkHub::report_presented`).
  - A sink resyncs when the queueing delay exceeds 900 ms. It requests keyframes only while the UI is actively pulling, and none at all during a lasting problem, so that a slow viewer does not cost the others quality.
  - `VideoStreamTelemetry.problem` says why a share plays badly *here*: not supported, decoder too slow, or download too slow. The viewer shows the reason with Try Again and Stop Watching actions.
### 6.4.1 Screen-Share Sound (see `docs/adr/0005-screen-share-audio.md`)
- **Capture (`mumina-audio::share_audio`):**
  - Windows: WASAPI *process loopback* (`ActivateAudioInterfaceAsync("VAD\Process_Loopback")`) in **exclude** mode on Mumina's own process tree, so viewers hear all system sound except Mumina (no voice echo). The C++ shim lives in `crates/mumina-audio/csrc/mumina_loopback.cpp`; it needs Windows 10 2004 or newer.
  - Linux uses a runtime-loaded PipeWire registry and stream. Non-lingering links follow all foreign playback streams or a selected application. Node and client metadata identify the owning process. A lock-free stereo ring and nonblocking eventfd carry samples from the real-time callback to the encoder thread.
  - Android 10+ uses the same projection for `AudioPlaybackCapture`. The share worker reads 48 kHz stereo float PCM from `AudioRecord`. Only eligible media, game and unknown usages pass the filter, with Mumina’s UID excluded. Apps can opt out.
  - `SyntheticShareAudio` (a tone) serves headless tests.
- **Send (`mumina-client-core::video::share_audio_tx`):** a dedicated `mumina-share-audio-enc` OS thread encodes 40 ms stereo Opus (`Application::Audio`, 128 kbps) and queues packets for the share's sound task, which has a `ShareAudio` stream of its own. A packet that finds no room in the budget within 120 ms is dropped and counted.
- **Receive (`share_audio_rx`):** one `mumina-share-audio-play` OS thread per watched presenter decodes and feeds its own RT-safe `MediaAudioOutput` stream. A 60 ms cushion follows each underrun, and queued audio beyond 300 ms is skipped. `AvSync` compares when pictures and sound with the same timestamp are shown and heard, and adds silence or skips packets when they are more than 45 ms apart. Per-presenter volume (0–200 %) and mute live in the viewer tile; deafen silences shared sound too.
- **Settings:** `screen_share_audio` (default on) and `screen_share_audio_app` (last Linux app, empty for all sound except Mumina). If capture cannot open, the share starts without sound and the UI shows a notice.

### 6.5 Bot Voice & Stereo Music I/O (`mumina-bot`, see `docs/adr/0006-stereo-bot-audio-and-music-bot.md`)
- **No audio devices:** bots have none, so `cpal` is never opened.
- **Hearing:** incoming voice datagrams go to a dedicated `mumina-bot-voice-rx` OS thread. It keeps one Opus decoder per speaker, decodes in arrival order (late or duplicate packets are dropped) and emits `BotEvent::Voice` (48 kHz mono PCM) and `BotEvent::VoiceEnded`.
- **Speaking & stereo music:** `mumina-bot-voice-tx` encodes either 48 kHz mono VoIP Opus (`BotAudioMode::VoiceMono`) or 48 kHz stereo Music Opus (`BotAudioMode::MusicStereo`, `Application::Audio`, `Signal::Music`, 32–256 kbps, 20 ms frames, DTX off) paced against a deadline clock. Supports incremental file streaming (`Bot::start_track`), pause/resume, seek, and click-free real-time volume ramping.
- **Audio files:** WAV is parsed/streamed in pure Rust. Other formats (WebM/Opus, M4A/AAC, MP3, FLAC, Ogg, AIFF, MP4/MKV) are decoded through the runtime-loaded FFmpeg `MediaDecoder` (`AudioTrackStream`).
- **Other languages (`mumina-bot-bridge`):** a binary in `crates/mumina-bot` (`bridge` module) that serves one connected `Bot` to its parent process over line-delimited JSON on stdin/stdout (typed `BridgeEvent` / `BridgeCommand`, base64 48 kHz mono s16le PCM, protocol version 1; see `docs/BOTS.md` §5). Late voice is dropped when the parent is slow; chat/channel commands run in order on one worker; speech control is immediate. Used by the Python Mumina Butler fork of Mumble-Butler.
- **Music bot (`mumina-music-bot`):** dedicated binary in `crates/mumina-bot` pairing `BotAudioMode::MusicStereo` with `yt-dlp` (direct subprocess, URL-validated, no shell), a persistent SQLite + disk song cache (`cache.db` + `tracks/`), coalesced downloads with next-track pre-fetching, and playlist chat commands.
- **Music player panel (ADR 0012):** the music bot publishes a `MusicPanel` over `StreamKind::BotPanel` and answers typed `MusicRequest`s through the same handlers as its chat commands. It keeps `play_history` (≤ 5,000 rows), `playlists` (≤ 1,500, unique case-insensitive names, each filed as a handmade playlist, an album or a discography of an artist) and `playlist_items` (≤ 10,000 per list, source URL + metadata) in `cache.db`, plus the links and channels imports came from so it can list an artist's new releases. Artists, releases and songs are looked up on YouTube Music (`music/youtube_music.rs`), videos on YouTube with `yt-dlp`, which also plays both. The queue is stored in `queue_items` within a second of a change and restored at startup, stopped at its current song. The client shows a now-playing bar and the music player, below.
- **Music player UI (`apps/desktop/src/music`, `ui/music_*.slint`):** one `MusicView`, shown as a page or in `MusicWindow`, with a separate touch layout. The desktop has a nav rail, a pane and a player deck; touch has tabs, a mini player and a now-playing page.
  - *Playlists* shows only `MusicPlaylistKind::Playlist`. Albums and discographies are grouped by artist, ignoring case and " - Topic", and listed as albums, EPs and singles with the newest first. Kinds, years, album covers and artist pictures come from YouTube Music; the bot looks up each artist in the library in the background and again every 30 days (`artist_info` in `cache.db`).
  - `SongList` is virtualized and computes row positions. Its `TouchArea` belongs to the list and not the rows, so a drag survives edge scrolling and panel updates.
  - `QueueTracks` holds every queue id and fills in details page by page: queues up to 1,000 songs are read whole, longer ones as they are viewed or searched. Moves show at once and are undone if the bot refuses them.
  - Covers are requested only for what is on screen (128 px rows, 256 px cards, 512 px large art).
  - The search box covers the bot's own library and queue. YouTube Music (songs, artists, albums) and YouTube (videos) are searched only on explicit request, each on a page of its own.
  - Volume is sent at most ten times a second plus the final value, and panel echoes are ignored during and shortly after a change.
  - UI tests drive the real player headless against a fake bot (`music/testing.rs`, `fit/music/`).

### 6.6 Chat Attachment Playback (native, see `docs/adr/0003-native-attachment-playback.md`)

Attachments are played with the FFmpeg libraries Mumina already bundles, so playback never depends on OS codecs:

- **Decode (`mumina-video::media`):** `MediaDecoder` wraps `csrc/mumina_media.cpp`, which `dlopen`s libavformat + libswresample (alongside avcodec/avutil/swscale) and demuxes from the decrypted in-memory buffer through a custom `AVIOContext` (plaintext never touches disk). Demuxers are whitelisted (MP4/MOV/M4A, Matroska/WebM, Ogg, MP3, FLAC, AAC, AIFF, AVI, FLV, MPEG-TS/PS, WAV, Y4M). The file and live decoders share device selection, GPU export and scaling. Desktop playback follows `video_hardware_decode` and can export 8-bit VA-API and D3D11 pictures. Other pictures use aspect-fit NV12, I420 or RGBA. Android files use bundled FFmpeg software decoding. Audio is interleaved stereo at the device rate.
- **Audio (`mumina-audio::media_output`):** `MediaAudioOutput` is a separate `cpal` output stream fed from a pre-allocated SPSC ring; the RT callback only pops samples and bumps atomics. Frames actually played are the master clock.
- **Session (`mumina-client-core::media_player`):** `MediaPlayerHub` runs one dedicated OS decode thread per player (≤ 4 open). The clock is audio-driven and falls back to a wall clock when there is no audio, the device fails, or audio is missing within the queue hard caps. Seeking reopens the audio stream, and so does losing the device, as soon as one opens again. Players nobody polls for 30 s shut down.
- **Editing before sending** (see `docs/adr/0026-photo-and-video-editor.md`): `mumina-photo` holds the photo editor's steps and removes hidden data (`client-core::hidden_data`, setting `remove_hidden_data`, on by default). `mumina-video::convert` (`csrc/mumina_convert*.cpp`) cuts and converts videos: `plan` chooses sizes and bitrates and predicts the file size, `working_encoders` tests hardware HEVC, hardware H.264 and software. `client-core::video_edit` runs one conversion at a time in the background and stores results in the cache folder `outgoing/` (`scratch.rs`). In `apps/desktop`, `staged.rs` keeps each attachment's original and edit, and `photo_editor.rs` / `video_editor.rs` map them onto Slint. Their bar, tool buttons and shortcut list are shared (`ui/editor_kit.slint`, `editors.rs`).
- **UI** uses a shared `MediaPump` in `apps/desktop/src/media_pump.rs` for chat attachments, watch parties and Files. A blocking worker feeds the window’s `VideoGl` with surfaces or NV12, falling back to RGBA for software rendering. Each player queues at most four surfaces. Docking Files moves the feed and repaints the last frame in the destination context. A Slint timer refreshes playback status every 250 ms.

## 7. Server Persistence & "Slight" Encryption at Rest

The server stores persistent state under a single data directory (`data_dir`, e.g., `/var/lib/mumina`):

```text
/var/lib/mumina/
├── mumina-server.toml   # Operator config (port, limits, invites by members, arcade)
├── server.crt           # TLS cert (auto-generated self-signed or operator-provided)
├── server.key.pem       # TLS private key (0600)
├── storage.key          # 256-bit random master key for at-rest AEAD (0600), OR derived via env passphrase
├── mumina.db            # SQLite database (WAL mode)
├── media/               # Encrypted media blobs (<uuid>.enc)
├── arcade/              # Games of the arcade (<id>.mgame, .mgame.off when turned off)
├── backups/             # Database, keys and config, one folder per backup (0700)
└── update/request       # What the server asks of mumina-update (§9)
```

- **Settings from the app** (`owner/settings.rs`) are written to `mumina-server.toml` with `toml_edit`, which keeps comments. Settings that need a restart are reported as pending until then.
- **RAM caches** (`store/caches.rs`): decrypted messages, files, previews and SQLite's page cache share `[memory] total_mb` (default 128 MB), or have limits of their own. They hold copies only and can be resized while the server runs.
- **Backups** (`owner/backup.rs`) copy the database with `VACUUM INTO` while the server runs, plus the keys and the config. `media/` is not included. `[backups]` sets how often and how many are kept.
- **`server_usage`** has one row per hour (bytes in and out, voice seconds, most people at once) and is kept for 400 days. **`server_changes`** is the change log: who changed what, the newest 5,000 entries. Neither says anything about a person's voice time.
- **Unlisted uploads** (`store/cleanup.rs`) are attachments older than a day that no live message and no library entry shows. Uploads of bots are left out. A SuperUser can list and delete them.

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
  - An upload reserves its full declared size against the quota until it commits, fails, is cancelled or expires after 30 idle minutes, so parallel uploads cannot overbook it. Staging files are named `media/.uploads/<id>.<bytes>.enc.part`, which lets `mumina-server storage` read reservations without opening the store.
- **Shared Files library (ADR 0010, ADR 0023):**
  - The native browser keeps selection and confirmation targets by media ID. It binds uploads to the open folder when queued and runs one upload and one download concurrently through client-core. Each attempt owns its own progress, pause and cancellation state. Bulk removal uses individual server requests and stops on the first failure.
  - Desktop layout choices (view, sort, thumbnail size and pane/column widths) live in the user config directory in `files-layout.json`. Search, transfer and recent access history stay in memory. Only server JPEG previews are cached under the user cache directory in `files/` (`src/thumb_cache.rs`, shared with chat video previews), keyed by server and media ID and trimmed to 64 MiB. Browsing never fetches originals to generate missing previews.
  - `attachments.library` (0/1) marks files published to the library. The uploader's bot badge comes from the account's role. Indexes: `idx_messages_attachment_id`, `idx_attachments_created`, `idx_attachments_blob_id`, `idx_attachments_sha256`. Columns and `media_blobs` are added by idempotent migrations (`store/library.rs`, `store/blobs.rs`).
  - `folders` holds channel, parent, creator, creation time and the encrypted name (AAD `mumina/folder/1` + ID). `attachments.folder_id` is `NULL` at a channel's top level. Names are unique within a place, ignoring case. The rules live in `store/folders.rs`, which loads the tree for each change.
  - A file is listed while it is in the library or a live message carries it. A rename re-encrypts the stored filename and is allowed for library files only. `Remove` with `from_chat` (`store/posted_files.rs`) also takes the file out of the messages that carry it, and deletes those with nothing left in them.
  - Removing a file from the library clears `library` when a chat message still carries it. Otherwise it deletes the `attachments` row and deletes the physical `<blob_id>.enc` file only when no other attachment references that blob. Attachments of deleted messages are kept, as before, because bots reuse `media_id`s.
- **Race circuits** use the `race_tracks` table. Name and creator public key are catalog metadata. The server encrypts the validated CBOR circuit with a fresh XChaCha20-Poly1305 nonce and associated data binding the `mumina/track/1` domain, creator and name. Anyone authenticated may load a circuit. Only its creator may replace or delete it. The catalog holds up to 128 tracks.
- **Arcade:** `arcade_saves` has what games save, as they gave it, per game and key. It is not encrypted. The tables of the former built-in games (`chickens`, `race_tracks`, `draw_word_lists`) stay as they were and are only read, once.
- **Media Safety:** Enforce configurable `max_upload_bytes` (default `5 GiB`) and total deduplicated `max_media_storage_bytes` (default `100 GiB`), sanitize filenames, never execute uploaded content, and decode images in the client with the pure-Rust `image` crate (bounded dimensions) and save files only to the user's Downloads folder. Each download has its own temporary file and is published under a free name without overwriting another file. The web gateway sends attachment types a browser could execute as sandboxed downloads and serves the PWA's own assets with `no-cache`, so a server update reaches browsers on the next load.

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
  - Floating **watch party window** (bots & watch parties, §4.4): when the current voice channel has a party, a small draggable Aero window shows the controller-synced native player. Its play, pause and seek controls drive the party for everyone; volume and "Leave" are local. A collapsed "Join" pill remains after leaving. Channels with a party show a party badge, playable chat attachments offer **Watch together**, and bot peers and bot chat messages carry a bot badge.
  - **Badges** (`ui/widgets_badge.slint`, emblems in `ui/icons/badges/`): what someone is (SuperUser, admin, bot) and how they are (muted, deafened, banned, live, ...). `small` is the coloured emblem alone, for the member tree and phones; the full one adds the word. The menu of a person shows the full ones.
  - **Pages and detachable windows** (`src/pages.rs`): Music and Files open as a page over the main window (`Store.page`; `MusicView` / `FilesView` with `embedded: true` and a `PageHeader`). Back or Esc closes the view's top-most dialog via its state global's `escape()` function, else leaves the page. The mouse back button does that too, but in Files it first goes back through the folders. The mouse forward button undoes it step by step (`music/window/way.rs`, the history in `files/browser.rs`), up to opening the page again. Both work in detached windows, and neither does anything while it is the PTT button. *Detach* moves the view into its own frameless window (`MusicWindow` / `FilesWindow`, which wrap the same view), and the dock button in that window's title bar brings it back. Each Slint window holds its own copy of a global, so `pages::Host<W>` hands the Rust side whichever copy is on screen, and moving a view copies every `in`/`in-out` property across with functions `build.rs` generates from the `.slint` declarations. Leaving the Files page keeps transfers running.
  - **Arcade** (`src/arcade/`, feature `arcade`, §4.5): a page of the main window with the games of the server, their rooms, and a dialog to open a room and post an invite. Its button counts what waits for you. Without the feature the button is hidden, and invite cards say that this version has no games.
  - **Files** (§4.3 `Files`): `FilesView` in `ui/files*.slint`, driven by `src/files/`, opened from the chat header's *Files* button. It browses the whole server's shared files:
    - places: *All files* (channels and the newest files), *My uploads*, *Opened recently*, and a tree of channels with nested folders (`tree.rs`), with *Posted in chat* for files that are only attached to messages
    - a path to click, back/forward/up, search below the open folder, type filters, sorting, and a thumbnail grid or list whose positions are computed, so only visible items exist (`files_grid.slint`)
    - several selected items (Ctrl, Shift, arrow keys, or a long press on touch), one context menu for files and folders, dragging onto folders, a Move dialog and undo (`moving.rs`), and folder dialogs (`folders.rs`)
    - upload and download of whole folders with their structure (`transfers.rs`)
    - a details pane (`files_details.slint`)
    - in-window media playback and image viewing (`ui/files_viewer.slint`, `src/files/player.rs`): videos play in an in-window theater overlay, audio plays in a docked bottom player bar, and images open in an in-window zoom/pan lightbox with Prev/Next navigation—all streaming chunked media inside `FilesWindow` without jumping back to chat
    - actions: chunked upload with live progress/speed, pause/resume, cancel, live upload/download speed limiters (also in Settings → Network) & instant deduplication feedback, play/view in-window, **Play for everyone** (synchronized voice-channel watch party), **Go to message** (switches chat channel, fetches a window around the message, highlights & scrolls to the message), chunked save to Downloads with progress/pause/resume/cancel, post to chat, publish a chat file to the library, rename and remove
    - image and video thumbnails are downloaded lazily, a few at a time, into a bounded cache (`src/thumbs.rs`)
  - Main right pane: Selected channel's persistent text chat (timestamps, sender nickname + tooltip fingerprint, inline image and video thumbnails, native attachment player for video/audio (§6.6), clickable media attachment cards, drag-and-drop / clipboard paste upload with preview tiles above the input (pictures and the first non-black frame of local videos, decoded off the UI thread in `src/staged.rs`; clipboard rules in `mumina-client-core/src/clipboard.rs`: copied files all attach, a screenshot becomes a PNG, and text wins over a picture of it, as Office copies), `@name` completion from online peers and recent senders (`src/chat/mentions.rs`; Up/Down, Tab/Enter, Esc), multi-line input box). Chat and Shared Files request server-generated JPEGs for visible videos. The server generates them once from stored attachments up to 32 MiB and keeps them encrypted in `media_thumbnails` (plus a bounded in-memory cache); the client caches the JPEGs on disk. Inline images and video thumbnails load for visible rows only, three at a time, into a 24 MiB decoded cache. Changes update single rows, with a full render as the fallback. While you are scrolled up or viewing search results or pins, a jump-to-latest pill reads "N new messages".

### Settings Page: Basic vs. Exhaustive Advanced Mode
Backed by a single typed `ClientSettings` struct in `mumina-client-core` (serialized as TOML in OS config dir) so UI forms never drift from engine capabilities. `ClientSettings::load_or_default()` reads TOML, upgrades settings from older versions, sets `schema_version` to 9 (retaining valid screen-share quality preferences and audio choices while retiring manual video bitrates, codec choice, and JPEG options) and sanitizes the result. Explicit values within the supported ranges survive loading, including older voice bitrate and keepalive defaults.

The dialog batches edits over 60 ms and serializes saves. Each edit updates only changed fields against the latest controller settings. Closing flushes pending edits. Audio restarts create a fresh sender route for the current channel and keep the previous route disabled. Mute, deafen and microphone monitoring are configured before the audio workers start. Rebinding push-to-talk clears the old key state and release delay. Automatic reconnect restores mute and deafen on the server. Connection parameters apply on the next connection.

Changing the output device reopens each watched screen share’s audio on its next packet. Active attachment and watch-party players reopen output on the decode thread and refill from the current playhead, preserving volume and pause state. If the device rate changes, stereo resampling adapts the decoder’s fixed rate to the new audio clock.

- **Basic Mode (Default):**
  - **Server emoji** lets connected members upload unlimited shared 64 × 64 emoji per server (no premade emojis). Static images are scaled to a 64 × 64 transparent square; GIFs and videos (up to 2 min) are converted server-side to animated 64 × 64 emojis up to 5 s (skipping frames when longer than 5 s) and the original video is deleted. Emojis are searchable in chat (picker + `:shortcode` autocomplete) and scale to fit each chat context. The creator or an administrator can replace or remove an emoji. Removal also clears its reactions.
  - Server bookmarks. There is nothing secret to remember: a known server is joined with the device key. The settings file is written `0600` on Unix (per-user `%APPDATA%` on Windows), and invite tokens and pairing codes are masked in diagnostic bundles.
  - **Account & Devices** (display name, device label, linking a new device, revoking devices) and **Members & Invites** (for admins; members only see invite creation where it is allowed): `src/account.rs`, `src/account/`, `ui/settings_{account,members}.slint`. Admins act on people who are online from the member tree and the chat: `src/moderation.rs`, `ui/moderation.slint`. The web client has the same actions in `apps/web/js/admin.js`.
  - Input & Output audio devices + Input/Output volume sliders
  - Voice normalization toggle (`voice_normalization_enabled`, on by default): evens out how loud each peer sounds
  - Voice mode: Push-to-Talk (+ keybind capture) vs. Voice Activation (+ single sensitivity slider + **VAD threshold helper**)
  - Echo Cancellation: On / Off
  - Noise Suppression: On / Off (DPDFNet) + "Automatically download the noise-cancellation model" (`auto_install_models`)
  - On Linux and Windows, **Settings → General** offers `minimize_to_tray` and `close_to_tray`, both off by default. A native StatusNotifierItem or Windows tray icon offers Show and Quit. Without an available tray the window minimizes or exits normally. Launch at login uses the per-user XDG autostart entry (the AppImage path when packaged) or Windows Run value as its source of truth.
  - **Voice shortcuts** in General bind `mute_hotkey`, `deafen_hotkey` and `mute_bots_hotkey` to single keys or mouse side buttons. Empty bindings are disabled. Reuse a key to toggle several actions together. The voice ticker samples one global listener per distinct key, with a focused fallback. The bot switch also appears on the self menu. It filters voice from authenticated bot sessions locally, including newcomers, without changing individual preferences or other listeners. It resets on manual disconnect.
  - Desktop notifications and local sound cues. `sound_cues` enables playback. Dial-Up supplies the bundled clips. Schema 9 ignores the retired `classic_sounds` preference and keeps custom packs and individual overrides. **Settings → Sounds** (ADR 0015) lists every cue with on/off, volume, preview, record, import and reset. `sounds` maps a cue to its `SoundPref` and `sound_pack` names the active pack. A cue plays your own file from the config directory’s `sounds/` folder, else the active pack’s, else the bundled one.
  - Watch party volume (`watch_party_volume_pct`, 0–100, default 20): set from the party panel's slider and remembered across parties and restarts
  - Prominent **"Advanced Mode"** checkbox in settings footer/header
- **Server** (SuperUsers only, desktop and Android; `src/server/`, `ui/server*.slint`): Overview with problems, Settings, Memory, Storage, Statistics, Backups, Updates, Music Bot and Changes. Edits are a draft until they are saved. A draft survives a reconnect, and is refused if someone else saved in between.
- **Advanced Mode (Unlocked):**
  - **Audio I/O:** Sample rate preference, buffer size (ms), exclusive vs. shared mode (WASAPI), loopback self-test with live RMS/peak meter (pre- and post-DPDFNet), soft limiter toggle, voice normalization target (`voice_normalization_target_dbfs`, −30…−12 dBFS, default −20) and max boost (`voice_normalization_max_boost_db`, 0…30 dB, default 18).
  - **Noise Suppression (DPDFNet):** Backend (`fast-dpdfnet` / ONNX / Bypass), model selection (`dpdfnet2_48khz_hr`, `dpdfnet8_48khz_hr`, `16khz`), attenuation limit (dB), wet/dry mix, live inference ms readout.
  - **Voice Activation (VAD) & PTT:** VAD threshold helper, open threshold (dB), close threshold (dB) hysteresis, hold time (ms), release ramp (ms), PTT release delay (ms), Linux Wayland portal vs. evdev selector.
  - **VAD Threshold Helper** (Audio and VAD & PTT tabs): a live post-DPDFNet level meter (the VAD's input signal) with the open threshold marked on it, next to the raw mic level, plus sliders for open/close thresholds, hold and release. **Calibrate VAD...** samples 3 s of silence and then 4 s of speech; `mumina_client_core::suggest_vad_thresholds` derives the thresholds from the noise p90 / speech p75 levels, and **Apply Suggestion** applies and saves them immediately. The helper uses a silent mic monitor (`ClientController::set_mic_test`), so it never plays the mic through speakers. Mic self-test audio is never transmitted to the channel.
  - **Opus & Jitter Buffer:** Frame duration (`10 / 20 / 40 ms`), bitrate (`16–128 kbps`, default 128), CBR vs. VBR, In-band FEC toggle, expected packet loss %, DTX toggle, jitter buffer min/max (ms; the delay in between adapts per sender), soft limiter toggle. The Opus settings only affect what *this* client sends. Receivers read each packet's duration from its Opus TOC and buffer decoded audio per sender, so peers may use different frame durations. A jitter buffer that sees a sender's sequence numbers restart (because the peer's audio engine restarted after a settings change) resynchronises instead of dropping the new stream as late.
  - **Network & Telemetry:** QUIC keepalive, max datagram size, reconnect backoff, live stats overlay (RTT, jitter, packet loss %, tx/rx kbps, active talkers, oversized and failed voice packets, local queue drops, playback depth and underruns).
  - **Identity & Security:** Ed25519 fingerprint viewer, export/import `identity.key`, TOFU pinned server certificate manager (view/revoke).
  - **Diagnostics & Logs:** Log level (`error/warn/info/debug/trace`), open log folder, export diagnostic bundle (redacted).

---

## 9. Self-Hosting & Deployment

- **Server (`mumina-server`):**
  - Target: Linux (`x86_64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu`).
  - First run: `mumina-server init --data-dir /var/lib/mumina` generates the TLS cert, `storage.key` and database, and prints a one-time invite for the first admin. It refuses to run on a directory that is already set up.
  - Runtime: `mumina-server run --config /var/lib/mumina/mumina-server.toml`.
  - Storage: `mumina-server storage --config <file>` reports quota, stored, reserved, staged and unlisted bytes plus free disk space. It is read-only, safe beside a running server, and never deletes anything.
  - Ships with a hardened `deploy/mumina-server.service` systemd unit and a minimal `deploy/Dockerfile`.
- **Server & bot auto-updates (`mumina-update`, see `docs/adr/0008-server-and-bot-auto-updates.md`):**
  - Both Linux bundles carry `mumina-update`, a `VERSION` file and `deploy/mumina-update.{service,timer,path}`. The timer runs it as root every 15 minutes; it is enabled by the documented install, and `systemctl disable --now mumina-update.timer` turns it off.
  - It reads the latest non-pre-release version from the release's `latest.json`, downloads `mumina-{server,bot}-linux-<arch>.tar.gz` + `.sig`, and verifies the Minisign signature (trusted comment must name the asset) against the release key compiled in (`RELEASE_PUBKEY`, overridable at build time with `MUMINA_UPDATE_PUBKEY`; the desktop updater uses the same key). CI signs the tarballs with `tauri signer sign`, used only as a Minisign tool.
  - Install layout: `/opt/mumina-{server,bot}` is a symlink into `/opt/mumina-{server,bot}-releases/<version>/`. The bundle's `VERSION` must equal the requested version (no replay of older signed bundles); only regular files and directories under the bundle's top directory are unpacked. A manually unpacked directory is migrated into the releases directory on the first update.
  - **When:** a running server decides (`[updates] mode`): once nobody has been in voice for two minutes, or only when a SuperUser asks. It writes a number and `none`, `check` or `install` to `<data_dir>/update/request`, and reads the outcome from `/var/lib/mumina-update/status.json`. `mumina-update.path` starts the updater when the request changes. Without such a server, updates install as soon as the timer finds them.
  - Installs: running units (`mumina-server.service`; `mumina-bot.service`, `mumina-music-bot.service`) are `try-restart`ed and must stay active with `NRestarts = 0` for 10 s, else the symlink flips back, the units restart on the old release and the version is recorded as bad in `/var/lib/mumina-update/state.json`. The current and previous releases are kept.
  - **Protocol-bump coordination:** `ServerHello` keeps its shape across protocol versions, so a client always learns the server's version. Clients return `ClientError::ProtocolMismatch`; bots exit with status 75 (`EXIT_SERVER_NEWER`) when the server is newer, and their units' `ExecStopPost=+…` starts `mumina-update.service` right away. The desktop sets `ClientSnapshot.server_requires_update` and runs an update check.
  - Firewall requirement: **Open 1 port: `7474/udp`.**
- **Client (`apps/desktop`):**
  - Built with `cargo build --release -p mumina-desktop`, then packaged by `apps/desktop/packaging/` (see `docs/DEPLOYMENT.md` §7).
  - Windows: NSIS `.exe` only (per-user install, no admin rights, `installer.nsi`).
  - Linux: `.AppImage` only (the single supported Linux client package, `build-appimage.sh`). Bundled resources live in `usr/lib/Mumina`, and `libopus` is shipped beside the binary.
  - **What’s New** uses the running version, the last version launched and a compact plain-text summary cached from `latest.json` after verification. Release builds also embed the matching Markdown from `docs/release-notes` for offline upgrades through other install paths. Fresh installations, failed installs and rollbacks do not trigger the dialog. Reopen it from General.
  - Self-update (`src/updater.rs`): reads the GitHub release's `latest.json` (platforms `linux-x86_64`, `linux-aarch64`, `windows-x86_64`, `android-aarch64`), downloads the asset, and verifies its Minisign `.sig` with `mumina_update::Verifier::release()`; the trusted comment must name the file, and the name the release's version. Only then does it disconnect cleanly and either swap the running AppImage (`$APPIMAGE`, atomic rename in the same folder) and restart it, or run the installer with `/S /UPDATE`. On Android it hands the verified APK to the system installer instead (the user confirms; Android checks the signing key).
  - Delta updates (`mumina_update::client`, `mumina-delta`, see `docs/adr/0024-delta-updates.md`): each platform in `latest.json` may list `deltas` (`from`, `url`, `size`, `signature`), signed patches from the last 5 stable releases. With one for the installed version, only the patch is downloaded, checked and applied to the installed AppImage, APK or `Mumina.exe`; any failure falls back to the full download. A patched AppImage or APK is byte for byte the released file and passes the same signature check. On Windows the new `Mumina.exe` is swapped in without the installer; the old one is renamed to `Mumina.exe.old` and deleted at the next start. Release CI makes the patches with `scripts/make_deltas.py` and keeps them in the rolling `deltas` pre-release.
- **Android client (`apps/android`, see `docs/adr/0013-android-client.md`):**
  - The same Slint client in a `NativeActivity` (arm64-v8a, Android 8+). `apps/android/build-apk.sh` builds the `.so` with the NDK (r30 or newer), a static Opus, the Java glue (`javac` + `d8`), resources (`aapt2`), 16 KiB-aligned uncompressed native libraries, and signs with `apksigner`. No Gradle.
  - Bundles ONNX Runtime (official `onnxruntime-android` AAR, SHA-256 pinned), the default DPDFNet weights as assets, and LGPL FFmpeg 9.1 built from the signed source tarball by `apps/android/build-ffmpeg.sh` (decoders/demuxers for media playback and software H.264 fallback, and MediaCodec encoders, AAC and the MP4 writer for the video editor). Live H.264 screen-share decoding and camera encoding use Android's hardware `MediaCodec` (NDK) with `HardwareBuffer` → GLES external textures.
  - `CameraActivity` takes photos and videos for the chat inside the app (Camera2 and `MediaRecorder`, ADR 0026). The file comes back like a picked one.
  - While connected a foreground service (`microphone|mediaPlayback`) with wake and Wi-Fi locks keeps voice running with the screen off. The touch layout is `Theme.touch` (one pane at a time below 720 px). Phones watch screen shares but cannot share their own screen yet.
  - The APK must always be signed with the same release key (kept outside Git); release CI publishes it only when that key is in its secrets.

