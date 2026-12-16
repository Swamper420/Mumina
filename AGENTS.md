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
   - WebView/web UI stacks (Tauri, Electron, React) or third-party UI kits, including Slint's `std-widgets.slint`. The desktop UI is native Slint with the in-house Dark Aero kit (`apps/desktop/ui/widgets*.slint`).
   - Screensharing before Milestone 5 is shipped (keep `StreamKind::VideoTrack` reserved only).
3. **Keep `mumina-server` audio-blind.** The server is a pure SFU packet forwarder for voice datagrams. NEVER decode, mix, or run noise suppression on the server.
4. **No fake implementations.** Never silently stub out cryptography, TOFU verification, or DPDFNet denoising as "working" when it is a no-op. If a feature is gated (e.g., `BypassDenoiser` when model weights are absent), surface that state explicitly in types and UI.

---

## 2. Codebase Intelligence: Graphify-First Workflow

This repo uses **Graphify** (`graphify-out/graph.json`) as its structural map across Rust crates (including the desktop client) and Markdown docs.

### Before Exploring or Refactoring
Always query the graph before doing broad directory scans or reading many files:
```bash
graphify query "how does voice datagram forwarding work"
graphify explain "DpdfNetDenoiser"
graphify affected "crates/mumina-protocol/src/lib.rs"
graphify god-nodes
```
- Use `graphify affected <file-or-symbol>` **before** changing any public struct, trait, wire message, or Slint view-model struct/global.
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
- **Know Graphify's limits:** Graphify parses ASTs (Tree-sitter) + `Cargo.toml` crate edges; it does **not** evaluate Rust trait resolution, lifetimes, or macros (`slint::include_modules!`), and it does not parse `.slint` files. Always verify types and call sites with `cargo check` / `cargo clippy`. The build script compiles `apps/desktop/ui/*.slint`, so UI type errors fail the build.

---

## 3. Repository Map & Strict Crate Boundaries

```text
crates/
  mumina-protocol/      Pure wire types, datagram/stream codecs, protocol version. ZERO I/O, ZERO tokio.
  mumina-crypto/        Ed25519 identity, TOFU fingerprints, XChaCha20-Poly1305 AEAD, Argon2id. ZERO net/tokio.
  mumina-audio/         cpal I/O, ringbuf, rubato, Denoiser trait (DPDFNet), VAD, Opus, jitter buffer, mixer. ZERO net/GUI.
  mumina-video/         Cross-platform screen capture (Wayland portal/PipeWire, X11, DXGI/GDI, Synthetic), runtime-loaded FFmpeg H.264 HW encode/decode shim + pure-Rust tile-delta JPEG fallback. ZERO net/tokio/GUI.
  mumina-net/           quinn QUIC client/server, rustls TOFU verifier, stream mux, datagram IO.
  mumina-server/        Linux server binary: SFU router, Mumble-style auth, SQLite + AEAD store, media blobs.
  mumina-client-core/   Headless client engine (net + audio + hotkeys + typed ClientSettings). Testable without GUI!
  mumina-bot/           Bot SDK + `mumina-bot` CLI on top of client-core: hear/speak (dedicated Opus OS threads), chat, host watch parties, `mumina-bot-bridge` (JSON lines over stdio for non-Rust bots). NO GUI.
  mumina-update/        Linux `mumina-update`: Minisign-verified self-updater for the server & bot release bundles (root systemd timer, symlinked releases, health-checked rollback). No Mumina crate deps.
apps/
  desktop/
    src/                Native Slint client (`mumina-desktop`): thin view layer mapping ClientController snapshots/events onto Slint globals; updater. NO net/audio/crypto logic.
    ui/                 `.slint` markup: Dark Aero widget kit, main window, dialogs, settings tabs, Draw & Guess window.
    packaging/          AppImage (linux/) and per-user NSIS installer (windows/) used by release CI.
    src/android/        Android-only glue for the same client (JNI to MuminaActivity, storage paths, picker, Back, voice service).
  android/              `mumina-android` cdylib (`android_main`), Java NativeActivity + services, manifest, Gradle-free `build-apk.sh` and LGPL `build-ffmpeg.sh`.
```

### Enforced Boundary Rules
- **Respect the DAG:** `mumina-protocol` and `mumina-crypto` are leaf crates. Never invert dependencies.
- **Headless-first testing:** Every client feature (connect, auth, join channel, send/receive voice, chat, media upload/download, settings update) MUST live in `mumina-client-core` so it can be integration-tested against `mumina-server` via `cargo test` without launching the desktop UI or a display server.
- **Typed UI boundary:** `apps/desktop/src` maps typed core state onto typed Slint structs and globals (`Store`, `SettingsState` + `SettingsData`, ...). Never pass opaque JSON strings for core state or settings.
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

