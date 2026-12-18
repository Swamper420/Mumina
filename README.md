<p align="center">
  <img src="apps/desktop/icons/logo.svg" alt="Mumina" width="72" />
</p>

<h1 align="center">Mumina</h1>

<p align="center">
  Self-hosted voice, screen sharing, and persistent chat for private groups.<br/>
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
- **[Desktop racing](#desktop-racing)** — offline practice, a shared 16-car grid, and a track editor.
- **Simple self-hosting** — one binary, one UDP port, Ed25519 + shared-password auth with TOFU certificate pinning, and signed auto-updates for server, bots, and clients.

## Desktop racing

Open **Race** in the sidebar. Choose a color and either the faster Tojota Korolla or the more agile Tojota Nauris. **Start race** works offline. For multiplayer, connect to the same racing-enabled server and select **Join server race** before the countdown. The first driver starts the race and can return everyone to the lobby.

Use **↑ / W** to accelerate, **↓ / S** to brake or reverse, and **← → / A D** to steer. Cross each gold checkpoint line in order, then cross the checkered line in the arrow direction. Enter a green pit circle below 29 km/h for a two-second tire change and refuel. Each crew serves one car at a time. Leave the circle to use that crew again. Cars in the pits remain solid, so pick a free bay.

Ease off before a fast bend. Braking while steering swings the rear wide, and a fast crest can lift the tires clear of the track. Steering and braking take effect again on landing. Tire tracks appear on loose ground and skids leave rubber on pavement.

In **Track editor**, load Pine Bay, North Pass, or a saved circuit. **Clear** gives you a blank field. Set a brush radius of 1–16 m and drag to paint roads or shape slopes. Hover over the circuit to preview an object. Use **Rotate**, **R** or right-click for quarter turns before placing it. Bridges have a ramp at each end and room to drive underneath from the side.

Place a start line with room behind it for four rows of cars and add one or more pit crews. Select **Gate** and click two ends across the road. Add 2–24 gates in driving order. **Undo** cancels a pending end or removes the whole last gate. **Erase** works anywhere along a gate. **Save** stores the track locally and replaces any track with the same name. **Use circuit** sets up practice. In multiplayer, any driver can choose **Use for everyone** while the lobby is open.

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
