# 0021. Protocol v10: Robust, Hassle-Free Voice Pipeline

Accepted for v10.

## Context

Under real-world Wi-Fi/WAN jitter, concurrent 8 Mbps screen shares, or file transfers, v9's single-connection voice pipeline experienced intermittent late packet drops and PLC glitches:

- Voice datagrams shared one QUIC congestion window (Cubic) and a 64 KiB datagram send queue with screen shares and unprioritized bulk file transfers.
- Both client voice RX (`ControllerState` `RwLock`) and server SFU forwarding (`ServerState` `RwLock`) awaited async locks on every voice packet, stalling delivery behind chat, pings, settings, and snapshots.
- Arrival timestamps were recorded when the playback thread drained its command queue rather than on socket receipt.
- Opus in-band FEC was paid for on senders but never decoded, 10 ms default frames clashed with 20 ms Windows WASAPI callbacks, the jitter buffer forgot spikes after 12 s, and proactive growth could only run during quiet audio.

## Decision

Upgrade the wire protocol to **Protocol v10** (`PROTOCOL_VERSION = 10`) with a robustness-first, zero-configuration voice design:

1. **Dedicated audio-only QUIC connection on the same `7474/udp` port:** `AuthOk` issues a random 128-bit single-use `voice_token`. Clients open a second QUIC connection to the same UDP port using BBR congestion control, 1 s keepalive / 3 s idle timeout, and an 8 KiB datagram send buffer, binding it with `StreamKind::VoiceBind (0x12)`. If it ever drops or blackholes, voice transparently falls back to the main QUIC connection while re-binding in the background (starting after 250 ms) via `RequestVoiceToken` / `VoiceToken`.
2. **Audio-blind lock-free SFU routing (`VoiceRouter`):** Server voice forwarding reads an immutable `Arc<VoiceRoutingTable>` snapshot without acquiring `ServerState`'s async `RwLock`, patching the 2-byte `sender_id` in-place. Bulk streams (`MediaUploadChunked`, `MediaDownloadChunked`, `MediaThumbnail`, `Files`) run at QUIC priority `-10`, below `VideoTrack (-1)` and `Control (+10)`, and all QUIC connections use BBR.
3. **Packet-level Adaptive RED (`VoiceFlags::HAS_RED`) + Opus FEC fallback:** Senders piggyback 1 prior Opus frame (`N-1`) by default (`VoiceRedundancyMode::Auto`), automatically escalating to 2 prior frames (`N-1`, `N-2`) when the SFU aggregates elevated listener loss via `VoiceQualityReport` / `ChannelVoiceAdvice`, stepping Opus bitrate down (e.g. cap `64 kbps` under 2× RED) so bundled packets stay comfortably within MTU without trimming, and auto-trimming as a last resort. Receivers unpack RED losslessly (for both speech and stereo music bots) and fall back to Opus in-band FEC (`StereoOpusDecoder::decode_fec_samples`) before PLC.
4. **Lock-free client RX, OS scheduling & robustness-first jitter buffer:** Client voice RX dispatches through an atomic `VoiceRxRoute` stamped with socket-arrival `Instant`. Dedicated voice DSP threads raise OS scheduling priority (Windows `TIME_CRITICAL` + `timeBeginPeriod(1)`, Linux `setpriority`), `PlaybackBuffer` recovers grown slack slowly after 60 s of calm playback, and `JitterBuffer` defaults to 20 ms Opus frames, 40–240 ms delay limits, 45 s spike memory, fast-attack / slow-decay boost, and symmetric WSOLA `splice::stretch` so continuous speech and music grow headroom proactively without underrunning.

## Consequences

- Protocol v10 requires matching v10 clients, bots, web assets, and servers; `ServerHello` remains stable so older peers see a clear version diagnostic.
- Clean-link latency rises modestly (~85–110 ms on 20 ms RTT, well below the 150 ms conversational threshold) in exchange for near-zero late drops and lossless single/double packet recovery without manual tuning.
- Web/iOS PWA peers continue using their single WebTransport/WebSocket connection, send 1× RED via `WebVoiceRedEncoder`, and unpack v10 RED frames natively via `mumina-web-core`.
