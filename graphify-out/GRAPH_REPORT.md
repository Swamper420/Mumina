# Graph Report - Mumina  (2026-12-17)

## Corpus Check
- 275 files · ~353,000 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 142 file(s) not represented in the graph (top: .opus 74, .slint 50, (none) 4)
- WARNING: 142 of 590 files seen (24%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7140 nodes · 19052 edges · 287 communities (198 shown, 89 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 814 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `23ab4a37`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- draw.rs
- .state
- ClientError
- super
- capture/linux.rs
- FilesUi
- format_cert_fingerprint
- StorageKey
- sink.rs
- ClientController
- ClientController
- transfers.rs
- mumina-client-core/src/bot_panel.rs
- SoundCue
- src/controller.rs
- share_audio/linux.rs
- store.rs
- SharedFileView
- panel.rs
- share_audio_rx.rs
- music/window.rs
- hotkeys/linux.rs
- bridge/mod.rs
- desktop/src/chat.rs
- ProtocolError
- ControlMessage
- draw_game/engine.rs
- mumina-net/src/lib.rs
- screen_share.rs
- bot_panels.rs
- .state
- BotCommand
- video_relay.rs
- bot_panels.rs
- server.rs
- instant
- DrawOp
- models.rs
- sender.rs
- media_transfer.rs
- src/session.rs
- media_player/mod.rs
- ServerError
- ServerError
- SessionId
- mumina-video/src/lib.rs
- AudioEngine
- ffmpeg.rs
- transfers.rs
- emoji.rs
- instant
- src/view.rs
- music/window.rs
- ProtocolError
- SharedFileView
- media.rs
- media_transfer.rs
- normalizer.rs
- mumina-bot/src/main.rs
- ControlMessage
- draw_game/engine.rs
- media_output.rs
- StreamKind
- mumina-client-core/src/clipboard.rs
- draw_select.rs
- ClientError
- VoiceFlags
- capture/windows.rs
- MusicSource
- deserialize
- updates
- CachedTrack
- MusicRequest
- updater.rs
- share_audio/mod.rs
- CameraPreview
- MusicSource
- MdxCapture
- attach.rs
- decode_loop
- MuminaFileProvider.java
- screenshot.rs
- interactions.rs
- mixer.rs
- CachedTrack
- instant
- SessionEvent
- mumina-protocol/src/lib.rs
- mumina_camera.cpp
- TransferObserver
- music_bot_e2e.rs
- draw.rs
- clipboard_wayland.rs
- handle_draw_game_request
- encode_cbor_frame
- download.rs
- encode_cbor_frame
- share_audio/linux.rs
- release.rs
- Callback
- duration
- deserialize
- Callback
- draw_game/mod.rs
- mumina-crypto/src/lib.rs
- src/session.rs
- ClientSession
- music/library.rs
- x11.rs
- desktop/src/main.rs
- format_cert_fingerprint
- connect.rs
- DelayEstimator
- rc
- AudioEngine
- settings_ui.rs
- AttachmentMetaDto
- bridge_e2e.rs
- ordering
- src/controller.rs
- mumina-server/src/watch_party.rs
- VideoSink
- src/window.rs
- ShareAudioCapture
- steps
- mumina-audio/src/lib.rs
- duration
- MffEncoder
- music/controller.rs
- ClientEngine
- cue_player.rs
- BotCommand
- mumina-protocol/src/lib.rs
- connect.rs
- CueRouter
- media_player/mod.rs
- VideoError
- systemd.rs
- ChatFrame
- bot.rs
- MffEncoderConfig
- mumina-client-core/src/watch_party.rs
- env
- bot.rs
- jobs
- model_install.rs
- DrawUi
- ytdlp_channels.rs
- sink.rs
- arc
- dpdfnet_controller.rs
- DecodedPixelFormat
- check_pinned_deps.py
- stats.rs
- pixels.rs
- android/mod.rs
- share_audio.rs
- IdentityKeypair
- NetError
- models.rs
- advanced_settings_telemetry.rs
- TransferControl
- include
- media_player/session.rs
- fuzzy.rs
- share_audio_tx.rs
- share_audio/windows.rs
- thumbnails.rs
- super
- desktop/src/music/mod.rs
- UpdateError
- v0.1.0-alpha.2.md
- Tool
- Bundle
- fuzzy.rs
- video/mod.rs
- codec.rs
- ServerStore
- AppRun
- ClientController
- SyncSender
- tests/media_playback.rs
- .drop_party_player_outside
- MediaPlayerCommand
- PasteMask
- .draw_word_list_request
- thumb.rs
- .decrypt_media_chunk
- draw_surface/tests.rs
- duration
- settings_ui.rs
- AudioDeviceInventory
- AtomicI32
- pathbuf
- AtomicUsize
- draw_surface/tests.rs
- AVFrame
- AVPacket
- c_int
- ui/lib.rs
- D
- draw_mask.rs
- CameraPreview.java
- tests/signature.rs
- PlayerShared
- MediaPlayerOptions
- mumina-client-core/src/lib.rs
- CueRequest
- video_emoji.rs
- mumina-update/src/state.rs
- desktop/build.rs

## God Nodes (most connected - your core abstractions)
1. `App` - 382 edges
2. `ClientError` - 246 edges
3. `SessionId` - 210 edges
4. `ChannelId` - 169 edges
5. `BotError` - 151 edges
6. `ClientSession` - 145 edges
7. `ClientController` - 131 edges
8. `ServerError` - 118 edges
9. `ControlMessage` - 94 edges
10. `ClientSnapshot` - 91 edges

## Surprising Connections (you probably didn't know these)
- `channel_name()` --references--> `ClientSnapshot`  [EXTRACTED]
  apps/desktop/src/ui_util.rs → crates/mumina-client-core/src/controller.rs
- `start_pump()` --calls--> `on_frame()`  [INFERRED]
  apps/desktop/src/media.rs → crates/mumina-server/src/bot_panels.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `flush()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui/autosave.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs

## Import Cycles
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-server/src/server.rs -> crates/mumina-server/src/watch_party.rs -> crates/mumina-server/src/server.rs`
- 2-file cycle: `crates/mumina-server/src/store.rs -> crates/mumina-server/src/store/blobs.rs -> crates/mumina-server/src/store.rs`
- 2-file cycle: `crates/mumina-server/src/store.rs -> crates/mumina-server/src/store/library.rs -> crates/mumina-server/src/store.rs`
- 2-file cycle: `crates/mumina-server/src/state.rs -> crates/mumina-server/src/watch_party.rs -> crates/mumina-server/src/state.rs`
- 2-file cycle: `crates/mumina-protocol/src/draw_game.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/draw_game.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-bot/src/music/ytdlp.rs -> crates/mumina-bot/src/music/ytdlp_channels.rs -> crates/mumina-bot/src/music/ytdlp.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/media_output.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`

## Communities (287 total, 89 thin omitted)

### Community 0 - "draw.rs"
Cohesion: 0.04
Nodes (38): W, attach(), back(), detach(), invite(), leave(), mark_invited(), on_snapshot() (+30 more)

### Community 1 - ".state"
Cohesion: 0.08
Nodes (42): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release() (+34 more)

### Community 2 - "ClientError"
Cohesion: 0.03
Nodes (34): ClientController, ClientError, Audio, AuthRejected, BotPanel, Cancelled, ChannelClosed, ChatError (+26 more)

### Community 3 - "super"
Cohesion: 0.11
Nodes (7): ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin, sync()

### Community 4 - "capture/linux.rs"
Cohesion: 0.06
Nodes (35): BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel, Rejected (+27 more)

### Community 5 - "FilesUi"
Cohesion: 0.07
Nodes (64): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+56 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 7 - "StorageKey"
Cohesion: 0.14
Nodes (15): attachment_meta_aead_round_trip_and_aad_binding(), CryptoError, DecryptFailed, EncryptFailed, InvalidKey, InvalidSignature, Io, dek_wrapping_round_trip_and_aad_binding() (+7 more)

### Community 8 - "sink.rs"
Cohesion: 0.09
Nodes (23): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, frame(), HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN (+15 more)

### Community 9 - "ClientController"
Cohesion: 0.09
Nodes (22): to_chat_message_view(), audio_config(), audio_restart_restores_voice_route_without_reviving_old_sender(), ClientSnapshot, ControllerEvent, AvatarChanged, BotPanelsChanged, ChatError (+14 more)

### Community 10 - "ClientController"
Cohesion: 0.07
Nodes (4): ChatHistoryPageView, ClientController, ClientController, manual_ptt_edges_and_rebinding_cannot_latch_the_microphone()

### Community 11 - "transfers.rs"
Cohesion: 0.11
Nodes (23): channels_are_bound_and_controls_independent(), command(), display(), download(), enqueue(), Item, Job, Download (+15 more)

### Community 12 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.07
Nodes (27): BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner, live() (+19 more)

### Community 13 - "SoundCue"
Cohesion: 0.05
Nodes (35): configure_portal_output(), extract_portal_stream(), has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+27 more)

### Community 14 - "src/controller.rs"
Cohesion: 0.05
Nodes (42): SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend, ChatSend, Connect (+34 more)

### Community 15 - "share_audio/linux.rs"
Cohesion: 0.07
Nodes (30): list_apps(), support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES (+22 more)

### Community 16 - "store.rs"
Cohesion: 0.07
Nodes (26): DownloadChunkHeader, normalize_chunk_size_clamps_and_aligns(), normalize_transfer_chunk_bytes(), AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord, cleanup_blob_if_unreferenced(), commit_new_blob_and_attachment(), find_existing_blob() (+18 more)

### Community 17 - "SharedFileView"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 18 - "panel.rs"
Cohesion: 0.07
Nodes (41): status_code(), artist(), build_panel(), cached_track_view(), DRIFT_MS, entry_from_saved(), is_playlist_link(), is_quick() (+33 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.05
Nodes (46): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+38 more)

### Community 20 - "music/window.rs"
Cohesion: 0.06
Nodes (38): After, attach(), channel_name(), detach(), empty_text(), GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY (+30 more)

### Community 21 - "hotkeys/linux.rs"
Cohesion: 0.05
Nodes (27): init(), open_log_file(), reload(), TeeGuard, TeeLogWriter, create_linux_backend(), EV_KEY, EvdevHotkeyBackend (+19 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_STEREO_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+13 more)

### Community 23 - "desktop/src/chat.rs"
Cohesion: 0.06
Nodes (65): App, install(), on_event(), start_event_pump(), load_thumb(), cancel_edit(), ChannelLog, Delivery (+57 more)

### Community 24 - "ProtocolError"
Cohesion: 0.08
Nodes (26): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind (+18 more)

### Community 25 - "ControlMessage"
Cohesion: 0.05
Nodes (53): DrawGameSummary, bot_and_watch_party_control_messages_round_trip(), ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ChannelsReordered (+45 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.06
Nodes (26): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), soft_limit_sample(), soft_limit_stereo() (+18 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.07
Nodes (34): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, canvas_refuses_points_past_the_cap(), CanvasReject, Full (+26 more)

### Community 29 - "bot_panels.rs"
Cohesion: 0.08
Nodes (23): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+15 more)

### Community 30 - ".state"
Cohesion: 0.10
Nodes (10): choose(), FilesUi, range_toggle_and_reverse(), sync_models(), FilesUi, open(), Layout, load() (+2 more)

### Community 31 - "BotCommand"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 32 - "video_relay.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 33 - "bot_panels.rs"
Cohesion: 0.12
Nodes (23): BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond, Retract (+15 more)

### Community 34 - "server.rs"
Cohesion: 0.08
Nodes (16): read_video_frame(), handle_word_lists_stream(), word_list_error(), answer(), handle_files_stream(), broadcast_control(), handle_connection(), handle_media_download_chunked_stream() (+8 more)

### Community 35 - "instant"
Cohesion: 0.05
Nodes (27): ActiveLocalShare, ClientController, encoder_config_from_settings(), Camera, list(), open(), pipeline_delivers_rgb_and_stops(), list_screen_sources() (+19 more)

### Community 36 - "DrawOp"
Cohesion: 0.12
Nodes (26): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+18 more)