### 4.5 Cross-Platform Client Discipline (Linux + Windows + Android)
- `mumina-server` targets Linux; all client crates (`mumina-audio`, `mumina-client-core`, `apps/desktop`) MUST compile cleanly on both **Linux** and **Windows**, and for **Android** (`aarch64-linux-android`, built by `apps/android/build-apk.sh`).
- **Android:** winit-only code stays behind `#[cfg(not(target_os = "android"))]`; Android equivalents go in `apps/desktop/src/android/`. Touch layouts are gated on `Theme.touch` (preview on the desktop with `MUMINA_TOUCH_UI=1`) so the desktop look never changes. Back is handled by `AppWindow.handle-back()` (called from Java, whatever has focus). See `docs/adr/0013-android-client.md`.
- Isolate OS-specific code (global PTT hotkeys, WASAPI/PipeWire device quirks, config paths) behind traits with clean `#[cfg(target_os = "windows")]` and `#[cfg(target_os = "linux")]` modules.
- **Linux Wayland PTT:** Do not assume X11-only global hooks work everywhere. Support `xdg-desktop-portal` `GlobalShortcuts` (`ashpd`) on Wayland alongside X11 and optional `evdev` fallback.
- Never hardcode `/` path separators or home paths—use `std::path::PathBuf` and `directories::ProjectDirs`.

### 4.6 UI Rules (Windows 7 Aero)
- **Visual Identity:** Authentic, crisp Windows 7 Aero styling (steel-blue/silver gradients, 1px dark outer border + 1px glossy inner highlight, beveled controls, inset inputs, classic status LEDs, Segoe UI / system sans-serif at `12–13px`).
- **Animations:** Allowed, but keep them short and purposeful (hover/press feedback, smooth scrolling). Never let one delay input or slow scrolling down, and keep idle CPU/GPU near zero (no looping animations while nothing changes).
- **In-house controls only:** Do NOT import `std-widgets.slint`; add any missing control to the in-house kit (`widgets_base/layout/input/window.slint`, re-exported by `widgets.slint`).
- **Simple Main Screen, Exhaustive Advanced Settings:**
  - Keep the main chat + voice window compact and uncluttered.
  - Settings defaults to **Basic Mode** (devices, volume, PTT/VAD, noise cancellation toggle, bookmarks, nickname).
  - Turning on **Advanced Mode** reveals comprehensive DSP, DPDFNet, Opus, jitter buffer, VAD hysteresis, network/telemetry, identity/TOFU, and diagnostic controls—all bound directly to the typed `ClientSettings` struct in `mumina-client-core`.
- **Design tokens:** Colours, fonts and metrics live in `apps/desktop/ui/theme.slint` (`Theme` global). Keep `.slint` files modular (one concern per file), with no third-party component kits.

---

## 5. Development Workflow & Definition of Done

Every change MUST leave the repository in a **buildable, tested, clean** state.

### Mandatory Verification Checklist (Run Before Completing Any Task)

**Check available memory before running builds or tests in parallel.** On Linux, run `free -h` and check the available RAM, swap usage and any container memory limit. Account for other running jobs, especially Slint compilation, linking and Android emulators. If headroom is uncertain or the machine has recently run out of memory, run one verification step at a time with `CARGO_BUILD_JOBS=1` and `RUST_TEST_THREADS=1`. Finish builds before starting the emulator and close it before the next build. Recheck memory before increasing concurrency.

1. **Format & Lint (Rust):**
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   ```
2. **Tests (Rust):**
   ```bash
   cargo test --workspace
   ```
3. **Android (when touching `apps/android`, `apps/desktop/src/android/` or `cfg(target_os = "android")` code):** `apps/android/build-apk.sh --clippy --abi arm64-v8a` (needs the Android SDK + NDK r30, see `docs/DEPLOYMENT.md` §7.0); for UI changes also build an APK and look at it on a phone or emulator. `MUMINA_TOUCH_UI=1 cargo run -p mumina-desktop` previews the touch layout on the desktop.
4. **Desktop UI:** the `.slint` files are compiled by `apps/desktop/ui/build.rs`, so steps 1–2 already check them. For UI changes, also run the client (`cargo run -p mumina-desktop`) and look at the result, because layout bugs don't fail the build.
5. **Graphify Sync (when code structure or docs changed):**
   ```bash
   graphify update .
   # Or, if Cargo.toml crate dependencies changed:
   graphify extract . --code-only --cargo
   ```
6. **Documentation Sync:** If you changed crate boundaries, wire protocol messages, SQLite schema, or settings schema, update `ARCHITECTURE.md` (and add a short ADR under `docs/adr/` for major architectural pivots) in the same commit.

### Commit & Change Hygiene
- Keep changes tightly scoped to one task or sub-milestone.
- Prefer real unit + loopback integration tests over mocks for `mumina-protocol`, `mumina-crypto`, `mumina-net`, `mumina-server`, and `mumina-client-core`.
- Treat compiler warnings as errors (`-D warnings`). Never silence warnings with blanket `#[allow(...)]` unless accompanied by a brief justification comment.
- **Keep `target/` lean (< 10 GiB):** Cargo never garbage-collects old artifacts in `target/debug/{deps,incremental}`. `[profile.dev]` strips third-party DWARF info (`debug = false`) and uses `line-tables-only` for workspace crates, and `.git/hooks/post-commit` auto-cleans `target/` if it exceeds 10 GiB. After workspace version bumps or cross-target builds, run `cargo clean` if `target/` has grown stale.

---

## 6. Common Agent Pitfalls (Explicitly Avoid)

