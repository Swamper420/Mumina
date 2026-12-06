# ADR 0002 — Hardware H.264 screen sharing, multi-stream SFU, pull-based playback

- **Status:** Accepted (supersedes the codec and renderer parts of ADR 0001)
- **Date:** 2026-12-07

## Context

The Milestone 6 JPEG dirty-tile codec (ADR 0001) is good for static desktops but cannot carry
gameplay. At 1080p60 with motion, every tile is dirty, which costs 50–150 Mbps of JPEG and saturates
a CPU core. Base64 JSON events into the webview added more per-frame cost. A viewer could also watch
only one presenter at a time, and the server cached opaque keyframes, which does not suit inter-frame
codecs.

Goals: gameplay-ready sharing (1080p60+ at 4–16 Mbps), GPU encode and decode on Linux and Windows,
several simultaneous presenters and watchers, resilience to congestion and packet bursts, and the
existing invariants: video-blind server, no GPL in shipped binaries, cross-platform builds without
libclang/bindgen.

## Decision

1. **H.264 via runtime-loaded FFmpeg (`mumina-video::hw`).**
   - A small C++ shim (`csrc/mumina_ffmpeg.cpp`) is compiled by `build.rs` against FFmpeg headers
     (from pkg-config or `MUMINA_FFMPEG_DIR`). It `dlopen`s/`LoadLibrary`s the exact library majors
     it was built against, so FFmpeg is never linked.
   - When FFmpeg is missing at runtime, every constructor returns `CodecUnavailable`. The share then
     falls back to JPEG tiles, and the UI reports the fallback (no silent stubs).
   - Encoder order is hardware first: NVENC → AMF (Windows) → Quick Sync → VA-API (Linux) → Media
     Foundation hardware MFT (Windows). Software fallback is libx264 → OpenH264 → MF software.
   - Every candidate is verified by encoding test frames before use.
   - Encoder settings: zero-latency tuning, no B-frames, CBR with a half-second VBV, forced IDR on
     demand, BT.709 limited range.
   - Decode uses VA-API/CUDA (Linux) or D3D11VA/DXVA2/CUDA (Windows) hwaccel, with a software
     fallback after repeated failures.
   - Every IDR carries SPS/PPS (`h264::ParameterSetCache`), so any watcher can join at any keyframe.
   - Releases bundle a SHA-256-pinned **LGPL** BtbN FFmpeg build (avcodec, avutil, swscale and
     swresample only).
2. **Windows capture via DXGI Desktop Duplication** (`csrc/mumina_dxgi.cpp`, Windows SDK only).
   - Capture is change-driven and paced to the target frame rate.
   - It survives mode changes and the UAC secure desktop, and falls back to GDI at runtime.
3. **Protocol v2 (breaking).**
   - Adds `VideoCodec::H264`.
   - Adds the control messages `WatchScreenShare{presenter, watch}` (several presenters per viewer),
     `RequestScreenShareKeyframe`, `ResyncScreenShare` and `VideoUplinkReport`.
   - Adds encoder and bitrate fields on `ScreenShareInfo`.
   - Adds the stream reset code `VIDEO_STREAM_RESTART_CODE`.
4. **Codec-blind multi-stream SFU relay (`mumina-server::video_relay`).**
   - Each watcher has a bounded queue and is gated on keyframes: a watcher that drops a frame skips
     to the next IDR instead of showing corruption.
   - Keyframe requests are coalesced and rate-limited (`KeyframeGate`).
   - The server estimates the presenter's uplink one-way delay and reports it (`VideoUplinkReport`)
     for delay-based adaptive bitrate.
   - The server never parses H.264; it only reads the keyframe flag in the frame header.
5. **Client pipeline (`mumina-client-core::video`).**
   - Capture thread → newest-wins slot → encode thread (paced, adaptive bitrate, halves the frame rate
     under congestion, re-encodes static frames as forced IDRs) → async writer.
   - Receive side: per-presenter `VideoSink` with chain validation, delay-based resync (watcher
     stream restart), and keyframe requests only while someone is viewing.
6. **Pull-based playback.**
   - The UI long-polls the `mumvid://` Tauri URI scheme for binary bodies, so playback has natural
     back-pressure and no base64.
   - It decodes with WebCodecs `VideoDecoder` when the webview supports H.264 (WebView2).
   - Otherwise it pulls natively decoded I420 sized to the tile and converts it to RGB with a WebGL2
     shader (WebKitGTK).

## Consequences

- Installers grow by about 40–100 MB (FFmpeg). Builds without FFmpeg headers still work (JPEG only).
- Protocol v2 servers and clients must be upgraded together.
- Native decode on WebKitGTK copies I420 through the URI scheme, about 3 MB per 1080p frame.
  Measured throughput is about 158 fps including GPU upload, enough for 60 fps. Viewer tiles request
  smaller frames when smaller.
- The DXGI capturer omits the mouse cursor, the same as GDI.