### Community 37 - "models.rs"
Cohesion: 0.16
Nodes (17): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+9 more)

### Community 38 - "sender.rs"
Cohesion: 0.08
Nodes (23): ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot, MIN_FORCED_IDR_SPACING, recv_audio(), ShareControl, SharePipeline (+15 more)

### Community 39 - "media_transfer.rs"
Cohesion: 0.10
Nodes (19): DownloadedMedia, download_bytes_chunked(), MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), probe_details(), read_exact_from_recv(), read_range_chunks(), RemoteMediaReader (+11 more)

### Community 40 - "src/session.rs"
Cohesion: 0.05
Nodes (3): Bot, PanelRequest, guess_mime_from_filename()

### Community 41 - "media_player/mod.rs"
Cohesion: 0.14
Nodes (10): MAX_MEDIA_PLAYERS, MediaPlayerHub, MediaPlayerInfo, MediaPlayerOptions, PlayerEntry, poisoned(), spawn_bytes(), PULL_KIND_DECODED (+2 more)

### Community 42 - "ServerError"
Cohesion: 0.09
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 43 - "ServerError"
Cohesion: 0.08
Nodes (26): ChatMessageDto, HistoryQuery, After, Around, Pinned, Search, ServerError, Crypto (+18 more)

### Community 44 - "SessionId"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 45 - "mumina-video/src/lib.rs"
Cohesion: 0.08
Nodes (15): Denoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, CaptureFrameOutcome, CaptureProcessor (+7 more)

