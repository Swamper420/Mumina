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
- **[Pet chickens](#pet-chickens)** — an egg that hatches and levels up with your time on the server, cosmetics, a recorded cluck, hats from Draw & Guess, and turn-based battles.
- **Simple self-hosting** — one binary, one UDP port, Ed25519 + shared-password auth with TOFU certificate pinning, and signed auto-updates for server, bots, and clients.

## Desktop racing

Open **Race** in the sidebar. The tabbed panel offers **Lobby** (pick a circuit, set laps as host, ready up, kick, start), **Garage** (customize one of four body styles — **Korolla**, **Nauris**, **Vipera**, or **Brawler** — with RGB paint, accent, wheel rim finish, 6 liveries, 7 spoilers, 5 front wings, racing numbers, and a 12-point Engine/Handling/Drift tune, saved locally), and **Rooms** (browse, create, or join up to 8 concurrent multiplayer lobbies on your server). **Start race** works offline. Hold **Space** for the handbrake to kick out the tail into a drift; wings trade top speed for cornering grip, and the balance between front and rear decides whether the car understeers or oversteers at speed. Fourteen circuits are built in. Ten are real, drawn from survey data with their true corners and relief: **Spa-Francorchamps**, the **Nürburgring Nordschleife**, **Monza**, **Le Mans**, **Monaco**, **Suzuka** (with its flyover), **Silverstone**, **Interlagos**, **Mount Panorama** at Bathurst and **Laguna Seca**.

Circuit data: [bacinger/f1-circuits](https://github.com/bacinger/f1-circuits) (MIT), © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) (ODbL, for the centrelines and landmarks of the Nordschleife, Le Mans, Bathurst and Laguna Seca) and [Terrain Tiles on AWS](https://registry.opendata.aws/terrain-tiles/).

Use **↑ / W** to accelerate, **↓ / S** to brake or reverse, and **← → / A D** to steer. Touch each gold checkpoint line with any part of the car, in order, then cross the checkered line in the arrow direction. Enter a green pit circle below 29 km/h to stop for tires and fuel, then press the ten **W A S D** buttons shown, in order, to get away. You can type ahead, but a wrong button holds the crew up for a moment. Each crew serves one car at a time. Leave the circle to use that crew again. Cars in the pits remain solid, so pick a free bay.

The stock car reaches 300 km/h in under five seconds and about 480 km/h flat out; the fastest builds pass 500. To drift, steer away from the corner for a moment, then turn in and pull the handbrake. Stay on the power and hold the key to keep the slide going, and let go of the wheel to straighten up. Match your wings: a big front wing with nothing at the rear spins the car in fast corners, and a big rear wing with nothing at the front barely turns at speed. A light tank makes the car faster and more agile, until it runs dry. Worn tires grip less. Tuck in behind a fast car for a slipstream on the straights, but its dirty air takes front grip in the bends.

Ease off before a fast bend. Braking while steering swings the rear wide, and a fast crest can lift the tires clear of the track. Steering and braking take effect again on landing. Tire tracks appear on loose ground and skids leave rubber on pavement.

Start on **Harbor Loop** or choose another built-in or saved circuit in the lobby. The next checkpoint is highlighted in gold. Landing in water costs two seconds before the car returns to dry ground. The **Sound** slider controls engine, road, impact and race sounds. Set it to zero to mute the race.

Press **F11** or the full screen button to race full screen. Press **C** to switch between the whole circuit and a camera that follows your car, and zoom it with the mouse wheel or **+ / −**. The follow camera shows a minimap. After your first lap, a ghost car replays your best lap on the circuit and each checkpoint shows how far ahead (green) or behind (red) you are. Press **G** to hide the ghost. **Esc** opens the race menu. Offline practice pauses while it is open.

Fans line the bends. They step aside for nobody: hitting one costs a good part of your speed, the fan stays down for the rest of the race, and your tires leave red tracks for a few seconds.

In **Track editor**, **New** gives you a blank 1500 × 800 pixel circuit. Zoom with the wheel, pan with the middle mouse button or Shift-drag, and press **0** or click the zoom percentage to fit the circuit. **Ground** tools paint a surface, flood-fill an area, raise, lower or smooth the ground with a radius of 1–48 m. **Scenery** places trees, houses, stands, barriers, bridges, pit crews and **Fans**. Drag barriers and fans along the roadside to place a row. Rotate scenery with **R**, right-click or the **±15°** buttons. Bridges have a ramp at each end and room to drive underneath from the side.

Under **Course**, click a road with **Checkpoint** to span it, or drag to draw your own line. Add 2–24 checkpoints in driving order. Click with **Start** to place the starting grid, or drag in the driving direction to aim it, leaving room behind for four rows of cars. **Move** drags scenery, the start or a checkpoint end, and **Erase** removes scenery and checkpoints. **Ctrl+Z** and **Ctrl+Y** undo and redo up to 60 steps. The panel lists what is still missing before the circuit can be raced.

**Save** stores a copy on this device. **Share** saves a named circuit on the server for everyone connected to it. You can replace or delete your own server circuits. Choose a different name to save a copy of someone else’s circuit. Use **Refresh** in the lobby to pick up other drivers’ changes. Server saves survive restarts. **Test drive** sets up practice. In multiplayer, any driver can choose **Use for everyone** while the lobby is open. Update the server and every racing client together.

## Pet chickens

Open **Chickens** in the chat header (or the dock on a phone). Everyone gets an egg on each server. It hatches after 3 hours connected to the server, then the chicken gains a level every 3 hours, up to level 100. It grows as it levels and gains features such as a comb, tail feathers, spurs and a crest.

At every new level, pick one of two offered moves or skip. A chicken knows up to four moves; learning a fifth replaces one you choose. Under **Style**, name it, choose any feather colour and paint a pattern on it. You can also wear a hat and record a cluck of up to 2 seconds, then select **Save**. The feather colour also sets the chicken's battle type, for example red for Fire and blue for Water. Every correct guess in Draw & Guess has a one in four chance to drop a hat, from common party hats to legendary crowns.

In **Yard**, challenge another player's chicken. Each turn, both players pick a move within 45 seconds. Speed and priority decide who goes first. Types, critical hits, stat changes, burns, sleep and the other status effects work much like in classic handheld monster games. Forfeiting or disconnecting loses. The winner takes one hat of their choice from the loser.

On desktop, everyone's chickens in your current channel roam around the main window in sync. They react to your cursor, and right-clicking opens a menu to drop seeds, treats, a water bowl or a toy ball, call or shoo the chickens, pet them (and hear their cluck), or hide the overlay. You can also toggle roaming in **Settings → General**.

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
