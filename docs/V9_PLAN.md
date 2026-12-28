# Mumina v9 Master Plan: Build Speed, Arcade Separation, Multi-Device Accounts & iOS Web PWA

This blueprint captures all finalized architectural decisions for Mumina's `v8.5.1 → v9.0` evolution across five pillars:

1. **Cutting iteration, swarm, and Android APK build times**
2. **Separating all games (`66,081` LOC / `38.1%` of the repo) into an optional desktop-only Arcade layer**
3. **Passwordless invite-only servers & multi-device user accounts (`PROTOCOL_VERSION = 9`)**
4. **Core `v9` maintainability refactoring (`mumina-session`, Desktop presenters, lock slimming, file splits)**
5. **Single-binary self-hosted Web / iOS PWA client (zero Apple account, zero Node server bloat)**

---

## Status (2026-12-28)

`v8.5.1` is still the released version. The v9 work below is on `main` but not released, and the workspace version is still `8.5.1`.

| Phase | State |
|---|---|
| 1. Build speed | Done |
| 2. Arcade separation | Done (ADR 0018) |
| 3. Protocol v9, accounts, invites, devices | Code and docs done (ADR 0016), two checks left (below) |
| 4. Maintainability | Partly done, paused |
| 5. Web / iOS PWA | Not started (ADR 0017 is reserved for it) |

**Phase 3, verified:** the last full test run passed (core 768 passed, 8 skipped; UI 180 passed, 4 skipped), and so did the full desktop clippy and `cargo fmt --check`. Upgrading a server from the published v8.5.1 binaries, going back to v8.5.1 and upgrading again kept all messages. The upgraded identities were bots; human ones are covered by unit tests only.

**Phase 3, still to run:**
- `apps/android/build-apk.sh --clippy --abi arm64-v8a` (interrupted, no result)
- `cargo test -p mumina-server --no-default-features` (last run in Phase 2)

**Not tested in v9 so far:** a Windows build, a full APK build, the Docker build, `cargo dev-ui` as a running app and `scripts/with-sccache.sh`.

**Phase 4, done:** `mumina-crypto` split into modules, `argon2` removed, and the video capture `linux.rs`, `blobs.rs` and music `library.rs` split.

**Phase 4, to do** (nothing of this is in the tree yet):
- `crates/mumina-session`: session, transfers, files, bot panels, watch-party registry, invite parsing and `ClientError`, without audio or video dependencies. `mumina-client-core` re-exports it at today's paths. `mumina-bot` moves to it, with `cpal`, `ort` and `rustfft` behind a default feature of `mumina-audio`.
- `WatchPartyHub` with its own lock, outside `RwLock<ServerState>`. Keep the cases one lock covers today correct: a channel emptying or being deleted, and somebody joining while a party changes.
- Check that a device or account revoked in v9 can't return when a server goes back to v8 and is upgraded again (`store/accounts/migrate.rs`). Not checked yet.
- Desktop `UiContext` and presenters, `PageId`, a data-driven mobile dock.
- `ControllerState` grouped into sub-structs.
- Split the files over 900 lines: `apps/desktop/src/chat.rs`, `mumina-bot/src/bot.rs`, `mumina-client-core/src/video/sink.rs`, `mumina-bot/tests/music_bot_e2e.rs`.

**Before the v9.0 release:** refresh Graphify (`graphify extract . --code-only --cargo`), run `cargo clean` (`target/` is far over 10 GiB), take new README screenshots, write the release notes and bump the version.

**Known limits:** `ClientSnapshot.capabilities` updates only on reconnect, and two devices of one account count as two Draw & Guess players.

---

## 0. Baseline Audit Summary (`v8.5.1` — `173,638` LOC)

