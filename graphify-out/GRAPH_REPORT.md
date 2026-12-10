# Graph Report - Mumina  (2026-12-10)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 5136 nodes · 13767 edges · 204 communities (161 shown, 43 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 542 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `b29a38f7`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- FilesUi
- ControlMessage
- BotError
- mumina-crypto/src/lib.rs
- mumina-protocol/src/lib.rs
- App
- capture/linux.rs
- mumina_ffmpeg.cpp
- voice.rs
- ClientController
- voice.rs
- share_audio/linux.rs
- screen_share.rs
- dpdfnet.rs
- mumina-net/src/lib.rs
- ClientSettings
- bot.rs
- mumina-audio/src/lib.rs
- store.rs
- draw/window.rs
- music/controller.rs
- mumina_ffmpeg.cpp
- store/draw_word_lists.rs
- mumina_media.cpp
- ServerError
- screen_share.rs
- mumina-bot/src/main.rs
- draw_surface.rs
- media_output.rs
- normalizer.rs
- Bot
- Mumina Architecture
- audio_file.rs
- Playlist
- capture/windows.rs
- hw/mod.rs
- video.rs
- server.rs
- share_audio_rx.rs
- VideoError
- normalizer.rs
- audio_file.rs
- ClientSettings
- draw/window.rs
- mixer.rs
- Playlist
- capture/windows.rs
- jpeg.rs
- mumina-client-core/src/clipboard.rs
- ClientController
- server.rs
- settings_ui.rs
- arc
- mumina_ffmpeg.cpp
- MusicCommand
- media.rs
- jpeg.rs
- media.rs
- Bundle
- mixer.rs
- draw_game/engine.rs
- desktop/src/media.rs
- attach.rs
- clipboard_wayland.rs
- src/controller.rs
- VideoError
- updater.rs
- media_transfer.rs
- mumina-update/src/main.rs
- ProtocolError
- draw.rs
- draw/view.rs
- ControllerState
- share_audio.rs
- write_cbor_frame
- draw_game/mod.rs
- mumina-update/src/main.rs
- mumina-client-core/src/watch_party.rs
- sink.rs
- SharedFileView
- mumina_loopback.cpp
- models.rs
- h264.rs
- bridge_e2e.rs
- SoundCue
- mumina-client-core/src/watch_party.rs
- with
- bot_e2e.rs
- engine_tests.rs
- mumina-update/src/main.rs
- draw_game/mod.rs
- release.rs
- format_cert_fingerprint
- bot_e2e.rs
- SessionEvent
- mumina-protocol/src/files.rs
- release.rs
- mumina-bot/src/main.rs
- encode_cbor_frame
- ClientEngine
- mumina-server/src/watch_party.rs
- MffEncoder
- MffEncoderConfig
- MffEncoderConfig
- logging.rs
- share.rs
- pathbuf
- vad_calibration.rs
- windows_dxgi.rs
- vad_calibration.rs
- MffEncoder
- MffEncoderConfig
- PlayerShared
- src/signature.rs
- format_cert_fingerprint
- settings_map.rs
- .active_session_and_pubkey
- .join_watch_party
- hotkeys/linux.rs
- mumina-update/src/state.rs
- ActivateHandler
- MffEncoderConfig
- jobs
- Input
- HotkeyBackendStatus
- jobs
- thumb.rs
- env
- bridge_e2e.rs
- ActivateHandler
- TransferControl
- VideoSink
- screen_sharing.rs
- hashmap
- screen_sharing.rs
- DrawGameRequest
- src/signature.rs
- Reader
- env
- tests.rs
- StreamKind
- mumina-protocol
- fuzzy.rs
- tests/media_playback.rs
- .start_screen_share
- DenoiserBackend
- fuzzy.rs
- Mumina Self-Hosting & Packaging Guide
- include
- thumb.rs
- tests/draw_game.rs
- tests/signature.rs
- manifest.json
- TofuProbePolicy
- publish-release
- on
- quic_video_track_uni_stream_round_trip
- F
- Handle
- MediaPlayerCommand
- TransferPhase
- LinuxHotkeyMode
- v0.1.0-alpha.2.md
- matrix
- MffSrcFormat
- matrix
- MffOutFormat
- build-appimage.sh

## God Nodes (most connected - your core abstractions)
1. `App` - 211 edges
2. `ClientError` - 184 edges
3. `ChannelId` - 173 edges
4. `SessionId` - 168 edges
5. `ClientSession` - 114 edges
6. `BotError` - 107 edges
7. `ClientController` - 101 edges
8. `ServerError` - 88 edges
9. `Bot` - 82 edges
10. `ControlMessage` - 81 edges