### Community 46 - "AudioEngine"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 48 - "transfers.rs"
Cohesion: 0.10
Nodes (32): on_focus_changed(), on_intent(), open_with_address(), drop_files(), ensure_unzoomed(), focus_native(), GetCursorPos(), hwnd() (+24 more)

### Community 49 - "emoji.rs"
Cohesion: 0.06
Nodes (35): Catalog, change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), EmojiEntry, encode_png(), ensure_anim_timer() (+27 more)

### Community 50 - "instant"
Cohesion: 0.06
Nodes (37): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+29 more)

### Community 51 - "src/view.rs"
Cohesion: 0.20
Nodes (14): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+6 more)

### Community 52 - "music/window.rs"
Cohesion: 0.14
Nodes (8): SessionId, CustomWord, DrawGame, Effects, Player, remaining_ms(), WordPick, builtin_words()

### Community 53 - "ProtocolError"
Cohesion: 0.11
Nodes (13): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns(), move_file(), MusicCache, NewCachedTrack (+5 more)

### Community 54 - "SharedFileView"
Cohesion: 0.09
Nodes (38): History, history_groups_typing(), Local, ViewerState, ARCHIVE, AUDIO, CATEGORIES, counts() (+30 more)

### Community 55 - "media.rs"
Cohesion: 0.12
Nodes (22): MAX_DRAW_GUESS_CHARS, MAX_DRAW_WORD_CHARS, builtin_list_is_clean_and_unique(), BUILTIN_WORDS_TXT, clean_custom_word(), clean_saved_word(), compact(), custom_words_are_tidied_and_validated() (+14 more)

