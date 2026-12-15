# Mumina

Mumina is a self-hosted voice and persistent chat app for small groups of up to ten people. A Linux server handles voice, chat, shared files and screen sharing over one QUIC port. The native Slint client runs on Linux and Windows desktops and on Android phones (see [ADR 0013](docs/adr/0013-android-client.md) and [DEPLOYMENT.md §7.0](docs/DEPLOYMENT.md) for building the APK).

For installation and upgrades, see [Deployment](docs/DEPLOYMENT.md). For bot setup and the SDK, see [Bots](docs/BOTS.md). The [architecture guide](ARCHITECTURE.md) covers crate boundaries, protocol and storage.

## Share video in a voice channel

On desktop, click **Share Video** and choose a screen, window or camera. On Android, tap the camera in the voice controls, select a camera and tap **Start Camera**. Scroll the list for additional lenses or tap **Refresh** after connecting a USB camera. The list includes video cameras and individual lenses exposed by Android’s [Camera2 API](https://developer.android.com/media/camera/camera2/multi-camera). The first time, allow camera access and tap **Start Camera** again. Phones that can run two cameras at once also offer **Rear + front cameras**, which shares both in one picture: stacked while the phone is upright and side by side when it is turned. Leaving the app stops camera capture. Each presenter can share one source at a time. Your usual microphone controls apply to camera calls.

Linux webcams use GStreamer with V4L2 support (on Ubuntu, install `gstreamer1.0-tools`, `gstreamer1.0-plugins-base` and `gstreamer1.0-plugins-good`). To share screen audio on Linux, play sound in the desired app, click **Refresh** and select that app under **Sound from**. Turn off **Share sound** for video only.

## Build from source

Use stable Rust with Cargo, rustfmt and Clippy. On Ubuntu, install the Linux build and test dependencies used by [CI](.github/workflows/release.yml).

```sh
sudo apt-get install build-essential cmake pkg-config libasound2-dev libdbus-1-dev \
    libfontconfig1-dev libfreetype-dev libxkbcommon-dev libopus-dev ffmpeg
```

For native H.264 and media playback, install matching FFmpeg headers and runtime libraries before building. On Ubuntu, the development packages are `libavcodec-dev libavutil-dev libswscale-dev libavformat-dev libswresample-dev`. CI uses a pinned FFmpeg bundle. Without headers, screen sharing can still use JPEG tiles.

From the workspace root, choose the package you need.

```sh
cargo build --locked --release -p mumina-server
cargo run --locked -p mumina-desktop
cargo build --locked --release -p mumina-bot --bins
```

## Faster development checks

| Change | Command |
| --- | --- |
| Slint markup or widget bindings | `cargo check -p mumina-desktop-ui` |
| Desktop handlers or integration with Slint | `cargo check -p mumina-desktop` |
| Headless workspace | `cargo check --workspace --exclude mumina-desktop --exclude mumina-desktop-ui` |
| Client settings, connection or model handling | `cargo test -p mumina-client-core --test session` |
| Voice or screen sharing | `cargo test -p mumina-client-core --test realtime` |
| Chat, transfers, Draw & Guess or watch parties | `cargo test -p mumina-client-core --test collaboration` |

Client integration tests share three executables to reduce linking. Filter by module to run one file, for example `cargo test -p mumina-client-core --test collaboration shared_files::`. Add new test modules to the matching suite's `main.rs` so Cargo discovers them.

Cargo caches the generated Slint library across edits to desktop handlers. Use `cargo build -p mumina-desktop --timings` to see which crates rebuilt. Switching profiles, targets or dependency features can produce separate artifacts.

## Verify the workspace

Before running multiple checks at once, check available RAM and swap with `free -h` on Linux. Slint compilation, linking and Android emulators can exhaust memory when run together. If memory is tight, close the emulator, run `export CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1` and run the commands below one at a time.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

For visual changes, also run the desktop client and inspect the affected views. See [AGENTS.md](AGENTS.md) for the repository workflow.