| Subsystem | Rust LOC | Slint LOC | Total LOC | Share | Target Disposition in `v9` |
|---|---:|---:|---:|---:|---|
| **Core VoIP, Chat, Files, Screen Share, Crypto, SFU** | 76,241 | 13,047 | **89,288** | 51.4% | Core workspace (all platforms + Web/iOS) |
| **Music Bot & Music Player UI** | 15,388 | 2,881 | **18,269** | 10.5% | Core feature (isolated behind clean UI presenter; included in Web/iOS) |
| **Pet Chickens (`mumina-chicken` / `coop`)** | 23,695 | 4,380 | **28,075** | 16.2% | Optional Arcade (`default = ["games"]` on desktop/server; excluded on Android & Web; roaming ledge dropped) |
| **Racing (`mumina-racing` + course renderer/UI)** | 24,065 | 2,546 | **26,611** | 15.3% | Optional Arcade (`default = ["games"]` on desktop/server; excluded on Android & Web) |
| **Draw & Guess (`mumina-draw` + rasterizer/UI)** | 8,987 | 2,408 | **11,395** | 6.6% | Optional Arcade (`default = ["games"]` on desktop/server; excluded on Android & Web; moved to room lobbies on `StreamKind::DrawGame`) |

### Root Build Bottlenecks Verified in `target/` & Build Scripts

- **Slint monolithic codegen:** [`apps/desktop/ui/build.rs`](../apps/desktop/ui/build.rs) compiles all 81 `.slint` files into a **`967,200`-line (`84.32 MB`) `out/app.rs`** (`incremental = false`), producing an **`884 MB` `.rlib`** and **`194 MB` `.rmeta`**. With `slint/live-preview`, `out/app.rs` drops **82× to `1.02 MB` (`19 MB` `.rlib`)**.
- **Cargo feature-unification thrashing:** Conflicting `tokio` features across [`Cargo.toml`](../Cargo.toml), [`crates/mumina-server/Cargo.toml`](../crates/mumina-server/Cargo.toml), and [`crates/mumina-bot/Cargo.toml`](../crates/mumina-bot/Cargo.toml) (plus split `slint` features) created `32` cached `tokio` builds and `44` cached `mumina-net` builds, forcing full async-tree rebuilds whenever switching Cargo commands.
- **Desktop test binary explosion:** `8` separate integration test roots in `apps/desktop/tests/` link `8 × ~485 MB` binaries (`~3.9 GB` + `2 × 684 MB` lib/bin targets = **`5.2 GB` linked** per full test pass).
- **`mumina-protocol` & `mumina-client-core` blast radius:** Game DTOs inside [`crates/mumina-protocol`](../crates/mumina-protocol/src/lib.rs) trigger full-workspace rebuilds on any game edit, and `mumina-server` in [`crates/mumina-client-core/Cargo.toml`](../crates/mumina-client-core/Cargo.toml) `[dev-dependencies]` blocks client unit tests behind bundled C SQLite (`rusqlite`) + `icu_*`.
- **Android & swarm friction:** [`apps/android/build-apk.sh`](../apps/android/build-apk.sh) runs `--clippy` with `PROFILE=release` and `-j 2`, while compiling all 66k LOC of games (including 26.6k LOC of desktop-only Racing); `sccache` is unused across swarm worktrees; and debug-mode `argon2` burns CPU across 35+ E2E test startups.

---

## 1. Build-Time & Multi-Agent Swarm Optimization Plan

1. **Unify Workspace Features in Root [`Cargo.toml`](../Cargo.toml):**
   - Add `"io-util"`, `"io-std"`, and `"process"` to `[workspace.dependencies] tokio` (internal `tokio` modules, zero new external crates).
   - Align target-conditional `slint` features across [`apps/desktop/Cargo.toml`](../apps/desktop/Cargo.toml) and [`apps/desktop/ui/Cargo.toml`](../apps/desktop/ui/Cargo.toml) so `-p mumina-desktop-ui`, `-p mumina-desktop`, and `--workspace` share one `slint` fingerprint.
2. **Isolated Fast UI Loop (`cargo dev-ui`):**
   - Add an opt-in `preview` feature on `mumina-desktop` / `mumina-desktop-ui` (`slint/live-preview` + `SLINT_LIVE_PREVIEW=1` in `build.rs`).
   - Add `.cargo/config.toml` alias `dev-ui = "run --target-dir target/preview -p mumina-desktop --no-default-features --features preview"` so `.slint` edits hot-reload in `0 s` and Rust UI edits link against a `19 MB` `.rlib` without polluting `target/`.