## Surprising Connections (you probably didn't know these)
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `set_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-server/src/server.rs -> crates/mumina-server/src/watch_party.rs -> crates/mumina-server/src/server.rs`
- 2-file cycle: `crates/mumina-server/src/state.rs -> crates/mumina-server/src/watch_party.rs -> crates/mumina-server/src/state.rs`
- 2-file cycle: `crates/mumina-protocol/src/draw_game.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/draw_game.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`

## Communities (204 total, 43 thin omitted)

### Community 0 - "FilesUi"
Cohesion: 0.06
Nodes (66): format_bytes(), apply_speed_limits(), cancel_transfer(), clear_transfer_if(), error(), format_speed(), fraction(), go_to_message() (+58 more)

### Community 1 - "ControlMessage"
Cohesion: 0.04
Nodes (58): BridgeChannel, BridgePeer, DrawGameSummary, ChannelInfo, ChatFrame, DeleteMessage, EditMessage, Error (+50 more)

### Community 2 - "BotError"
Cohesion: 0.06
Nodes (31): measure_track_loudness_db(), probe_file_duration_ms(), BotError, Audio, Client, Config, Crypto, FingerprintMismatch (+23 more)

### Community 3 - "mumina-crypto/src/lib.rs"
Cohesion: 0.05
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 4 - "mumina-protocol/src/lib.rs"
Cohesion: 0.07
Nodes (38): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, frame() (+30 more)

### Community 5 - "App"
Cohesion: 0.07
Nodes (45): App, install(), on_event(), start_event_pump(), load_thumb(), cancel_edit(), ChannelLog, ChatState (+37 more)

### Community 6 - "capture/linux.rs"
Cohesion: 0.05
Nodes (36): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+28 more)

### Community 7 - "mumina_ffmpeg.cpp"
Cohesion: 0.05
Nodes (32): VideoTrackSender, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close() (+24 more)

### Community 8 - "voice.rs"
Cohesion: 0.04
Nodes (22): ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto, DrawWordList (+14 more)

### Community 9 - "ClientController"
Cohesion: 0.07
Nodes (46): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+38 more)

### Community 10 - "voice.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 11 - "share_audio/linux.rs"
Cohesion: 0.07
Nodes (41): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+33 more)

### Community 12 - "screen_share.rs"
Cohesion: 0.06
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 13 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 14 - "mumina-net/src/lib.rs"
Cohesion: 0.05
Nodes (52): CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_LOW_TIME_MS, DRAW_SUBPIXEL, DrawChatEntry (+44 more)

### Community 15 - "ClientSettings"
Cohesion: 0.07
Nodes (28): SharedFilesHandle, to_view(), an_older_server_is_reported_as_unsupported(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT (+20 more)

### Community 16 - "bot.rs"
Cohesion: 0.05
Nodes (30): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+22 more)

### Community 17 - "mumina-audio/src/lib.rs"
Cohesion: 0.06
Nodes (42): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+34 more)

### Community 18 - "store.rs"
Cohesion: 0.09
Nodes (30): SharedFileDto, decode_attachment_meta(), is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions() (+22 more)

### Community 19 - "draw/window.rs"
Cohesion: 0.06
Nodes (32): on_window_event(), reader(), shutdown(), invite(), leave(), mark_invited(), on_snapshot(), open_game() (+24 more)

### Community 20 - "music/controller.rs"
Cohesion: 0.10
Nodes (23): MUSIC_HELP_TEXT, MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, QUEUE_PAGE_SIZE, find_downloaded_thumbnail(), BoxFuture, DownloadedMedia (+15 more)

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 22 - "store/draw_word_lists.rs"
Cohesion: 0.09
Nodes (29): DrawUi, label(), models(), wire(), WordLists, ClientController, DrawWordListDraft, DrawWordListRequest (+21 more)

### Community 23 - "mumina_media.cpp"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 24 - "ServerError"
Cohesion: 0.08
Nodes (33): ChunkedUploadInit, DownloadChunkHeader, normalize_chunk_size_clamps_and_aligns(), normalize_transfer_chunk_bytes(), ServerError, Crypto, Io, Net (+25 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.10
Nodes (21): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+13 more)

### Community 26 - "mumina-bot/src/main.rs"
Cohesion: 0.07
Nodes (36): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+28 more)

