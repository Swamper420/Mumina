# AGENTS.md — Mumina Engineering & Shipping Guide

This repository (**Mumina**) is an AI-agent-built, private, self-hosted VoIP and persistent messaging application for small trusted groups.

Before writing code, read [ARCHITECTURE.md](./ARCHITECTURE.md) for the full system blueprint. This file defines the **rules, invariants, Graphify workflow, and verification gates** every agent must follow so the codebase stays maintainable and ships working software.

---

## 1. Prime Directive & Scope Discipline

1. **Ship vertical slices, not horizontal frameworks.** Never leave half-built layers; every change should build, pass tests, and work end-to-end.
2. **Optimize for small groups.** Reject enterprise bloat. Do NOT introduce:
   - Microservices, Docker-only dependencies, Redis, Postgres, or external DB servers (SQLite only).
   - Open registration, passwords, OAuth/OIDC, email verification, or complex RBAC. Accounts are invite-only with three roles (member, admin, bot), see `docs/adr/0016-accounts-and-devices.md`. An admin can also be a SuperUser, who runs the server from the app (`docs/adr/0025-superuser.md`).
   - Full Signal/MLS E2EE ratchets (security model is TLS 1.3 in transit + server-side AEAD at rest).
   - WebRTC (transport is single-port QUIC via `quinn`).
   - WebView/web UI stacks for desktop/Android (Tauri, Electron, React) or third-party UI kits, including Slint's `std-widgets.slint`. The desktop & Android UI is native Slint with the in-house Dark Aero kit (`apps/desktop/ui/widgets*.slint`). A self-hosted zero-Node browser/iOS PWA served by `mumina-server --features web` is permitted per `docs/adr/0017-web-ios-pwa-client.md`.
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
  mumina-photo/         Pure photo editing (steps, painter, gestures) and removal of hidden data from photos and videos. ZERO tokio, ZERO Slint.
  mumina-crypto/        Ed25519 identity, TOFU fingerprints, XChaCha20-Poly1305 AEAD. ZERO net/tokio.
  mumina-audio/         cpal I/O, ringbuf, rubato, Denoiser trait (DPDFNet), VAD, Opus, jitter buffer, mixer. ZERO net/GUI.
  mumina-video/         Cross-platform screen capture (Wayland portal/PipeWire, X11, DXGI/GDI, Synthetic), runtime-loaded FFmpeg H.264 HW encode/decode shim, video converter (`convert/`). ZERO net/tokio/GUI.
  mumina-net/           quinn QUIC client/server, rustls TOFU verifier, stream mux, datagram IO.
  mumina-server/        Linux server binary: SFU router, Mumble-style auth, SQLite + AEAD store, media blobs.
  mumina-session/       Shared headless QUIC sessions, auth, chat, transfers, files, bot panels and watch-party clocks. NO audio/video or GUI dependencies.
  mumina-client-core/   Headless client engine (net + audio + hotkeys + typed ClientSettings). Testable without GUI!
  mumina-arcade/        Pure: manifest, `.mgame` files, events and calls of games, graphics commands, wire types. ZERO I/O, ZERO tokio, ZERO sandbox.
  mumina-arcade-host/   The sandbox (wasmtime) with its limits. ZERO net/GUI.
  mumina-arcade-gpu/    Carries out a game's graphics commands with wgpu. ZERO GUI.
  mumina-arcade-server/ Optional (feature `arcade`): arcade folder, rooms, saved data. Never depends on mumina-server.
  mumina-arcade-client/ Optional (feature `arcade`): downloads and runs games on top of client-core. Headless, NO GUI.
  mumina-arcade-sdk/    For games only: traits, calls, wgpu backend, sound, tests, the Cubes example.
  mumina-arcade-slint/  For games only: Slint with Mumina's widgets inside the sandbox.
  mumina-arcade-tool/   `mumina-arcade` CLI: pack, inspect and try games.
  mumina-bot/           Bot SDK + `mumina-bot` CLI on top of mumina-session: hear/speak (dedicated Opus OS threads), chat, host watch parties, `mumina-bot-bridge` (JSON lines over stdio for non-Rust bots). NO GUI.
  mumina-e2e-tests/     Loopback tests of client-core against a real mumina-server (test targets only, `publish = false`).
  mumina-update/        Linux `mumina-update`: Minisign-verified self-updater for the server & bot release bundles (root systemd timer, symlinked releases, health-checked rollback). Feature `client`: update logic of the desktop & Android client. Only Mumina dep: mumina-delta (with `client`).
  mumina-delta/         Binary patches between client releases, and the `mumina-delta` tool that release CI makes them with. ZERO net/tokio.
