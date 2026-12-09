# AGENTS.md — Mumina Engineering & Shipping Guide

This repository (**Mumina**) is an AI-agent-built, private, self-hosted VoIP and persistent messaging application for small trusted groups (**≤10 concurrent users**).

Before writing code, read [ARCHITECTURE.md](./ARCHITECTURE.md) for the full system blueprint. This file defines the **rules, invariants, Graphify workflow, and verification gates** every agent must follow so the codebase stays maintainable and ships working software.

---

## 1. Prime Directive & Scope Discipline

1. **Ship vertical slices, not horizontal frameworks.** Follow the Milestones in `ARCHITECTURE.md` §11 in order. Never start Milestone N+1 until Milestone N builds, passes tests, and works end-to-end.
2. **Optimize for ≤10 users.** Reject enterprise bloat. Do NOT introduce:
   - Microservices, Docker-only dependencies, Redis, Postgres, or external DB servers (SQLite only).
   - Account registration systems, OAuth/OIDC, email verification, or complex RBAC.
   - Full Signal/MLS E2EE ratchets (security model is TLS 1.3 in transit + server-side AEAD at rest).
   - WebRTC (transport is single-port QUIC via `quinn`).
   - CSS frameworks (Tailwind, MUI, Chakra, shadcn) or UI animation libraries (Framer Motion, etc.).
   - Screensharing before Milestone 5 is shipped (keep `StreamKind::VideoTrack` reserved only).
3. **Keep `mumina-server` audio-blind.** The server is a pure SFU packet forwarder for voice datagrams. NEVER decode, mix, or run noise suppression on the server.
4. **No fake implementations.** Never silently stub out cryptography, TOFU verification, or DPDFNet denoising as "working" when it is a no-op. If a feature is gated (e.g., `BypassDenoiser` when model weights are absent), surface that state explicitly in types and UI.

---

## 2. Codebase Intelligence: Graphify-First Workflow

This repo uses **Graphify** (`graphify-out/graph.json`) as its structural map across Rust crates, TypeScript UI, and Markdown docs.

### Before Exploring or Refactoring
Always query the graph before doing broad directory scans or reading many files:
```bash
graphify query "how does voice datagram forwarding work"
graphify explain "DpdfNetDenoiser"
graphify affected "crates/mumina-protocol/src/lib.rs"
graphify god-nodes
```
- Use `graphify affected <file-or-symbol>` **before** changing any public struct, trait, wire message, or Tauri IPC DTO.
- Use `graphify save-result` when you uncover a non-obvious architectural invariant or dead end so future sessions inherit it.

### Keeping Graphify Fresh
- Git hooks (`graphify hook install`) refresh the graph automatically on commits.
- After structural changes (new files, modules, traits, or doc edits), run:
  ```bash
  graphify update .
  ```
- When adding/changing Cargo workspace crates or `Cargo.toml` dependencies, run:
  ```bash
  graphify extract . --code-only --cargo
  ```
- **Know Graphify's limits:** Graphify parses ASTs (Tree-sitter) + `Cargo.toml` crate edges; it does **not** evaluate Rust trait resolution, lifetimes, or proc-macros (`#[tauri::command]`). Always verify types and call sites with `cargo check` / `cargo clippy` and `tsc --noEmit`.

---

## 3. Repository Map & Strict Crate Boundaries

