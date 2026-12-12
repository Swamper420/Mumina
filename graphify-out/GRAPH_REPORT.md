# Graph Report - Mumina  (2026-12-12)

## Corpus Check
- 208 files · ~290,609 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 53 file(s) not represented in the graph (top: .slint 36, (none) 4, .service 4)

## Summary
- 5863 nodes · 16017 edges · 232 communities (173 shown, 59 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 607 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `e16a91eb`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- draw_game/engine.rs
- BotError
- CachedTrack
- mumina-crypto/src/lib.rs
- sink.rs
- desktop/src/chat.rs
- capture/linux.rs
- mumina_ffmpeg.cpp
- ServerState
- ClientController
- VoiceSpeaker
- share_audio/linux.rs
- screen_share.rs
- dpdfnet.rs
- draw/window.rs
- ClientSettings
- bridge_e2e.rs
- bridge/mod.rs
- ServerError
- draw/window.rs
- CachedTrack
- mumina_ffmpeg.cpp
- tests/draw_game.rs
- mumina_media.cpp
- SessionEvent
- screen_share.rs
- mumina-bot/src/main.rs
- draw_surface.rs
- media_output.rs
- normalizer.rs
- Bot
- Mumina Architecture
- audio_file.rs
- Playlist
- DrawOp
- hw/mod.rs
- DrawUi
- server.rs
- share_audio_rx.rs
- draw_input.rs
- normalizer.rs
- audio_file.rs
- ClientSettings
- draw/window.rs
- duration
- Playlist
- capture/windows.rs
- controller/watch_party.rs
- mumina-client-core/src/clipboard.rs
- ClientController
- server.rs
- settings_map.rs
- media_player/mod.rs
- mumina_ffmpeg.cpp
- MusicCommand
- media.rs
- jpeg.rs
- media.rs
- Bundle
- music/window.rs
- draw_game/engine.rs
- desktop/src/media.rs
- attach.rs
- clipboard_wayland.rs
- src/controller.rs
- mumina-client-core/src/bot_panel.rs
- updater.rs
- panel.rs
- mumina-video/src/lib.rs
- ProtocolError
- DrawUi
- App
- h264.rs
- ShareAudioCapture
- draw_game/mod.rs
- find_model
- ChannelId
- sink.rs
- share_audio/mod.rs
- mumina_loopback.cpp
- media_transfer.rs
- VideoSinkHub
- mumina-net/src/lib.rs
- SoundCue
- mumina-client-core/src/draw_game.rs
- with
- bot_e2e.rs
- engine_tests.rs
- mumina-update/src/main.rs
- draw_game/mod.rs
- BotPanelFrame
- format_cert_fingerprint
- bot_e2e.rs
- download.rs
- music/library.rs
- release.rs
- BotPanel
- encode_cbor_frame
- ClientEngine
- mumina-server/src/watch_party.rs
- MffEncoder
- FilesUi
- framing.rs
- VideoSink
- rc
- mixer.rs
- ConnectRequest
- windows_dxgi.rs
- vad_calibration.rs
- build_tofu_client_config_with_options
- MffEncoderConfig
- bot_panels.rs
- MusicRequest
- format_cert_fingerprint
- mumina-bot/src/music/mod.rs
- ClientError
- NetError
- hotkeys/linux.rs
- systemd.rs
- ActivateHandler
- MffEncoderConfig
- jobs
- Input
- SharedFileView
- jobs
- StreamKind
- env
- mumina_bot_bridge.rs
- ActivateHandler
- PlayerShared
- .start_screen_share
- screen_sharing.rs
- mumina_music_bot.rs
- screen_sharing.rs
- Bundle
- IncomingPanelRequest
- KnownServers
- env
- tests.rs
- dpdfnet_controller.rs
- mumina-protocol
- fuzzy.rs
- music/mod.rs
- ClientController
- cbor_bytes.rs
- music/rows.rs
- Mumina Self-Hosting & Packaging Guide
- include
- screen_share_audio.rs
- .drop_party_player_outside
- super
- manifest.json
- publish-release
- on
- F
- BotPanelResponse
- music_bot_e2e.rs
- pathbuf
- v0.1.0-alpha.2.md
- matrix
- MffSrcFormat
- matrix
- MffOutFormat
- desktop/build.rs
- build-appimage.sh
- mumina-bot/src/main.rs
- TofuProbePolicy
- controller/bot_panel.rs
- DrawGameRequest
- draw.rs
- tests/draw_game.rs
- mumina-protocol/src/lib.rs
- Selection
- connect.rs
- logging.rs
- models.rs
- model_auto_install.rs
- MediaPlayerCommand
- tests/signature.rs
- src/signature.rs
- mumina-bot/src/music/mod.rs
- VideoCodec

## God Nodes (most connected - your core abstractions)
1. `App` - 306 edges
2. `ClientError` - 208 edges
3. `SessionId` - 204 edges
4. `BotError` - 149 edges
5. `ChannelId` - 148 edges
6. `ClientSession` - 120 edges
7. `ClientController` - 106 edges
8. `Bot` - 91 edges
9. `ServerError` - 88 edges
10. `ClientSnapshot` - 85 edges

## Surprising Connections (you probably didn't know these)
- `set_pending()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs
- `receive_drop()` --calls--> `parse_file_uri_list()`  [INFERRED]
  apps/desktop/src/clipboard_wayland.rs → crates/mumina-client-core/src/clipboard.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs

## Import Cycles
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `crates/mumina-protocol/src/draw_game.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/draw_game.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`

## Communities (232 total, 59 thin omitted)

### Community 0 - "draw_game/engine.rs"
Cohesion: 0.05
Nodes (46): DrawChatEntry, DrawChatKind, Chat, Close, Correct, Error, Guess, Insider (+38 more)

### Community 1 - "BotError"
Cohesion: 0.07
Nodes (22): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+14 more)

### Community 2 - "CachedTrack"
Cohesion: 0.11
Nodes (15): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file() (+7 more)

### Community 3 - "mumina-crypto/src/lib.rs"
Cohesion: 0.05
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 4 - "sink.rs"
Cohesion: 0.13
Nodes (18): DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN (+10 more)

### Community 5 - "desktop/src/chat.rs"
Cohesion: 0.07
Nodes (51): cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, install(), jump_to_hit(), jump_to_message() (+43 more)

### Community 6 - "capture/linux.rs"
Cohesion: 0.04
Nodes (60): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+52 more)

### Community 7 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (28): SHARE_AUDIO_RATE_HZ, VideoTrackSender, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop() (+20 more)

### Community 8 - "ServerState"
Cohesion: 0.06
Nodes (42): DrawGameSummary, ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError (+34 more)

### Community 9 - "ClientController"
Cohesion: 0.09
Nodes (29): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+21 more)

### Community 10 - "VoiceSpeaker"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 11 - "share_audio/linux.rs"
Cohesion: 0.15
Nodes (23): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+15 more)

### Community 12 - "screen_share.rs"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 13 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 14 - "draw/window.rs"
Cohesion: 0.10
Nodes (14): W, back(), back(), DRAW, FILES, focus(), hide(), Host (+6 more)

### Community 15 - "ClientSettings"
Cohesion: 0.07
Nodes (25): an_older_server_is_reported_as_unsupported(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+17 more)

### Community 16 - "bridge_e2e.rs"
Cohesion: 0.13
Nodes (11): JitterBufferConfig, compute_rms_db(), bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone() (+3 more)

### Community 17 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (46): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+38 more)

### Community 18 - "ServerError"
Cohesion: 0.04
Nodes (73): SharedFilesHandle, to_view(), can_manage_shared_file(), FILES_LIST_PAGE, SharedFileDto, PublicKeyBytes, ChunkedUploadInit, DownloadChunkHeader (+65 more)

### Community 19 - "draw/window.rs"
Cohesion: 0.20
Nodes (15): drop_files(), install(), is_printable(), key_event(), matches_hotkey(), minimize(), ptt(), ptt_allowed() (+7 more)

### Community 20 - "CachedTrack"
Cohesion: 0.15
Nodes (4): CachedTrack, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 22 - "tests/draw_game.rs"
Cohesion: 0.13
Nodes (26): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+18 more)

### Community 23 - "mumina_media.cpp"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 24 - "SessionEvent"
Cohesion: 0.12
Nodes (22): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+14 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.10
Nodes (20): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+12 more)

### Community 26 - "mumina-bot/src/main.rs"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 27 - "draw_surface.rs"
Cohesion: 0.08
Nodes (25): Action, Clear, Fill, Paste, Stroke, CHECKPOINT_EVERY, clamp_u8(), DrawingSurface (+17 more)

### Community 28 - "media_output.rs"
Cohesion: 0.06
Nodes (30): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DenoiserStatus, Bypassed, DpdfNetActive (+22 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.12
Nodes (21): builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word(), clean_saved_word(), compact(), custom_words_are_tidied_and_validated(), edit_distance() (+13 more)

### Community 30 - "Bot"
Cohesion: 0.03
Nodes (28): Bot, BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error (+20 more)

### Community 31 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 32 - "audio_file.rs"
Cohesion: 0.09
Nodes (28): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+20 more)

### Community 33 - "Playlist"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 34 - "DrawOp"
Cohesion: 0.10
Nodes (20): OpQueue, queue_merges_extends(), canvas_refuses_points_past_the_cap(), CanvasReject, Full, NoEffect, DrawCanvas, DrawOp (+12 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.12
Nodes (7): SessionId, CustomWord, DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 36 - "DrawUi"
Cohesion: 0.24
Nodes (3): DrawUi, models(), wire()

### Community 37 - "server.rs"
Cohesion: 0.06
Nodes (28): DownloadedMedia, read_cbor_frame(), write_cbor_frame(), handle_word_lists_stream(), answer(), handle_files_stream(), broadcast_chat(), broadcast_control() (+20 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.17
Nodes (6): entry_from_cached(), entry_from_resolved(), MusicBotEngine, Origin, Chat, Panel

### Community 39 - "draw_input.rs"
Cohesion: 0.10
Nodes (31): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+23 more)

### Community 40 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 41 - "audio_file.rs"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 42 - "ClientSettings"
Cohesion: 0.05
Nodes (34): model_settings_changed(), ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved() (+26 more)

### Community 43 - "draw/window.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 44 - "duration"
Cohesion: 0.15
Nodes (8): MediaFrame, MediaFramePull, Empty, Frame, Gone, DecodedPixelFormat, I420, Rgba

### Community 45 - "Playlist"
Cohesion: 0.13
Nodes (8): format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), titles(), TrackEntry

### Community 46 - "capture/windows.rs"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 47 - "controller/watch_party.rs"
Cohesion: 0.17
Nodes (8): PartyPlayer, SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerInfo, MediaPlayerOptions, spawn_bytes(), spawn_reader(), spawn_with()

### Community 48 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.10
Nodes (32): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+24 more)

### Community 49 - "ClientController"
Cohesion: 0.10
Nodes (18): to_chat_message_view(), audio_config_from_settings(), ClientController, ClientSnapshot, ControllerEvent, BotPanelsChanged, ChatError, ChatMessage (+10 more)

### Community 50 - "server.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 51 - "settings_map.rs"
Cohesion: 0.21
Nodes (16): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS, edits_apply() (+8 more)

### Community 52 - "media_player/mod.rs"
Cohesion: 0.18
Nodes (4): MAX_MEDIA_PLAYERS, MediaPlayerHub, PlayerEntry, poisoned()

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 54 - "MusicCommand"
Cohesion: 0.08
Nodes (33): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+25 more)

### Community 55 - "media.rs"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 56 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 57 - "media.rs"
Cohesion: 0.12
Nodes (12): JitterBuffer, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats, PlayoutState (+4 more)

### Community 58 - "Bundle"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 59 - "music/window.rs"
Cohesion: 0.05
Nodes (52): After, MusicWin, attach(), channel_name(), close(), detach(), empty_text(), GEN_HISTORY (+44 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 61 - "desktop/src/media.rs"
Cohesion: 0.11
Nodes (28): time_text(), clock(), close_all(), close_player(), control(), format_clock(), install(), join_party() (+20 more)

### Community 62 - "attach.rs"
Cohesion: 0.10
Nodes (26): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+18 more)

### Community 63 - "clipboard_wayland.rs"
Cohesion: 0.08
Nodes (18): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, poll_readable(), READ_TIMEOUT (+10 more)

### Community 64 - "src/controller.rs"
Cohesion: 0.07
Nodes (22): LiveAudioParams, sanitize_download_filename(), SavedMediaInfo, unique_destination_path(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch (+14 more)

### Community 65 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.14
Nodes (8): BotPanels, Inner, live(), LivePanel, lock(), on_frame(), Pending, BotPanelEntry

### Community 66 - "updater.rs"
Cohesion: 0.12
Nodes (16): DRAW_TIMES, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), letter_count(), model() (+8 more)

### Community 67 - "panel.rs"
Cohesion: 0.10
Nodes (31): artist(), build_panel(), cached_track_view(), DRIFT_MS, entry_from_saved(), is_playlist_link(), LIBRARY_COUNT_EVERY, MAX_QUEUE (+23 more)

### Community 68 - "mumina-video/src/lib.rs"
Cohesion: 0.07
Nodes (28): SharePipelineParams, blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged (+20 more)

### Community 69 - "ProtocolError"
Cohesion: 0.11
Nodes (19): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind (+11 more)

### Community 71 - "App"
Cohesion: 0.04
Nodes (65): App, install(), on_event(), start_event_pump(), on_window_event(), receive_drops(), shutdown(), attach() (+57 more)

### Community 72 - "h264.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 73 - "ShareAudioCapture"
Cohesion: 0.11
Nodes (4): ShareAudioCapture, ActiveLocalShare, ClientController, encoder_config_from_settings()

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.17
Nodes (11): CHOOSE_TIME, MAX_PLAYERS, REVEAL_TIME, deliver(), event(), handle_draw_game_request(), Outbound, ServerState (+3 more)

### Community 76 - "find_model"
Cohesion: 0.42
Nodes (3): find_model(), ModelInstallStatus, ModelManager

### Community 77 - "ChannelId"
Cohesion: 0.04
Nodes (22): run_party_sync(), ChatHistoryPageRaw, ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats, clip_finishes_when_the_party_clock_passes_the_end(), finished_party_does_not_restart_a_finished_player() (+14 more)

### Community 78 - "sink.rs"
Cohesion: 0.10
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 79 - "share_audio/mod.rs"
Cohesion: 0.09
Nodes (22): list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, share_audio_support(), ShareAudioApp (+14 more)

### Community 80 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 81 - "media_transfer.rs"
Cohesion: 0.08
Nodes (30): download_to_path_chunked(), download_to_path_legacy(), hash_file_with_progress(), MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), RateLimiter, read_exact_from_recv(), read_exact_throttled() (+22 more)

### Community 82 - "VideoSinkHub"
Cohesion: 0.11
Nodes (13): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoPull, Decoded, Empty (+5 more)

### Community 83 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (9): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, tls_crypto_provider(), TofuCertVerifier (+1 more)

### Community 84 - "SoundCue"
Cohesion: 0.07
Nodes (35): AcousticNote, all_cues_synthesize_clean_click_free_pcm(), apply_room_reverb(), apply_soundboard_body(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueSpec, ModalPartial (+27 more)

### Community 85 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.20
Nodes (9): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, LocalDrawGame, low_time_cue_does_not_repeat_when_state_refreshes(), state(), stroke() (+1 more)

### Community 86 - "with"
Cohesion: 0.11
Nodes (28): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+20 more)

### Community 87 - "bot_e2e.rs"
Cohesion: 0.17
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 88 - "engine_tests.rs"
Cohesion: 0.26
Nodes (21): ANN, BO, chats(), close_guesses_get_a_private_hint(), custom_words_come_first_with_a_saved_list(), custom_words_go_to_other_players_only(), CY, faster_guesser_wins_a_duel() (+13 more)

### Community 89 - "mumina-update/src/main.rs"
Cohesion: 0.13
Nodes (19): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+11 more)

### Community 90 - "draw_game/mod.rs"
Cohesion: 0.14
Nodes (7): write_stereo_frame(), MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 91 - "BotPanelFrame"
Cohesion: 0.18
Nodes (11): BotPanelFrame, Error, Incoming, Publish, Removed, Reply, Request, Respond (+3 more)

### Community 92 - "format_cert_fingerprint"
Cohesion: 0.20
Nodes (23): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video() (+15 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.17
Nodes (13): after_model_installed(), ClientController, run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), ModelAutoInstallState, Failed (+5 more)

### Community 94 - "download.rs"
Cohesion: 0.11
Nodes (15): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), MusicUi (+7 more)

### Community 95 - "music/library.rs"
Cohesion: 0.11
Nodes (20): SORTS, create_library_tables(), LIBRARY_COLUMNS, LIBRARY_FILTER, library_filter_treats_wildcards_literally(), LibraryPage, LibraryRow, like_pattern() (+12 more)

### Community 96 - "release.rs"
Cohesion: 0.14
Nodes (8): DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 97 - "BotPanel"
Cohesion: 0.31
Nodes (5): unsupported(), BotPanels, SongFileInfo, BotPanel, Music

### Community 98 - "encode_cbor_frame"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 99 - "ClientEngine"
Cohesion: 0.13
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 100 - "mumina-server/src/watch_party.rs"
Cohesion: 0.13
Nodes (21): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+13 more)

### Community 101 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 102 - "FilesUi"
Cohesion: 0.05
Nodes (70): apply_speed_limits(), cancel_transfer(), clear_transfer_if(), error(), format_speed(), fraction(), go_to_message(), next_upload() (+62 more)

### Community 103 - "framing.rs"
Cohesion: 0.13
Nodes (6): bind_client_endpoint_for(), bind_server_endpoint(), read_stream_kind(), read_video_frame(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 104 - "VideoSink"
Cohesion: 0.25
Nodes (5): SinkState, VideoPullMode, Decoded, Encoded, VideoSink

### Community 105 - "rc"
Cohesion: 0.06
Nodes (32): frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_video_thumb(), frame(), jpeg(), JpegCompositor (+24 more)

### Community 106 - "mixer.rs"
Cohesion: 0.12
Nodes (16): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss() (+8 more)

### Community 107 - "ConnectRequest"
Cohesion: 0.22
Nodes (9): ConnectRequest, identity_export_import_persists_and_rejects_invalid(), temp_dir(), black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected() (+1 more)

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 109 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 110 - "build_tofu_client_config_with_options"
Cohesion: 0.21
Nodes (10): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+2 more)

### Community 111 - "MffEncoderConfig"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 112 - "bot_panels.rs"
Cohesion: 0.16
Nodes (14): BotPanelHub, failed_reply(), handle_bot_panel_stream(), Hub, music(), new_streams_get_a_snapshot_and_a_bot_stream_owns_its_panel(), on_frame(), PanelPeer (+6 more)

### Community 113 - "MusicRequest"
Cohesion: 0.06
Nodes (46): ART_PX, bar_request(), Local, on_changed(), on_snapshot(), pump_thumbs(), reload(), render() (+38 more)

### Community 114 - "format_cert_fingerprint"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 115 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.39
Nodes (6): decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY

### Community 116 - "ClientError"
Cohesion: 0.05
Nodes (26): ClientController, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel (+18 more)

### Community 117 - "NetError"
Cohesion: 0.13
Nodes (14): peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect, Connection, Io (+6 more)

### Community 118 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (27): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+19 more)

### Community 119 - "systemd.rs"
Cohesion: 0.60
Nodes (3): is_active(), restart_count(), unhealthy()

### Community 120 - "ActivateHandler"
Cohesion: 0.24
Nodes (16): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+8 more)

### Community 121 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 122 - "jobs"
Cohesion: 0.27
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 123 - "Input"
Cohesion: 0.24
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 124 - "SharedFileView"
Cohesion: 0.16
Nodes (26): ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension(), file(), filtering_sorting_and_counts() (+18 more)

### Community 125 - "jobs"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 126 - "StreamKind"
Cohesion: 0.17
Nodes (11): StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownload, MediaDownloadChunked, MediaThumbnail (+3 more)

### Community 127 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 128 - "mumina_bot_bridge.rs"
Cohesion: 0.17
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 130 - "PlayerShared"
Cohesion: 0.11
Nodes (21): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+13 more)

### Community 131 - ".start_screen_share"
Cohesion: 0.43
Nodes (3): ClientController, OpenedShareAudio, ShareAudioRequest

### Community 132 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 133 - "mumina_music_bot.rs"
Cohesion: 0.60
Nodes (4): Cli, main(), pick_channel(), run_session()

### Community 134 - "screen_sharing.rs"
Cohesion: 0.57
Nodes (6): SharedFilesView, connect(), find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 135 - "Bundle"
Cohesion: 0.10
Nodes (12): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), Result, save_state() (+4 more)

### Community 138 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 139 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 140 - "dpdfnet_controller.rs"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 141 - "mumina-protocol"
Cohesion: 0.45
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 142 - "fuzzy.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 143 - "music/mod.rs"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 146 - "music/rows.rs"
Cohesion: 0.07
Nodes (47): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+39 more)

### Community 147 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 148 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 149 - "screen_share_audio.rs"
Cohesion: 0.29
Nodes (8): ConnectResult, Connected, TofuMismatch, TofuPrompt, connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 151 - "super"
Cohesion: 0.43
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

### Community 157 - "F"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 158 - "BotPanelResponse"
Cohesion: 0.17
Nodes (14): done(), failed(), index(), MusicBotEngine, plural(), MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly() (+6 more)

### Community 159 - "music_bot_e2e.rs"
Cohesion: 0.06
Nodes (34): opus_packet_channels(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json() (+26 more)

### Community 160 - "pathbuf"
Cohesion: 0.18
Nodes (5): DEFAULT_WATCH_PARTY_VOLUME_PCT, connect(), temp_dir(), wait_for(), watch_party_queue_end_to_end()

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

### Community 167 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 171 - "mumina-bot/src/main.rs"
Cohesion: 0.10
Nodes (21): BOT_SAMPLE_RATE_HZ, Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session() (+13 more)

### Community 175 - "controller/bot_panel.rs"
Cohesion: 0.12
Nodes (16): BotPanelsStatus, Failed, Loading, Ready, Unsupported, PANEL_REQUEST_TIMEOUT, PANEL_SLOW_REQUEST_TIMEOUT, SavedBotSong (+8 more)

### Community 181 - "DrawGameRequest"
Cohesion: 0.09
Nodes (22): on_draw_game_event(), DrawGameEnvelope, DrawGameEvent, Canvas, Chat, Closed, Draw, Listed (+14 more)

### Community 186 - "draw.rs"
Cohesion: 0.08
Nodes (14): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, drag_selects_copy_paste_move_and_drop(), Floating, MIN_SELECTION (+6 more)

### Community 188 - "tests/draw_game.rs"
Cohesion: 0.32
Nodes (8): DrawGameView, next_event_matching(), connect(), controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 189 - "mumina-protocol/src/lib.rs"
Cohesion: 0.03
Nodes (77): a_full_queue_fits_in_one_frame(), a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), only_the_uploader_or_an_admin_manages_a_file(), sample(), ALPN_PROTOCOL, AttachmentMetaDto, bot_and_watch_party_control_messages_round_trip() (+69 more)

### Community 199 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 201 - "connect.rs"
Cohesion: 0.24
Nodes (14): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+6 more)

### Community 203 - "logging.rs"
Cohesion: 0.12
Nodes (9): init(), install_panic_hook(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter, main() (+1 more)

### Community 204 - "models.rs"
Cohesion: 0.18
Nodes (10): default_model_manifest(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), temp_dir() (+2 more)

### Community 205 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 206 - "MediaPlayerCommand"
Cohesion: 0.19
Nodes (12): MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerStatus, unknown(), drifted_or_stopped_player_is_seeked_and_started() (+4 more)

### Community 214 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 216 - "src/signature.rs"
Cohesion: 0.19
Nodes (7): host_arch(), VERSION_FILE, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 220 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.18
Nodes (11): MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, ResolvedLinkPlaylist, PlaybackStatus, Loading (+3 more)

### Community 240 - "VideoCodec"
Cohesion: 0.20
Nodes (7): UnknownVideoCodec, VideoCodec, H264, Jpeg, JpegTiles, Opus, ScreenShareRequest

## Knowledge Gaps
- **622 isolated node(s):** `File`, `Bytes`, `Brush`, `Eraser`, `Fill` (+617 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1702 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **59 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `hw/mod.rs` to `draw_game/engine.rs`, `.start_screen_share`, `sink.rs`, `mumina_ffmpeg.cpp`, `IncomingPanelRequest`, `ServerState`, `VoiceSpeaker`, `bridge/mod.rs`, `music/rows.rs`, `SessionEvent`, `screen_share.rs`, `Bot`, `audio_file.rs`, `server.rs`, `mumina-bot/src/main.rs`, `controller/bot_panel.rs`, `ClientController`, `server.rs`, `mumina_ffmpeg.cpp`, `media.rs`, `media.rs`, `mumina-protocol/src/lib.rs`, `src/controller.rs`, `mumina-client-core/src/bot_panel.rs`, `mumina-video/src/lib.rs`, `ProtocolError`, `ShareAudioCapture`, `draw_game/mod.rs`, `ChannelId`, `share_audio/mod.rs`, `VideoSinkHub`, `BotPanelFrame`, `BotPanel`, `mumina-server/src/watch_party.rs`, `VideoSink`, `mixer.rs`, `bot_panels.rs`, `MusicRequest`, `ClientError`, `ActivateHandler`?**
  _High betweenness centrality (0.067) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 3 INFERRED edges - model-reasoned connections that need verification._
- **What connects `File`, `Bytes`, `Brush` to the rest of the system?**
  _622 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `draw_game/engine.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05450733752620545 - nodes in this community are weakly interconnected._
- **Why does `App` connect `App` to `desktop/src/chat.rs`, `draw/window.rs`, `draw/window.rs`, `tests/draw_game.rs`, `DrawUi`, `ClientController`, `draw.rs`, `music/window.rs`, `desktop/src/media.rs`, `attach.rs`, `DrawUi`, `connect.rs`, `logging.rs`, `with`, `download.rs`, `FilesUi`, `rc`, `MusicRequest`, `format_cert_fingerprint`, `ActivateHandler`?**
  _High betweenness centrality (0.058) - this node is a cross-community bridge._
- **Should `BotError` be split into smaller, more focused modules?**
  _Cohesion score 0.07457627118644068 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ChannelId` to `draw_game/engine.rs`, `desktop/src/chat.rs`, `mumina_music_bot.rs`, `mumina_ffmpeg.cpp`, `ServerState`, `bridge/mod.rs`, `ServerError`, `.drop_party_player_outside`, `SessionEvent`, `Bot`, `server.rs`, `mumina-bot/src/main.rs`, `controller/bot_panel.rs`, `controller/watch_party.rs`, `ClientController`, `DrawGameRequest`, `mumina-protocol/src/lib.rs`, `src/controller.rs`, `mumina-video/src/lib.rs`, `ProtocolError`, `draw_game/mod.rs`, `media_transfer.rs`, `VideoSinkHub`, `mumina-client-core/src/draw_game.rs`, `mumina-server/src/watch_party.rs`, `MusicRequest`, `ClientError`, `ActivateHandler`, `SharedFileView`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._