### Community 56 - "media_transfer.rs"
Cohesion: 0.19
Nodes (5): is_slow(), MusicBotEngine, Origin, Chat, Panel

### Community 57 - "normalizer.rs"
Cohesion: 0.23
Nodes (9): done(), failed(), index(), MusicBotEngine, plural(), MusicBotEngine, BotPanelResponse, Done (+1 more)

### Community 58 - "mumina-bot/src/main.rs"
Cohesion: 0.19
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 59 - "ControlMessage"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.12
Nodes (9): duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), titles() (+1 more)

### Community 62 - "StreamKind"
Cohesion: 0.20
Nodes (9): StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownloadChunked, MediaThumbnail, MediaUploadChunked (+1 more)

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.11
Nodes (35): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+27 more)

### Community 64 - "draw_select.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 65 - "ClientError"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 66 - "VoiceFlags"
Cohesion: 0.08
Nodes (16): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+8 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.11
Nodes (29): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+21 more)

### Community 68 - "MusicSource"
Cohesion: 0.11
Nodes (29): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+21 more)

### Community 69 - "deserialize"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 70 - "updates"
Cohesion: 0.08
Nodes (23): default-days, semver-major-days, semver-minor-days, semver-patch-days, patterns, github-actions, rust-minor-and-patch, slint (+15 more)

### Community 71 - "CachedTrack"
Cohesion: 0.15
Nodes (5): measure_track_loudness_db(), CachedTrack, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 72 - "MusicRequest"
Cohesion: 0.06
Nodes (31): MusicRequest, AddToPlaylist, ChannelReleases, ClearQueue, CreatePlaylist, CreatePlaylistFromLink, DeletePlaylist, Enqueue (+23 more)

### Community 73 - "updater.rs"
Cohesion: 0.08
Nodes (32): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+24 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.12
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 75 - "CameraPreview"
Cohesion: 0.13
Nodes (32): SharedFilesHandle, to_view(), can_manage_shared_file(), SharedFileDto, PublicKeyBytes, is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives(), check_manage() (+24 more)

### Community 76 - "MusicSource"
Cohesion: 0.16
Nodes (9): MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem, Queue (+1 more)

### Community 77 - "MdxCapture"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 78 - "attach.rs"
Cohesion: 0.06
Nodes (49): UiState, add_pending(), attach_path(), attachment_at(), clear_pending(), find_attachment_by_id(), FULL_H, FULL_W (+41 more)

