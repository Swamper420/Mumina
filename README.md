<p align="center">
  <img src="apps/desktop/icons/logo.svg" alt="Mumina" width="72" />
</p>

<h1 align="center">Mumina</h1>

<p align="center">
  Self-hosted voice, screen sharing, and persistent chat for small groups (up to 10 people).<br/>
  Single-port QUIC Linux server with native clients for Linux, Windows, and Android.
</p>

<p align="center">
  <img src="docs/images/desktop.png" alt="Mumina desktop client" width="74%" />
  &nbsp;
  <img src="docs/images/mobile.png" alt="Mumina Android client" width="22%" />
</p>

## What it does

- **Low-latency voice** over QUIC datagrams (`7474/udp`), Opus audio, per-user volume up to 1000%, voice normalization, and client-side DPDFNet noise cancellation.
- **Screen & camera sharing** with hardware H.264 (NVENC, AMF, QSV, VA-API, Media Foundation) plus JPEG-tile fallback, share audio, and dual-camera support on Android.
- **Persistent chat & shared files** stored on the server in SQLite with XChaCha20-Poly1305 encryption at rest, replies, pins, mentions, custom static/video emojis, multi-file attachments, and resumable chunked transfers with SHA-256 deduplication.
- **Watch parties, bots & Draw & Guess** — synchronized channel video playback, a `yt-dlp` stereo music bot with an in-app player, a JSON-lines bot bridge, and a built-in drawing game.
- **Simple self-hosting** — one binary, one UDP port, Ed25519 + shared-password auth with TOFU certificate pinning, and signed auto-updates for server, bots, and clients.

## Documentation

- [Deployment & self-hosting](docs/DEPLOYMENT.md) — server setup, systemd, Docker, Android APK, and installers
- [Bots & watch parties](docs/BOTS.md) — party bot, stereo music bot, Rust SDK, and `mumina-bot-bridge`
- [Architecture](ARCHITECTURE.md) — crate layout, wire protocol, audio/video pipeline, and storage

## Build from source

Requires stable Rust (1.90+) with `rustfmt` and `clippy`.

### Linux prerequisites (Debian / Ubuntu)

```sh
sudo apt-get install build-essential cmake pkg-config libasound2-dev libdbus-1-dev \
    libfontconfig1-dev libfreetype-dev libxkbcommon-dev libopus-dev ffmpeg
```

For native H.264 screen sharing and attachment playback, also install FFmpeg development headers (`libavcodec-dev libavutil-dev libswscale-dev libavformat-dev libswresample-dev`). Without them, screen sharing falls back to JPEG tiles. Linux webcams also use GStreamer (`gstreamer1.0-tools gstreamer1.0-plugins-base gstreamer1.0-plugins-good`).

### Build & run

```sh
# Server
cargo build --locked --release -p mumina-server

# Desktop client
cargo run --locked -p mumina-desktop

# Bots (mumina-bot, mumina-music-bot, mumina-bot-bridge)
cargo build --locked --release -p mumina-bot --bins
```

To preview the Android touch layout on desktop, run `MUMINA_TOUCH_UI=1 cargo run --locked -p mumina-desktop`. For building the Android APK, see [docs/DEPLOYMENT.md §7.0](docs/DEPLOYMENT.md#70-android-apk).

### Verify

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