| Pitfall | Correct Approach |
|---|---|
| Putting audio or QUIC logic inside `apps/desktop` | Put it in `mumina-audio` / `mumina-client-core`; keep `apps/desktop` a thin view layer. |
| Calling `rusqlite` or `argon2` directly inside an `async fn` | Wrap in `tokio::task::spawn_blocking`. |
| Using `Mutex` or `Vec::push` inside `cpal` audio callbacks | Pre-allocate buffers and use lock-free SPSC `ringbuf`. |
| Sending voice over reliable QUIC streams | Voice ALWAYS uses QUIC unreliable datagrams (`send_datagram` / `read_datagram`). |
| Relying on `serde` untyped JSON for wire protocol or UI state | Use versioned typed structs in `mumina-protocol` (CBOR for streams, fixed binary header for voice datagrams). |
| Using Slint std-widgets or a third-party component kit | Add the control to the in-house Dark Aero kit (`apps/desktop/ui/widgets*.slint`). |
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
- **Released:** `v0.1.0-alpha.1`–`v0.1.0-alpha.11` pre-releases, `v0.2.0`, `v0.3.0`, `v0.4.0`, `v0.4.1`, `v0.5.0`, the `v0.6.0-alpha.1`–`v0.6.6-alpha.1` pre-releases, `v0.6.7` (first stable release of the native Slint client; GitHub Releases via `.github/workflows/release.yml` on `v*` tags; tags containing `-` are published as GitHub pre-releases, which the desktop updater and `mumina-update` never install because they read `releases/latest`; Linux server bundles ship for both `x86_64` and `aarch64`, plus `x86_64` and `aarch64` bot bundles containing `mumina-bot`, `mumina-music-bot` and `mumina-bot-bridge`; desktop bundles ship a SHA-256-pinned ONNX Runtime from NuGet, LGPL FFmpeg, default DPDFNet weights, and signed `latest.json` auto-updater manifests), `v6.7.1`, `v6.7.2`, `v6.8.0`, `v6.9.0`, `v6.10.0`, `v6.11.0`, `v6.12.0`, `v6.13.0`, `v6.14.0`, `v6.15.0`, `v6.15.1`, `v6.16.0`, `v6.16.1`, `v6.17.0`, `v6.18.0`, `v7.0.0` and **`v7.0.1`**.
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
  - Shared `DrawCanvas` op model in `mumina-protocol` (stroke/extend/fill/clear/undo/redo, 60 000-point cap, replay ops for late joiners); headless `LocalDrawGame` mirror + sequence-numbered events in `mumina-client-core`; loopback e2e test `crates/mumina-client-core/tests/collaboration/draw_game.rs`.
  - Separate frameless Tauri window `draw.html` (label `draw-game`), opened from the chat header button or chat invite cards; deterministic pure-TS rasterizer `ui/src/draw/surface.ts` (keep it IEEE-exact: no `Math.hypot`/trig) and full drawing tools. See `docs/adr/0007-draw-and-guess.md`.
- **Unreleased — Server & bot auto-updates (protocol v5 compatible):**
  - New `crates/mumina-update` binary shipped in both Linux bundles with `VERSION` + `deploy/mumina-update.{service,timer}` (every 15 min, on by default in the documented install). It verifies `tauri signer`-signed tarballs against the compiled-in desktop updater key (`RELEASE_PUBKEY` / `MUMINA_UPDATE_PUBKEY`), and refuses a `VERSION` other than the one requested as well as non-file entries. It installs into `/opt/mumina-{server,bot}-releases/<ver>` behind an atomic symlink, `try-restart`s the running units, and rolls back (recording the bad version) if a unit is not active with `NRestarts = 0` after 10 s.
  - `ClientError::ProtocolMismatch { server, client }` (`ServerHello` must keep its shape across protocol versions). Bots exit `75` (`EXIT_SERVER_NEWER`) on a newer server, and their units' `ExecStopPost=-+…` starts `mumina-update.service`. The desktop sets `ClientSnapshot.server_requires_update`, runs an update check and shows a banner.
  - Server unit now runs `/opt/mumina-server/mumina-server`; release CI signs the server/bot tarballs. See `docs/adr/0008-server-and-bot-auto-updates.md` and `docs/DEPLOYMENT.md` §4.1.
- **`v0.6.0-alpha.1` pre-release — Native Slint desktop client (replaces Tauri; protocol v5 compatible, merged into `main`; ships the server & bot auto-updates above):**
  - `apps/desktop` is now the `mumina-desktop` crate: Slint 1.19 (winit + FemtoVG, software fallback), with `ui/*.slint` compiled by `build.rs`. `src-tauri/`, the React/TypeScript UI and the whole Node toolchain are gone. Historical entries above that mention Tauri, `mumvid://`, WebGL or `ui/src/*.ts(x)` describe the old client.
  - The view layer (`src/app.rs` `App` + `UiState`) mirrors `ClientSnapshot`/events onto Slint globals. `App::spawn` runs futures on Tokio and delivers results on the UI thread. Screen shares and attachments are pulled as RGBA on Tokio tasks and handed over through `watch` channels.
  - The Draw & Guess rasterizer is `src/draw_surface.rs`. Keep it IEEE-exact: no `hypot`/trig. Input smoothing and op batching are in `src/draw_input.rs`, and the window is `DrawWindow` (`ui/draw.slint`).
  - Self-updater `src/updater.rs` reuses `mumina_update::{Verifier, release}` with the same `latest.json` + Minisign key. It swaps the AppImage at `$APPIMAGE`, or runs the NSIS installer with `/S /UPDATE`.
  - Packaging: `apps/desktop/packaging/linux/build-appimage.sh` (pinned appimagetool + type2 runtime, resources in `usr/lib/Mumina`, bundled `libopus`) and `apps/desktop/packaging/windows/installer.nsi` (upgrades Tauri installs in place). Release CI no longer needs Node except for `npx @tauri-apps/cli signer sign`, used only as the Minisign tool. Windows clippy covers `mumina-desktop`.
  - On Linux, pasting files or images now needs `wl-paste`/`xclip` (core `read_clipboard_attachment`), because the GTK clipboard reader went away with GTK. See `docs/adr/0009-slint-desktop.md` and `docs/DEPLOYMENT.md` §7.