apps/
  desktop/
    src/                Native Slint client (`mumina-desktop`): thin view layer mapping ClientController snapshots/events onto Slint globals; updater. NO net/audio/crypto logic.
    ui/                 `.slint` markup: Dark Aero widget kit, main window, dialogs, settings tabs.
    packaging/          AppImage (linux/) and per-user NSIS installer (windows/) used by release CI.
    src/android/        Android-only glue for the same client (JNI to MuminaActivity, storage paths, picker, Back, voice service).
  android/              `mumina-android` cdylib (`android_main`), Java NativeActivity + services, manifest, Gradle-free `build-apk.sh` and LGPL `build-ffmpeg.sh`.
```

### Enforced Boundary Rules
- **Respect the DAG:** `mumina-protocol` and `mumina-crypto` are leaf crates. Never invert dependencies.
- **Headless-first testing:** Every client feature (connect, auth, join channel, send/receive voice, chat, media upload/download, settings update) MUST live in `mumina-client-core` (games: `mumina-arcade-client`) so it can be integration-tested against `mumina-server` (in `crates/mumina-e2e-tests`) via `cargo test` without launching the desktop UI or a display server.
- **No games here:** Games are plugins with repositories of their own ([docs/ARCADE.md](./docs/ARCADE.md)). The arcade itself is behind the `arcade` feature, and the main window and the core crates must build without it (`cargo check-core`).
- **The arcade API is a promise:** Everything a game sees (`mumina-arcade::{abi, gpu, manifest}`) may grow, but never change, without raising `ARCADE_API`. Games never get a call that reaches files, the network or other people's data.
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
- SQLite queries (`rusqlite`) and file I/O run inside `tokio::task::spawn_blocking`.

### 4.3 DPDFNet Noise Cancellation Contract
- Always implement noise cancellation behind the `Denoiser` trait in `mumina-audio` (`BypassDenoiser`, `DpdfNetDenoiser`).
- Target [`suyash-singh101/fast-dpdfnet`](https://github.com/suyash-singh101/fast-dpdfnet) / [`Ceva-IP/DPDFNet`](https://github.com/ceva-ip/DPDFNet) streaming 48 kHz models (10 ms hop = 480 samples; default `dpdfnet2_48khz_hr`).
- Run DPDFNet **before** VAD and Opus encoding on the client.
- Keep inference budget **< 4 ms per 10 ms hop** (RTF < 0.4) on standard desktop CPUs; write a benchmark/unit test verifying latency and finite non-NaN output on synthetic PCM audio.
- **Never commit binary `.onnx` / model weight files to Git.** Track URLs and SHA-256 checksums in `models/manifest.json` and load verified weights from the OS app data directory.

### 4.4 Security & Cryptography (`mumina-crypto`)
- Use only audited RustCrypto crates (`ed25519-dalek`, `chacha20poly1305`, `blake3`, `rcgen`, `rustls`). Never write custom cryptographic primitives.
- Always generate nonces/keys from the OS CSPRNG through `mumina_crypto::random_bytes` (`SysRng`). Never reuse a nonce under the same key.
- Always bind Associated Data (AAD) for `XChaCha20-Poly1305`:
  - Chat messages: bind `channel_id`, `message_id`, `sender_pubkey`.
  - Chunked media blobs: bind `media_id`, `chunk_index`, and `is_final` flag.
- Auth challenge signatures MUST bind both the server nonce AND the server TLS certificate SHA-256 fingerprint (prevents MITM relay).
- Server MUST overwrite/validate `SenderId` on forwarded voice datagrams using the authenticated QUIC session—never trust client-claimed sender IDs.
- Permissions follow the server's `AccountId`, role and SuperUser flag. Never trust an account, role or flag a client claims. SuperUser requests never take a path, an address or a command. Store invite tokens and pairing codes only as SHA-256 digests.
- Never log invite tokens, pairing codes, private keys (`identity.key`, `server.key.pem`), or `storage.key`. Never commit keys, certs, or `*.db` files to Git.
- Enforce server-side upload size limits (`max_upload_bytes`), storage quotas, and safe filename sanitization.

### 4.5 Cross-Platform Client Discipline (Linux + Windows + Android)
- `mumina-server` targets Linux; all client crates (`mumina-audio`, `mumina-client-core`, `apps/desktop`) MUST compile cleanly on both **Linux** and **Windows**, and for **Android** (`aarch64-linux-android`, built by `apps/android/build-apk.sh`).
- **Android:** winit-only code stays behind `#[cfg(not(target_os = "android"))]`; Android equivalents go in `apps/desktop/src/android/`. Touch layouts are gated on `Theme.touch` (preview on the desktop with `MUMINA_TOUCH_UI=1`) so the desktop look never changes. Back is handled by `AppWindow.handle-back()` (called from Java, whatever has focus). See `docs/adr/0013-android-client.md`.
- Isolate OS-specific code (global PTT hotkeys, WASAPI/PipeWire device quirks, config paths) behind traits with clean `#[cfg(target_os = "windows")]` and `#[cfg(target_os = "linux")]` modules.
- **Linux Wayland PTT:** Do not assume X11-only global hooks work everywhere. Support `xdg-desktop-portal` `GlobalShortcuts` (`ashpd`) on Wayland alongside X11 and optional `evdev` fallback.
- Never hardcode `/` path separators or home paths—use `std::path::PathBuf` and `directories::ProjectDirs`.