3. **Consolidate Desktop Headless UI Tests (`8 → 2` Binaries):**
   - Merge `composer.rs`, `scroll.rs`, and `sounds.rs` into a single `apps/desktop/tests/core_ui/main.rs` sharing a `MinimalSoftwareWindow` harness (modeled on [`apps/desktop/src/fit.rs`](../apps/desktop/src/fit.rs)).
   - Move `coop*.rs` and `racing_editor.rs` into a single `games_ui` test binary inside the new Arcade UI crate.
4. **Decouple E2E Loopback Tests into `crates/mumina-e2e-tests`:**
   - Move `crates/mumina-client-core/tests/{collaboration,realtime,session}` into a `publish = false` workspace member `crates/mumina-e2e-tests`.
   - Drop `mumina-server` from `mumina-client-core` `[dev-dependencies]` so `cargo test -p mumina-client-core --lib` runs in ~1–2 s and `mumina-client-core` compiles in parallel with `mumina-server`.
5. **Fix [`apps/android/build-apk.sh`](../apps/android/build-apk.sh) & Permanently Strip Games from Android:**
   - Force `PROFILE=debug` when `--clippy` is passed (unless `--release` is explicitly requested) and scale default `CARGO_BUILD_JOBS` from available cores/RAM instead of hardcoded `2`.
   - Depend on `mumina-desktop` with `default-features = false` in [`apps/android/Cargo.toml`](../apps/android/Cargo.toml) so Android never compiles any of the 66k LOC of games.
6. **Core-Only Cargo Aliases & Multi-Worktree Swarm `sccache` Helper:**
   - Commit `.cargo/config.toml` aliases (`check-core`, `clippy-core`, `test-core`, `run-core` passing `--no-default-features`, plus `cargo nextest` integration).
   - Add `scripts/with-sccache.sh` setting `RUSTC_WRAPPER=sccache` and `SCCACHE_BASEDIRS` (workspace parent dir) for parallel `/swarm` worktrees so all 300+ third-party crates share `~/.cache/sccache` while single-tree dev retains `rustc` incremental compilation.

---

## 2. Game Separation Architecture ("Mumina Arcade")

> [!IMPORTANT]
> **Settled Boundary Rules:**
> - **Desktop & Server:** Games live in isolated workspace crates + a dedicated `mumina-games-ui` Slint crate, enabled for releases via `default = ["games"]` and skipped completely via `--no-default-features`.
> - **Main Window Surface:** `AppWindow` (`mumina-desktop-ui`) becomes **100% game-free**—no embedded `DrawView`/`CoopView`, no `RaceWindow` re-export, no roaming chickens (`RoamLedge` and `ClientSettings.roaming_chickens` are removed), and no scattered game buttons in the chat header or sidebar. A single **Arcade** menu item on desktop opens `RaceWindow`, `DrawWindow`, or `CoopWindow` directly.
> - **Android & Web/iOS:** Strictly Core communication + Music/Files/Watch-Parties (**zero games**).

```mermaid
flowchart TD
    subgraph Leaf["Pure Leaf Crates (ZERO I/O, ZERO Tokio)"]
        Proto["mumina-protocol v9 (Core Wire Only + Reserved StreamKind Bytes)"]
        Crypto["mumina-crypto (Ed25519, TOFU, XChaCha20-Poly1305 — Argon2 Removed)"]
        Race["mumina-racing (Physics, Circuits + Course/Car Pixel Renderer + Wire DTOs)"]
        Chicken["mumina-chicken (Rules, Battles, Sprites + Procedural SFX + Wire DTOs)"]
        Draw["mumina-draw (NEW: Engine, Word Matcher, Canvas + IEEE-Exact Rasterizer + Wire DTOs)"]
    end

    subgraph Core["Core Application (Linux, Windows, Android, Bots, Web Core)"]
        Audio["mumina-audio (RT-Safe VoIP, DPDFNet, Opus, Jitter, Mixer)"]
        Video["mumina-video (Capture, FFmpeg H.264/Media, JPEG Tiles)"]
        Net["mumina-net (QUIC Transport & Framing)"]
        Session["mumina-session (NEW: Auth v9, Accounts/Invites, Chat, Files, WatchParty, BotPanels)"]
        ClientCore["mumina-client-core (Native Audio/Video/Hotkeys Controller)"]
        DesktopUI["mumina-desktop-ui (AppWindow, Chat, Files, Music, Settings — ZERO Games)"]
    end

    subgraph Arcade["Desktop & Server Optional Arcade (feature = 'games')"]
        GamesServer["mumina-games-server (RacingHub, DrawRoomHub, Opt-In CoopHub + SQLite Game Store)"]
        GamesClient["mumina-games-client (Race Driver/Sound, Coop Client/Cluck, LocalDrawGame)"]
        GamesUI["mumina-games-ui (Standalone RaceWindow, DrawWindow, CoopWindow)"]
    end

    Proto --> Net --> Session --> ClientCore
    Crypto --> Net
    Audio --> ClientCore
    Video --> ClientCore
    ClientCore --> Desktop["apps/desktop"]
    DesktopUI --> Desktop
    Desktop -- "default-features = false (No Games)" --> Android["apps/android"]

    Proto --> Race & Chicken & Draw
    Race & Chicken & Draw --> GamesClient & GamesServer
    Session --> GamesClient
    GamesClient -. "feature = games" .-> Desktop
    GamesUI -. "feature = games" .-> Desktop
    GamesServer -. "feature = games" .-> Server["mumina-server"]
```