### Community 27 - "draw_surface.rs"
Cohesion: 0.08
Nodes (18): Action, Clear, Fill, Stroke, CHECKPOINT_EVERY, clamp_u8(), DrawingSurface, FILL_TOLERANCE (+10 more)

### Community 28 - "media_output.rs"
Cohesion: 0.08
Nodes (21): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DenoiserStatus, Bypassed, DpdfNetActive, LoadError (+13 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.07
Nodes (29): DrawTurnScore, MAX_CUSTOM_WORDS_TOTAL, Phase, Choosing, Drawing, GameOver, Lobby, Reveal (+21 more)

### Community 31 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 32 - "audio_file.rs"
Cohesion: 0.08
Nodes (29): candidate_ordering_respects_preference_and_forced_name(), encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly, ensure_loaded(), fit_dimensions() (+21 more)

### Community 33 - "Playlist"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 34 - "capture/windows.rs"
Cohesion: 0.06
Nodes (10): ConnectParams, PendingHistoryMap, SessionNetworkStats, generate(), handle_thumbnail_stream(), MAX_CACHED, MAX_SOURCE_BYTES, REQUEST_TIMEOUT (+2 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.15
Nodes (7): SessionId, CustomWord, DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 36 - "video.rs"
Cohesion: 0.08
Nodes (18): frame_loop(), frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_video_thumb(), frame(), jpeg() (+10 more)

### Community 37 - "server.rs"
Cohesion: 0.09
Nodes (17): handle_word_lists_stream(), word_list_error(), broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_chunked_stream(), handle_media_download_stream() (+9 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.17
Nodes (6): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ControllerState, ChatHistoryPageRaw, ChannelId

### Community 39 - "VideoError"
Cohesion: 0.10
Nodes (31): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+23 more)

### Community 40 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 41 - "audio_file.rs"
Cohesion: 0.10
Nodes (33): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo(), encode_wav_pcm16() (+25 more)

### Community 42 - "ClientSettings"
Cohesion: 0.09
Nodes (26): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated(), legacy_jpeg_era_screen_share_defaults_upgrade_to_1080p60(), legacy_keepalive_migrates_to_fast_dead_peer_detection(), OpusFrameDurationMs (+18 more)

### Community 43 - "draw/window.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 44 - "mixer.rs"
Cohesion: 0.08
Nodes (19): ChatHistoryPageView, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility (+11 more)

### Community 45 - "Playlist"
Cohesion: 0.11
Nodes (12): PlaybackState, format_progress_bar(), PlaybackStatus, Loading, Paused, Playing, Stopped, Playlist (+4 more)

### Community 46 - "capture/windows.rs"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 47 - "jpeg.rs"
Cohesion: 0.10
Nodes (18): DEFAULT_WATCH_PARTY_VOLUME, SYNC_INTERVAL, position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), open_linux_capturer(), list_screen_sources(), open_screen_capturer(), ScreenCapturer (+10 more)

### Community 48 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.10
Nodes (30): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+22 more)

### Community 49 - "ClientController"
Cohesion: 0.17
Nodes (3): ClientController, ClientSnapshot, StateChanged

### Community 50 - "server.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 51 - "settings_ui.rs"
Cohesion: 0.10
Nodes (29): device_labels(), DPDFNET_MODELS, add_bookmark(), busy(), Calibration, finish(), install(), NOISE_SECS (+21 more)

### Community 52 - "arc"
Cohesion: 0.10
Nodes (14): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, MediaPlayerInfo (+6 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 54 - "MusicCommand"
Cohesion: 0.09
Nodes (32): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+24 more)

### Community 55 - "media.rs"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 56 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 57 - "media.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 58 - "Bundle"
Cohesion: 0.10
Nodes (15): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), is_executable_file(), Layout (+7 more)

### Community 59 - "mixer.rs"
Cohesion: 0.12
Nodes (14): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all() (+6 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 61 - "desktop/src/media.rs"
Cohesion: 0.12
Nodes (25): clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install(), join_party() (+17 more)

### Community 62 - "attach.rs"
Cohesion: 0.09
Nodes (28): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+20 more)

### Community 63 - "clipboard_wayland.rs"
Cohesion: 0.11
Nodes (8): is_would_block(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, run(), setup(), Shared, State

### Community 64 - "src/controller.rs"
Cohesion: 0.09
Nodes (21): LiveAudioParams, interleave_addrs(), interleave_addrs_alternates_families(), LAST_ADDR_CONNECT_TIMEOUT, live_params_from_settings(), NEXT_ADDR_CONNECT_TIMEOUT, ParsedInviteUri, PeerView (+13 more)

### Community 65 - "VideoError"
Cohesion: 0.09
Nodes (15): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+7 more)

