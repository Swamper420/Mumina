# Graph Report - Mumina  (2026-12-10)

## Corpus Check
- 179 files · ~230,254 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 46 file(s) not represented in the graph (top: .slint 29, (none) 4, .service 4)

## Summary
- 4757 nodes · 12500 edges · 189 communities (172 shown, 17 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 460 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `9fbf8103`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- VideoCodec
- MfmPlayer
- src/engine.rs
- src/session.rs
- capture/linux.rs
- AudioError
- ControlMessage
- voice.rs
- ClientController
- store.rs
- dpdfnet.rs
- BridgeEvent
- mumina_ffmpeg.cpp
- bot.rs
- ClientSettings
- mumina-net/src/lib.rs
- desktop/src/chat.rs
- DrawUi
- dpdfnet.rs
- mumina_loopback.cpp
- FilesUi
- ClientController
- cache.rs
- ffmpeg.rs
- ytdlp.rs
- Bot
- video.rs
- AsyncMusicCache
- normalizer.rs
- SessionId
- SessionId
- audio_file.rs
- Playlist
- capture/windows.rs
- hw/mod.rs
- video.rs
- ChannelId
- share_audio_rx.rs
- share.rs
- video_relay.rs
- jpeg.rs
- mumina-client-core/src/lib.rs
- mixer.rs
- mixer.rs
- clipboard.rs
- MdxCapture
- jpeg.rs
- JitterBuffer
- Bot
- server.rs
- DrawOp
- share_audio/mod.rs
- mumina_ffmpeg.cpp
- src/controller.rs
- media.rs
- WatchPartyState
- media.rs
- SharedFiles
- mumina_loopback.cpp
- mumina-client-core/src/draw_game.rs
- attach.rs
- BotCommand
- media_player/mod.rs
- draw/view.rs
- MuminaServer
- updater.rs
- mumina-client-core/src/clipboard.rs
- mumina-update/src/main.rs
- duration
- src/engine.rs
- serialize
- draw_game/engine.rs
- src/install.rs
- models.rs
- x11.rs
- h264.rs
- SessionEvent
- sink.rs
- DrawingSurface
- with
- ClientEngine
- h264.rs
- bridge_e2e.rs
- Bundle
- src/window.rs
- release.rs
- mumina_music_bot.rs
- VideoSinkHub
- VideoPull
- logging.rs
- release.rs
- MffEncoder
- bot_e2e.rs
- tests/install.rs
- tests/install.rs
- model_install.rs
- mumina-bot/src/main.rs
- vad_calibration.rs
- ControlMessage
- draw_input.rs
- draw_surface.rs
- MffEncoderConfig
- MffEncoderConfig
- files/view.rs
- music_bot_e2e.rs
- resampler.rs
- model_install.rs
- windows_dxgi.rs
- hotkeys/linux.rs
- DrawGamePhase
- pathbuf
- windows_dxgi.rs
- src/signature.rs
- with
- share_audio/windows.rs
- src/signature.rs
- env
- connect.rs
- env
- ActivateHandler
- mumina-protocol/src/lib.rs
- screen_sharing.rs
- VideoFrame
- poll_readable
- connect_cancel.rs
- env
- build_tofu_client_config_with_options
- mumina_bot_bridge.rs
- Tool
- DenoiserStatus
- AppCapture
- framing.rs
- mumina-client-core
- video.rs
- music/controller.rs
- ClipboardAttachment
- tests/draw_game.rs
- library.rs
- Mumina Self-Hosting & Packaging Guide
- include
- mumina-video/build.rs
- mumina-bot/src/main.rs
- model_auto_install.rs
- publish-release
- mumina-client-core
- fuzzy.rs
- v0.1.0-alpha.2.md
- BotEvent
- tests/signature.rs
- Mumina Self-Hosting & Packaging Guide
- ClientSnapshot
- manifest.json
- .drop_party_player_outside
- model_auto_install.rs
- ServerError
- links.rs
- draw.rs
- instant
- ChatFrame
- DenoiserBackend
- hashmap
- PublicKeyBytes
- draw_input.rs
- StreamKind
- deserialize
- bridge/mod.rs
- BridgeCommand
- fuzzy.rs
- run_bridge
- protocol.rs
- RepeatMode
- music/mod.rs
- shared_files.rs
- DelayEstimator
- VideoCodec
- screen_share_audio.rs
- systemd.rs

## God Nodes (most connected - your core abstractions)
1. `App` - 185 edges
2. `SessionId` - 167 edges
3. `ChannelId` - 159 edges
4. `ClientError` - 153 edges
5. `ClientSession` - 109 edges
6. `BotError` - 107 edges
7. `ClientController` - 92 edges
8. `Bot` - 82 edges
9. `ControlMessage` - 81 edges
10. `ClientSnapshot` - 80 edges

## Surprising Connections (you probably didn't know these)
- `set_pending()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs
- `set_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`

## Communities (189 total, 17 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.04
Nodes (23): ClientController, ClientController, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError (+15 more)

### Community 1 - "VideoCodec"
Cohesion: 0.11
Nodes (20): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownVideoCodec (+12 more)

### Community 2 - "MfmPlayer"
Cohesion: 0.03
Nodes (58): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_next() (+50 more)

### Community 3 - "src/engine.rs"
Cohesion: 0.08
Nodes (12): select_output_device(), build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock() (+4 more)

### Community 4 - "src/session.rs"
Cohesion: 0.07
Nodes (4): REQUEST_TIMEOUT, ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 5 - "capture/linux.rs"
Cohesion: 0.05
Nodes (37): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+29 more)

### Community 6 - "AudioError"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 7 - "ControlMessage"
Cohesion: 0.10
Nodes (16): BridgeChannel, BridgePeer, DrawGameSummary, ChannelInfo, PeerInfo, ScreenShareInfo, ActiveSession, ChannelRemoval (+8 more)

### Community 8 - "voice.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 9 - "ClientController"
Cohesion: 0.11
Nodes (12): audio_config_from_settings(), ClientController, ClientSnapshot, StateChanged, VoiceTelemetry, ControllerState, ReconnectTarget, run_reconnect_loop() (+4 more)

### Community 10 - "store.rs"
Cohesion: 0.09
Nodes (12): BridgeAttachment, AttachmentMetaDto, position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), generate_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow (+4 more)

### Community 11 - "dpdfnet.rs"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_STEREO_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+13 more)

### Community 12 - "BridgeEvent"
Cohesion: 0.15
Nodes (13): BridgeEvent, Channels, Chat, ConnectFailed, Disconnected, Error, PeerJoined, PeerLeft (+5 more)

### Community 13 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 14 - "bot.rs"
Cohesion: 0.07
Nodes (14): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, BotAudioMode, MusicStereo, VoiceMono, BotConfig (+6 more)

### Community 15 - "ClientSettings"
Cohesion: 0.07
Nodes (17): ShareAudioCapture, ActiveLocalShare, ClientController, encoder_config_from_settings(), SharePipelineParams, list_screen_sources(), open_screen_capturer(), ScreenCapturer (+9 more)

### Community 16 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (11): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, tls_crypto_provider(), tofu_probe_policy_captures_observed_fingerprint() (+3 more)

### Community 17 - "desktop/src/chat.rs"
Cohesion: 0.10
Nodes (36): cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, install(), jump_to_hit(), load_all() (+28 more)

### Community 19 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 20 - "mumina_loopback.cpp"
Cohesion: 0.07
Nodes (28): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+20 more)

### Community 21 - "FilesUi"
Cohesion: 0.11
Nodes (25): attachment_kind(), attachment(), error(), next_upload(), notice(), open(), pick_uploads(), post() (+17 more)

### Community 22 - "ClientController"
Cohesion: 0.07
Nodes (22): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+14 more)

### Community 23 - "cache.rs"
Cohesion: 0.08
Nodes (24): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+16 more)

### Community 24 - "ffmpeg.rs"
Cohesion: 0.12
Nodes (26): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+18 more)

### Community 25 - "ytdlp.rs"
Cohesion: 0.08
Nodes (31): model_settings_changed(), ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved() (+23 more)

### Community 26 - "Bot"
Cohesion: 0.07
Nodes (23): App, install(), on_event(), start_event_pump(), on_updated(), apply_rows(), render(), on_window_event() (+15 more)

### Community 27 - "video.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 28 - "AsyncMusicCache"
Cohesion: 0.15
Nodes (5): measure_track_loudness_db(), CachedTrack, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 29 - "normalizer.rs"
Cohesion: 0.10
Nodes (23): MediaPlayerOptions, ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding (+15 more)

### Community 30 - "SessionId"
Cohesion: 0.08
Nodes (30): opus_packet_channels(), make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json() (+22 more)

### Community 31 - "SessionId"
Cohesion: 0.16
Nodes (6): SessionId, CustomWord, DrawGame, Effects, Player, WordPick

### Community 32 - "audio_file.rs"
Cohesion: 0.08
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 33 - "Playlist"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 34 - "capture/windows.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 36 - "video.rs"
Cohesion: 0.13
Nodes (10): frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), frame(), jpeg(), JpegCompositor, Rgba (+2 more)

### Community 37 - "ChannelId"
Cohesion: 0.10
Nodes (20): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), INTERNAL_SAMPLE_RATE_HZ, mixer_sums_multiple_senders_with_soft_limiter() (+12 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.14
Nodes (5): Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 39 - "share.rs"
Cohesion: 0.18
Nodes (13): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+5 more)

### Community 40 - "video_relay.rs"
Cohesion: 0.19
Nodes (5): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageRaw, ChannelId

### Community 41 - "jpeg.rs"
Cohesion: 0.09
Nodes (27): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+19 more)

### Community 42 - "mumina-client-core/src/lib.rs"
Cohesion: 0.08
Nodes (18): ChatHistoryPageView, check_media_compatibility(), DownloadedMedia, guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av() (+10 more)

### Community 43 - "mixer.rs"
Cohesion: 0.15
Nodes (10): encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all(), SenderOverride (+2 more)

### Community 44 - "mixer.rs"
Cohesion: 0.11
Nodes (27): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+19 more)

### Community 45 - "clipboard.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 46 - "MdxCapture"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 47 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 48 - "JitterBuffer"
Cohesion: 0.07
Nodes (22): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+14 more)

### Community 50 - "server.rs"
Cohesion: 0.15
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+5 more)

### Community 51 - "DrawOp"
Cohesion: 0.13
Nodes (15): OpQueue, queue_merges_extends(), canvas_refuses_points_past_the_cap(), DrawCanvas, DrawOp, Clear, Extend, Fill (+7 more)

### Community 52 - "share_audio/mod.rs"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.10
Nodes (10): is_would_block(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, Reader, run(), setup(), Shared (+2 more)

### Community 54 - "src/controller.rs"
Cohesion: 0.07
Nodes (21): LiveAudioParams, find_model(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs() (+13 more)

### Community 55 - "media.rs"
Cohesion: 0.19
Nodes (22): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+14 more)

### Community 56 - "WatchPartyState"
Cohesion: 0.20
Nodes (11): WatchPartyAction, Pause, Play, Seek, ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock() (+3 more)

### Community 57 - "media.rs"
Cohesion: 0.12
Nodes (25): clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install(), join_party() (+17 more)

### Community 58 - "SharedFiles"
Cohesion: 0.08
Nodes (23): an_older_server_is_reported_as_unsupported(), Inner, lock(), on_frame(), Pending, SharedFiles, SharedFilesStatus, Failed (+15 more)

### Community 59 - "mumina_loopback.cpp"
Cohesion: 0.10
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 60 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.09
Nodes (23): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, LocalDrawGame, state(), stroke(), DrawChatEntry (+15 more)

### Community 61 - "attach.rs"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 62 - "BotCommand"
Cohesion: 0.11
Nodes (26): add_bookmark(), busy(), Calibration, finish(), install(), NOISE_SECS, sample(), SPEECH_SECS (+18 more)

### Community 63 - "media_player/mod.rs"
Cohesion: 0.14
Nodes (10): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry (+2 more)

### Community 64 - "draw/view.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), LOW_TIME_MS (+9 more)

### Community 65 - "MuminaServer"
Cohesion: 0.11
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 66 - "updater.rs"
Cohesion: 0.15
Nodes (25): on_snapshot(), apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release() (+17 more)

### Community 67 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.12
Nodes (22): CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES, from_hex() (+14 more)

### Community 68 - "mumina-update/src/main.rs"
Cohesion: 0.12
Nodes (21): host_arch(), UpdateError, Bundle, Failed, Http, Io, Manifest, Signature (+13 more)

### Community 69 - "duration"
Cohesion: 0.15
Nodes (11): main(), resource_dirs(), DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerInfo (+3 more)

### Community 70 - "src/engine.rs"
Cohesion: 0.05
Nodes (31): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngine, AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size() (+23 more)

### Community 71 - "serialize"
Cohesion: 0.18
Nodes (10): default_model_manifest(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), temp_dir() (+2 more)

### Community 72 - "draw_game/engine.rs"
Cohesion: 0.12
Nodes (20): MAX_CUSTOM_WORDS_TOTAL, MAX_PLAYERS, remaining_ms(), builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word(), compact() (+12 more)

### Community 73 - "src/install.rs"
Cohesion: 0.13
Nodes (24): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+16 more)

### Community 74 - "models.rs"
Cohesion: 0.18
Nodes (18): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS, edits_apply() (+10 more)

### Community 75 - "x11.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 76 - "h264.rs"
Cohesion: 0.10
Nodes (15): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), is_executable_file(), Layout (+7 more)

### Community 77 - "SessionEvent"
Cohesion: 0.08
Nodes (25): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+17 more)

### Community 78 - "sink.rs"
Cohesion: 0.14
Nodes (16): DECODER_QUEUE_FRAMES, DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES (+8 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.21
Nodes (9): CHOOSE_TIME, REVEAL_TIME, deliver(), event(), handle_draw_game_request(), Outbound, ServerState, spawn_draw_game_ticker() (+1 more)

### Community 80 - "with"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 81 - "ClientEngine"
Cohesion: 0.13
Nodes (10): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioDecoder, ShareAudioEncoder, stereo_opus_round_trip_keeps_the_tone() (+2 more)

### Community 82 - "h264.rs"
Cohesion: 0.12
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 83 - "bridge_e2e.rs"
Cohesion: 0.24
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 84 - "Bundle"
Cohesion: 0.16
Nodes (4): bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE, UpdateState

### Community 85 - "src/window.rs"
Cohesion: 0.25
Nodes (12): leave(), wire(), install(), is_printable(), key_event(), matches_hotkey(), ptt(), ptt_allowed() (+4 more)

### Community 86 - "release.rs"
Cohesion: 0.18
Nodes (3): clamp_u8(), DrawingSurface, Rect

### Community 87 - "mumina_music_bot.rs"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 88 - "VideoSinkHub"
Cohesion: 0.17
Nodes (3): decoder_thread(), VideoSink, VideoSinkHub

### Community 89 - "VideoPull"
Cohesion: 0.16
Nodes (11): DecodedFrame, SinkState, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode (+3 more)

### Community 90 - "logging.rs"
Cohesion: 0.15
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 91 - "release.rs"
Cohesion: 0.13
Nodes (10): VERSION_FILE, Result, DEFAULT_REPO, Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+2 more)

### Community 92 - "MffEncoder"
Cohesion: 0.28
Nodes (16): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, garbage_dump_yields_empty_graph(), Graph, is_foreign_app_stream() (+8 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 94 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 95 - "tests/install.rs"
Cohesion: 0.16
Nodes (17): list_apps(), support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), share_audio_support(), ShareAudioApp, ShareAudioMode (+9 more)

### Community 96 - "model_install.rs"
Cohesion: 0.10
Nodes (22): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, DrawGame, SharedFilesChanged, on_draw_game_event() (+14 more)

### Community 97 - "mumina-bot/src/main.rs"
Cohesion: 0.14
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 98 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 99 - "ControlMessage"
Cohesion: 0.05
Nodes (46): a_full_listing_page_fits_in_one_frame(), bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelCreated (+38 more)

### Community 100 - "draw_input.rs"
Cohesion: 0.23
Nodes (11): Action, Emit, None, Pick, Preview, clamp_point(), eraser_fill_and_picker(), Input (+3 more)

### Community 101 - "draw_surface.rs"
Cohesion: 0.16
Nodes (9): CHECKPOINT_EVERY, FILL_TOLERANCE, js_round(), js_rounding_matches_math_round(), MAX_CHECKPOINTS, q(), replay_reproduces_identical_pixels(), stroke() (+1 more)

### Community 102 - "MffEncoderConfig"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 103 - "MffEncoderConfig"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 104 - "files/view.rs"
Cohesion: 0.13
Nodes (26): ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension(), file(), filtering_sorting_and_counts() (+18 more)

### Community 105 - "music_bot_e2e.rs"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 106 - "resampler.rs"
Cohesion: 0.17
Nodes (14): decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY, playback_available(), plays_raw_video_frames_in_order_with_timestamps() (+6 more)

### Community 107 - "model_install.rs"
Cohesion: 0.14
Nodes (13): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+5 more)

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.30
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 109 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (27): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+19 more)

### Community 110 - "DrawGamePhase"
Cohesion: 0.12
Nodes (18): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+10 more)

### Community 111 - "pathbuf"
Cohesion: 0.13
Nodes (8): ConnectResult, Connected, TofuMismatch, TofuPrompt, identity_export_import_persists_and_rejects_invalid(), temp_dir(), next_event_matching(), temp_dir()

### Community 112 - "windows_dxgi.rs"
Cohesion: 0.18
Nodes (5): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry, WatchPartyState

### Community 113 - "src/signature.rs"
Cohesion: 0.21
Nodes (12): decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, Verifier, accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name() (+4 more)

### Community 114 - "with"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 115 - "share_audio/windows.rs"
Cohesion: 0.21
Nodes (13): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+5 more)

### Community 116 - "src/signature.rs"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 117 - "env"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 118 - "connect.rs"
Cohesion: 0.28
Nodes (16): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete() (+8 more)

### Community 119 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 121 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (38): CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_SUBPIXEL, DrawCustomWord, DrawGameSettings (+30 more)

### Community 122 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 123 - "VideoFrame"
Cohesion: 0.22
Nodes (10): ReceivedVideoFrame, WriterEvent, Audio, Restart, Video, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives() (+2 more)

### Community 125 - "connect_cancel.rs"
Cohesion: 0.40
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 126 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 127 - "build_tofu_client_config_with_options"
Cohesion: 0.21
Nodes (10): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+2 more)

### Community 128 - "mumina_bot_bridge.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 129 - "Tool"
Cohesion: 0.20
Nodes (8): Tool, Brush, Ellipse, Eraser, Fill, Line, Picker, Rect

### Community 130 - "DenoiserStatus"
Cohesion: 0.09
Nodes (11): Denoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, CaptureFrameOutcome, CaptureProcessor (+3 more)

### Community 131 - "AppCapture"
Cohesion: 0.20
Nodes (4): AppCapture, dump_graph(), link_app(), real_pipewire_app_capture()

### Community 132 - "framing.rs"
Cohesion: 0.07
Nodes (21): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+13 more)

### Community 133 - "mumina-client-core"
Cohesion: 0.49
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 134 - "video.rs"
Cohesion: 0.17
Nodes (8): MAX_H, MAX_W, set_focus(), show_frame(), start_viewer(), sync(), VideoUi, Viewer

### Community 135 - "music/controller.rs"
Cohesion: 0.16
Nodes (10): Cli, main(), pick_channel(), run_session(), MUSIC_HELP_TEXT, MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig (+2 more)

### Community 136 - "ClipboardAttachment"
Cohesion: 0.25
Nodes (8): attachment_from_offers(), ClipboardAttachment, FilePath, Image, offers_prefer_existing_files_then_images(), oversized_or_empty_images_are_skipped(), read_with_tool(), run_cmd()

### Community 137 - "tests/draw_game.rs"
Cohesion: 0.27
Nodes (7): ClientController, DrawGameView, connect(), controller(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 138 - "library.rs"
Cohesion: 0.17
Nodes (22): decode_attachment_meta(), is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), library_add_rename_remove_and_permissions(), LIBRARY_EVENT_CAPACITY, LibraryRemoval (+14 more)

### Community 139 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 140 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 141 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 142 - "mumina-bot/src/main.rs"
Cohesion: 0.19
Nodes (10): format_timestamp(), Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session() (+2 more)

### Community 143 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 144 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 145 - "mumina-client-core"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 146 - "fuzzy.rs"
Cohesion: 0.40
Nodes (4): Action, Clear, Fill, Stroke

### Community 147 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 148 - "BotEvent"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 149 - "tests/signature.rs"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 150 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 151 - "ClientSnapshot"
Cohesion: 0.28
Nodes (13): apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected(), meter_level(), meter_maps_db_range(), on_disconnected(), peer_row() (+5 more)

### Community 152 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 160 - "ServerError"
Cohesion: 0.10
Nodes (14): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+6 more)

### Community 161 - "links.rs"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 162 - "draw.rs"
Cohesion: 0.15
Nodes (6): FLUSH_MS, MAX_CHAT, PAINT_MS, MAX_DIAMETER_PX, sanitize_op(), W

### Community 163 - "instant"
Cohesion: 0.15
Nodes (15): ClientController, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerStatus, drifted_or_stopped_player_is_seeked_and_started() (+7 more)

### Community 164 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 165 - "DenoiserBackend"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 166 - "hashmap"
Cohesion: 0.15
Nodes (9): Local, MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), THUMB_H, THUMB_W (+1 more)

### Community 167 - "PublicKeyBytes"
Cohesion: 0.26
Nodes (8): to_chat_message_view(), ChatMessageDto, PublicKeyBytes, answer(), handle_files_stream(), message_crud_pagination_and_encryption_at_rest(), ServerStore, unix_now_ms()

### Community 168 - "draw_input.rs"
Cohesion: 0.21
Nodes (13): constrain(), LiveStroke, MIN_POINT_SPACING, preview_path(), shape_points(), ShapeDrag, shapes_constrain_and_double_corners(), SMOOTHING_FOLLOW (+5 more)

### Community 169 - "StreamKind"
Cohesion: 0.22
Nodes (7): UnknownStreamKind, StreamKind, Control, Files, MediaDownload, MediaUpload, VideoTrack

### Community 170 - "deserialize"
Cohesion: 0.25
Nodes (9): SharedFilesHandle, to_view(), can_manage_shared_file(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, Upsert, only_the_uploader_or_an_admin_manages_a_file(), sample() (+1 more)

### Community 173 - "bridge/mod.rs"
Cohesion: 0.21
Nodes (6): chat_event(), COMMAND_QUEUE, EVENT_QUEUE, map_event(), write_event(), write_events()

### Community 174 - "BridgeCommand"
Cohesion: 0.22
Nodes (10): execute(), run_ordered_commands(), BridgeCommand, JoinChannel, Quit, SendFile, SendMessage, SetVoiceState (+2 more)

### Community 175 - "fuzzy.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 176 - "run_bridge"
Cohesion: 0.24
Nodes (8): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, ready_event(), run_bridge(), serve()

### Community 177 - "protocol.rs"
Cohesion: 0.31
Nodes (6): BRIDGE_PROTOCOL_VERSION, decode_pcm_s16le_b64(), encode_pcm_s16le_b64(), pcm_decode_rejects_bad_input(), pcm_encode_clips_out_of_range_samples(), pcm_roundtrip_is_exact_for_16_bit_values()

### Community 178 - "RepeatMode"
Cohesion: 0.33
Nodes (4): RepeatMode, All, Off, One

### Community 179 - "music/mod.rs"
Cohesion: 0.29
Nodes (6): format_progress_bar(), PlaybackStatus, Loading, Paused, Playing, Stopped

### Community 180 - "shared_files.rs"
Cohesion: 0.57
Nodes (6): SharedFilesView, connect(), find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 181 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 182 - "VideoCodec"
Cohesion: 0.29
Nodes (5): VideoCodec, H264, Jpeg, JpegTiles, Opus

### Community 183 - "screen_share_audio.rs"
Cohesion: 0.60
Nodes (4): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 184 - "systemd.rs"
Cohesion: 0.60
Nodes (3): is_active(), restart_count(), unhealthy()

## Knowledge Gaps
- **491 isolated node(s):** `File`, `Bytes`, `Loading`, `Ready`, `Failed` (+486 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1417 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **17 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `SessionId` to `ClientError`, `VideoCodec`, `src/session.rs`, `ControlMessage`, `voice.rs`, `ClientController`, `store.rs`, `BridgeEvent`, `bot.rs`, `mumina-bot/src/main.rs`, `ClientSettings`, `BotEvent`, `ClientController`, `ClientSnapshot`, `instant`, `jpeg.rs`, `mixer.rs`, `bridge/mod.rs`, `clipboard.rs`, `MdxCapture`, `JitterBuffer`, `run_bridge`, `protocol.rs`, `server.rs`, `src/controller.rs`, `media.rs`, `WatchPartyState`, `mumina-client-core/src/draw_game.rs`, `src/engine.rs`, `draw_game/engine.rs`, `SessionEvent`, `sink.rs`, `DrawingSurface`, `VideoSinkHub`, `VideoPull`, `tests/install.rs`, `ControlMessage`, `DrawGamePhase`, `windows_dxgi.rs`, `src/signature.rs`, `mumina-protocol/src/lib.rs`, `VideoFrame`?**
  _High betweenness centrality (0.064) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `File`, `Bytes`, `Loading` to the rest of the system?**
  _491 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.040096230954290296 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `video_relay.rs` to `ClientError`, `VideoCodec`, `src/session.rs`, `framing.rs`, `music/controller.rs`, `ControlMessage`, `ClientController`, `store.rs`, `BridgeEvent`, `bot.rs`, `mumina-bot/src/main.rs`, `ClientSettings`, `desktop/src/chat.rs`, `BotEvent`, `mumina_loopback.cpp`, `ClientController`, `ClientSnapshot`, `.drop_party_player_outside`, `ServerError`, `instant`, `ChatFrame`, `PublicKeyBytes`, `mumina-client-core/src/lib.rs`, `deserialize`, `BridgeCommand`, `Bot`, `protocol.rs`, `server.rs`, `src/controller.rs`, `WatchPartyState`, `mumina-client-core/src/draw_game.rs`, `duration`, `SessionEvent`, `DrawingSurface`, `ControlMessage`, `files/view.rs`, `model_install.rs`, `windows_dxgi.rs`, `mumina-protocol/src/lib.rs`, `VideoFrame`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Should `VideoCodec` be split into smaller, more focused modules?**
  _Cohesion score 0.11290322580645161 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientError` to `src/session.rs`, `framing.rs`, `ClientController`, `tests/draw_game.rs`, `ClientSettings`, `ClientController`, `ytdlp.rs`, `normalizer.rs`, `instant`, `video_relay.rs`, `jpeg.rs`, `mumina-client-core/src/lib.rs`, `deserialize`, `src/controller.rs`, `SharedFiles`, `media_player/mod.rs`, `duration`, `serialize`, `SessionEvent`, `model_install.rs`, `mumina-bot/src/main.rs`, `vad_calibration.rs`, `connect.rs`?**
  _High betweenness centrality (0.034) - this node is a cross-community bridge._