- **`v0.6.1-alpha.1` pre-release — Slint client fixes (client-only, protocol v5 compatible):**
  - Draw & Guess restored to the pre-Slint layout: frameless window sharing the kit's `WindowTitleBar`/`ResizeEdges` (`ui/widgets_window.slint`), letter-box hint, ranked players, two-card lobby, score/medal overlays, open-games list, icon toolbar and keyboard shortcuts. UI split into `ui/draw_{state,side,stage,toolbar}.slint`; view mapping in `src/draw/view.rs`.
  - The kit `ScrollView`/`ListView` handle the mouse wheel themselves and move instantly (`wheel-speed`), because Slint's `Flickable` eased every wheel tick over 180 ms.
  - Chat loads older pages when scrolled to the top (`Store.scroll-row-top` keeps the old first row at the top).
  - The zero-animation rule is dropped (§4.6): short, purposeful animations are allowed.
- **`v0.6.3-alpha.1` pre-release — Slint client polish (client-only, protocol v5 compatible; there is no 0.6.2):**
  - Frameless move/resize no longer leaves Slint's mouse grab stuck: `src/window.rs` `start_move`/`start_resize` send the left-button release the compositor swallows.
  - Screen sharing: Share dialog with source cards and resolution/fps presets (`ui/share_dialog.slint`, `src/share.rs`); stage with hover controls, spotlight layout and window fullscreen (`ui/share.slint`). The telemetry strip became the **Live Stats** panel (`ui/stats.slint`, `src/stats.rs`) with per-stream decode stats; codec details left the share headers.
  - Chat: clickable links via Slint `StyledText` (`src/links.rs`: everything escaped except detected `http(s)`/`www.`/`mumina://` links), a Copy button on every message, and a lightbox that closes on clicks beside the picture, with wheel zoom, drag-pan and 100%/fit.
  - Linux clipboard files/images without external tools: `src/clipboard_wayland.rs` reads the selection over the window's own `wl_display` (works on GNOME, KDE and wlroots), core `clipboard/x11.rs` reads X11 with `x11rb` (incl. `INCR`), and `attachment_from_offers` picks the format for every backend. `wl-paste`/`xclip` are only a last resort.
- **`v0.6.4-alpha.1` pre-release — Shared Files library & Dark Aero theme fixes (protocol v5 compatible; the server must be updated for Files):**
  - New `StreamKind::Files = 0x05` with CBOR `FilesFrame`s (`mumina-protocol::files`). It lists every library upload and live chat attachment, newest first, and handles publish/rename/remove (uploader or admin only). The server pushes `Upsert`/`Removed`/`Resync` from a broadcast change feed.
  - Server: `store/library.rs` migration (`attachments.library`, `known_peers.is_bot`, two indexes) and `files.rs` stream handler. Removing a file that a chat message still carries only clears its library flag.
  - Client-core: `files::SharedFiles` (listing pages, buffered live changes, `Unsupported` on older servers), `ClientController::{shared_files, upload_to_library, add_to_library, rename_shared_file, remove_shared_file, post_shared_file}` and `ControllerEvent::SharedFilesChanged`. Loopback e2e test: `crates/mumina-client-core/tests/collaboration/shared_files.rs`.
  - Desktop: frameless `FilesWindow` (`ui/files*.slint`, `src/files/`), opened from the chat header's *Files* button. It has a channel filter, Images/Videos/Audio/Files categories, search, sorting, grid/list views, a details pane and lazy thumbnails.
  - Chat message Copy/Edit/Delete buttons are clickable again: they live inside the row's `TouchArea`. The carbon fibre weave is denser, and buttons, headers and controls have Tauri-style gloss (`Gloss` in `widgets_base.slint`).
  - See `docs/adr/0010-shared-files-library.md`.
- **`v0.6.5-alpha.2` pre-release — Draw & Guess colour wheel and video thumbnails (protocol v5 compatible):**
  - The current colour swatch opens a hue and saturation wheel with a brightness slider.
  - Chat and Shared Files fetch server-generated JPEGs over `StreamKind::MediaThumbnail` (`0x06`). Thumbnail generation uses `ffmpeg` on the Linux server and supports existing video attachments up to 32 MiB. See `docs/adr/0011-video-thumbnails.md`.