```text
crates/
  mumina-protocol/      Pure wire types, datagram/stream codecs, protocol version. ZERO I/O, ZERO tokio.
  mumina-crypto/        Ed25519 identity, TOFU fingerprints, XChaCha20-Poly1305 AEAD, Argon2id. ZERO net/tokio.
  mumina-audio/         cpal I/O, ringbuf, rubato, Denoiser trait (DPDFNet), VAD, Opus, jitter buffer, mixer. ZERO net/tauri.
  mumina-video/         Cross-platform screen capture (Wayland portal/PipeWire, X11, DXGI/GDI, Synthetic), runtime-loaded FFmpeg H.264 HW encode/decode shim + pure-Rust tile-delta JPEG fallback. ZERO net/tokio/tauri.
  mumina-net/           quinn QUIC client/server, rustls TOFU verifier, stream mux, datagram IO.
  mumina-server/        Linux server binary: SFU router, Mumble-style auth, SQLite + AEAD store, media blobs.
  mumina-client-core/   Headless client engine (net + audio + hotkeys + typed ClientSettings). Testable without GUI!
  mumina-bot/           Bot SDK + `mumina-bot` CLI on top of client-core: hear/speak (dedicated Opus OS threads), chat, host watch parties, `mumina-bot-bridge` (JSON lines over stdio for non-Rust bots). NO tauri.
  mumina-update/        Linux `mumina-update`: Minisign-verified self-updater for the server & bot release bundles (root systemd timer, symlinked releases, health-checked rollback). No Mumina crate deps.
apps/
  desktop/
    src-tauri/          Thin Tauri v2 bridge (IPC commands/events, tray, window). NO business logic.
    ui/                 Thin React + TypeScript + Vite + plain Win7 Aero CSS. NO net/audio/crypto/disk logic.
```

### Enforced Boundary Rules
- **Respect the DAG:** `mumina-protocol` and `mumina-crypto` are leaf crates. Never invert dependencies.
- **Headless-first testing:** Every client feature (connect, auth, join channel, send/receive voice, chat, media upload/download, settings update) MUST live in `mumina-client-core` so it can be integration-tested against `mumina-server` via `cargo test` without launching Tauri or a display server.
- **Typed IPC boundary:** `apps/desktop/src-tauri` exposes explicit typed DTOs to `apps/desktop/ui`. Never pass opaque `serde_json::Value` blobs for core state or settings.
- **No giant files:** Keep modules focused (~300–500 LOC target). Split cleanly by responsibility when a file grows beyond ~600 LOC.

---

## 4. Non-Negotiable Technical Invariants

### 4.1 Real-Time Audio Safety (`mumina-audio`)
Inside `cpal` input/output audio callbacks (real-time OS audio threads), you **MUST NEVER**:
- Allocate or deallocate heap memory (`Vec::push`, `String`, `Box`, `format!`, `Arc::new`).
- Lock a blocking mutex (`std::sync::Mutex`, `RwLock`) or wait on channels/condvars.
- Perform logging (`tracing::*`, `println!`), file I/O, or network I/O.
- Run Opus or DPDFNet inference directly inside the `cpal` callback.

Instead: transfer audio samples between `cpal` callbacks and dedicated OS DSP/mixer threads exclusively through pre-allocated lock-free SPSC ring buffers (`ringbuf`).

### 4.2 Async Runtime Hygiene (`tokio`)
Never block Tokio worker threads with CPU-heavy or synchronous operations:
- DPDFNet inference, Opus encode/decode, and resampling run on **dedicated OS audio threads** (not Tokio tasks).
- Argon2id password hashing/verification, SQLite queries (`rusqlite`), and file I/O run inside `tokio::task::spawn_blocking`.

