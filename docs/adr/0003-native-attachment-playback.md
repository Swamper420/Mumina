# ADR 0003 — Native playback of chat video/audio attachments

- **Status:** Accepted
- **Date:** 2026-12-07

## Context

Inline chat videos were played by the WebView's `<video>` element from a decrypted `blob:` URL.
That depends on the OS media stack: WebKitGTK needs GStreamer demuxer and decoder plugins, which the
AppImage does not reliably find, and WebView2 lacks codecs such as HEVC. On Linux most users saw
"This system has no player for video/mp4".

Mumina already ships a SHA-256-pinned LGPL FFmpeg for H.264 screen sharing (ADR 0002).

## Decision

1. Play attachments with that FFmpeg, not the WebView. A second C++ shim
   (`mumina-video/csrc/mumina_media.cpp`) loads libavformat and libswresample at runtime by exact
   major, using the same search path as the H.264 shim. Release bundles now include libavformat.
2. Demux from memory through a custom `AVIOContext`, so decrypted plaintext is never written to disk.
   A demuxer whitelist limits the parser surface to common media containers.
3. Play audio on a separate RT-safe `cpal` output stream (`mumina-audio::MediaAudioOutput`), fed
   through a lock-free SPSC ring. Played frames drive the A/V clock.
4. Pace and convert pictures on a dedicated OS thread (`mumina-client-core::media_player`). The UI
   pulls them over `mumvid://localhost/media` in the existing decoded-picture layout and renders them
   with the existing WebGL2 I420 shader. No new UI dependencies.
5. Fall back to the WebView `<video>` element only when FFmpeg cannot be loaded. When neither path
   works, the UI says why and offers Save (no silent failure).

## Consequences

- Videos play the same way on every Linux distribution and on Windows, including MKV, AVI, HEVC and
  audio-only attachments.
- One more bundled LGPL library (libavformat). Builds without FFmpeg headers compile a stub that
  reports playback as unavailable.
- Software decoding only; this is sized for chat clips, not 4K films.