### Community 66 - "updater.rs"
Cohesion: 0.09
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), model() (+9 more)

### Community 67 - "media_transfer.rs"
Cohesion: 0.09
Nodes (22): MAX_RESUME_ATTEMPTS, STREAM_BLOCK_BYTES, STREAM_CACHE_BLOCKS, UploadOutcome, AttachmentMetaDto, chunked_media_frames_round_trip(), ChunkedDownloadRequest, ChunkedDownloadResponse (+14 more)

### Community 68 - "mumina-update/src/main.rs"
Cohesion: 0.11
Nodes (18): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+10 more)

### Community 69 - "ProtocolError"
Cohesion: 0.11
Nodes (20): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind (+12 more)

### Community 70 - "draw.rs"
Cohesion: 0.11
Nodes (7): DrawUi, FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, sanitize_op()

### Community 71 - "draw/view.rs"
Cohesion: 0.13
Nodes (26): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+18 more)

### Community 72 - "ControllerState"
Cohesion: 0.11
Nodes (14): audio_config_from_settings(), ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, DrawGame, SharedFilesChanged (+6 more)

### Community 73 - "share_audio.rs"
Cohesion: 0.09
Nodes (9): open_share_audio(), ShareAudioCapture, ShareAudioSource, Application, Synthetic, SystemExceptSelf, ActiveLocalShare, ClientController (+1 more)

### Community 74 - "write_cbor_frame"
Cohesion: 0.12
Nodes (12): open_chunked_download_stream(), read_exact_from_recv(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit, Ready, Unsupported, upload_bytes_chunked() (+4 more)

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.15
Nodes (16): CHOOSE_TIME, GameEffect, Canvas, Chat, Draw, State, Summary, MAX_PLAYERS (+8 more)

### Community 76 - "mumina-update/src/main.rs"
Cohesion: 0.14
Nodes (18): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+10 more)

### Community 77 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.12
Nodes (14): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+6 more)

### Community 78 - "sink.rs"
Cohesion: 0.10
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 79 - "SharedFileView"
Cohesion: 0.15
Nodes (27): file_subtitle(), ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension(), file() (+19 more)

### Community 80 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 81 - "models.rs"
Cohesion: 0.17
Nodes (17): dpdfnet_real_model_denoises_and_resets_cleanly(), model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest (+9 more)

### Community 82 - "h264.rs"
Cohesion: 0.10
Nodes (19): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, LocalDrawGame, low_time_cue_does_not_repeat_when_state_refreshes(), state(), stroke() (+11 more)

### Community 83 - "bridge_e2e.rs"
Cohesion: 0.10
Nodes (7): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, TofuCertVerifier

### Community 84 - "SoundCue"
Cohesion: 0.11
Nodes (22): all_cues_synthesize_clean_click_free_pcm(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, game_note(), notes_for(), SoundCue, .ALL, .COUNT (+14 more)

### Community 85 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.13
Nodes (15): OpQueue, queue_merges_extends(), canvas_refuses_points_past_the_cap(), DrawCanvas, DrawOp, Clear, Extend, Fill (+7 more)

### Community 86 - "with"
Cohesion: 0.16
Nodes (24): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 87 - "bot_e2e.rs"
Cohesion: 0.14
Nodes (15): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+7 more)

### Community 88 - "engine_tests.rs"
Cohesion: 0.17
Nodes (26): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System (+18 more)

### Community 89 - "mumina-update/src/main.rs"
Cohesion: 0.12
Nodes (19): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+11 more)

### Community 90 - "draw_game/mod.rs"
Cohesion: 0.14
Nodes (7): write_stereo_frame(), MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 91 - "release.rs"
Cohesion: 0.15
Nodes (13): chat_event(), map_event(), ChatMessageDto, PublicKeyBytes, answer(), handle_files_stream(), channel_crud_and_persistence(), load_attachment_meta_in_tx() (+5 more)

### Community 92 - "format_cert_fingerprint"
Cohesion: 0.21
Nodes (22): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir() (+14 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.14
Nodes (20): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), ModelAutoInstallState (+12 more)

### Community 94 - "SessionEvent"
Cohesion: 0.11
Nodes (22): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+14 more)