### Specific Game Refactorings

1. **Extract `crates/mumina-draw`:** Consolidate `DrawCanvas` + wire types, [`crates/mumina-server/src/draw_game/engine.rs`](../crates/mumina-server/src/draw_game/engine.rs) (`icu_normalizer` / `icu_properties` removed from core `mumina-server`), and the deterministic rasterizer/flood-fill/mask engine from `apps/desktop/src/draw_{surface,mask,select,input}.rs` (`~2,450` LOC).
2. **Move Pure Renderers & SFX Out of Core Crates:** Move `apps/desktop/src/racing/{render,course,relief,art,dents,wings,trails,smoke}.rs` (`~3,500+` LOC) into `mumina-racing::render`, and move `crates/mumina-audio/src/chicken_sfx/` (`1,390` LOC) into `mumina-chicken::sfx`.
3. **Protocol `v9` Stream Isolation & Room-Based Draw & Guess:**
   - Remove `DrawGame`, `DrawGameEvent`, and `active_draw_games` from [`crates/mumina-protocol/src/control.rs`](../crates/mumina-protocol/src/control.rs) (`ControlMessage` and `AuthOk`).
   - Give Draw & Guess its own optional `StreamKind::DrawGame = 0x11` with **Racing-style named server rooms** (`DrawRoomHub`, completely decoupled from chat `ChannelId` and `ServerState`).
   - Route the `Draw → Chickens` hat-drop reward through an internal `mumina-games-server` event channel instead of coupling `ServerState` to `Coop`.
4. **Server `[games]` Config & Opt-In Pet Chickens:**
   - Add `[games]` to `mumina-server.toml` (`enabled = true`, `racing = true`, `draw = true`, `chickens = true`) and advertise enabled games in `ServerHello` / `AuthOk` capabilities so desktop hides disabled games cleanly.
   - **Opt-in chicken lifecycle:** Do **not** auto-create a chicken row or run the 14-day neglect clock on `Control` auth. Create and track a user's chicken only after that `AccountId` first opens `StreamKind::Coop`—ensuring Android-only and iOS-only users never get phantom eggs hatching or dying.

---

## 3. Invite-Only Servers & Passwordless Multi-Device Accounts (`v9`)

`PROTOCOL_VERSION = 9` makes a **clean break** from `v8`'s shared server password (`server_password_hash`) and single-device pubkey identity—with **zero passwords, zero Argon2id, zero email/OAuth**, and seamless multi-device use across Desktop, Android, and iOS Web PWA.

### 3.1 Core Identity & SQLite Schema (`mumina-server`)

Every user (or bot) has a permanent, randomly generated 32-byte **`AccountId` (`[u8; 32]`)** on the server, backed by one or more enrolled per-device Ed25519 public keys whose private keys never leave their respective devices:

