# ADR 0017: Self-hosted Web and iOS PWA client

Accepted for v9.

## Context

Desktop (Linux, Windows) and Android ship as native Slint clients. Supporting iPhones and iPads natively would require an Apple Developer account, App Store review or weekly sideloading, and a separate build pipeline. At the same time, Mumina rejects WebRTC, Electron/Tauri desktop wrappers, and Node.js server runtimes.

## Decision

Amend `AGENTS.md` §1.2 and `ARCHITECTURE.md` §1 to permit a self-hosted browser and iOS Progressive Web App (PWA) served directly by `mumina-server`, while keeping Linux, Windows, and Android 100% native Slint and continuing to reject WebRTC, Electron/Tauri, React, and server-side Node.js.

- **Single-binary server gateway (`feature = "web"`).** `mumina-server` hosts the PWA and its transport gateway behind an optional Cargo feature `web` (off by default during fast Rust dev checks; enabled in release server builds). Configuration lives under `[web]` in `mumina-server.toml` and is always parsed so configs stay portable.
- **Audio-blind transport.**
  - **Primary:** WebTransport over HTTP/3 (`https://<host>:<web_port>/wt`, Baseline in Safari/iOS 26.4+ and Chromium/Firefox), mapping 1:1 to Mumina's multiplexed streams and RFC 9221 unreliable voice datagrams.
  - **Fallback:** `wss://<host>:<web_port>/ws` WebSocket multiplexing CBOR streams and 18-byte `VoiceDatagram`s over a compact binary frame header, dropping stale outbound voice frames when a client's voice queue exceeds ~80 ms.
  - Both gateways share `mumina-server`'s existing session, SFU, chat, files, bot-panel, watch-party, and video-relay handlers verbatim through a narrow `PeerConn` transport boundary—zero server-side audio decoding or mixing.
- **HTTPS for both domains and raw IPs.** Supports standard TLS certificates (`web.tls_cert_path` / `web.tls_key_path` or reverse-proxy termination) as well as an auto-generated local Root CA (`mumina-ca.crt` + leaf cert) with a 1-tap `/ca.mobileconfig` iOS configuration profile and `/setup` guide so raw-IP servers work on iOS without a domain name.
- **Authenticated HTTP `Range` media & thumbnails.** Exposes `/api/media/{id}` (O(1)-seekable 64 KiB AEAD blobs with `206 Partial Content`) and `/api/thumbnail/{id}` authorized by a short-lived per-session media token issued after `AuthOk`.
- **Zero-Node PWA & WASM core.** Static PWA assets live under `apps/web/` (plain ES modules + Dark Aero mobile CSS + Service Worker + manifest). Protocol CBOR/binary framing, Ed25519 identity/signing, and voice DSP (`JitterBuffer`, `VoiceNormalizer`, `VadGate`, `BypassDenoiser`, mixer) compile to `mumina-web-core` (`wasm32-unknown-unknown` + `wasm-bindgen`) via standalone `scripts/build-web.sh` and are embedded into `mumina-server --features web`—no nested WASM build during ordinary `cargo check` or `cargo test`.
- **iOS audio & storage honesty.** Uses `getUserMedia` with hardware AEC/NS/AGC + `AudioWorklet` + `navigator.wakeLock` while in voice; surfaces `BypassDenoiser` honestly; stores the device Ed25519 key in IndexedDB with 1-tap Export/Import; and prompts non-installed iOS Safari tabs (`!navigator.standalone`) to *Add to Home Screen* before consuming a single-use invite.
- **Scope.** Voice (VAD/PTT + per-peer volume), Persistent Chat (emojis, replies, pins, mentions, reactions, search, uploads), Shared Files, watch-only Screen-Share (WebCodecs H.264 `VideoDecoder` + `JpegTiles` canvas fallback) and Watch-Party playback, Music Bot Player controls, and Account/Devices/Invites/Pairing. Zero games.

## Consequences

- Native desktop and Android builds are unaffected and remain 100% Slint with no web dependencies.
- `mumina-server` gains an optional `web` feature that binds a TCP/UDP web port (default `7443`) alongside QUIC `7474/udp` when `[web].enabled = true`.
- On iOS, locking the screen suspends web microphone capture due to OS policy; the PWA documents this clearly and reconnects cleanly on unlock.
- `scripts/build-web.sh` requires `wasm32-unknown-unknown` and `wasm-bindgen-cli` only when rebuilding the embedded PWA bundle.
