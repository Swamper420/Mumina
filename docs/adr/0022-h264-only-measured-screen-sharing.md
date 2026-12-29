# 0022. Screen sharing: H.264 only, within a measured upload budget

Accepted for v10. Replaces the JPEG fallback and the rate control of [ADR 0001](0001-milestone6-screensharing.md) and [ADR 0002](0002-hardware-h264-video.md), and the shared audio/video track of [ADR 0005](0005-screen-share-audio.md).

## Context

Presenters had to choose a codec, a bitrate, a resolution and a frame rate. Few people know their upload, so shares either looked worse than necessary or filled the connection and made voice late. Under congestion the old rate control halved the frame rate first, which is what people notice most in a game. JPEG tiles hid missing encoders behind a picture that needed far more data and could not show motion.

## Decision

1. **Measure, then offer.** The client tests the upload to the server before a screen is shared. The dialog offers only the pairs of resolution and frame rate that fit into 60 % of the result, below the server's optional limit, and that the source delivers and the encoder sustains. There is no bitrate setting. Bitrates come from one table with 8 Mbit/s for 1080p at 60 fps as its anchor.
2. **Only a rate that was held counts.** Rates double until one does not get through, then one just below that is held for 2.6 s. A burst allowance or an extrapolation never raises the result. A test that fails gives a reason, not a default.
3. **Keep a result for 7 days per server and network.** The network is recognised by a hash of its route. Nothing readable is stored or logged. If the network changes during a share, the share pauses at once.
4. **The budget is a hard limit.** One pacer books pictures, sound and headers. No rolling second exceeds the budget. Pictures that do not fit are skipped before they are encoded.
5. **Motion first.** Under pressure the bitrate goes down first, without reopening the encoder, then the resolution, then the frame rate. Quality comes back in steps after 15 to 20 healthy seconds.
6. **H.264 only.** The JPEG codecs are gone from the wire, the server, the clients and the web version. Without a working encoder no share is announced. A viewer who cannot decode a stream is told, with Retry and Stop Watching actions, and nobody else is affected. JPEG stays for still pictures.
7. **Direct GPU pipelines and pointer capture.** Desktop capture and display keep pictures on the GPU wherever supported: Linux uses native PipeWire DMA-BUFs (`csrc/mumina_pipewire.c`, `libpipewire-0.3` loaded at runtime) into VA-API/GL, Windows uses DXGI Desktop Duplication D3D11 textures with GPU pointer compositing and D3D11 Video Processor conversion into FFmpeg hardware encoders (`D3d11`), and the viewer renders directly in Slint's OpenGL context (`apps/desktop/src/video_gl`) via EGL DMA-BUF (Linux), `WGL_NV_DX_interop2` (Windows, verified against a CPU readback on the first picture), or `EGL_ANDROID_image_native_buffer` (Android), falling back cleanly to PBO-staged NV12 shader conversion and then CPU RGBA. Every capture backend (PipeWire portal, pure-Rust X11 with XFixes, `grim -c`, DXGI, GDI) includes the visible pointer.
8. **Android MediaCodec.** Android decodes watched shares with NDK `MediaCodec` (`mumina-video::hw::mediacodec`, `AvcCodecs.java` capability enumeration via `VideoCapabilities`, hardware-first with low-latency mode on API 30+, shared hardware session slots, background suspension via `nativeVisible`, and bundled FFmpeg software fallback) and encodes phone cameras (front, rear, dual) with `MediaCodec` H.264 instead of JPEG.
9. **Protocol.** `VideoFrame` headers carry a generation, a format revision and microseconds, with a 4 MiB frame cap. Sound moves to a stream of its own (`ShareAudio`), so a large keyframe cannot hold it up. Uplink reports carry the bytes delivered. v10 was not released yet, so this is part of it.

## Bitrate table verification

A ±20 % sweep (`crates/mumina-video/tests/bitrate_sweep.rs`) on `h264_vaapi` (AMD Radeon RX 9070) across fast diagonal pans, scrolling fine text, and scene cuts verified that every table preset from `480p30` to `4K60` lands at 29.4–30.4 dB PSNR (matching the `1080p60` 8 Mbit/s anchor at 29.58 dB), with peak IDRs below 250 KiB (far under the 4 MiB wire cap) and p95 encode times of 3.3 ms (`1080p60`), 5.1 ms (`1440p120`), and 9.7 ms (`4K60`). No table values needed adjustment.

## Consequences

- The first share on a network starts a few seconds later than before. After that the result is reused.
- Clients, bots, the web version and the server must all be on v10.
- A computer without an H.264 encoder can no longer share its screen.
- The 60 % rule leaves room for voice, but also leaves upload unused.
- The server's delay reports start at the moment of capture. The presenter therefore has to subtract what its own pacer added before it can blame the network.
- Where the operating system does not tell the route, a result lasts only as long as the connection, and a change of network is noticed only by its effects.