### Community 95 - "mumina-protocol/src/files.rs"
Cohesion: 0.12
Nodes (24): a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip() (+16 more)

### Community 96 - "release.rs"
Cohesion: 0.12
Nodes (10): host_arch(), VERSION_FILE, DEFAULT_REPO, Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+2 more)

### Community 97 - "mumina-bot/src/main.rs"
Cohesion: 0.31
Nodes (10): download_to_path_chunked(), download_to_path_legacy(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver, upload_file_chunked() (+2 more)

### Community 98 - "encode_cbor_frame"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 99 - "ClientEngine"
Cohesion: 0.13
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 100 - "mumina-server/src/watch_party.rs"
Cohesion: 0.20
Nodes (11): WatchPartyAction, Pause, Play, Seek, ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock() (+3 more)

### Community 101 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 102 - "MffEncoderConfig"
Cohesion: 0.14
Nodes (11): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+3 more)

### Community 103 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (8): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), Connection, quic_tofu_cbor_and_datagram_round_trip(), VoiceDatagram

### Community 104 - "logging.rs"
Cohesion: 0.14
Nodes (5): init(), open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 105 - "share.rs"
Cohesion: 0.16
Nodes (16): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+8 more)

### Community 106 - "pathbuf"
Cohesion: 0.14
Nodes (5): next_event_matching(), connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 107 - "vad_calibration.rs"
Cohesion: 0.16
Nodes (13): ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt, identity_export_import_persists_and_rejects_invalid(), temp_dir(), black_hole() (+5 more)

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 109 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 110 - "MffEncoder"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 111 - "MffEncoderConfig"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 112 - "PlayerShared"
Cohesion: 0.19
Nodes (5): OpenReply, PlayerShared, run(), spawn_reader(), spawn_with()

### Community 113 - "src/signature.rs"
Cohesion: 0.16
Nodes (12): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+4 more)

### Community 114 - "format_cert_fingerprint"
Cohesion: 0.20
Nodes (16): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+8 more)

### Community 115 - "settings_map.rs"
Cohesion: 0.22
Nodes (15): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), edits_apply(), f(), from_data() (+7 more)

### Community 117 - ".join_watch_party"
Cohesion: 0.15
Nodes (3): ClientController, ClientController, run_party_sync()

### Community 118 - "hotkeys/linux.rs"
Cohesion: 0.20
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 119 - "mumina-update/src/state.rs"
Cohesion: 0.14
Nodes (9): Result, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE, UpdateState, is_active(), restart_count() (+1 more)

### Community 120 - "ActivateHandler"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 121 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 122 - "jobs"
Cohesion: 0.30
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 123 - "Input"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 124 - "HotkeyBackendStatus"
Cohesion: 0.20
Nodes (9): create_hotkey_backend(), HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend, normalize_keybind() (+1 more)

### Community 125 - "jobs"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 126 - "thumb.rs"
Cohesion: 0.22
Nodes (5): HotkeyBackend, create_windows_backend(), GetAsyncKeyState(), keybind_to_vk(), Win32HotkeyBackend

### Community 127 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 128 - "bridge_e2e.rs"
Cohesion: 0.24
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 131 - "VideoSink"
Cohesion: 0.14
Nodes (9): NetError, CertGen, Connect, Io, MissingPeerCert, Protocol, ReadExact, SendDatagram (+1 more)

### Community 132 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 133 - "hashmap"
Cohesion: 0.22
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 134 - "screen_sharing.rs"
Cohesion: 0.24
Nodes (11): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, SharedFilesView, connect(), find() (+3 more)

### Community 135 - "DrawGameRequest"
Cohesion: 0.15
Nodes (13): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+5 more)

### Community 136 - "src/signature.rs"
Cohesion: 0.22
Nodes (4): decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, Verifier

### Community 137 - "Reader"
Cohesion: 0.21
Nodes (4): poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 138 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 139 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 140 - "StreamKind"
Cohesion: 0.18
Nodes (10): StreamKind, Control, DrawWordLists, Files, MediaDownload, MediaDownloadChunked, MediaThumbnail, MediaUpload (+2 more)

### Community 141 - "mumina-protocol"
Cohesion: 0.45
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 142 - "fuzzy.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 143 - "tests/media_playback.rs"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 144 - ".start_screen_share"
Cohesion: 0.31
Nodes (4): ClientController, OpenedShareAudio, ShareAudioRequest, format_pubkey_fingerprint()