- **`accounts`:**
  - `account_id BLOB PRIMARY KEY` (`32` bytes — drop-in replacement for `PublicKeyBytes` across `messages.sender_pubkey`, XChaCha20-Poly1305 AAD bindings, `avatars`, `reactions`, `mentions`, `channel_reads`, `attachments`, `server_emojis`, `chickens`, `race_tracks`, and `draw_word_lists`).
  - `username TEXT NOT NULL UNIQUE COLLATE NOCASE` (unique handle, e.g. `terry`, used for `@terry` mentions and admin management).
  - `display_name TEXT NOT NULL` (editable display nickname).
  - `role INTEGER NOT NULL` (`0 = Member`, `1 = Admin`, `2 = Bot`).
  - `created_at_ms INTEGER NOT NULL`, `disabled_at_ms INTEGER` (banning/disabling an account immediately disconnects and blocks all of its devices).
- **`account_devices`:**
  - `device_pubkey BLOB PRIMARY KEY` (`32`-byte Ed25519 public key).
  - `account_id BLOB NOT NULL REFERENCES accounts(account_id) ON DELETE CASCADE`.
  - `device_label TEXT NOT NULL` (e.g. `"Linux PC"`, `"Pixel 9"`, `"iPhone"`).
  - `created_at_ms INTEGER NOT NULL`, `last_seen_ms INTEGER NOT NULL`, `revoked_at_ms INTEGER`.
- **`invites`:**
  - `invite_id TEXT PRIMARY KEY` (short display ID for listing/revoking).
  - `token_sha256 BLOB NOT NULL UNIQUE` (SHA-256 digest of the 256-bit random invite secret; plaintext token is never stored).
  - `kind INTEGER NOT NULL` (`NewAccount { role: Member | Admin | Bot }` or `RecoverAccount { target_account_id }`).
  - `created_by BLOB REFERENCES accounts(account_id)`.
  - `max_uses INTEGER NOT NULL` (`1` default, or `N` / `0 = unlimited` before expiry), `uses INTEGER NOT NULL DEFAULT 0`.
  - `expires_at_ms INTEGER`, `revoked_at_ms INTEGER`, `created_at_ms INTEGER NOT NULL`.
- **`device_pairings` (in-memory table with TTL cleanup):**
  - Short-lived **8-character Crockford Base32 code** formatted `XXXX-XXXX` (`40` bits of entropy = `1.1 trillion` combinations), stored SHA-256-hashed, bound to `account_id`, valid for **5 minutes**, deleted after **1 success or 5 failed attempts** (+ per-IP rate limit).

### 3.2 Three Passwordless Auth Flows on `StreamKind::Control`

```mermaid
sequenceDiagram
    participant D1 as "Device 1 (Enrolled PC)"
    participant D2 as "Device 2 (Phone / iOS PWA)"
    participant S as "Mumina Server (v9)"

    Note over D1,S: Flow A — Bootstrap / Invite Redemption (First Device)
    S-->>D1: ServerHello (v9, nonce, server_name, capabilities)
    D1->>S: ClientAuth { device_pubkey, sig(nonce || cert_fp), RedeemInvite(token, username, display_name, device_label) }
    S-->>D1: AuthOk { session_id, account_id, username, role, channels, peers, ... }

    Note over D1,S: Flow B — Normal Reconnect (Zero Secrets Sent)
    S-->>D1: ServerHello (v9, nonce, ...)
    D1->>S: ClientAuth { device_pubkey, sig(nonce || cert_fp), EnrolledDevice }
    S-->>D1: AuthOk { ... }

    Note over D1,D2: Flow C — Multi-Device Pairing (XXXX-XXXX, 5 min TTL)
    D1->>S: CreateDevicePairing
    S-->>D1: DevicePairingCreated { code: "K7M9-P4X2", native_uri, web_url, expires_in_s: 300 }
    S-->>D2: ServerHello (v9, nonce, ...)
    D2->>S: ClientAuth { device2_pubkey, sig(nonce || cert_fp), PairDevice(code: "K7M9-P4X2", device_label: "iPhone") }
    S-->>D2: AuthOk { account_id (same as D1!), ... }
    S-->>D1: AccountDevicesUpdated (live refresh in Settings)
```

