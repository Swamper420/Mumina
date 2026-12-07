# ADR 0006 — Stereo Bot Audio & `mumina-music-bot`

- **Status:** Accepted
- **Date:** 2026-12-07

## Context

Bots (`mumina-bot`, ADR 0004) originally spoke only 48 kHz mono VoIP Opus, and desktop clients
decoded every remote voice sender through a mono `OpusDecoder` and duplicated that mono signal
across output channels. Playing music through a bot sounded narrow and constrained, and there was
no dedicated music bot with playlist controls, `yt-dlp` sourcing, or persistent local caching.

Constraints:

- **Server stays audio-blind:** `mumina-server` forwards `VoiceDatagram`s without inspecting or
  decoding Opus payloads (AGENTS.md §1.3).
- **Wire compatibility:** avoid a protocol version bump if stereo can travel transparently over
  protocol v4.
- **No Tokio worker blocking & RT-safe audio:** FFmpeg decoding and stereo Opus encoding run on
  dedicated OS threads; SQLite cache queries run in `spawn_blocking`; `cpal` callbacks remain
  allocation- and lock-free.
- **Safe `yt-dlp` invocation:** never invoke a shell and validate URLs strictly before spawning
  subprocesses.

## Decision

1. **Transparent stereo over existing `VoiceDatagram` (protocol v4 unchanged).**
   - Opus packets self-describe their channel count (1 or 2) in their TOC byte.
   - `mumina-audio` adds `StereoOpusEncoder` (`Channels::Stereo`, `Application::Audio`,
     `Signal::Music`, 32–256 kbps, default 192 kbps, DTX off) and `StereoOpusDecoder`
     (`Channels::Stereo`).
   - `VoiceMixer` switches per-sender decoders to `StereoOpusDecoder` and adds
     `mix_frame_stereo` with a stereo-linked soft limiter (so mono voice packets decode to
     centered `L == R` identically to before, while stereo bots preserve full L/R separation).
     `mix_frame` remains as an allocation-free mono downmix wrapper.
   - `AudioEngine` playback (`run_playback_thread`, `build_playback_stream`) upgrades to
     interleaved stereo with `StereoResampler`, downmixing cleanly to mono only on 1-channel
     output devices.
   - Backwards compatibility: older v4 clients with mono `OpusDecoder` still decode stereo Opus
     packets cleanly via libopus's built-in stereo-to-mono downmix.

2. **Streaming stereo playback in `mumina-bot` SDK.**
   - `BotConfig` gains `audio_mode: BotAudioMode` (`VoiceMono` default, `MusicStereo` via
     `BotConfig::new_music`).
   - `audio_file::AudioTrackStream` decodes WAV (pure Rust) and FFmpeg containers (WebM/Opus,
     M4A/AAC, MP3, FLAC, Ogg, AIFF) incrementally to 48 kHz interleaved stereo with seeking and no
     15-minute PCM RAM limit.
   - `mumina-video/csrc/mumina_media.cpp` expands `FORMAT_WHITELIST` to include `mp3,flac,aac,aiff`
     (safe local audio demuxers; playlist/network demuxers remain excluded).
   - `VoiceSpeaker` adds `play_track`, `pause`, `resume`, `seek`, real-time perceptual volume
     (`0..=100` with 10 ms click-free sample ramping), smooth fade-in/out transitions, and
     `BotEvent::TrackFinished` / `BotEvent::TrackError`.

3. **Dedicated `mumina-music-bot` binary inside `crates/mumina-bot`.**
   - Lives alongside `mumina-bot` (party bot) so `!play`/`!pause`/`!stop` never conflict with
     watch-party commands, and both binaries share the SDK, FFmpeg bundle, and release tarball.
   - Implements `!pause`, `!stop`, `!play`/`!p [{num}]`, `!skip`, `!volume [{0..100}]`,
     `!now`/`!np`, `!queue [page]`, `!url {url}`, `!playlist {url} [{offset}]`,
     `!yplay {keywords}`, plus `!prev`, `!seek`, `!remove`, `!clear`, `!shuffle`, `!repeat`,
     `!cache`, and `!local`.
   - Persistent SQLite + disk cache (`<data-dir>/music-cache/cache.db` + `tracks/` + `thumbs/`):
     indexes by canonical `(extractor, id)` and normalized URL aliases, extracts YouTube IDs
     offline across URL variants (`youtu.be`, `watch?v=`, `music.youtube.com`, `shorts`) for
     instant cache hits without calling `yt-dlp`, self-heals deleted files, supports optional
     `--max-cache-mb` LRU eviction, and coalesces concurrent downloads (including background
     next-track pre-fetching).
   - **512px `yt-dlp` chat thumbnails:** thumbnails written by `yt-dlp --write-thumbnail` are
     decoded via `MediaDecoder` (safe in-memory pipe demuxers `jpeg_pipe,png_pipe,webp_pipe,bmp_pipe,mjpeg`),
     aspect-fit scaled to `<= 512×512`, encoded as baseline JPEG via `mumina_video::JpegEncoder`,
     cached in `thumbs/`, and attached to Playing / `!now` chat messages (reusing the uploaded
     `media_id` per channel so `!now` and replays do not duplicate blobs). Desktop chat renders
     bot image attachments (`chat-msg.is-bot`) at up to 512px while keeping user-submitted image
     previews at 320×220.
   - **Loudness normalization:** active gated RMS (400 ms windows, −50 dBFS silence gate) and
     sample peak are measured once on download, clamped to `[-12, +12]` dB toward −14 dBFS with
     peak protection (`<= 0.98`), stored in `cache.db`, and applied smoothly in `VoiceSpeaker`
     alongside a stereo-linked soft limiter.
   - **Empty-channel auto-stop:** when `PeerLeft` / `PeerUpdated` leaves zero non-bot human
     listeners in the bot's voice channel, playback stops automatically while preserving the queue.

## Consequences

- Desktop clients immediately hear music bots in 48 kHz stereo with normal per-peer volume, mute,
  and speaking indicators, with zero server changes required.
- `mumina-music-bot` requires `yt-dlp` on `PATH` (or `--yt-dlp`) for downloading remote URLs;
  already-cached songs play completely offline.