- **`v0.6.6-alpha.1` pre-release — Files browser polish, in-window playback, chunked transfers, SHA-256 deduplication & speed limiters (protocol v5 compatible):**
  - `FilesWindow` plays videos (in-window theater overlay), audio (docked bottom player bar), and images (in-window zoom/pan lightbox with Prev/Next) directly inside the Files window without returning to chat, and adds **Go to message**, **Play for everyone**, clickable sortable list headers, and live transfer progress with Pause/Resume, Cancel, and live Upload/Download Speed Limiters (also in **Settings → Network**).
  - Server defaults raised to `max_upload_bytes = 5 GiB` and `max_media_storage_bytes = 100 GiB`, with SHA-256 content-addressed blob deduplication (`media_blobs`, ref-counted deletion, idempotent migration in `store/blobs.rs`).
  - Additive protocol v5 streams `StreamKind::MediaUploadChunked` (`0x07`) and `StreamKind::MediaDownloadChunked` (`0x08`) with per-chunk SHA-256 verification, resumable transfers, O(1)-seek ranged AEAD decryption, and `MediaDecoder::open_reader` / `RemoteMediaReader` for streaming multi-gigabyte media with ~16 MiB RAM.
- **`v0.6.7` — Stable Slint desktop release, sound cues, desktop notifications & final UI polish (protocol v5 compatible):**
  - First stable release since `v0.5.0`, rolling up the native Slint desktop client, Shared Files library, in-window playback, video thumbnails, chunked resumable transfers, SHA-256 blob deduplication, speed limiters, and `mumina-update` server/bot auto-updates for everyone.
  - Synthesized click-free sound cues (`mumina-audio::cues`: `SoundCue`, `CueMixer`, `play_cue_oneshot`) wired to `ClientSettings::sound_cues` in `ClientController` for voice join/leave, peer channel join/leave, and mute/deafen toggles.
  - Native desktop notifications (`apps/desktop/src/notify.rs`: `org.freedesktop.Notifications` over D-Bus on Linux with `notify-send` fallback, PowerShell WinRT Toast on Windows, plus `winit` taskbar attention) wired to `ClientSettings::desktop_notifications` for messages arriving unfocused or in other channels.
  - Final Slint UI & keyboard polish: vertically centered icons/tags/checkboxes/sliders across all rows and dialogs, hover tooltips on disabled controls, anchor-aware tooltip clamping, `Escape` closing chat search / canceling edits, `Ctrl+F` refocusing open search (+ close button), fixed `chat.typing` PTT focus tracking, `Space`/`←`/`→` playback shortcuts in chat `PlayerDialog`, wheel scrolling in `AeroTextArea`, live volume updates while dragging screen-share audio sliders, spotlight thumbnail clamping, and `ChannelDialog` auto-focus.
- **`v6.7.1` — Saved Draw & Guess word lists (protocol v5 compatible):** Players can create server-wide lists of up to 1,000 multilingual prompts. Hosts select one under **Word source**, and the game snapshots it for the match. The server encrypts prompt contents at rest and restricts editing to the creator and server admins. This release also revises drawing scores and adds turn cues. See `docs/release-notes/v6.7.1.md`.
- **`v6.8.0` — Bot panels & music player (protocol v5 compatible; the server must be updated for the player):**
  - New `StreamKind::BotPanel = 0x0A` with CBOR `BotPanelFrame`s (`mumina-protocol::bot_panel`, `cbor_bytes`). Bots publish typed panels and answer requests. The content-blind `mumina-server::bot_panels::BotPanelHub` relays them with the authenticated sender session.
  - Client-core: `bot_panel::BotPanels`, `ClientController::{bot_panels, bot_panel_request}` and `ControllerEvent::BotPanelsChanged`. Bot SDK: `Bot::{publish_panel, retract_panel, respond_panel}` and `BotEvent::PanelRequest`.
  - `mumina-music-bot` publishes a `MusicPanel` and answers `MusicRequest`s through its chat handlers (`music/controller/panel.rs`). It keeps play history and playlists in `cache.db` (`music/library.rs`) and adds `--no-chat-announce`. Loopback e2e: `music_player_panel_controls_queue_playlists_and_history_e2e`.
  - Desktop: sidebar `NowPlayingBar` and frameless `MusicWindow` (`ui/music*.slint`, `src/music/`) with now playing, queue, history, library and playlists. See `docs/adr/0012-bot-panels-and-music-player.md`.
- **`v6.9.0` — In-window pages & music player downloads (protocol v5 compatible; server and bot must be updated for song downloads):**
  - Music, Files and Draw & Guess open as pages over the main window (`Store.page`, `src/pages.rs` `Host<W>`, `PageHeader` in `ui/widgets_window.slint`), left with Back, Esc or the mouse back button, and detachable into their own frameless window with a dock button to bring them back. Each view is a `MusicView`/`FilesView`/`DrawView` component shared by the page and the window; `build.rs` generates the functions that copy a state global between windows.
  - `MusicRequest::SongFile` / `MusicResponse::SongFile` read saved songs in `MAX_SONG_CHUNK` pieces (`music/controller/song_file.rs`); `ClientController::save_bot_song_to_downloads` (`bot_song.rs`). `MusicPanel` gains `library_bytes`, `library_limit_bytes` and `song_files`.
  - Music window: Ctrl/Shift multi-select with a selection bar (`src/music/selection.rs`), queued song downloads (`src/music/download.rs`), cache stats, 1% volume steps and no notice banner. See `docs/release-notes/v6.9.0.md`.