1. **Server Bootstrap & CLI Escape Hatch:**
   - `mumina-server init --data-dir /var/lib/mumina` no longer prompts for a server password. Instead, it initializes `mumina.db`, creates a single-use **Bootstrap Admin Invite**, and prints both `mumina://host:7474?invite=<token>#<cert_fp>` and (when `[web]` is enabled) `https://host:7443/#invite=<token>`.
   - CLI administration: `mumina-server invite create [--role admin|member|bot] [--max-uses N] [--expires 24h] [--recover <username>]` lets the host operator bootstrap or recover an admin account via SSH at any time without restarting the server.
   - `mumina-bot` / `mumina-music-bot`: Accepts `invite_uri` (or `--invite`) on first boot, redeems its `Bot`-role invite with its local `bot_identity.key`, and reconnects via `EnrolledDevice` challenge-response on every subsequent run.
2. **Simultaneous Multi-Device Sessions & Voice Roster Rules:**
   - An account can connect from **any number of devices simultaneously** (e.g. Desktop + Android + iPhone PWA) and **join voice on multiple devices at the same time, unmuted and undeafened like normal**.
   - Every connected device gets its own `SessionId` (`u16`) and **always appears as its own entry in the server and voice-channel roster** (`PeerInfo` carries `session_id`, `account_id`, `username`, `display_name`, and `device_label`, e.g. `Terry · Linux PC` / `Terry · iPhone`), with independent per-session local volume/mute sliders and SFU voice forwarding to all sessions except the sending `session_id` itself.
   - Social & persistent state (`ChatMessageDto`, reactions, avatars, `channel_reads` unread cursors, file ownership, admin role, and account bans) is keyed by **`AccountId`**, so reading chat or reacting on your phone syncs seamlessly with your desktop.
3. **In-App Account, Devices & Invites Management:**
   - **Settings → Account & Devices** (all users): Shows `@username`, editable `display_name`, editable `device_label`, **Link New Device** (`XXXX-XXXX` code + copyable links), and a live list of your enrolled devices with **Revoke** buttons.
   - **Settings → Members & Invites** (admins + optional `allow_member_invites` toggle allowing members to create member invites): Create single-use or multi-use/expiring Member, Admin, and Bot invites; revoke active invites; list all server accounts; promote/demote admins; ban/disable accounts (revoking all devices); and issue **Account Recovery Invites** (`RecoverAccount`) so a friend who lost all devices regains their exact `AccountId` and history.

---

## 4. Core `v9` Refactoring Pass (Maintainability)

1. **Split `crates/mumina-session` Out of `mumina-client-core` (`30,270` LOC):**
   - Move `ClientSession`, `v9` auth/invite/pairing flows, chat/files/bot-panel streams, chunked media upload/download, watch-party clock sync, and invite URI parsing into `crates/mumina-session` (~4.5k LOC).
   - Point [`crates/mumina-bot/Cargo.toml`](../crates/mumina-bot/Cargo.toml) at `mumina-session` instead of `mumina-client-core`, dropping `cpal`, `ort`, `rustfft`, `x11rb`, `hotkeys`, `MediaPlayerHub`, and `VideoSinkHub` from bot builds.
2. **Modularize [`crates/mumina-crypto`](../crates/mumina-crypto/src/lib.rs) (`931` LOC) & Remove `argon2`:**
   - Split single-file `lib.rs` into `identity.rs` (Ed25519 + `v9` challenge signatures), `tofu.rs` (SHA-256 cert fingerprints), and `aead.rs` (XChaCha20-Poly1305 + 64 KiB streaming blob encryption). Remove `argon2` from workspace dependencies completely (also eliminating 35+ debug-mode Argon2id stalls in E2E tests).
3. **Break Up Desktop `App` God-Node ([`apps/desktop/src/app.rs`](../apps/desktop/src/app.rs), `491` Graphify Edges):**
   - Replace `&Rc<App>` across 60+ UI modules with a narrow `UiContext` (`rt`, `ctrl`, `spawn`, `error`/`notice`, `sound`).
   - Encapsulate domain views into independent presenters (`ChatPresenter`, `FilesPresenter`, `MusicPresenter`, `SettingsPresenter`, `AccountInvitesPresenter`, plus optional desktop `ArcadeMenu`). Music and Files remain first-class core features.
   - Replace magic `Store.page` integers (`0..=4`) and `MobileDock` index math in [`apps/desktop/ui/mobile.slint`](../apps/desktop/ui/mobile.slint) with a clean core `PageId` (`None | Music | Files`) and data-driven mobile dock items.
