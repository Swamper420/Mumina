<p align="center">
  <img src="apps/desktop/icons/logo.svg" alt="Mumina" width="72" />
</p>

<h1 align="center">Mumina</h1>

<p align="center">
  Voice, screen sharing and chat for a small group, on your own server.<br/>
  Clients for Linux, Windows and Android.<br/>
  <a href="https://swamper420.github.io/Mumina/"><strong>Website</strong></a> &middot;
  <a href="https://github.com/Swamper420/Mumina/releases/latest"><strong>Releases</strong></a> &middot;
  <a href="docs/DEPLOYMENT.md"><strong>Self-Host Guide</strong></a>
</p>

<p align="center">
  <img src="docs/images/desktop.png" alt="Mumina on desktop with voice chat, a photo, custom reactions and a video" width="68%" />
  &nbsp;
  <img src="docs/images/mobile.png" alt="Mumina chat and voice controls on Android" width="27%" />
</p>

<p align="center">
  <img src="docs/images/files.png" alt="Files: a folder tree, photos in a folder and the details of one" width="48%" />
  &nbsp;
  <img src="docs/images/music.png" alt="The music player: playlists with cover art" width="48%" />
</p>

## Features

- **Voice:** Opus over QUIC, noise cancellation (DPDFNet) and echo cancellation that run on your own device, push-to-talk or voice activation, and a volume slider for each person.
- **Screen and camera sharing:** Share a screen or camera with hardware H.264 where available. Android can share the phone screen and, on Android 10+, sound from apps that allow capture.
- **Chat that stays:** replies, pins, mentions, reactions, custom emoji and search. History is stored on the server.
- **Photos and videos:** crop, draw on, brighten, blur or black out a photo, and cut or shrink a video before you send it. Location and camera details are removed. The Android app has its own camera.
- **Files:** send any file in chat and find it later under Files, or sort files into shared folders. Interrupted transfers resume.
- **Watch parties and music:** play a video in sync for the whole channel with GPU playback on supported desktops, or let the music bot take requests.
- **Bots:** write your own in Rust, or in any language that can read and write JSON lines.

There are also a few [games](docs/GAMES.md).

## Hosting

The server is one Linux program (x86_64 or ARM64) that needs one open port, `7474/udp`. It stores everything in SQLite, so there is no separate database to run. A small VPS or a home mini-PC is enough.

1. Download the server from the [latest release](https://github.com/Swamper420/Mumina/releases/latest) and follow the [setup guide](docs/DEPLOYMENT.md).
2. Open the admin invite that the setup prints, then make an invite link for each friend under **Settings → Members & Invites**.
3. They install the client from the same release page (`.AppImage`, `.exe` or `.apk`) and paste the link.

There are no passwords and no sign-up: an invite makes your account, and every device you link to it has its own key. You can be online on several devices at once. As the owner you change settings, make backups and see statistics in the app, under **Settings → Server**. The server and the clients can update themselves with signed releases.

## Security

Traffic is encrypted with TLS 1.3, and clients remember the server's certificate and warn if it changes. Messages and files are encrypted on the server's disk. This is not end-to-end encryption: whoever runs the server holds the key and could read them.

## Documentation

- [Hosting and installers](docs/DEPLOYMENT.md)
- [Bots and watch parties](docs/BOTS.md)
- [Architecture](ARCHITECTURE.md)
- [Games](docs/GAMES.md)

## Build from source

You need stable Rust, 1.96 or newer.

On Debian or Ubuntu, install these first:

```sh
sudo apt-get install build-essential cmake pkg-config libasound2-dev libdbus-1-dev \
    libfontconfig1-dev libfreetype-dev libxkbcommon-dev libopus-dev libpipewire-0.3-dev ffmpeg
```

For H.264 screen sharing and video playback, also install the FFmpeg headers (`libavcodec-dev libavutil-dev libswscale-dev libavformat-dev libswresample-dev`). Without them, screens cannot be shared or watched. Linux webcams use V4L2 directly. Linux share audio uses the PipeWire library and can capture all sound except Mumina or just one app.

```sh
# Server
cargo build --locked --release -p mumina-server

# Desktop client
cargo run --locked -p mumina-desktop

# Bots (mumina-bot, mumina-music-bot, mumina-bot-bridge)
cargo build --locked --release -p mumina-bot --bins
```

To preview the Android touch layout on desktop, run `MUMINA_TOUCH_UI=1 cargo run --locked -p mumina-desktop`. For building the Android APK, see [docs/DEPLOYMENT.md §7.0](docs/DEPLOYMENT.md#70-android-apk).

Before sending a change:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Credits

Racing circuit data: [bacinger/f1-circuits](https://github.com/bacinger/f1-circuits) (MIT), © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) (ODbL) and [Terrain Tiles on AWS](https://registry.opendata.aws/terrain-tiles/). Details are in [docs/GAMES.md](docs/GAMES.md#racing).

## License

MIT or Apache-2.0, whichever you prefer.