### Community 79 - "decode_loop"
Cohesion: 0.13
Nodes (19): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+11 more)

### Community 80 - "MuminaFileProvider.java"
Cohesion: 0.10
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 81 - "screenshot.rs"
Cohesion: 0.13
Nodes (27): label(), models(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove (+19 more)

### Community 82 - "interactions.rs"
Cohesion: 0.07
Nodes (36): ChannelReadState, EMOJI_SIDE, EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES, MAX_EMOJI_VIDEO_SOURCE_MS, MAX_MESSAGE_ATTACHMENTS (+28 more)

### Community 83 - "mixer.rs"
Cohesion: 0.13
Nodes (14): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all() (+6 more)

### Community 84 - "CachedTrack"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 85 - "instant"
Cohesion: 0.09
Nodes (22): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+14 more)

### Community 86 - "SessionEvent"
Cohesion: 0.09
Nodes (26): SessionEvent, AvatarChanged, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated, ChatMessage, ChatMessageDeleted (+18 more)

### Community 87 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (51): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+43 more)

### Community 88 - "mumina_camera.cpp"
Cohesion: 0.08
Nodes (18): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, poll_readable(), READ_TIMEOUT (+10 more)

### Community 89 - "TransferObserver"
Cohesion: 0.28
Nodes (8): download_to_path_chunked(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver, upload_file_chunked(), write_throttled()

### Community 90 - "music_bot_e2e.rs"
Cohesion: 0.16
Nodes (14): ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end() (+6 more)

### Community 91 - "draw.rs"
Cohesion: 0.05
Nodes (54): on_draw_game_event(), age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DRAW_CRITICAL_TIME_MS, DrawGameChange, DrawGameEnvelope, DrawGameView (+46 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 93 - "handle_draw_game_request"
Cohesion: 0.11
Nodes (23): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+15 more)

### Community 94 - "encode_cbor_frame"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 95 - "download.rs"
Cohesion: 0.10
Nodes (16): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), MusicUi (+8 more)

### Community 96 - "encode_cbor_frame"
Cohesion: 0.16
Nodes (18): a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ChannelCreated (+10 more)

### Community 97 - "share_audio/linux.rs"
Cohesion: 0.16
Nodes (20): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+12 more)

### Community 98 - "release.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 99 - "Callback"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 100 - "duration"
Cohesion: 0.20
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 101 - "deserialize"
Cohesion: 0.10
Nodes (19): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone() (+11 more)

### Community 102 - "Callback"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 104 - "mumina-crypto/src/lib.rs"
Cohesion: 0.08
Nodes (12): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, AUTH_DOMAIN_SEPARATOR, cert_fingerprint_parse_round_trip(), PasswordHash, DEK_AAD_PREFIX, MEDIA_AAD_PREFIX (+4 more)

### Community 105 - "src/session.rs"
Cohesion: 0.08
Nodes (21): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_stream_kind(), recv_voice_datagram(), send_voice_datagram(), write_stream_kind(), write_video_frame() (+13 more)

### Community 106 - "ClientSession"
Cohesion: 0.14
Nodes (5): DrawingSurface, js_round(), DrawingSurface, Rect, js_rounding_matches_math_round()

### Community 107 - "music/library.rs"
Cohesion: 0.12
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 108 - "x11.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 109 - "desktop/src/main.rs"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 110 - "format_cert_fingerprint"
Cohesion: 0.11
Nodes (33): ConnectResult, Connected, TofuMismatch, TofuPrompt, parse_invite_uri(), admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching() (+25 more)

### Community 111 - "connect.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 113 - "rc"
Cohesion: 0.05
Nodes (42): ClipboardUi, on_window_event(), reader(), receive_drops(), shutdown(), drop_on_surface(), install(), open_channel_dialog() (+34 more)

### Community 114 - "AudioEngine"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 115 - "settings_ui.rs"
Cohesion: 0.08
Nodes (41): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS (+33 more)

### Community 116 - "AttachmentMetaDto"
Cohesion: 0.10
Nodes (24): AttachmentMetaDto, chunked_media_frames_round_trip(), ChunkedDownloadRequest, ChunkedDownloadResponse, Err, Ok, ChunkedUploadInit, ChunkedUploadInitResponse (+16 more)

### Community 117 - "bridge_e2e.rs"
Cohesion: 0.15
Nodes (11): MAX_OPUS_PACKET_SAMPLES, OpusConfig, bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone() (+3 more)