### 4.6 UI Rules (Windows 7 Aero)
- **Visual Identity:** Authentic, crisp Windows 7 Aero styling (steel-blue/silver gradients, 1px dark outer border + 1px glossy inner highlight, beveled controls, inset inputs, classic status LEDs, Segoe UI / system sans-serif at `12–13px`). The chat is for reading, so its text and buttons are larger (`Theme.chat-*`, `AeroButton { roomy: true; }`).
- **Animations:** Allowed, but keep them short and purposeful (hover/press feedback, smooth scrolling). Never let one delay input or slow scrolling down, and keep idle CPU/GPU near zero (no looping animations while nothing changes).
- **In-house controls only:** Do NOT import `std-widgets.slint`; add any missing control to the in-house kit (`widgets_base/layout/input/window.slint`, re-exported by `widgets.slint`).
- **Simple Main Screen, Exhaustive Advanced Settings:**
  - Keep the main chat + voice window compact and uncluttered.
  - Settings defaults to **Basic Mode** (devices, volume, PTT/VAD, noise cancellation toggle, bookmarks, account and devices, invites).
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
   While iterating, `cargo check-core`, `clippy-core` and `test-core` (`.cargo/config.toml`) skip the arcade crates' own targets, and `cargo dev-ui` runs the desktop client with `.slint` hot reload. With several worktrees side by side, prefix cargo with `scripts/with-sccache.sh`.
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
- Keep changes tightly scoped to one task.
- Prefer real unit + loopback integration tests over mocks for `mumina-protocol`, `mumina-crypto`, `mumina-net`, `mumina-server`, and `mumina-client-core`.
- Treat compiler warnings as errors (`-D warnings`). Never silence warnings with blanket `#[allow(...)]` unless accompanied by a brief justification comment.
- **Keep `target/` lean (< 10 GiB):** Cargo never garbage-collects old artifacts in `target/debug/{deps,incremental}`. `[profile.dev]` strips third-party DWARF info (`debug = false`) and uses `line-tables-only` for workspace crates, and the local post-commit hook reports excess usage. Run `cargo clean` for stale artifacts only when all builds, tests and clients using that target directory are idle. Never delete artifacts from a background commit hook.
- **Pre-release pinned dependency check:** Before cutting a release, run `python3 scripts/check_pinned_deps.py` (uses a 7-day cooldown by default; pass `--apply` to download, SHA-256-verify, and bump pinned FFmpeg, ONNX Runtime, AppImage tooling, and `@tauri-apps/cli` versions in `.github/workflows/release.yml` and `apps/android/build-ffmpeg.sh`).

