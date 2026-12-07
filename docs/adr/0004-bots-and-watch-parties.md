# ADR 0004 — Bots and Synchronized Watch Parties (protocol v3)

- **Status:** Accepted
- **Date:** 2026-12-07

## Context

Groups wanted automated participants (bots) that can listen, talk and chat. They also wanted
"watch parties": a video that starts, pauses and seeks for everyone in a voice channel at the same
moment, shown in a small window. Constraints:

- **Server stays media-blind:** the server never decodes or mixes audio or video (AGENTS.md §1.3).
- **No new transport:** single-port QUIC and the existing encrypted attachment store must be enough.
- **No account system:** bots must authenticate without one.
- **Clock-skew tolerant:** sync must work across machines whose system clocks disagree.

## Decision

1. **Bots are ordinary clients with a flag.**
   - `ClientAuth { is_bot }` and `PeerInfo { is_bot }` (CBOR `serde(default)`).
   - Bots use the normal Ed25519 + password auth and count towards `max_users`.
   - Operators may refuse them with `allow_bots = false`, which rejects them at auth.
   - Clients show a BOT badge on the peer and on chat messages from online bots.
2. **New crate `mumina-bot`** (library + CLI) on top of `mumina-client-core`:
   - Voice is decoded and encoded on dedicated OS threads (`mumina-bot-voice-rx/tx`).
   - Speech is paced to real time with 20 ms frames and no DTX.
   - Audio files are read as pure-Rust WAV, or through the runtime-loaded FFmpeg `MediaDecoder`.
   - Server certificates are pinned by invite URI, `--fingerprint`, or TOFU in `known_servers.txt`.
   - The DAG is unchanged: `mumina-bot` sits beside `apps/desktop` above `mumina-client-core`.
3. **Watch parties replay an existing chat attachment instead of live-streaming video.**
   - Each voice channel has at most one party.
   - **Messages:** `StartWatchParty { media_id, duration_ms }`, `WatchPartyControl { Play | Pause |
     Seek }` and `StopWatchParty` from clients. `WatchPartyUpdated(WatchPartyState)` and
     `WatchPartyEnded` go to all clients, and `AuthOk.active_watch_parties` carries running parties.
   - **Media check:** the server validates that the media is a stored `audio/*` or `video/*`
     attachment.
   - **Clock:** the server keeps `(playing, anchor_position, anchor Instant)` and a global revision
     counter. It rewrites `position_ms` to the moment it sends each state.
   - **Ending:** a party ends when it is stopped, when its channel is deleted, or when the channel
     empties.
   - **Permissions:** anyone in the channel may start, control or stop a party (small trusted
     groups).
4. **Client sync uses only monotonic clocks.**
   - **Anchoring:** on receipt, the client anchors the position at `Instant::now() - rtt/2` (QUIC
     RTT).
   - **Correction:** `plan_watch_party_sync` (pure, unit-tested) produces play, pause or seek
     commands for the local `MediaPlayerHub` player. A controller task runs it every 200 ms. It
     seeks when drift exceeds 400 ms, with a 2 s settle cooldown that a new revision bypasses.
5. **Protocol version 3.** Old clients would drop their control stream on the unknown variants. The
   version bump makes the mismatch fail cleanly at `ServerHello` instead.

## Alternatives considered

- **Bot re-encodes the video into the screen-share `VideoTrack`.** This gives true live broadcast
  with no upload limit. But it carries no audio track, and it costs H.264 encode CPU on the bot
  host. It also adds a codec path to the bot.
- **Wall-clock timestamps (`server_time_ms`) with NTP-style offset estimation.** This is no more
  accurate than receipt-time anchoring, and it is fragile when client clocks are wrong.
- **Host-only control.** This is safer for large groups. It is needlessly rigid for ≤10 trusted
  people, and bots are often the host.

## Consequences

- **File size:** a party file is bounded by `max_upload_bytes`, which operators raise for films.
  Every viewer downloads the whole (encrypted at rest, TLS in transit) file before it plays.
- **Accuracy:** sync is typically within a few hundred milliseconds. The end-to-end test asserts
  that a desktop controller follows a bot-hosted party within 700 ms, and parks within 500 ms of a
  paused position.
- **Bot hearing:** bot voice input is decoded in arrival order, without a jitter buffer or packet
  loss concealment. That is adequate for recording, transcription and commands.
