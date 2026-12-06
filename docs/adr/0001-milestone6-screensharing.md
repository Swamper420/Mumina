# ADR 0001 — Milestone 6 Screensharing over `StreamKind::VideoTrack`

- **Status:** Accepted
- **Date:** 2026-12-06

## Context

Milestone 6 adds low-latency screen sharing for Mumina's small-group (≤10 concurrent users) VoIP & messaging platform while preserving core invariants:

1. Single-port QUIC transport (`7474/udp`), reusing reserved `StreamKind::VideoTrack` (`0x10`).
2. Video-blind SFU `mumina-server` (zero decoding/transcoding on the server, zero dependency on capture/codec crates).
3. Clean cross-platform builds on Linux (Wayland + X11) and Windows without introducing C++ video codec toolchains (`nasm`, FFmpeg dev headers, or `libclang`/`pipewire-rs` bindgen) that complicate self-hosting and CI packaging.
4. Headless-first testing in `mumina-client-core` without requiring a display server or Tauri runtime.
5. Thin Tauri v2 + React UI with zero animations and reliable playback on both Linux WebKitGTK 4.1 and Windows WebView2.

## Decision

1. **Dedicated `crates/mumina-video` crate** (mirroring `mumina-audio`): ZERO `tokio`, `quinn`, or `tauri` dependencies. Never depended on by `mumina-server`.
   - **Capture backends behind `ScreenCapturer` trait:**
     - Linux Wayland: `xdg-desktop-portal` ScreenCast (`dbus`) + GStreamer `pipewiresrc` (with `grim` fallback on wlroots).
     - Linux X11: dynamically loaded `libX11` + `libXrandr` via `x11-dl` (`XGetImage`, zero link-time X11 dev deps).
     - Windows: direct Win32 GDI FFI (`EnumDisplayMonitors` + reusable `BitBlt`/`GetDIBits`, zero external Win32 crates).
     - Headless/Tests: `SyntheticScreenCapturer` generating deterministic animated RGB frames.
   - **Pure-Rust Codec (`VideoCodec::Jpeg` + `VideoCodec::JpegTiles`):**
     - Baseline YCbCr 4:2:0 JPEG encoder using AAN fast 8×8 DCT and ITU-T T.81 Annex K tables (zero `unsafe`, zero external C deps).
     - 64×64 dirty-tile differ skips static screens completely (0 kbps idle) and sends compact tile-delta payloads for partial updates; falls back to full keyframe on resolution changes, periodic intervals, watcher join (`RequestVideoKeyframe`), or >55% dirty tiles.
2. **Unidirectional QUIC `StreamKind::VideoTrack` (`0x10`) + Opt-In SFU Watching:**
   - Presenter announces share via `ControlMessage::StartScreenShare` and pushes 23-byte binary-framed `VideoFrame` packets over a client→server uni-stream.
   - Server validates session/channel, stamps authenticated `sender_id`, caches the latest opaque keyframe bytes, and forwards via bounded per-watcher queues (`try_send`, dropping frames for slow watchers so latency never snowballs) to watchers who explicitly sent `ControlMessage::WatchScreenShare`.
3. **HTML5 `<canvas>` + `createImageBitmap` Renderer:**
   - Separate `video_events_tx` broadcast channel in `ClientController` prevents video frames from ever evicting control/chat events.
   - WebView decodes JPEG keyframes and dirty tiles natively via `createImageBitmap` and composites onto `<canvas>` with zero CSS animations.

## Consequences

- Zero new C/assembly build dependencies in `.github/workflows/release.yml` on Linux or Windows.
- Desktop text/code screens share crisply with near-zero idle bandwidth and sub-second first-frame join latency.
- Future hardware-accelerated inter-frame codecs (e.g., H.264/AV1) can be added cleanly as new `VideoCodec` enum variants without breaking `VideoFrame` framing or SFU routing.