- **`v6.10.0` — Watch party queue, Draw & Guess copy/paste & fixes (protocol v5 compatible; the server must be updated for queues, paste and custom words with a list):**
  - Watch party queue: `ControlMessage::WatchPartyQueue` (`Add`/`Remove`/`Advance`), `WatchPartyState.{queue, queue_supported}`; clients auto-advance when a clip ends and the party (and its panel) ends after the last clip. `ClientController::{watch_together, remove_from_watch_party_queue, skip_watch_party_clip, set_watch_party_volume}`; the volume is persisted as `ClientSettings::watch_party_volume_pct` (no more hard-coded 20%). The party panel is draggable and shows "Up next" with remove and Next/Finish buttons. Loopback e2e: `crates/mumina-client-core/tests/collaboration/watch_party_queue.rs`.
  - Draw & Guess: `DrawOp::Paste` with a select tool (`apps/desktop/src/draw_select.rs`), gated by `ClientAuth.features` (`CLIENT_FEATURE_DRAW_PASTE`) and `DrawGameState.paste_enabled`; custom words can be added while a saved list is selected (they come first); `DrawGameState.saveable_words` + "Save Words as List…"; guesses show their letter count; the game chat keeps following new messages.
  - Fixes: Wayland file drag and drop (`clipboard_wayland.rs` handles `wl_data_device` drops), Windows clipboard open retries and a panic hook that logs crashes, Windows restore-on-drag after fullscreen/maximize (`window.rs`). See `docs/release-notes/v6.10.0.md`.
- **`v6.11.0` — New logos & icons, rolling startup mascot & Draw & Guess lasso tool (protocol v5 compatible):**
  - Desktop branding: new Mumina logos and icons (`apps/desktop/icons/*`, `brand.svg`) generated from `logo.svg`, plus the rolling `mascot.png` animation on the startup screen (`WelcomeCard` in `apps/desktop/ui/chat.slint`, unmounted when connected).
  - Draw & Guess: freeform lasso selection tool (`apps/desktop/src/draw_mask.rs`, `tool-lasso.svg`) with masked copy/paste (`DrawOp::Paste` mask support in `mumina-protocol` and `mumina-server`). See `docs/release-notes/v6.11.0.md`.
- **`v6.12.0` — Protocol v6, chat fuzzy search, watch party sync & Draw & Guess transforms:**
  - Protocol v6 (`PROTOCOL_VERSION = 6`): retires legacy `MediaUpload`/`MediaDownload` (`0x03`/`0x04`) in favor of unified chunked media (`MediaDetails`, `UploadOptions`, `UPLOAD_CANCELLED`) and removes legacy Draw & Guess / watch-party feature flags.
  - Chat: server-side typo-tolerant fuzzy search (`mumina-protocol::search`, `HistoryQuery::{Before, After, Around, Search}`) with `Search all`, `Load newer`, and `Latest` navigation (`apps/desktop/src/chat/history.rs`), plus scroll-anchored history prepending.
  - Watch party: per-entry `entry_id` tracking, `Move`/`PlayNow`/`Clear` queue controls, and viewer readiness sync (`WatchPartyQueueRequest::Viewer`, `WatchPartyState::viewers`).
  - Draw & Guess: click-to-close polygon tool (`tool-polygon.svg`), selection cut/rotate/flip/resize (`PasteTransform`), and round screenshot PNG export (`apps/desktop/src/draw/screenshot.rs`).
  - Shared Files & Music: modularized `apps/desktop/src/files/` (`browser.rs`, `cache.rs`, `preferences.rs`, `transfers.rs`, `window.rs`) and `mumina-protocol::bot_panel` / music UI updates. See `docs/release-notes/v6.12.0.md`.
- **`v6.13.0` — Homemade sound pack & Dark Aero UI consistency refactor (protocol v6 compatible):**
  - Homemade license-free sound cues (`crates/mumina-audio/assets/sounds/*.opus`, `CuePlayer`, `CueRouter`): 30 normalized 48 kHz stereo Ogg Opus sounds covering app startup/close, connect/disconnect, server/channel presence (including bot and per-user join cues), mute/unmute, settings save, chat image send, screen share start, watch party start, Draw & Guess game start/word select/10s & 5s countdowns/results, UI clicks/back, and error sounds.
  - Desktop UI refactor: extracted `apps/desktop/ui` into `mumina-desktop-ui`, consolidated Dark Aero `Theme` tokens and shared dialog/media widgets (`widgets_dialogs.slint`, `widgets_media.slint`), modularized `music/window`, `draw_surface`, `chat/search`, `media_pump`, and `ui_util`, and organized `mumina-client-core` integration tests into `tests/{collaboration,realtime,session}/`. See `docs/release-notes/v6.13.0.md`.
- **`v6.14.0` — Dial-Up sounds (protocol v6 compatible)**
  - The default set includes 40 stereo clips generated offline by `crates/mumina-audio/assets/sounds/render.py`. **Settings → General → Use classic Mumina sounds** restores the original recordings. Custom WAV and Opus overrides work with both sets. See `docs/release-notes/v6.14.0.md`.
