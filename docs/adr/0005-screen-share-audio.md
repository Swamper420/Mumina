# ADR 0005 — Screen-Share Sound (protocol v4)

- **Status:** Accepted
- **Date:** 2026-12-07

## Context

People share games and videos and want viewers to hear them. Constraints:

- **Server stays media-blind:** it must not decode or mix the sound (AGENTS.md §1.3).
- **No echo:** viewers must not hear their own voices coming back through the presenter's
  system mix.
- **Linux has no "everything except me" loopback:** PipeWire can capture a monitor (which
  includes Mumina's voice output) or individual application streams.

## Decision

1. **Sound rides the existing VideoTrack stream.** A new `VideoCodec::Opus = 4` marks 40 ms
   48 kHz stereo Opus packets (`Application::Audio`, 128 kbps) in the normal `VideoFrame`
   header. `ScreenShareInfo.has_audio` and `StartScreenShare { has_audio }` (CBOR
   `serde(default)`) announce it. `PROTOCOL_VERSION` becomes 4.
   - The server forwards audio frames ungated: they skip keyframe gating, and a full watcher
     queue drops only that packet instead of re-gating the watcher's picture. The per-watcher
     queue grows from 12 to 20 frames to make room for the interleaved packets.
   - Sharing the reliable stream keeps sound and picture in order and in step, and needs no new
     stream kind, subscription or priority logic.
2. **Capture per platform behind one trait (`ShareAudioCapture`).**
   - **Windows:** WASAPI process loopback in *exclude* mode on Mumina's own process tree
     (Windows 10 2004+). Viewers hear all system sound except Mumina. A small C++ shim
     (`mumina-audio/csrc/mumina_loopback.cpp`, built by `build.rs` on Windows only) wraps the
     COM activation.
   - **Linux:** the presenter picks one application. `pw-record` opens an unconnected capture
     node and a linker thread `pw-link`s the app's output streams to it as they appear. The
     PipeWire CLI tools are used instead of linking `libpipewire`, which keeps the crate free of
     new C build dependencies; their absence is reported in the UI as "unavailable".
3. **Playback on dedicated OS threads.** Each watched presenter gets a decode thread and its own
   `MediaAudioOutput` cpal stream (RT-safe ring buffer). A 300 ms queue cap skips audio rather
   than letting it lag the picture. Viewers set volume (0–200 %) and mute per presenter;
   deafen silences it.
4. **On by default, never fatal.** `screen_share_audio` defaults to true. If capture cannot
   start, the share continues without sound and the UI says why.

## Consequences

- Server and clients must be upgraded together (protocol v4).
- Linux sound sharing depends on PipeWire and its CLI tools; PulseAudio-only systems share
  without sound.
- Audio packets share the video stream's QUIC priority (-1, below voice). Under heavy congestion
  shared sound degrades together with the picture, while voice stays unaffected.