---

## 6. Common Agent Pitfalls (Explicitly Avoid)

| Pitfall | Correct Approach |
|---|---|
| Putting audio or QUIC logic inside `apps/desktop` | Put it in `mumina-audio` / `mumina-client-core`; keep `apps/desktop` a thin view layer. |
| Calling `rusqlite` directly inside an `async fn` | Wrap in `tokio::task::spawn_blocking`. |
| Using `Mutex` or `Vec::push` inside `cpal` audio callbacks | Pre-allocate buffers and use lock-free SPSC `ringbuf`. |
| Sending voice over reliable QUIC streams | Voice ALWAYS uses QUIC unreliable datagrams (`send_datagram` / `read_datagram`). |
| Relying on `serde` untyped JSON for wire protocol or UI state | Use versioned typed structs in `mumina-protocol` (CBOR for streams, fixed binary header for voice datagrams). |
| Using Slint std-widgets or a third-party component kit | Add the control to the in-house Dark Aero kit (`apps/desktop/ui/widgets*.slint`). |
| A card or side panel that needs more height than the smallest window has | Put the content in `ScrollView` and size the card `min(<space there is>, natural-height)`. Add the screen to `apps/desktop/src/fit.rs`, which clicks the last button at the smallest window size. |
| Committing `*.onnx`, `*.db`, `*.key`, or `graphify-out/graph.html` bloat | Keep `.gitignore` and `.graphifyignore` respected at all times. |

---

## 7. Current Project Status

- **Current release:** `v10.5.0` (`PROTOCOL_VERSION = 10`). See [docs/release-notes/v10.5.0.md](./docs/release-notes/v10.5.0.md), [ADR 0021](./docs/adr/0021-protocol-v10-robust-voice.md), [ADR 0022](./docs/adr/0022-h264-only-measured-screen-sharing.md), [ADR 0023](./docs/adr/0023-folders-in-shared-files.md), [ADR 0025](./docs/adr/0025-superuser.md), [ADR 0026](./docs/adr/0026-photo-and-video-editor.md), and [ADR 0027](./docs/adr/0027-arcade-plugins.md).
- **Shipping targets:**
  - Linux server & bot bundles (`x86_64` and `aarch64`) with `mumina-update` signed auto-updates.
  - Native Slint desktop client (`apps/desktop`) as Linux `.AppImage` and Windows per-user NSIS `.exe`.
  - Android `arm64-v8a` APK (`apps/android`, built via `apps/android/build-apk.sh`, no Gradle).
- **CI & dependency automation:** Release & verification workflow in `.github/workflows/release.yml` (pushes to `main` run lint, tests and the Android build; the other packages are built for tags, and twice a week to keep the caches warm; only `main` saves Rust caches), client patches from the last 5 releases (`scripts/make_deltas.py`, [ADR 0024](./docs/adr/0024-delta-updates.md)), daily RustSec audit in `.github/workflows/audit.yml`, Dependabot with cooldowns in `.github/dependabot.yml`, and pre-release pinned-binary checker in `scripts/check_pinned_deps.py`.
- **History & design decisions:** See `docs/release-notes/` for per-release changelogs and `docs/adr/` for Architecture Decision Records.