4. **Slim Hot-Path `RwLock`s & Split `>900-LOC` Modules:**
   - Extract `WatchPartyHub` out of `RwLock<ServerState>` in [`crates/mumina-server/src/state.rs`](../crates/mumina-server/src/state.rs) (and `DrawRoomHub` into `mumina-games-server`), leaving `ServerState` dedicated strictly to sessions, channels, and SFU routing.
   - Group `ControllerState`'s 35 flat fields in [`crates/mumina-client-core/src/controller.rs`](../crates/mumina-client-core/src/controller.rs) into focused sub-structs (`VoiceRuntime`, `ScreenShareRuntime`, `SocialState`, `TransferHandles`).
   - Split oversized files into focused ~300–450 LOC submodules: [`crates/mumina-video/src/capture/linux.rs`](../crates/mumina-video/src/capture/linux.rs) (`1,244` LOC → `x11`, `portal_pipewire`, `v4l2`), [`crates/mumina-server/src/store/blobs.rs`](../crates/mumina-server/src/store/blobs.rs) (`1,119` LOC → `staging`, `reader`, `gc`), [`crates/mumina-bot/src/music/library.rs`](../crates/mumina-bot/src/music/library.rs) (`1,047` LOC), and [`apps/desktop/src/chat.rs`](../apps/desktop/src/chat.rs) (`928` LOC).

---

## 5. Self-Hosted Web / iOS PWA Client (Zero Apple Account)

### 5.1 Governance & Single-Binary Deployment

- **New ADR (`docs/adr/0017-web-ios-pwa-client.md`):** Explicitly amends [`AGENTS.md`](../AGENTS.md) §1.2 and [`ARCHITECTURE.md`](../ARCHITECTURE.md) §1 to permit a self-hosted browser/iOS PWA served by `mumina-server`, while keeping Linux, Windows, and Android 100% native Slint and rejecting WebRTC/Electron/Tauri/React bloat.
- **Single-Binary Server Integration (`[web]` in `mumina-server.toml`):**
  - Built directly into `mumina-server` behind an optional Cargo feature `web` (enabled in release server tarballs; off by default during fast Rust unit/clippy runs).
  - Static PWA assets (plain ES modules / vanilla TS + Dark Aero mobile CSS + compiled `mumina-web-core.wasm`) are built via standalone `scripts/build-web.sh` (`cargo build --target wasm32-unknown-unknown -p mumina-web-core` + `wasm-bindgen`) and embedded into `mumina-server`—**zero Node.js/npm runtime on the server, and zero nested WASM builds during normal `cargo check`/`test`**.

### 5.2 Transport, TLS, Audio & Media on iOS Safari / WebKit