### Community 118 - "ordering"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 119 - "src/controller.rs"
Cohesion: 0.07
Nodes (23): LiveAudioParams, decode_still_image_rgba(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), PLAYABLE_MEDIA_MIMES, SAFE_IMAGE_PREVIEW_MIMES (+15 more)

### Community 120 - "mumina-server/src/watch_party.rs"
Cohesion: 0.10
Nodes (30): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+22 more)

### Community 121 - "VideoSink"
Cohesion: 0.14
Nodes (8): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink, VideoSinkHub, VideoStreamTelemetry

### Community 122 - "src/window.rs"
Cohesion: 0.13
Nodes (8): camera_and_application_sound_selection(), chat_scroll_and_prepend(), chat_social_actions(), draw_tools_stay_reachable(), Headless, message(), mobile_navigation_and_video_actions(), server_emoji_picker()

### Community 124 - "ShareAudioCapture"
Cohesion: 0.14
Nodes (24): package-server-linux, steps, steps, if, name, runs-on, steps, steps (+16 more)

### Community 125 - "steps"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, jobs, cargo-audit, name, on, pull_request (+13 more)

### Community 126 - "mumina-audio/src/lib.rs"
Cohesion: 0.13
Nodes (13): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DEFAULT_DPDFNET_MODEL, dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), opus_sine_wave_round_trip_preserves_energy() (+5 more)

### Community 127 - "duration"
Cohesion: 0.08
Nodes (24): resource_dirs(), run(), run_android(), run_client(), SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir() (+16 more)

### Community 128 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 129 - "music/controller.rs"
Cohesion: 0.11
Nodes (14): entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, ResolvedLinkPlaylist (+6 more)

### Community 130 - "ClientEngine"
Cohesion: 0.09
Nodes (15): list_audio_devices(), DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle() (+7 more)

### Community 131 - "cue_player.rs"
Cohesion: 0.11
Nodes (10): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+2 more)

### Community 132 - "BotCommand"
Cohesion: 0.17
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 134 - "connect.rs"
Cohesion: 0.20
Nodes (16): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint(), fingerprint_wrapping_preserves_all_digits() (+8 more)

### Community 135 - "CueRouter"
Cohesion: 0.20
Nodes (3): AudioCueHandle, CueRouter, router_syncs_sound_cues_flag_and_ignores_when_disabled()

### Community 136 - "media_player/mod.rs"
Cohesion: 0.15
Nodes (12): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+4 more)

### Community 137 - "VideoError"
Cohesion: 0.08
Nodes (20): GrimCapturer, open_linux_capturer(), parse_ppm_p6(), portal_live_capture_produces_frames(), FallbackCapturer, H264EncoderConfig, H264Decoder, H264Encoder (+12 more)

### Community 138 - "systemd.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 139 - "ChatFrame"
Cohesion: 0.07
Nodes (32): ChatPost, Mention, chat_and_media_frames_cbor_round_trip(), ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage (+24 more)

### Community 140 - "bot.rs"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 141 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 142 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 144 - "env"
Cohesion: 0.18
Nodes (18): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+10 more)

### Community 145 - "bot.rs"
Cohesion: 0.08
Nodes (15): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, BotAudioMode, MusicStereo, VoiceMono, BotConfig (+7 more)

### Community 146 - "jobs"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 148 - "DrawUi"
Cohesion: 0.07
Nodes (17): DrawUi, FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, DrawUi, HIGHLIGHT (+9 more)

### Community 149 - "ytdlp_channels.rs"
Cohesion: 0.24
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 151 - "sink.rs"
Cohesion: 0.10
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 152 - "arc"
Cohesion: 0.08
Nodes (16): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+8 more)

### Community 153 - "dpdfnet_controller.rs"
Cohesion: 0.60
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 154 - "DecodedPixelFormat"
Cohesion: 0.18
Nodes (8): MediaFrame, MediaFramePull, Empty, Frame, Gone, DecodedPixelFormat, I420, Rgba

### Community 155 - "check_pinned_deps.py"
Cohesion: 0.10
Nodes (30): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase() (+22 more)

### Community 156 - "stats.rs"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 157 - "pixels.rs"
Cohesion: 0.05
Nodes (33): download_decoded(), budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), spawn_rgba_watch() (+25 more)

### Community 158 - "android/mod.rs"
Cohesion: 0.05
Nodes (39): Bridge, parse_lenses(), call_string(), call_void(), call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES (+31 more)

