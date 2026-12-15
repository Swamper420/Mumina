# Graph Report - Mumina  (2026-12-15)

## Corpus Check
- 264 files · ~336,747 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 141 file(s) not represented in the graph (top: .opus 74, .slint 49, (none) 4)
- WARNING: 141 of 573 files seen (25%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6734 nodes · 17955 edges · 279 communities (193 shown, 86 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 743 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `e04b2c5d`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- .state
- mumina-crypto/src/lib.rs
- super
- capture/linux.rs
- music_bot_e2e.rs
- format_cert_fingerprint
- panel.rs
- draw.rs
- mumina-net/src/lib.rs
- mumina-client-core/src/lib.rs
- desktop/src/media.rs
- ClientEngine
- SoundCue
- src/controller.rs
- mixer.rs
- BotPanels
- SharedFileView
- voice.rs
- share_audio_rx.rs
- BotError
- mumina_ffmpeg.cpp
- bridge/mod.rs
- store/library.rs
- sender.rs
- hotkeys/linux.rs
- draw_game/engine.rs
- server.rs
- screen_share.rs
- bot_panels.rs
- src/engine.rs
- mumina_ffmpeg.cpp
- video_relay.rs
- dpdfnet.rs
- BotError
- hw/mod.rs
- DrawOp
- MfmInfo
- mumina-client-core/src/files.rs
- MusicRequest
- mumina-audio/src/lib.rs
- draw_input.rs
- word_lists.rs
- SessionId
- SessionId
- mumina-video/src/lib.rs
- share.rs
- ffmpeg.rs
- FilesUi
- Mumina Architecture
- instant
- H264EncoderConfig
- super
- ProtocolError
- audio_file.rs
- media.rs
- media_transfer.rs
- normalizer.rs
- media_player/session.rs
- VideoCodec
- draw_game/engine.rs
- media_output.rs
- MusicBotEngine
- mumina-client-core/src/clipboard.rs
- draw_select.rs
- ClientError
- bot_e2e.rs
- capture/windows.rs
- MusicSource
- deserialize
- MusicCommand
- JitterBuffer
- jpeg.rs
- updater.rs
- share_audio/mod.rs
- CameraPreview
- ServerError
- MdxCapture
- MuminaActivity
- DrawingSurface
- MuminaFileProvider.java
- screenshot.rs
- VideoSinkHub
- CachedTrack
- DrawUi
- pipeline.rs
- share_audio/linux.rs
- mumina_camera.cpp
- cues/mod.rs
- App
- clipboard_wayland.rs
- links.rs
- encode_cbor_frame
- PasteMask
- draw/view.rs
- mumina_loopback.cpp
- release.rs
- BotPanelResponse
- duration
- engine_tests.rs
- Callback
- draw_game/mod.rs
- h264.rs
- Feed
- ClientSession
- cue_player.rs
- x11.rs
- bridge_e2e.rs
- connect.rs
- DelayEstimator
- attach.rs
- mumina_ffmpeg.cpp
- with
- src/install.rs
- android/mod.rs
- desktop/src/music/mod.rs
- phone_camera.rs
- music_bot_e2e.rs
- attach
- src/window.rs
- SessionEvent
- ShareAudioCapture
- BotError
- mumina-update/src/main.rs
- windows_dxgi.rs
- tests/install.rs
- MuminaVoiceService
- vad_calibration.rs
- jvm.rs
- BotCommand
- mumina-protocol/src/lib.rs
- cbor_bytes.rs
- mumina-bot/src/main.rs
- media_player/mod.rs
- stats.rs
- UpdateError
- StereoResampler
- share_audio/windows.rs
- mumina-protocol
- mumina-client-core/src/watch_party.rs
- mumina-protocol/src/bot_panel.rs
- env
- Selection
- jobs
- model_install.rs
- ActivateHandler
- ytdlp_channels.rs
- scroll.rs
- sink.rs
- logging.rs
- mumina-bot/src/music/mod.rs
- Bundle
- env
- hashmap
- media_player/tests.rs
- src/signature.rs
- share_audio.rs
- mumina-protocol
- src/view.rs
- models.rs
- advanced_settings_telemetry.rs
- Mumina Self-Hosting & Packaging Guide
- include
- VideoSink
- browser.rs
- mumina-bot/src/config.rs
- desktop/src/lib.rs
- ServerError
- model_auto_install.rs
- publish-release
- on
- v0.1.0-alpha.2.md
- v0.1.0-alpha.1.md
- DrawGameRequest
- BotEvent
- MuminaActivity.java
- MfmItem
- ChatMessageDto
- build-appimage.sh
- build-apk.sh
- call_string
- AppCapture
- android_main
- models.rs
- build-ffmpeg.sh
- draw_surface/tests.rs
- pixels.rs
- settings_ui.rs
- render.py
- collaboration/draw_game.rs
- artist.rs
- music/controller.rs
- PlayerShared
- W
- MediaPlayerOptions
- tests/signature.rs
- mumina-video/build.rs
- next_event_matching
- SoundCue
- desktop/build.rs
- BotConfig
- screen_share_audio.rs
- shared_files.rs
- MediaPlayerCommand
- pick_files
- WriterEvent
- mumina_bot_bridge.rs
- screen_sharing.rs

## God Nodes (most connected - your core abstractions)
1. `App` - 348 edges
2. `ClientError` - 211 edges
3. `SessionId` - 203 edges
4. `ChannelId` - 164 edges
5. `BotError` - 149 edges
6. `ClientSession` - 123 edges
7. `ClientController` - 114 edges
8. `Bot` - 92 edges
9. `ClientSnapshot` - 91 edges
10. `ServerError` - 91 edges

## Surprising Connections (you probably didn't know these)
- `set_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `channel_name()` --references--> `ClientSnapshot`  [EXTRACTED]
  apps/desktop/src/ui_util.rs → crates/mumina-client-core/src/controller.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `set_pending()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui/autosave.rs -> apps/desktop/src/settings_ui.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/screen_share.rs`
- 2-file cycle: `crates/mumina-audio/src/cue_player.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/cue_player.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/media_output.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`

## Communities (279 total, 86 thin omitted)

### Community 1 - ".state"
Cohesion: 0.12
Nodes (7): ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin, sync()

### Community 2 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 3 - "super"
Cohesion: 0.04
Nodes (66): notify(), on_event(), UiState, has_pending(), cancel_edit(), ChannelLog, ChatState, fetch_page() (+58 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.05
Nodes (35): configure_portal_output(), extract_portal_stream(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions(), next_token() (+27 more)

### Community 5 - "music_bot_e2e.rs"
Cohesion: 0.11
Nodes (19): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_search_results_json(), parse_single_track_json() (+11 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.17
Nodes (26): parse_invite_uri(), parse_invite_uri_variants(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads(), streaming_media_player_plays_and_seeks_over_chunked_download() (+18 more)

### Community 7 - "panel.rs"
Cohesion: 0.06
Nodes (45): status_code(), build_panel(), DRIFT_MS, entry_from_saved(), index(), is_playlist_link(), LIBRARY_COUNT_EVERY, MAX_QUEUE (+37 more)

### Community 8 - "draw.rs"
Cohesion: 0.08
Nodes (28): on_draw_game_event(), age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DRAW_CRITICAL_TIME_MS, DrawGameChange, DrawGameEnvelope, LocalDrawGame (+20 more)

### Community 9 - "mumina-net/src/lib.rs"
Cohesion: 0.04
Nodes (52): closed_listing_reports_stream_failure(), REQUEST_TIMEOUT, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_stream_kind(), read_video_frame(), recv_voice_datagram() (+44 more)

### Community 10 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (34): model_settings_changed(), ParsedInviteUri, ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_VOICE_MODE, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend (+26 more)

### Community 11 - "desktop/src/media.rs"
Cohesion: 0.07
Nodes (50): open(), apply_status(), close_all(), close_image(), close_media(), control(), file_subtitle(), MAX_VIEWER_IMAGE_BYTES (+42 more)

### Community 12 - "ClientEngine"
Cohesion: 0.08
Nodes (16): AudioDeviceInventory, list_audio_devices(), DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex() (+8 more)

### Community 13 - "SoundCue"
Cohesion: 0.04
Nodes (47): load_cue_stereo(), SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend, ChatSend (+39 more)

### Community 14 - "src/controller.rs"
Cohesion: 0.06
Nodes (36): LiveAudioParams, to_chat_message_view(), audio_config(), audio_restart_restores_voice_route_without_reviving_old_sender(), ClientController, ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome (+28 more)

### Community 15 - "mixer.rs"
Cohesion: 0.11
Nodes (16): JitterBufferConfig, encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss() (+8 more)

### Community 16 - "BotPanels"
Cohesion: 0.11
Nodes (12): BotPanels, Inner, live(), LivePanel, lock(), on_frame(), Pending, BotPanels (+4 more)

### Community 17 - "SharedFileView"
Cohesion: 0.08
Nodes (39): choose(), History, history_groups_typing(), range_toggle_and_reverse(), sync_models(), ARCHIVE, AUDIO, CATEGORIES (+31 more)

### Community 18 - "voice.rs"
Cohesion: 0.05
Nodes (30): BotAudioMode, MusicStereo, VoiceMono, ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES (+22 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 20 - "BotError"
Cohesion: 0.06
Nodes (24): AsyncMusicCache, clean_playlist_name(), create_library_tables(), history_is_newest_first_and_bounded(), HistoryRow, LIBRARY_COLUMNS, LIBRARY_FILTER, library_filter_treats_wildcards_literally() (+16 more)

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (20): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_STEREO_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+12 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (45): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+37 more)

### Community 23 - "store/library.rs"
Cohesion: 0.16
Nodes (24): SharedFileDto, PublicKeyBytes, is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions() (+16 more)

### Community 24 - "sender.rs"
Cohesion: 0.08
Nodes (21): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+13 more)

### Community 25 - "hotkeys/linux.rs"
Cohesion: 0.08
Nodes (21): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+13 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.06
Nodes (41): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS (+33 more)

### Community 27 - "server.rs"
Cohesion: 0.05
Nodes (34): CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, MAX_BACKLOG_SAMPLES, read_cbor_frame(), write_cbor_frame(), DrawChatEntry, deliver() (+26 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.07
Nodes (35): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+27 more)

### Community 29 - "bot_panels.rs"
Cohesion: 0.12
Nodes (23): BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond, Retract (+15 more)

### Community 30 - "src/engine.rs"
Cohesion: 0.05
Nodes (36): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngine, AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size() (+28 more)

### Community 31 - "mumina_ffmpeg.cpp"
Cohesion: 0.05
Nodes (42): av_err(), copy_err(), decoder_free(), mff_decoder_close(), mff_decoder_convert(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open() (+34 more)

### Community 32 - "video_relay.rs"
Cohesion: 0.11
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 33 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 34 - "BotError"
Cohesion: 0.05
Nodes (14): decode_audio_file(), Bot, PanelRequest, BotError, Audio, Client, Config, Crypto (+6 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.12
Nodes (22): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+14 more)

### Community 36 - "DrawOp"
Cohesion: 0.07
Nodes (35): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, canvas_refuses_points_past_the_cap(), CanvasReject, Full (+27 more)

### Community 37 - "MfmInfo"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 38 - "mumina-client-core/src/files.rs"
Cohesion: 0.07
Nodes (23): SharedFilesHandle, to_view(), Inner, lock(), on_frame(), Pending, SharedFiles, SharedFilesStatus (+15 more)

### Community 39 - "MusicRequest"
Cohesion: 0.05
Nodes (41): PANEL_REQUEST_TIMEOUT, PANEL_SLOW_REQUEST_TIMEOUT, SavedBotSong, SONG_DOWNLOAD_CANCELLED, BotPanelsHandle, link_and_search_requests_wait_longer(), panel_request_timeout(), BotPanelRequest (+33 more)

### Community 40 - "mumina-audio/src/lib.rs"
Cohesion: 0.09
Nodes (22): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DEFAULT_DPDFNET_MODEL, dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter() (+14 more)

### Community 41 - "draw_input.rs"
Cohesion: 0.07
Nodes (37): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+29 more)

### Community 42 - "word_lists.rs"
Cohesion: 0.06
Nodes (43): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+35 more)

### Community 43 - "SessionId"
Cohesion: 0.13
Nodes (5): DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 44 - "SessionId"
Cohesion: 0.05
Nodes (52): BridgePeer, DrawGameSummary, ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage (+44 more)

### Community 45 - "mumina-video/src/lib.rs"
Cohesion: 0.12
Nodes (18): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+10 more)

### Community 46 - "share.rs"
Cohesion: 0.17
Nodes (15): set_immersive(), apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog() (+7 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 48 - "FilesUi"
Cohesion: 0.05
Nodes (50): apply_speed_limits(), error(), go_to_message(), notice(), play_for_everyone(), post(), publish(), refresh() (+42 more)

### Community 49 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 50 - "instant"
Cohesion: 0.05
Nodes (43): Camera, list(), open(), pipeline_delivers_rgb_and_stops(), GrimCapturer, has_command(), open_linux_capturer(), parse_ppm_p6() (+35 more)

### Community 51 - "H264EncoderConfig"
Cohesion: 0.16
Nodes (4): H264EncoderConfig, H264Decoder, H264Encoder, REASON

### Community 52 - "super"
Cohesion: 0.05
Nodes (40): channel_name(), GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY, GEN_PLAYLISTS, GEN_SEARCH, links_and_searches_are_told_apart(), LIST_HISTORY (+32 more)

### Community 53 - "ProtocolError"
Cohesion: 0.11
Nodes (19): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+11 more)

### Community 54 - "audio_file.rs"
Cohesion: 0.10
Nodes (33): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo(), encode_wav_pcm16() (+25 more)

### Community 55 - "media.rs"
Cohesion: 0.12
Nodes (9): duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), titles() (+1 more)

### Community 56 - "media_transfer.rs"
Cohesion: 0.06
Nodes (33): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), show_download() (+25 more)

### Community 57 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 58 - "media_player/session.rs"
Cohesion: 0.15
Nodes (15): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+7 more)

### Community 59 - "VideoCodec"
Cohesion: 0.25
Nodes (6): VideoStreamTelemetry, VideoCodec, H264, Jpeg, JpegTiles, Opus

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.04
Nodes (51): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+43 more)

### Community 61 - "media_output.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 62 - "MusicBotEngine"
Cohesion: 0.18
Nodes (5): is_slow(), MusicBotEngine, Origin, Chat, Panel

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 64 - "draw_select.rs"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 65 - "ClientError"
Cohesion: 0.04
Nodes (39): DownloadedMedia, ClientController, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected (+31 more)

### Community 66 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (10): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), start_server(), temp_dir(), TestServer (+2 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.11
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 68 - "MusicSource"
Cohesion: 0.14
Nodes (10): After, MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem (+2 more)

### Community 69 - "deserialize"
Cohesion: 0.16
Nodes (14): check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible (+6 more)

### Community 70 - "MusicCommand"
Cohesion: 0.08
Nodes (32): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+24 more)

### Community 71 - "JitterBuffer"
Cohesion: 0.08
Nodes (16): JitterBuffer, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats, PlayoutState (+8 more)

### Community 72 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 73 - "updater.rs"
Cohesion: 0.11
Nodes (29): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+21 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.13
Nodes (11): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioCapture, ShareAudioDecoder, ShareAudioEncoder (+3 more)

### Community 76 - "ServerError"
Cohesion: 0.12
Nodes (12): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, Cli, Command, HashPassword (+4 more)

### Community 77 - "MdxCapture"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.11
Nodes (8): Action, Clear, Fill, Paste, Stroke, DrawingSurface, DrawingSurface, Rect

### Community 81 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 83 - "VideoSinkHub"
Cohesion: 0.15
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 84 - "CachedTrack"
Cohesion: 0.12
Nodes (13): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file(), MusicCache (+5 more)

### Community 85 - "DrawUi"
Cohesion: 0.06
Nodes (17): DrawUi, FLUSH_MS, Local, MAX_CHAT, PAINT_MS, DrawUi, HIGHLIGHT, HIGHLIGHT_ALPHA (+9 more)

### Community 86 - "pipeline.rs"
Cohesion: 0.08
Nodes (14): Denoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, CaptureFrameOutcome, CaptureProcessor (+6 more)

### Community 87 - "share_audio/linux.rs"
Cohesion: 0.26
Nodes (18): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph(), Graph (+10 more)

### Community 88 - "mumina_camera.cpp"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 90 - "cues/mod.rs"
Cohesion: 0.12
Nodes (25): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+17 more)

### Community 91 - "App"
Cohesion: 0.04
Nodes (63): App, install(), start_event_pump(), ClipboardUi, on_window_event(), receive_drops(), shutdown(), PALETTE (+55 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.08
Nodes (18): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, poll_readable(), READ_TIMEOUT (+10 more)

### Community 93 - "links.rs"
Cohesion: 0.18
Nodes (17): open_url(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 94 - "encode_cbor_frame"
Cohesion: 0.10
Nodes (29): round_trip(), thumbnails_are_cbor_byte_strings(), a_full_listing_page_fits_in_one_frame(), can_manage_shared_file(), files_frames_cbor_round_trip(), only_the_uploader_or_an_admin_manages_a_file(), sample(), bot_and_watch_party_control_messages_round_trip() (+21 more)

### Community 95 - "PasteMask"
Cohesion: 0.21
Nodes (10): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+2 more)

### Community 96 - "draw/view.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 97 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 98 - "release.rs"
Cohesion: 0.12
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 99 - "BotPanelResponse"
Cohesion: 0.13
Nodes (23): artist(), cached_track_view(), done(), failed(), is_quick(), MusicBotEngine, plural(), saved_track_view() (+15 more)

### Community 100 - "duration"
Cohesion: 0.17
Nodes (9): compute_rms_db(), MAX_OPUS_PACKET_SAMPLES, OpusConfig, PASSWORD, PASSWORD, ConnectParams, sine_frame(), temp_client_dir() (+1 more)

### Community 101 - "engine_tests.rs"
Cohesion: 0.12
Nodes (35): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System (+27 more)

### Community 102 - "Callback"
Cohesion: 0.11
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.35
Nodes (4): event(), handle_draw_game_request(), Outbound, ServerState

### Community 104 - "h264.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 106 - "ClientSession"
Cohesion: 0.04
Nodes (15): ChatHistoryPageView, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerInfo, upload_bytes_chunked(), UploadOutcome (+7 more)

### Community 107 - "cue_player.rs"
Cohesion: 0.13
Nodes (10): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+2 more)

### Community 108 - "x11.rs"
Cohesion: 0.14
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 110 - "bridge_e2e.rs"
Cohesion: 0.21
Nodes (5): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, temp_dir(), tone()

### Community 111 - "connect.rs"
Cohesion: 0.23
Nodes (16): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint(), fingerprint_wrapping_preserves_all_digits() (+8 more)

### Community 112 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 113 - "attach.rs"
Cohesion: 0.11
Nodes (21): attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, install(), load_thumb(), open_attachment() (+13 more)

### Community 114 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (37): encoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_encoder_close(), mff_encoder_open(), mff_library_symbol() (+29 more)

### Community 115 - "with"
Cohesion: 0.16
Nodes (23): verify, steps, steps, steps, steps, steps, id, if (+15 more)

### Community 116 - "src/install.rs"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 117 - "android/mod.rs"
Cohesion: 0.20
Nodes (7): init(), install_apk(), on_snapshot(), PICK, set_voice_active(), VOICE, write_user_dirs()

### Community 118 - "desktop/src/music/mod.rs"
Cohesion: 0.11
Nodes (29): ART_PX, bar_request(), Local, MusicUi, on_changed(), on_snapshot(), parse_thumb_id(), pump_thumbs() (+21 more)

### Community 119 - "phone_camera.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 120 - "music_bot_e2e.rs"
Cohesion: 0.18
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 122 - "src/window.rs"
Cohesion: 0.10
Nodes (29): move_to_background(), on_back(), ensure_unzoomed(), GetCursorPos(), hwnd(), in_ptt_channel(), install(), install_native_events() (+21 more)

### Community 123 - "SessionEvent"
Cohesion: 0.11
Nodes (22): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+14 more)

### Community 124 - "ShareAudioCapture"
Cohesion: 0.09
Nodes (7): codec_text(), ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, ShareAudioRequest

### Community 125 - "BotError"
Cohesion: 0.14
Nodes (8): measure_track_loudness_db(), probe_file_duration_ms(), CachedTrack, CacheStats, NewCachedTrack, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 126 - "mumina-update/src/main.rs"
Cohesion: 0.17
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 127 - "windows_dxgi.rs"
Cohesion: 0.27
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 128 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 130 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 131 - "jvm.rs"
Cohesion: 0.16
Nodes (16): call_string(), call_void(), call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES, JniResult, native_back() (+8 more)

### Community 132 - "BotCommand"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 133 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (42): FILES_LIST_PAGE, ALPN_PROTOCOL, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES, MAX_MEDIA_THUMBNAIL_BYTES, MAX_SCREEN_SOURCE_NAME_CHARS (+34 more)

### Community 134 - "cbor_bytes.rs"
Cohesion: 0.12
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 135 - "mumina-bot/src/main.rs"
Cohesion: 0.12
Nodes (9): BOT_SAMPLE_RATE_HZ, EXIT_SERVER_NEWER, Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel() (+1 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (10): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry (+2 more)

### Community 137 - "stats.rs"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 138 - "UpdateError"
Cohesion: 0.15
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 139 - "StereoResampler"
Cohesion: 0.11
Nodes (14): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, INTERNAL_SAMPLE_RATE_HZ, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact() (+6 more)

### Community 140 - "share_audio/windows.rs"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 141 - "mumina-protocol"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, shell (+4 more)

### Community 142 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.14
Nodes (15): clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync() (+7 more)

### Community 143 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.18
Nodes (24): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+16 more)

### Community 144 - "env"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 145 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 146 - "jobs"
Cohesion: 0.14
Nodes (13): jobs, package-android, package-bot-linux, package-server-linux, name, name, runs-on, if (+5 more)

### Community 147 - "model_install.rs"
Cohesion: 0.19
Nodes (14): after_model_installed(), ClientController, install_selected(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), ModelAutoInstallState (+6 more)

### Community 149 - "ytdlp_channels.rs"
Cohesion: 0.26
Nodes (15): builds_channel_search_and_releases_urls(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json(), parse_channel_search_json(), parses_channel_search_and_releases_json(), percent_encode_query() (+7 more)

### Community 150 - "scroll.rs"
Cohesion: 0.14
Nodes (6): camera_and_application_sound_selection(), chat_scroll_and_prepend(), draw_tools_stay_reachable(), Headless, message(), mobile_navigation_and_video_actions()

### Community 151 - "sink.rs"
Cohesion: 0.10
Nodes (22): DecodedFrame, DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED (+14 more)

### Community 152 - "logging.rs"
Cohesion: 0.13
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 153 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.18
Nodes (14): decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY, playback_available(), plays_raw_video_frames_in_order_with_timestamps() (+6 more)

### Community 154 - "Bundle"
Cohesion: 0.10
Nodes (11): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), save_state(), bad_versions_round_trip_and_cap() (+3 more)

### Community 155 - "env"
Cohesion: 0.13
Nodes (15): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+7 more)

### Community 156 - "hashmap"
Cohesion: 0.17
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 157 - "media_player/tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 158 - "src/signature.rs"
Cohesion: 0.17
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 159 - "share_audio.rs"
Cohesion: 0.15
Nodes (18): list_apps(), support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), share_audio_support(), ShareAudioApp, ShareAudioMode (+10 more)

### Community 160 - "mumina-protocol"
Cohesion: 0.35
Nodes (12): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+4 more)

### Community 161 - "src/view.rs"
Cohesion: 0.15
Nodes (19): on_snapshot(), install(), open_channel_dialog(), open_channel_menu(), open_peer_menu(), submit_channel_dialog(), on_telemetry(), apply_snapshot() (+11 more)

### Community 162 - "models.rs"
Cohesion: 0.25
Nodes (6): find_model(), ModelInstallStatus, ModelManager, controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 163 - "advanced_settings_telemetry.rs"
Cohesion: 0.16
Nodes (13): ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt, identity_export_import_persists_and_rejects_invalid(), temp_dir(), black_hole() (+5 more)

### Community 164 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 165 - "include"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 166 - "VideoSink"
Cohesion: 0.24
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 167 - "browser.rs"
Cohesion: 0.19
Nodes (6): open_path(), app_project_dirs(), channel_name(), open_path_in_os(), string_model(), sync_model()

### Community 169 - "desktop/src/lib.rs"
Cohesion: 0.36
Nodes (5): resource_dirs(), resource_dirs(), run(), run_android(), run_client()

### Community 170 - "ServerError"
Cohesion: 0.07
Nodes (30): AttachmentMetaDto, ChunkedUploadInit, AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord, cleanup_blob_if_unreferenced(), commit_new_blob_and_attachment(), find_existing_blob(), has_column() (+22 more)

### Community 171 - "model_auto_install.rs"
Cohesion: 0.57
Nodes (7): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), changing_models_during_install_checks_the_latest_selection(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 172 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 173 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 174 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 175 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 176 - "DrawGameRequest"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 177 - "BotEvent"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 178 - "MuminaActivity.java"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 179 - "MfmItem"
Cohesion: 0.25
Nodes (8): MfmItem, audio, audio_frames, height, pts_ms, video, video_len, width

### Community 180 - "ChatMessageDto"
Cohesion: 0.29
Nodes (6): ChatMessageDto, HistoryQuery, After, Around, Search, ServerStore

### Community 184 - "build-apk.sh"
Cohesion: 0.50
Nodes (4): ANDROID_NDK, ANDROID_NDK_ROOT, build_opus(), build-apk.sh script

### Community 188 - "models.rs"
Cohesion: 0.20
Nodes (6): android_system_roots(), install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), temp_dir(), verified_copy_installs_matching_file(), verified_copy_rejects_checksum_mismatch_without_leaving_files()

### Community 196 - "draw_surface/tests.rs"
Cohesion: 0.29
Nodes (10): js_round(), q(), cut_rotate_and_resize_are_one_replayable_action(), js_rounding_matches_math_round(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke() (+2 more)

### Community 197 - "pixels.rs"
Cohesion: 0.06
Nodes (28): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles() (+20 more)

### Community 199 - "settings_ui.rs"
Cohesion: 0.08
Nodes (38): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS (+30 more)

### Community 204 - "render.py"
Cohesion: 0.27
Nodes (8): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase()

### Community 205 - "collaboration/draw_game.rs"
Cohesion: 0.54
Nodes (6): DrawGameView, controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 210 - "artist.rs"
Cohesion: 0.11
Nodes (22): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+14 more)

### Community 219 - "music/controller.rs"
Cohesion: 0.11
Nodes (17): Cli, main(), pick_channel(), run_session(), entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, MusicBotCore (+9 more)

### Community 220 - "PlayerShared"
Cohesion: 0.23
Nodes (3): PlayerShared, PlayerState, QueuedFrame

### Community 221 - "W"
Cohesion: 0.11
Nodes (5): W, wire(), wire_window(), Host<W>, wire_detached_window()

### Community 222 - "MediaPlayerOptions"
Cohesion: 0.24
Nodes (7): MediaPlayerOptions, open_audio(), OpenReply, run(), spawn_bytes(), spawn_reader(), spawn_with()

### Community 223 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 224 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 227 - "SoundCue"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 230 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 232 - "BotConfig"
Cohesion: 0.19
Nodes (4): connect_one(), BotConfig, parses_plain_hosts_and_invites(), ServerTarget

### Community 240 - "screen_share_audio.rs"
Cohesion: 0.48
Nodes (4): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 254 - "shared_files.rs"
Cohesion: 0.67
Nodes (5): SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 255 - "MediaPlayerCommand"
Cohesion: 0.40
Nodes (5): MediaPlayerCommand, Pause, Play, Seek, SetVolume

### Community 261 - "pick_files"
Cohesion: 0.67
Nodes (3): pick_files(), pick_file(), pick_files()

### Community 267 - "WriterEvent"
Cohesion: 0.50
Nodes (4): WriterEvent, Audio, Restart, Video

### Community 276 - "mumina_bot_bridge.rs"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 292 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

## Knowledge Gaps
- **675 isolated node(s):** `JoinChannel`, `LeaveChannel`, `PeerJoined`, `PeerLeft`, `Mute` (+670 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1983 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **86 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `.state`, `super`, `stats.rs`, `desktop/src/media.rs`, `src/controller.rs`, `SharedFileView`, `scroll.rs`, `logging.rs`, `src/view.rs`, `word_lists.rs`, `share.rs`, `FilesUi`, `super`, `media_transfer.rs`, `MusicSource`, `pixels.rs`, `settings_ui.rs`, `updater.rs`, `artist.rs`, `DrawUi`, `links.rs`, `W`, `connect.rs`, `attach.rs`, `android/mod.rs`, `desktop/src/music/mod.rs`, `attach`, `src/window.rs`?**
  _High betweenness centrality (0.093) - this node is a cross-community bridge._
- **Are the 31 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 31 INFERRED edges - model-reasoned connections that need verification._
- **What connects `JoinChannel`, `LeaveChannel`, `PeerJoined` to the rest of the system?**
  _675 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.11529411764705882 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `mumina-protocol/src/lib.rs`, `mumina-bot/src/main.rs`, `panel.rs`, `stats.rs`, `mumina-net/src/lib.rs`, `draw.rs`, `src/controller.rs`, `mixer.rs`, `BotPanels`, `mumina-client-core/src/watch_party.rs`, `voice.rs`, `share_audio_rx.rs`, `bridge/mod.rs`, `sink.rs`, `sender.rs`, `draw_game/engine.rs`, `server.rs`, `bot_panels.rs`, `src/engine.rs`, `share_audio.rs`, `video_relay.rs`, `hw/mod.rs`, `DrawOp`, `VideoSink`, `MusicRequest`, `SessionId`, `BotEvent`, `ProtocolError`, `VideoCodec`, `ClientError`, `JitterBuffer`, `VideoSinkHub`, `BotPanelResponse`, `engine_tests.rs`, `draw_game/mod.rs`, `ClientSession`, `desktop/src/music/mod.rs`, `music_bot_e2e.rs`, `SessionEvent`, `ShareAudioCapture`?**
  _High betweenness centrality (0.078) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05578947368421053 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ClientSession` to `super`, `mumina-protocol/src/lib.rs`, `mumina-bot/src/main.rs`, `draw.rs`, `mumina-net/src/lib.rs`, `ClientEngine`, `src/controller.rs`, `mumina-client-core/src/watch_party.rs`, `SharedFileView`, `bridge/mod.rs`, `store/library.rs`, `sender.rs`, `server.rs`, `screen_share.rs`, `BotError`, `hw/mod.rs`, `DrawOp`, `mumina-client-core/src/files.rs`, `MusicRequest`, `word_lists.rs`, `ServerError`, `SessionId`, `mumina-video/src/lib.rs`, `DrawGameRequest`, `BotEvent`, `ChatMessageDto`, `ProtocolError`, `media_transfer.rs`, `MusicBotEngine`, `ClientError`, `deserialize`, `VideoSinkHub`, `music/controller.rs`, `encode_cbor_frame`, `draw_game/mod.rs`, `desktop/src/music/mod.rs`, `SessionEvent`?**
  _High betweenness centrality (0.043) - this node is a cross-community bridge._