| Layer | Design for iOS Safari & Desktop Browsers |
|---|---|
| **Transport (Audio-Blind Gateway)** | **Primary:** `WebTransport` over HTTP/3 (Baseline in Safari/iOS `26.4+` as of March 2026)—maps 1:1 to Mumina's multiplexed streams + RFC 9221 unreliable voice datagrams.<br>**Fallback (`iOS < 26.4`):** `wss://` WebSocket multiplexing CBOR streams + 18-byte voice datagrams, dropping stale outbound voice packets if a client's TCP send queue exceeds ~80 ms. Zero server-side audio decoding or mixing. |
| **HTTPS & Raw-IP Support** | Supports **both**: (1) standard TLS certs (`web.tls_cert_path` / reverse proxy / Let's Encrypt / Tailscale `*.ts.net`), and (2) an auto-generated local **Root CA (`mumina-ca.crt`) + 1-tap `/ca.mobileconfig` iOS profile** page so raw-IP servers without a domain get full trusted HTTPS/WSS/WebTransport on iPhones. |
| **Account, Invites & iOS Storage Isolation** | Generates device Ed25519 key in IndexedDB; supports `#invite=<token>` redemption, `XXXX-XXXX` multi-device pairing, **and** 1-tap device key Export/Import. When opened in a non-installed iOS Safari tab (`!navigator.standalone`), prompts the user to *Add to Home Screen* before consuming a single-use invite (or lets them pair the Home-Screen PWA in seconds via `XXXX-XXXX`). |
| **Voice Pipeline (`AudioWorklet` + WASM)** | `getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } })` engages iPhone hardware AEC & Apple Voice Isolation → `AudioWorklet` runs WASM `libopus` + Mumina's Rust `JitterBuffer`, `Normalizer`, and stereo mixer (`BypassDenoiser` surfaced honestly). Requests `navigator.wakeLock.request('screen')` while in voice; documents Apple's OS lock-screen mic suspension honestly with instant unlock reconnect. |
| **Web v1 Feature Scope** | **Voice** (VAD + Push-to-Talk + per-peer volume), **Persistent Chat** (custom animated/static server emojis, replies, pins, mentions, reactions, search, file uploads), **Shared Files**, **Screen-Share & Watch-Party viewing** (watch-only video in v1: hardware H.264 via `WebCodecs` `VideoDecoder` + `JpegTiles` fallback + authenticated HTTP `Range` media streaming from O(1)-seekable 64 KiB AEAD blobs), and **Music Bot Player controls**. **Zero games.** |

---

## 6. Phased Execution Roadmap (Vertical Slices)

Each phase ships as a self-contained, verified vertical slice (`cargo fmt`, `cargo clippy`, `cargo nextest` / `cargo test`, `graphify update .`, and doc sync):

1. **Phase 1 — Build, Swarm & Android Compile Speedups (No Wire Changes):**
   - Unify `tokio` & `slint` workspace features; add `preview` feature + `.cargo/config.toml` (`cargo dev-ui` on `target/preview`, core aliases) + `scripts/with-sccache.sh`.
   - Consolidate `apps/desktop/tests/` (`8 → 2` binaries), extract `crates/mumina-e2e-tests`, and fix `apps/android/build-apk.sh` (`--clippy` dev profile + job scaling).
2. **Phase 2 — Arcade Separation (`mumina-draw`, `mumina-games-*`, `mumina-games-ui`):**
   - Extract `crates/mumina-draw` (engine + rasterizer), move Racing pixel renderer to `mumina-racing`, move `chicken_sfx` to `mumina-chicken`, and move game wire DTOs out of `mumina-protocol`.
   - Split all 34 game `.slint` files into `mumina-games-ui`; strip roaming chickens and game views/buttons from `AppWindow` behind a single desktop **Arcade** menu item; set `default-features = false` on `apps/android`; add `[games]` server config and opt-in chicken creation.
3. **Phase 3 — Protocol `v9`: Invite-Only Servers & Multi-Device Accounts (`ADR 0016`):**
   - Remove `server_password_hash` and `argon2`; add SQLite `accounts`, `account_devices`, `invites`, and `XXXX-XXXX` `device_pairings`; move Draw & Guess to room-based `StreamKind::DrawGame`.
   - Implement `v9` bootstrap admin invite (`mumina-server init` + `mumina-server invite` CLI), bot invite enrollment, simultaneous multi-device roster/voice support, and Desktop/Android **Account & Devices** + **Members & Invites** UI.
4. **Phase 4 — Core `v9` Maintainability Refactoring:**
   - Split `crates/mumina-session` from `mumina-client-core` (repointing `mumina-bot`); modularize `mumina-crypto`; refactor Desktop `App` into `UiContext` + presenters; pull `WatchPartyHub` out of `RwLock<ServerState>`; split `>900-LOC` files.
5. **Phase 5 — Self-Hosted Web / iOS PWA Client (`ADR 0017`):**
   - Build `crates/mumina-web-core` (`wasm32-unknown-unknown`) + `AudioWorklet` Opus/jitter pipeline; add optional `[web]` audio-blind WebTransport + WebSocket gateway & raw-IP `/ca.mobileconfig` Root CA helper to `mumina-server`; build the zero-Node Dark Aero mobile PWA (`scripts/build-web.sh`) covering Voice, Chat, Files, Screen-Share/Watch-Party viewing, Music Bot panel, and Account/Invite/Device-Pairing flows.