- **`v6.15.0` — Music player YouTube search, artist release importer & settings/audio/scroll fixes (protocol v6 compatible):**
  - Music player (`mumina-protocol::bot_panel`, `mumina-bot`, `apps/desktop/src/music/`): top-5 YouTube search results picker (`MusicRequest::Search` / `MusicResponse::SearchResults`, `SearchPane`), plus **Import artist…** (`MusicRequest::{SearchChannels, ChannelReleases, CreatePlaylistFromLink}`, `ytdlp_channels.rs`, `music_artist.slint`, `artist.rs`) to browse an artist channel's `/releases` tab and import selected releases into saved playlists (one per release or combined; `MAX_PLAYLISTS = 500`).
  - Settings autosave (`apps/desktop/src/settings_ui/autosave.rs`), output-device hot-reopen for share audio & media players, denoiser restart/privacy fixes, Wayland/DXGI static-frame capture fixes, and chat history scroll/wheel fixes. See `docs/release-notes/v6.15.0.md`.
- **`v6.15.1` — Windows fullscreen/maximize window dragging fix (protocol v6 compatible):**
  - Fixed Windows frameless window dragging getting stuck after fullscreen or maximize/restore transitions (`apps/desktop/src/window.rs`, `apps/desktop/src/share.rs`): initiate moves via Win32 `WM_SYSCOMMAND` (`SC_MOVE | HTCAPTION`), verify `IsZoomed` / `SW_RESTORE` on restore-for-drag and unmaximize, clear fullscreen before toggling maximize, forward `share::set_fullscreen` directly to `winit`, and log `drag_window()` errors. See `docs/release-notes/v6.15.1.md`.