### Community 159 - "share_audio.rs"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 160 - "IdentityKeypair"
Cohesion: 0.21
Nodes (6): auth_challenge_binds_nonce_and_cert(), build_auth_signing_input(), identity_export_import_and_save_round_trip(), IdentityKeypair, verify_auth_challenge(), write_secret_file()

### Community 162 - "models.rs"
Cohesion: 0.12
Nodes (16): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+8 more)

### Community 165 - "include"
Cohesion: 0.21
Nodes (6): VERSION_FILE, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 166 - "media_player/session.rs"
Cohesion: 0.20
Nodes (4): PlayerShared, run(), spawn_reader(), spawn_with()

### Community 167 - "fuzzy.rs"
Cohesion: 0.18
Nodes (11): jobs, package-android, package-bot-linux, verify, name, runs-on, if, name (+3 more)

### Community 168 - "share_audio_tx.rs"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 169 - "share_audio/windows.rs"
Cohesion: 0.24
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 170 - "thumbnails.rs"
Cohesion: 0.16
Nodes (7): generate(), handle_thumbnail_stream(), MAX_CACHED, MAX_SOURCE_BYTES, REQUEST_TIMEOUT, ServerStore, ThumbnailCache

### Community 171 - "super"
Cohesion: 0.16
Nodes (6): read_song_chunk(), song_chunks_cover_the_file_exactly(), song_file_name(), song_file_names_read_well_and_are_safe(), SongFileSource, MAX_SONG_CHUNK

### Community 172 - "desktop/src/music/mod.rs"
Cohesion: 0.13
Nodes (26): ART_PX, back(), bar_request(), close(), Local, on_changed(), on_snapshot(), parse_thumb_id() (+18 more)

### Community 173 - "UpdateError"
Cohesion: 0.15
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 174 - "v0.1.0-alpha.2.md"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 175 - "Tool"
Cohesion: 0.15
Nodes (11): Tool, Brush, Ellipse, Eraser, Fill, Lasso, Line, Picker (+3 more)

### Community 176 - "Bundle"
Cohesion: 0.20
Nodes (6): Bundle, .ALL, Bot, Server, bundle_relative(), extract()

### Community 177 - "fuzzy.rs"
Cohesion: 0.24
Nodes (8): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), is_word_boundary(), match_token(), within_one_edit()

### Community 178 - "video/mod.rs"
Cohesion: 0.24
Nodes (5): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, PULL_KIND_ENCODED

### Community 179 - "codec.rs"
Cohesion: 0.24
Nodes (5): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, INTERNAL_SAMPLE_RATE_HZ

### Community 180 - "ServerStore"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, steps (+4 more)

### Community 181 - "AppRun"
Cohesion: 0.35
Nodes (12): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+4 more)

### Community 183 - "SyncSender"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 184 - "tests/media_playback.rs"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 186 - "MediaPlayerCommand"
Cohesion: 0.28
Nodes (6): MediaPlayerCommand, Pause, Play, Seek, SetVolume, unknown()

### Community 187 - "PasteMask"
Cohesion: 0.19
Nodes (7): PasteMask, Action, Clear, Fill, Paste, Stroke, DrawingSurface

### Community 189 - "thumb.rs"
Cohesion: 0.15
Nodes (12): Client, CacheStats, decode_and_scale_to_jpeg(), fetch_preview_thumbnail(), MAX_PASSTHROUGH_BYTES, MAX_PREVIEW_DOWNLOAD_BYTES, MAX_PREVIEW_ENTRIES, MAX_THUMBNAIL_PX (+4 more)

### Community 190 - ".decrypt_media_chunk"
Cohesion: 0.60
Nodes (3): media_chunk_aad(), media_chunk_aead_detects_reordering_and_truncation(), media_chunk_nonce()