### 4.3 DPDFNet Noise Cancellation Contract
- Always implement noise cancellation behind the `Denoiser` trait in `mumina-audio` (`BypassDenoiser`, `DpdfNetDenoiser`).
- Target [`suyash-singh101/fast-dpdfnet`](https://github.com/suyash-singh101/fast-dpdfnet) / [`Ceva-IP/DPDFNet`](https://github.com/ceva-ip/DPDFNet) streaming 48 kHz models (10 ms hop = 480 samples; default `dpdfnet2_48khz_hr`).
- Run DPDFNet **before** VAD and Opus encoding on the client.
- Keep inference budget **< 4 ms per 10 ms hop** (RTF < 0.4) on standard desktop CPUs; write a benchmark/unit test verifying latency and finite non-NaN output on synthetic PCM audio.
- **Never commit binary `.onnx` / model weight files to Git.** Track URLs and SHA-256 checksums in `models/manifest.json` and load verified weights from the OS app data directory.

### 4.4 Security & Cryptography (`mumina-crypto`)
- Use only audited RustCrypto crates (`ed25519-dalek`, `chacha20poly1305`, `argon2`, `blake3`, `rcgen`, `rustls`). Never write custom cryptographic primitives.
- Always generate nonces/keys with `OsRng`. Never reuse a nonce under the same key.
- Always bind Associated Data (AAD) for `XChaCha20-Poly1305`:
  - Chat messages: bind `channel_id`, `message_id`, `sender_pubkey`.
  - Chunked media blobs: bind `media_id`, `chunk_index`, and `is_final` flag.
- Auth challenge signatures MUST bind both the server nonce AND the server TLS certificate SHA-256 fingerprint (prevents MITM relay).
- Server MUST overwrite/validate `SenderId` on forwarded voice datagrams using the authenticated QUIC session—never trust client-claimed sender IDs.
- Never log plaintext passwords, private keys (`identity.key`, `server.key.pem`), or `storage.key`. Never commit keys, certs, or `*.db` files to Git.
- Enforce server-side upload size limits (`max_upload_bytes`), storage quotas, and safe filename sanitization.

### 4.5 Cross-Platform Client Discipline (Linux + Windows)
- `mumina-server` targets Linux; all client crates (`mumina-audio`, `mumina-client-core`, `apps/desktop`) MUST compile cleanly on both **Linux** and **Windows**.
- Isolate OS-specific code (global PTT hotkeys, WASAPI/PipeWire device quirks, config paths) behind traits with clean `#[cfg(target_os = "windows")]` and `#[cfg(target_os = "linux")]` modules.
- **Linux Wayland PTT:** Do not assume X11-only global hooks work everywhere. Support `xdg-desktop-portal` `GlobalShortcuts` (`ashpd`) on Wayland alongside X11 and optional `evdev` fallback.
- Never hardcode `/` path separators or home paths—use `std::path::PathBuf` and `directories::ProjectDirs`.

### 4.6 UI Rules (Windows 7 Aero, Strictly Zero Animations)
- **Visual Identity:** Authentic, crisp Windows 7 Aero styling (steel-blue/silver gradients, 1px dark outer border + 1px glossy inner highlight, beveled controls, inset inputs, classic status LEDs, Segoe UI / system sans-serif at `12–13px`).
- **STRICTLY ZERO ANIMATIONS:** Keep `* { transition: none !important; animation: none !important; }` in the root stylesheet. Do NOT add CSS transitions, keyframe animations, smooth scrolling, spinners with CSS animations, or animated skeletons.
- **Simple Main Screen, Exhaustive Advanced Settings:**
  - Keep the main chat + voice window compact and uncluttered.
  - Settings defaults to **Basic Mode** (devices, volume, PTT/VAD, noise cancellation toggle, bookmarks, nickname).
  - Turning on **Advanced Mode** reveals comprehensive DSP, DPDFNet, Opus, jitter buffer, VAD hysteresis, network/telemetry, identity/TOFU, and diagnostic controls—all bound directly to the typed `ClientSettings` struct in `mumina-client-core`.
- **Plain CSS only:** Use CSS custom properties (`tokens.css`) and modular plain CSS files. No Tailwind, no CSS-in-JS, no third-party component kits.

---

## 5. Development Workflow & Definition of Done

Every change MUST leave the repository in a **buildable, tested, clean** state.

### Mandatory Verification Checklist (Run Before Completing Any Task)
1. **Format & Lint (Rust):**
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   ```
2. **Tests (Rust):**
   ```bash
   cargo test --workspace
   ```
3. **Frontend Checks (once `apps/desktop/ui` exists):**
   ```bash
   npm --prefix apps/desktop/ui run typecheck
   npm --prefix apps/desktop/ui run build
   ```
4. **Graphify Sync (when code structure or docs changed):**
   ```bash
   graphify update .
   # Or, if Cargo.toml crate dependencies changed:
   graphify extract . --code-only --cargo
   ```
5. **Documentation Sync:** If you changed crate boundaries, wire protocol messages, SQLite schema, or settings schema, update `ARCHITECTURE.md` (and add a short ADR under `docs/adr/` for major architectural pivots) in the same commit.

### Commit & Change Hygiene
- Keep changes tightly scoped to one task or sub-milestone.
- Prefer real unit + loopback integration tests over mocks for `mumina-protocol`, `mumina-crypto`, `mumina-net`, `mumina-server`, and `mumina-client-core`.
- Treat compiler warnings as errors (`-D warnings`). Never silence warnings with blanket `#[allow(...)]` unless accompanied by a brief justification comment.

---

## 6. Common Agent Pitfalls (Explicitly Avoid)

| Pitfall | Correct Approach |
|---|---|
| Putting audio or QUIC logic inside `apps/desktop/src-tauri` | Put it in `mumina-audio` / `mumina-client-core`; keep `src-tauri` a thin IPC wrapper. |
| Calling `rusqlite` or `argon2` directly inside an `async fn` | Wrap in `tokio::task::spawn_blocking`. |
| Using `Mutex` or `Vec::push` inside `cpal` audio callbacks | Pre-allocate buffers and use lock-free SPSC `ringbuf`. |
| Sending voice over reliable QUIC streams | Voice ALWAYS uses QUIC unreliable datagrams (`send_datagram` / `read_datagram`). |
| Relying on `serde` untyped JSON for wire protocol or IPC | Use versioned typed structs in `mumina-protocol` (CBOR for streams, fixed binary header for voice datagrams). |
| Adding fade/hover animations "to make Win7 Aero feel polished" | Violates core spec. Zero animations everywhere. |
| Committing `*.onnx`, `*.db`, `*.key`, or `graphify-out/graph.html` bloat | Keep `.gitignore` and `.graphifyignore` respected at all times. |

---

## 7. Current Project Status & Next Milestone

- **Completed:** **Milestone 0 — Repo & Toolchain Boot**; **Milestone 1 — Headless Voice Loop** (QUIC stream/datagram framing & TOFU in `mumina-net`, Opus encode/decode + jitter buffer + soft-limited mixer + capture pipeline in `mumina-audio`, QUIC SFU server + Ed25519/Argon2id auth in `mumina-server`, headless `ClientSession` in `mumina-client-core`, and automated two-client loopback voice integration test); **Milestone 2 — Desktop Voice MVP** (RT-safe `cpal`/`ringbuf` `AudioEngine` + Catmull-Rom resampler in `mumina-audio`, `TofuProbePolicy` + `parse_cert_fingerprint`, cross-platform Linux evdev/Windows Win32 PTT hotkeys with window-focus fallback, headless `ClientController` with TOFU prompt/mismatch/pinning + live channel/peer roster + per-peer volume, thin Tauri v2 IPC/event bridge, and Win7 Aero zero-animation Desktop Voice UI); **Milestone 3 — Client-Side DPDFNet** (real `DpdfNetDenoiser` via `ort` + Vorbis STFT/ISTFT + 16 kHz `Fixed3xRateAdapter` in `mumina-audio`, verified `models/manifest.json` + streaming SHA-256 `ModelManager` in `mumina-client-core`, live pre/post DPDFNet loopback self-test in `AudioEngine`/`ClientController`/UI, and verified RTF < 0.4 release benchmark); **Milestone 4 — Encrypted Persistent Chat & Media** (SQLite WAL + `XChaCha20-Poly1305` message AEAD & per-file DEK-wrapped 64 KiB chunked media blobs in `mumina-server`, bidirectional `Chat`/`MediaUpload`/`MediaDownload` QUIC streams, headless `ClientSession`/`ClientController` chat pagination/edit/delete & streaming SHA-256-verified media transfer, thin Tauri v2 IPC commands/events, and Win7 Aero zero-animation chat UI with inline image previews, lightbox, drag-and-drop/paste, and file downloads); **Milestone 5 — Exhaustive Advanced Settings, Telemetry & Packaging** (Ed25519 key export/import in `mumina-crypto`/`mumina-client-core`, configurable QUIC keepalive/MTU in `mumina-net`, VAD release ramp + `MixerTelemetry` + audio I/O buffer/sample-rate knobs in `mumina-audio`, full `ClientSettings::sanitize()`, bounded exponential auto-reconnect with channel rejoin, rolling TX/RX kbps & live telemetry overlay, redacted diagnostic bundle export & live log-level reload in `src-tauri`, complete Advanced Mode tabs & TOFU certificate manager in `SettingsDialog`, `deploy/` systemd/Docker/TOML templates, `docs/DEPLOYMENT.md`, and `.github/workflows/release.yml`); **Milestone 6 — Screensharing** (`VideoFrame`/`VideoCodec`/`JpegTiles`/`ScreenShareInfo` & `ControlMessage` signaling in `mumina-protocol`, unidirectional `StreamKind::VideoTrack` framing in `mumina-net`, new zero-C-dep `mumina-video` crate with Linux Wayland portal/PipeWire + X11 `x11-dl` + Win32 GDI + headless `SyntheticScreenCapturer` and pure-Rust 64×64 dirty-tile JPEG encoder, video-blind opt-in SFU forwarding with bounded per-watcher drop queues and keyframe caching in `mumina-server`, dedicated capture/encode OS thread + separate video broadcast stream + end-to-end integration test in `mumina-client-core`, thin Tauri v2 commands/events, and zero-animation Win7 Aero `ScreenShareDialog`/`ScreenSharePane` `<canvas>` viewer, channel `[LIVE]` badges, context menus, and Screen Share settings tab).
- **Gameplay screen sharing (v0.1.0-alpha.4, protocol v2):**
  - Hardware H.264: NVENC/AMF/QSV/VA-API/MF encode and VA-API/D3D11VA/CUDA decode through a runtime-loaded FFmpeg C++ shim in `mumina-video`, falling back to x264/OpenH264, then JPEG tiles.
  - DXGI Desktop Duplication capture on Windows.
  - Codec-blind multi-stream SFU relay with keyframe gating, uplink-delay reports and adaptive bitrate.
  - Multi-presenter watching.
  - Pull-based `mumvid://` playback via WebCodecs or native-decode + WebGL2.
  - Releases bundle a SHA-256-pinned LGPL FFmpeg 9.1. See `docs/adr/0002-hardware-h264-video.md`.
- **Released:** `v0.1.0-alpha.1`–`v0.1.0-alpha.11` pre-releases, `v0.2.0`, `v0.3.0`, `v0.4.0`, `v0.4.1`, and **`v0.5.0`** (GitHub Releases via `.github/workflows/release.yml` on `v*` tags; Linux server bundles ship for both `x86_64` and `aarch64`, plus `x86_64` and `aarch64` bot bundles containing `mumina-bot`, `mumina-music-bot` and `mumina-bot-bridge`; desktop bundles ship a SHA-256-pinned ONNX Runtime from NuGet and signed Tauri v2 auto-updater manifests).
- **v0.1.0-alpha.5 fixes:**
  - Chat list scrolling.
  - Opt-in saved server passwords.
  - Wayland portal capture: stream parsing bug fixed.
  - X11 capture: no more `exit()` on XWayland.
  - Voice mixer tolerates peers with a different Opus frame duration.
- **v0.1.0-alpha.6 updates:**
  - Smaller 45° true-black 2×2 twill carbon fibre background and neutral Dark Aero chrome.
  - Cross-platform frameless custom Dark Aero window titlebar with caption buttons and edge/corner resize handles.
  - Global Dark Aero tooltips across all controls, settings, menus, and disabled buttons.
  - Crisp SVG icons, resizable sidebar splitter, clickable status shortcuts, welcome card, and modal keyboard flow.
  - Screen-sharing fullscreen/scaling polish and inline TOFU certificate replacement.
  - Linux ARM64 (`aarch64`) server release tarball added to CI release bundles.
- **v0.1.0-alpha.7 updates:**
  - Native chat attachment player: FFmpeg demux/decode from memory (`mumina-video::media`, `csrc/mumina_media.cpp`) and an RT-safe `cpal` output (`mumina-audio::media_output`) as the A/V master clock. A paced decode thread (`mumina-client-core::media_player`) serves `mumvid://localhost/media`, drawn by the WebGL2 I420 renderer. The WebView `<video>` is a fallback only. Release bundles add libavformat. See `docs/adr/0003-native-attachment-playback.md`.
  - Simplified Connect dialog: a single address/invite box, a saved-server list, and advanced fields under "More options".
  - Minimal welcome card ("Rustingly fast voicecoms.").
- **v0.1.0-alpha.8 — Bots & watch parties (protocol v3):**
  - `is_bot` auth flag with BOT badges, and `allow_bots` in the server config.
  - New `mumina-bot` crate: SDK + party-bot CLI with chat commands, TOFU `known_servers.txt` and reconnect. It hears decoded per-speaker PCM, speaks paced Opus, and plays WAV, or other formats via FFmpeg.
  - Media-blind per-channel watch-party clocks on the server.
  - Monotonic-clock `WatchPartyRegistry` + `plan_watch_party_sync` drift correction for the controller's native party player.
  - Tauri `start/stop/join/leave_watch_party` + `watch_party_control`.
  - Zero-animation floating `WatchPartyWindow`, PARTY and BOT badges, and a "Watch together" action on chat attachments.
  - Release CI packages `mumina-bot-linux-x86_64.tar.gz` and (on a native `ubuntu-24.04-arm` runner) `mumina-bot-linux-aarch64.tar.gz`, each with its arch's pinned FFmpeg.
  - See `docs/BOTS.md` and `docs/adr/0004-bots-and-watch-parties.md`.
- **v0.1.0-alpha.9 — Screen-share sound & chat collapse (protocol v4):**
  - `VideoCodec::Opus` share-audio frames on the VideoTrack stream, forwarded ungated by the server.
  - Windows WASAPI process loopback excluding Mumina (`mumina-audio/csrc/mumina_loopback.cpp`); Linux per-app PipeWire capture via `pw-record` + `pw-link`.
  - Per-presenter viewer volume/mute, "Share audio" option in `ScreenShareDialog` (on by default).
  - Chat images and videos can be collapsed again after opening.
  - AMF forced IDRs for screen sharing; cancellable connect with 4 s/8 s per-address timeouts. Windows ships the NSIS `.exe` only (no MSI).
  - See `docs/adr/0005-screen-share-audio.md`.
- **v0.1.0-alpha.10 — Stereo bot music, `mumina-music-bot`, 512px song thumbnails, loudness normalization & empty-channel auto-stop (protocol v4 compatible):**
  - `StereoOpusEncoder` (`Application::Audio`, `Signal::Music`, 32–256 kbps), `StereoOpusDecoder`, stereo `VoiceMixer::mix_frame_stereo` with stereo-linked soft limiter, `StereoResampler`, and stereo `AudioEngine` playback in `mumina-audio`.
  - `BotAudioMode::MusicStereo`, `AudioTrackStream` incremental stereo decoder (WAV + FFmpeg with `mp3,flac,aac,aiff` and image pipe demuxers whitelisted in `mumina_media.cpp`), pause/resume/seek/ramped-volume + loudness-normalized streaming in `mumina-bot`.
  - Dedicated `mumina-music-bot` binary with `yt-dlp` integration, persistent SQLite + disk song cache (`cache.db` + `tracks/` + `thumbs/`), offline YouTube URL canonicalization, 512px `yt-dlp` JPEG thumbnails attached in chat (with per-channel `media_id` reuse and 512px bot thumbnail display in desktop chat), gated RMS/peak loudness normalization toward −14 dBFS, empty-channel auto-stop, coalesced background pre-fetching, full playlist commands (`!pause`, `!stop`, `!play`/`!p`, `!skip`, `!volume`, `!now`/`!np`, `!queue`, `!url`, `!playlist`, `!yplay`, plus `!prev`/`!seek`/`!remove`/`!clear`/`!shuffle`/`!repeat`/`!cache`/`!local`), `deploy/mumina-music-bot.service`, and bundled in the Linux bot release tarball.
  - See `docs/BOTS.md` and `docs/adr/0006-stereo-bot-audio-and-music-bot.md`.
- **v0.1.0-alpha.11 — `mumina-bot-bridge` (protocol v4 compatible):**
  - New `mumina_bot::bridge` module + `mumina-bot-bridge` binary. It serves one bot session to a parent process over line-delimited JSON on stdin/stdout: typed `BridgeEvent`/`BridgeCommand`, base64 48 kHz mono s16le PCM, bridge protocol v1, exit codes 0/1/2.
  - Loopback e2e test `crates/mumina-bot/tests/bridge_e2e.rs`; bundled in the Linux bot tarball.
  - Lets the Python [Mumina Butler](https://github.com/Swamper420/Mumina-Butler) (fork of Mumble-Butler) run on Mumina. See `docs/BOTS.md` §5.
- **v0.2.0 — Persistent per-user settings, native chat paste/drop, chat fuzzy search, auto-scroll & fast dead-peer cleanup (protocol v4 compatible):**
  - Persistent per-peer local voice volume, local mute, screen-share audio volume, and screen-share audio mute saved in `settings.toml` (`peer_preferences`, keyed by peer Ed25519 fingerprint) and restored across reconnects and restarts.
  - Native Tauri v2 drag-and-drop (`onDragDropEvent` + `inspect_local_file` / streaming `upload_media_file`) and cross-platform OS clipboard attachment reader (`mumina_client_core::clipboard`: Windows `CF_HDROP`/PNG/`CF_DIB`, Linux Wayland `wl-paste` and X11 `xclip`) with window-wide paste support.
  - Incompatible media file type warnings on upload (`check_media_compatibility` + FFmpeg container/codec probe on local files) surfaced immediately in an amber banner before sending.
  - Hardened chat auto-scroll with layout/viewport resize awareness, `<img onLoad>` re-pinning, and a **Jump to latest** button when scrolled up.
  - Chat fuzzy search (`Ctrl+F` or header Search button) across message bodies, authors, and attachment filenames with multi-token subsequence + 1-edit typo tolerance, highlight marks, prev/next navigation, Filter mode, and full-history loading.
  - Watch Together default volume lowered to **20%** in both `mumina-client-core` and `WatchPartyWindow` (preserved across Small/Large window resizes).
  - Prompt server cleanup on force-shut/crash (QUIC server keepalive `2 s`, max idle timeout `6 s`; settings schema v4 migration of default client keepalive `10 s → 2 s`) plus graceful QUIC `CONNECTION_CLOSE` flush on desktop window close / app exit.
- **v0.3.0 — Signed desktop auto-updates, native Wayland clipboard & portal file picker, and compact chat/sidebar UI (protocol v4 compatible):**
  - Signed Tauri v2 desktop auto-updater (`tauri-plugin-updater`, `apps/desktop/src-tauri/src/updater.rs`, startup check & **Settings → General** controls, CI Minisign signing and `latest.json` generation).
  - Native Linux GTK/GDK clipboard reader (`apps/desktop/src-tauri/src/linux_desktop.rs`) so Wayland/X11 file copy-paste (`text/uri-list`, `x-special/gnome-copied-files`) and images work directly over the focused Wayland connection without `wl-paste`/`xclip`, plus path detection and window-wide `Ctrl+V` handling in `ChatPane`.
  - Native Linux `xdg-desktop-portal` FileChooser (`org.freedesktop.portal.FileChooser.OpenFile` over D-Bus) for the chat **Attach...** button so KDE/GNOME/other desktops open their system default file picker instead of WebKitGTK's GTK dialog.
  - Cleaner chat & layout polish: inline image previews hide the redundant filename/Save card (kept in the opened lightbox), **Jump to latest** floats cleanly as a pill without a full-width strip, top bar controls sit above **Channels** in the sidebar, and the DPDFNet pill is removed from the main window.
- **v0.4.0 — Per-user volume to 1000%, automatic voice normalization, Wayland AppImage shutdown fix & ARM64 bot bundle (protocol v4 compatible):**
  - Per-peer local volume up to 1000% (`MAX_SENDER_GAIN` in `mumina-audio::mixer`, `MAX_PEER_VOLUME_PCT` in client-core) with a non-linear, 100%-centred context menu slider (`apps/desktop/ui/src/peerVolume.ts`).
  - Speech-gated per-sender playback AGC (`mumina-audio::normalizer`, `NormalizerConfig`/`VoiceNormalizer`) applied on the mixer thread before the manual gain: slow boost / fast cut, per-frame gain ramp, −1 dBFS boost peak guard. Settings `voice_normalization_enabled` (Basic, default on), `voice_normalization_target_dbfs` (default −20) and `voice_normalization_max_boost_db` (default 18), live-applied via `LiveAudioParams`.
  - AppImage on Wayland sets `WEBKIT_DMABUF_RENDERER_FORCE_SHM=1` at startup to avoid a `WebKitWebProcess` abort on close.
  - `mumina-bot-linux-aarch64.tar.gz` built on a native `ubuntu-24.04-arm` runner.
- **v0.4.1 — Voice normalization fixes (client-only, protocol v4 compatible):**
  - The normalizer's relative speech gate compares against a 0.4 s short-term level and the long-term level is tracked in dB, so a shout no longer latches a sender turned down until restart (regression test `gain_recovers_after_a_shout`).
  - Bot senders opt out of normalization (`VoiceMixer`/`AudioEngine::set_sender_normalization`, driven by the controller's roster `bot_sessions`).
- **v0.5.0 — Draw & Guess (protocol v5, breaking: server, clients and bots must all update):**
  - Server-authoritative drawing/guessing game per channel (`mumina-server::draw_game`: pure `engine::DrawGame` state machine, built-in `words.txt`, 200 ms timer ticker) with personalised `DrawGameEvent::State` (word hidden from guessers), hints, close-guess notes, insider chat, scoring and host controls.
  - Player-submitted custom words that are only ever offered to *other* drawers.
  - Shared `DrawCanvas` op model in `mumina-protocol` (stroke/extend/fill/clear/undo/redo, 60 000-point cap, replay ops for late joiners); headless `LocalDrawGame` mirror + sequence-numbered events in `mumina-client-core`; loopback e2e test `crates/mumina-client-core/tests/draw_game.rs`.
  - Separate frameless Tauri window `draw.html` (label `draw-game`), opened from the chat header button or chat invite cards; deterministic pure-TS rasterizer `ui/src/draw/surface.ts` (keep it IEEE-exact: no `Math.hypot`/trig) and full drawing tools. See `docs/adr/0007-draw-and-guess.md`.
- **Unreleased — Server & bot auto-updates (protocol v5 compatible):**
  - New `crates/mumina-update` binary shipped in both Linux bundles with `VERSION` + `deploy/mumina-update.{service,timer}` (every 15 min, on by default in the documented install). It verifies `tauri signer`-signed tarballs against the compiled-in desktop updater key (`RELEASE_PUBKEY` / `MUMINA_UPDATE_PUBKEY`), and refuses a `VERSION` other than the one requested as well as non-file entries. It installs into `/opt/mumina-{server,bot}-releases/<ver>` behind an atomic symlink, `try-restart`s the running units, and rolls back (recording the bad version) if a unit is not active with `NRestarts = 0` after 10 s.
  - `ClientError::ProtocolMismatch { server, client }` (`ServerHello` must keep its shape across protocol versions). Bots exit `75` (`EXIT_SERVER_NEWER`) on a newer server, and their units' `ExecStopPost=-+…` starts `mumina-update.service`. The desktop sets `ClientSnapshot.server_requires_update`, runs an update check and shows a banner.
  - Server unit now runs `/opt/mumina-server/mumina-server`; release CI signs the server/bot tarballs. See `docs/adr/0008-server-and-bot-auto-updates.md` and `docs/DEPLOYMENT.md` §4.1.
- **Current Milestone:** All core roadmap Milestones (0–6) are implemented and verified! Ready for real-world multi-machine & Windows screen-sharing testing and polish.
- Always update this section when a Milestone is completed so the next agent knows the exact state of the project immediately.