- **`v6.16.0` — Android app (protocol v6 compatible, client-only):**
  - The Slint client runs on Android phones (arm64, Android 8+): `mumina-desktop` is now a library (`run`, `run_android`) with a thin `main.rs`, and `apps/android` is a `cdylib` exporting `android_main`. Slint backends are chosen per target (winit on desktops, `android-activity` with Skia on Android).
  - Android glue in `apps/desktop/src/android/` (JNI to `MuminaActivity`): app-private `HOME`/`XDG_*`, public `Download/Mumina` and `Pictures/Mumina`, the system file picker, links/files through `MuminaFileProvider`, notifications, `mumina://` links and *Share to Mumina*, APK self-update via the system installer, immersive fullscreen shares, Back routed to `AppWindow.handle-back()`, and `MuminaVoiceService` (foreground `microphone|mediaPlayback`, wake + Wi-Fi locks) while connected. Swiping the app away disconnects and ends the process.
  - Touch UI (`Theme.touch`): no window chrome or hover tooltips, safe-area and keyboard insets, long press = right-click, *Hold to talk*, single-pane phone layouts for the main window, Settings (tab picker), Music, Files and Draw & Guess, finger-sized combo box rows. Phones cannot share their own screen yet (`Store.can-share`).
  - `apps/android/build-apk.sh` (no Gradle; NDK r30+, static Opus, 16 KiB-aligned libraries) and `build-ffmpeg.sh` (LGPL FFmpeg 9.1, unversioned sonames); ONNX Runtime from the pinned AAR. reqwest uses the Android system CA store. Release CI builds the APK and publishes it only with the Android keystore secrets (`ANDROID_KEYSTORE_BASE64`/`ANDROID_KEYSTORE_PASSWORD`, configured since 2026-12-15: later tags publish the APK, its `.sig` and `android-aarch64` in `latest.json`, so phones auto-update; v6.16.0's APK was attached by hand). See `docs/adr/0013-android-client.md` and `docs/release-notes/v6.16.0.md`.
- **`v6.16.1` — Android touch polish, lightweight denoiser default & idle DPDFNet bypass (protocol v6 compatible):**
  - Android fresh installs now default to the lightweight 16 kHz `dpdfnet_baseline` model (`DEFAULT_DPDFNET_MODEL`, bundled in APK assets) and Push-to-Talk (`DEFAULT_VOICE_MODE`).
  - `CaptureProcessor` (`crates/mumina-audio/src/pipeline.rs`) skips DPDFNet inference and resets its state once whenever muted, deafened, or Push-to-Talk idle (after `END_OF_STREAM`), while VAD mode continues running DPDFNet before VAD.
  - Touch UI & layout polish (`Theme.touch`): interactive `Flickable` touch scrolling with overlay scrollbars (disabling drag-selection on chat text), modest control/typography scaling, vertically stacked `FieldRow`/`NumberRow`, single-tap peer options, tap-to-toggle screen-share controls, inline chat message action rows, unified phone top bar with persistent voice strip and `WelcomeCard` saved servers, full safe-area in-window pages for Music/Files/Draw & Guess, keeping the Connect dialog open on TOFU prompts/errors (`connect.rs`), and resetting `mobile_pane` on disconnect (`view.rs`). See `docs/release-notes/v6.16.1.md`.
- **`v6.17.0` — Camera sharing, Linux share-audio app picker & mobile navigation dock (protocol v6 compatible):**
  - Cross-platform camera sharing on the existing presenter video track (`ScreenSourceKind::Camera`): Linux V4L2/GStreamer (`crates/mumina-video/src/capture/linux_camera.rs`), Windows Media Foundation (`windows_camera.rs`, `csrc/mumina_camera.cpp`), and Android Camera2 NV21 preview bridge (`CameraPreview.java`, `apps/desktop/src/android/camera.rs`, `crates/mumina-video/src/phone_camera.rs`) with on-demand `CAMERA` permission and foreground-only capture. Camera shares leave voice controls and saved screen-share quality/audio settings untouched.
  - Share dialog & Linux share-audio setup (`apps/desktop/src/share.rs`, `apps/desktop/ui/share_dialog.slint`): unified *Share Screen or Camera* picker (camera-only on Android), requiring an explicit app selection under **Sound from** on Linux (`ShareAudioMode::Application`) when **Share sound** is enabled, with inline guidance to play sound and click **Refresh** or turn off **Share sound**.
  - Mobile navigation dock (`apps/desktop/ui/mobile.slint`): persistent voice controls (including *Hold to talk* even while Settings is open) above a horizontally scrollable bottom bar (Channels, Chat, Draw, Files, Music, Settings), wrapped TOFU fingerprints on touch (`connect.rs`), and UI regression tests in `apps/desktop/tests/scroll.rs`. See `docs/release-notes/v6.17.0.md`.
- **`v6.18.0` — Dual cameras, Draw & Guess toolbar & guess sounds, instant Settings & Android flinging (protocol v6 compatible, client-only):**
  - Android *Rear + front cameras* source (`CameraPreview.java` multi-feed, `camera:dual`) when `getConcurrentCameraIds()` reports a rear/front pair; `mumina-video::phone_camera` composites both NV21 feeds into one RGB frame (stacked upright, side by side when turned) and rotates every frame for the live display rotation (`CameraBridge::{start -> Vec<Lens>, poll(slot), display_rotation}`).
  - Draw & Guess toolbar (`apps/desktop/ui/draw_toolbar.slint`): one unconditional layout so it sizes from its rows (rows under `if` left it zero-height, covered by the phone chat panel); `DrawView.toolbar-mode` picks wide/medium/phone rows from the space beside the side panels. Regression test `draw_tools_stay_reachable` in `apps/desktop/tests/scroll.rs`. New `SoundCue::{DrawCorrect, DrawClose}` played for correct/close guesses.
  - Settings opens from cached state (`ClientController::devices`) and refreshes devices afterwards; `refresh_devices` enumerates in `spawn_blocking`. Android `list_audio_devices` returns nothing (cpal's Oboe host probed `getMinBufferSize` over JNI per rate/channel/format/device) and device selection always uses the default.
  - `apps/desktop/src/android/motion.rs` keeps Slint fling momentum when Android animations are off, overriding the backend's reduced-motion flag through `i-slint-core` (pinned `=1.19.1`; revisit on Slint upgrades). See `docs/release-notes/v6.18.0.md`.
- **`v7.0.0` — Protocol v7: Social chat, unlimited 64×64 & server-side video emojis, multi-attachments, admin moderation & channel reordering (protocol v7):**
  - Chat social suite: replies with live excerpts, pinned messages, identity-bound `@mentions`, durable send receipts with retry, 48×48 user avatars, typing indicators (`SetTyping`/`SocialEvent::Typing`), AEAD-encrypted message edit history (`FetchEditHistory`/`EditHistory` + `EditHistoryDialog`), and persisted per-channel unread/mention read cursors (`MarkRead`/`SocialEvent::ReadState` + `NEW MESSAGES` divider & `@N` mention badges).
  - Unlimited 64×64 server emojis (no premade emojis, no per-server limit): hash-indexed `EmojiCatalog` + local disk cache + `FetchEmojis` on connect; server-side FFmpeg video-to-emoji conversion (`CreateVideoEmoji` in anonymous `memfd`, up to 2 min input, frame-skipped to 5 s at 10 fps, original video deleted immediately); searchable chat emoji picker, `:shortcode` autocomplete, reaction search, and context-aware scaling in chat.
  - Multiple attachments per chat message (`MAX_MESSAGE_ATTACHMENTS = 8`, `message_attachments` table, multi-file picker/staging/upload, inline cards for all attachments).
  - Admin moderation controls (`ServerMutePeer`, `MovePeer`, `KickPeer` / `Kicked`) in the peer context menu, and persisted channel ordering (`position` on `ChannelInfo`, `ReorderChannels` / `ChannelsReordered`, Move up / Move down in the channel menu). See `docs/release-notes/v7.0.0.md`.
- **`v7.0.1` — Emoji UI stability, desktop typing indicator height & SVG emoji icon (protocol v7 compatible, client-only):**
  - Diffs `Store.{custom_emoji,emoji_choices,emoji_search_results,emoji_autocomplete}` in place via `ui_util::sync_model` and ticks animated frames in place across pickers and `app.chat_rows` reactions/body emojis instead of replacing `ModelRc` every 100 ms.
  - Constrains `vertical-stretch: 0` on the chat composer, typing indicator text, and `ChatEmojiPicker` so the typing indicator stays single-line on desktop.
  - Adds `apps/desktop/ui/icons/emoji.svg` and replaces the `☺`/`+☺` glyphs on the composer emoji button and message reaction buttons for mobile/Android compatibility. See `docs/release-notes/v7.0.1.md`.
- **Current Milestone:** All core roadmap Milestones (0–6) are implemented and verified! Ready for real-world multi-machine & Windows screen-sharing testing and polish.
- Always update this section when a Milestone is completed so the next agent knows the exact state of the project immediately.