### Community 196 - "draw_surface/tests.rs"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 197 - "duration"
Cohesion: 0.35
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 199 - "settings_ui.rs"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 200 - "AudioDeviceInventory"
Cohesion: 0.57
Nodes (7): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), changing_models_during_install_checks_the_latest_selection(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 202 - "AtomicI32"
Cohesion: 0.25
Nodes (8): MfmItem, audio, audio_frames, height, pts_ms, video, video_len, width

### Community 204 - "pathbuf"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 205 - "AtomicUsize"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 206 - "draw_surface/tests.rs"
Cohesion: 0.39
Nodes (7): cut_rotate_and_resize_are_one_replayable_action(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke(), strokes_fill_and_undo_follow_protocol_rules(), transparent_paste_leaves_out_the_white_background()

### Community 208 - "AVFrame"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 209 - "AVPacket"
Cohesion: 0.22
Nodes (8): name, on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 211 - "c_int"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 212 - "ui/lib.rs"
Cohesion: 0.50
Nodes (4): ANDROID_NDK, ANDROID_NDK_ROOT, build_opus(), build-apk.sh script

### Community 215 - "D"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 216 - "draw_mask.rs"
Cohesion: 0.38
Nodes (8): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws(), white_cut_off_by_the_lasso_is_background_too()

### Community 219 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 241 - "mumina-client-core/src/lib.rs"
Cohesion: 0.04
Nodes (48): after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet() (+40 more)

### Community 283 - "CueRequest"
Cohesion: 0.10
Nodes (28): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+20 more)

### Community 288 - "video_emoji.rs"
Cohesion: 0.24
Nodes (7): CONVERT_TIMEOUT, MAX_VIDEO_EMOJI_SOURCE_BYTES, probe_duration_secs(), ServerStore, split_mjpeg_frames(), splits_concatenated_mjpeg_frames(), transcode_video_emoji()

### Community 289 - "mumina-update/src/state.rs"
Cohesion: 0.19
Nodes (6): Result, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE, UpdateState

### Community 293 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

## Knowledge Gaps
- **707 isolated node(s):** `Io`, `TomlEncode`, `TomlDecode`, `Crypto`, `Net` (+702 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2096 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **89 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `desktop/src/chat.rs` to `draw.rs`, `super`, `FilesUi`, `connect.rs`, `ClientController`, `transfers.rs`, `env`, `DrawUi`, `music/window.rs`, `stats.rs`, `pixels.rs`, `.state`, `android/mod.rs`, `desktop/src/music/mod.rs`, `transfers.rs`, `emoji.rs`, `src/view.rs`, `MusicSource`, `MusicSource`, `attach.rs`, `screenshot.rs`, `mumina-protocol/src/lib.rs`, `download.rs`, `rc`, `settings_ui.rs`?**
  _High betweenness centrality (0.081) - this node is a cross-community bridge._
- **Are the 51 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 51 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Io`, `TomlEncode`, `TomlDecode` to the rest of the system?**
  _707 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `draw.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.042947056645686786 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `music/window.rs` to `ClientError`, `sink.rs`, `ClientController`, `ClientController`, `bot.rs`, `mumina-client-core/src/bot_panel.rs`, `share_audio/linux.rs`, `bot.rs`, `share_audio_rx.rs`, `ProtocolError`, `ControlMessage`, `draw_game/engine.rs`, `stats.rs`, `bot_panels.rs`, `screen_share.rs`, `bot_panels.rs`, `server.rs`, `instant`, `sender.rs`, `desktop/src/music/mod.rs`, `instant`, `VoiceFlags`, `share_audio/mod.rs`, `MuminaFileProvider.java`, `mixer.rs`, `SessionEvent`, `mumina-protocol/src/lib.rs`, `draw.rs`, `handle_draw_game_request`, `deserialize`, `Callback`, `src/session.rs`, `rc`, `AudioEngine`, `src/controller.rs`, `mumina-server/src/watch_party.rs`, `VideoSink`?**
  _High betweenness centrality (0.063) - this node is a cross-community bridge._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.07518796992481203 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ClientError` to `ClientEngine`, `ClientController`, `ClientController`, `ChatFrame`, `bot.rs`, `mumina-client-core/src/bot_panel.rs`, `VideoError`, `store.rs`, `bot.rs`, `share_audio_rx.rs`, `desktop/src/chat.rs`, `arc`, `ControlMessage`, `ProtocolError`, `screen_share.rs`, `server.rs`, `sender.rs`, `media_transfer.rs`, `src/session.rs`, `ServerError`, `desktop/src/music/mod.rs`, `instant`, `SharedFileView`, `ClientController`, `.drop_party_player_outside`, `CameraPreview`, `interactions.rs`, `instant`, `SessionEvent`, `mumina-protocol/src/lib.rs`, `TransferObserver`, `draw.rs`, `handle_draw_game_request`, `encode_cbor_frame`, `deserialize`, `src/session.rs`, `rc`, `AttachmentMetaDto`, `src/controller.rs`, `mumina-server/src/watch_party.rs`?**
  _High betweenness centrality (0.039) - this node is a cross-community bridge._