### Community 145 - "DenoiserBackend"
Cohesion: 0.28
Nodes (6): DenoiserBackend, Bypass, DpdfNet, controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 146 - "fuzzy.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 147 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 148 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 149 - "thumb.rs"
Cohesion: 0.32
Nodes (6): decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY

### Community 150 - "tests/draw_game.rs"
Cohesion: 0.61
Nodes (7): DrawGameView, connect(), controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 151 - "tests/signature.rs"
Cohesion: 0.36
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 152 - "manifest.json"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 154 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 155 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 156 - "quic_video_track_uni_stream_round_trip"
Cohesion: 0.40
Nodes (4): read_stream_kind(), read_video_frame(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 157 - "F"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 159 - "MediaPlayerCommand"
Cohesion: 0.40
Nodes (5): MediaPlayerCommand, Pause, Play, Seek, SetVolume

### Community 160 - "TransferPhase"
Cohesion: 0.40
Nodes (5): TransferPhase, Deduplicated, Downloading, Hashing, Uploading

### Community 161 - "LinuxHotkeyMode"
Cohesion: 0.40
Nodes (5): LinuxHotkeyMode, Auto, Evdev, WaylandPortal, X11

### Community 162 - "v0.1.0-alpha.2.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 163 - "matrix"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 164 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 165 - "matrix"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 166 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

## Knowledge Gaps
- **532 isolated node(s):** `DeleteMessage`, `EditMessage`, `Error`, `FetchHistory`, `HistoryPage` (+527 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1520 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **43 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `share_audio_rx.rs` to `ControlMessage`, `mumina-protocol/src/lib.rs`, `App`, `mumina_ffmpeg.cpp`, `voice.rs`, `DrawGameRequest`, `mumina-net/src/lib.rs`, `ClientSettings`, `bot.rs`, `mumina-audio/src/lib.rs`, `store.rs`, `music/controller.rs`, `ServerError`, `mumina-bot/src/main.rs`, `media_output.rs`, `Bot`, `capture/windows.rs`, `server.rs`, `mixer.rs`, `Playlist`, `jpeg.rs`, `ClientController`, `src/controller.rs`, `VideoError`, `media_transfer.rs`, `mumina-update/src/main.rs`, `ProtocolError`, `ControllerState`, `write_cbor_frame`, `draw_game/mod.rs`, `mumina-client-core/src/watch_party.rs`, `SharedFileView`, `h264.rs`, `release.rs`, `SessionEvent`, `mumina-protocol/src/files.rs`, `mumina-bot/src/main.rs`, `mumina-server/src/watch_party.rs`, `MffEncoderConfig`, `MffEncoderConfig`, `.active_session_and_pubkey`, `.join_watch_party`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `DeleteMessage`, `EditMessage`, `Error` to the rest of the system?**
  _532 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `FilesUi` be split into smaller, more focused modules?**
  _Cohesion score 0.05777491408934708 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `hw/mod.rs` to `ControlMessage`, `mumina-protocol/src/lib.rs`, `mumina_ffmpeg.cpp`, `voice.rs`, `voice.rs`, `mumina-net/src/lib.rs`, `bot.rs`, `mumina-audio/src/lib.rs`, `.start_screen_share`, `screen_share.rs`, `mumina-bot/src/main.rs`, `normalizer.rs`, `capture/windows.rs`, `server.rs`, `jpeg.rs`, `ClientController`, `server.rs`, `mumina_ffmpeg.cpp`, `media.rs`, `media.rs`, `mixer.rs`, `src/controller.rs`, `ProtocolError`, `ControllerState`, `share_audio.rs`, `draw_game/mod.rs`, `mumina-client-core/src/watch_party.rs`, `h264.rs`, `release.rs`, `SessionEvent`, `mumina-server/src/watch_party.rs`, `MffEncoderConfig`, `ActivateHandler`?**
  _High betweenness centrality (0.060) - this node is a cross-community bridge._
- **Should `ControlMessage` be split into smaller, more focused modules?**
  _Cohesion score 0.04249084249084249 - nodes in this community are weakly interconnected._
- **Why does `BotError` connect `BotError` to `MffEncoderConfig`, `share_audio_rx.rs`, `audio_file.rs`, `pathbuf`, `voice.rs`, `bot.rs`, `mumina-audio/src/lib.rs`, `thumb.rs`, `mumina-bot/src/main.rs`, `format_cert_fingerprint`, `Bot`?**
  _High betweenness centrality (0.038) - this node is a cross-community bridge._