# Graph Report - Mumina  (2026-12-17)

## Corpus Check
- 306 files · ~354,234 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 142 file(s) not represented in the graph (top: .opus 74, .slint 50, (none) 4)
- WARNING: 142 of 621 files seen (23%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7280 nodes · 18872 edges · 341 communities (202 shown, 139 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 869 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `5fbf9485`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- files/mod.rs
- .state
- ClientError
- super
- capture/linux.rs
- FilesUi
- format_cert_fingerprint
- StorageKey
- media_transfer/mod.rs
- src/controller.rs
- ClientController
- rc
- mumina-client-core/src/bot_panel.rs
- SoundCue
- src/controller.rs
- share_audio/linux.rs
- ServerError
- SharedFileView
- panel_publish.rs
- share_audio_rx.rs
- music/window.rs
- HotkeyBackendStatus
- bridge/mod.rs
- desktop/src/chat.rs
- ProtocolError
- SessionId
- draw_game/engine.rs
- mumina-net/src/lib.rs
- screen_share.rs
- AudioEngine
- .state
- BotCommand
- video_relay.rs
- bot_panels.rs
- ControlMessage
- instant
- DrawOp
- models.rs
- sender.rs
- src/session.rs
- media_player/mod.rs
- ServerError
- ChannelId
- SessionId
- mumina-audio/src/lib.rs
- AudioEngine
- ffmpeg.rs
- transfers.rs
- screenshot.rs
- instant
- src/view.rs
- music/window.rs
- ProtocolError
- SharedFileView
- media.rs
- music/controller.rs
- BotPanelResponse
- mumina-bot/src/main.rs
- ControlMessage
- draw_game/engine.rs
- media_output.rs
- StreamKind
- mumina-client-core/src/clipboard.rs
- draw_select.rs
- ClientError
- screen_share.rs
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
- mumina-protocol/src/lib.rs
- mixer.rs
- CachedTrack
- instant
- mumina-protocol/src/bot_panel.rs
- mumina_camera.cpp
- music_bot_e2e.rs
- DrawGamePhase
- clipboard_wayland.rs
- ServerState
- encode_cbor_frame
- pathbuf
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
- App
- settings_map.rs
- upload.rs
- bridge_e2e.rs
- ordering
- mumina-client-core/src/lib.rs
- mumina-server/src/watch_party.rs
- VideoSink
- Origin
- ShareAudioCapture
- steps
- settings_ui.rs
- duration
- MffEncoder
- ModelRc
- ClientEngine
- workers.rs
- BotCommand
- mumina-protocol/src/lib.rs
- connect.rs
- artist.rs
- media_player/mod.rs
- VideoError
- systemd.rs
- handle_chat_stream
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
- mumina_bot_bridge.rs
- jvm.rs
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
- include
- emoji.rs
- fuzzy.rs
- share_audio_tx.rs
- share_audio/windows.rs
- logging.rs
- super
- desktop/src/music/mod.rs
- UpdateError
- v0.1.0-alpha.2.md
- Tool
- Bundle
- fuzzy.rs
- runtime.rs
- hotkeys/linux.rs
- ServerStore
- AppRun
- ClientController
- SyncSender
- tests/media_playback.rs
- autosave.rs
- NetError
- PasteMask
- .draw_word_list_request
- mumina-bot/src/music/mod.rs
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
- ClientSettings
- model_install.rs
- camera.rs
- ClientSnapshot
- CueRequest
- Reader
- server/video.rs
- share_audio_tx.rs
- desktop/src/lib.rs
- collaboration/draw_game.rs
- mumina-update/src/state.rs
- attach
- Target
- TofuProbePolicy
- desktop/build.rs

## God Nodes (most connected - your core abstractions)
1. `App` - 382 edges
2. `ClientError` - 258 edges
3. `SessionId` - 221 edges
4. `ChannelId` - 188 edges
5. `BotError` - 151 edges
6. `ServerError` - 121 edges
7. `Bot` - 89 edges
8. `PublicKeyBytes` - 87 edges
9. `ClientSession` - 84 edges
10. `VideoError` - 78 edges

## Surprising Connections (you probably didn't know these)
- `label()` --references--> `DrawWordListSummary`  [EXTRACTED]
  apps/desktop/src/draw/word_lists.rs → crates/mumina-protocol/src/draw_word_lists.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `flush()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui/autosave.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs

## Import Cycles
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/media_output.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/video.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/voice.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`

## Communities (341 total, 139 thin omitted)

### Community 0 - "files/mod.rs"
Cohesion: 0.04
Nodes (28): W, install(), on_changed(), on_snapshot(), THUMB_H, THUMB_W, CHANNEL_COOLDOWN, format_preview() (+20 more)

### Community 1 - ".state"
Cohesion: 0.08
Nodes (41): find_downloaded_thumbnail(), BoxFuture, builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url() (+33 more)

### Community 2 - "ClientError"
Cohesion: 0.04
Nodes (25): ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel, Cancelled, ChannelClosed (+17 more)

### Community 3 - "super"
Cohesion: 0.12
Nodes (7): ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin, sync()

### Community 4 - "capture/linux.rs"
Cohesion: 0.05
Nodes (36): PanelRequest, BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+28 more)

### Community 5 - "FilesUi"
Cohesion: 0.06
Nodes (64): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+56 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 7 - "StorageKey"
Cohesion: 0.11
Nodes (19): argon2_password_hash_and_verify(), attachment_meta_aead_round_trip_and_aad_binding(), CryptoError, DecryptFailed, EncryptFailed, InvalidKey, InvalidSignature, Io (+11 more)

### Community 8 - "media_transfer/mod.rs"
Cohesion: 0.07
Nodes (16): RateLimiter, read_exact_throttled(), SpeedMeter, TransferControl, TransferObserver, TransferPhase, Deduplicated, Downloading (+8 more)

### Community 9 - "src/controller.rs"
Cohesion: 0.04
Nodes (47): ChatMessageDeletedEvent, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), LAST_ADDR_CONNECT_TIMEOUT (+39 more)

### Community 10 - "ClientController"
Cohesion: 0.15
Nodes (5): ClientController, connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 11 - "rc"
Cohesion: 0.09
Nodes (30): apply_status(), clock(), close_all(), close_player(), control(), install(), join_party(), leave_party() (+22 more)

### Community 12 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.07
Nodes (28): empty_text(), BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner (+20 more)

### Community 13 - "SoundCue"
Cohesion: 0.05
Nodes (39): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+31 more)

### Community 14 - "src/controller.rs"
Cohesion: 0.04
Nodes (43): SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend, ChatSend, Connect (+35 more)

### Community 15 - "share_audio/linux.rs"
Cohesion: 0.08
Nodes (25): list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, share_audio_support(), ShareAudioApp (+17 more)

### Community 16 - "ServerError"
Cohesion: 0.04
Nodes (53): AttachmentMetaDto, ChunkedUploadInit, ServerError, Crypto, Io, Net, Protocol, Sqlite (+45 more)

### Community 17 - "SharedFileView"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 18 - "panel_publish.rs"
Cohesion: 0.08
Nodes (33): status_code(), MAX_QUEUE, only_real_changes_and_seeks_republish(), panel(), playlist_links_are_told_apart_from_songs_in_a_playlist(), build_panel(), DRIFT_MS, entry_from_saved() (+25 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.05
Nodes (46): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+38 more)

### Community 20 - "music/window.rs"
Cohesion: 0.07
Nodes (29): attach(), GEN_ARTIST, GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY, GEN_PLAYLISTS, GEN_SEARCH, links_and_searches_are_told_apart() (+21 more)

### Community 21 - "HotkeyBackendStatus"
Cohesion: 0.10
Nodes (19): create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend (+11 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 23 - "desktop/src/chat.rs"
Cohesion: 0.04
Nodes (82): on_event(), send_with_attachment(), cancel_edit(), ChannelLog, ChatState, Delivery, install(), Outgoing (+74 more)

### Community 24 - "ProtocolError"
Cohesion: 0.05
Nodes (35): MAX_VIDEO_FRAME_BYTES, MAX_VIDEO_TILES, PROTOCOL_VERSION, ProtocolError, CborDecode, CborEncode, DatagramTooShort, FrameTooLarge (+27 more)

### Community 25 - "SessionId"
Cohesion: 0.11
Nodes (11): SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS, ScreenShareRequest, ServerState, SessionRegistration (+3 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.06
Nodes (26): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), soft_limit_sample(), soft_limit_stereo() (+18 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (18): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+10 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.04
Nodes (60): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, MAX_DIAMETER_PX, MAX_OP_POINTS, SUB (+52 more)

### Community 29 - "AudioEngine"
Cohesion: 0.05
Nodes (22): AudioCueHandle, AudioEngineConfig, DenoiserEngineConfig, LiveAudioParams, PlaybackCommand, Clear, PlayCue, PushPacket (+14 more)

### Community 30 - ".state"
Cohesion: 0.13
Nodes (8): choose(), FilesUi, range_toggle_and_reverse(), sync_models(), FilesUi, open(), save(), format_bytes()

### Community 31 - "BotCommand"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 32 - "video_relay.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 33 - "bot_panels.rs"
Cohesion: 0.11
Nodes (25): BotPanelFrame, Error, Incoming, Publish, Removed, Reply, Request, Respond (+17 more)

### Community 34 - "ControlMessage"
Cohesion: 0.03
Nodes (75): ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated, ClientAuth (+67 more)

### Community 35 - "instant"
Cohesion: 0.06
Nodes (31): Camera, list(), open(), pipeline_delivers_rgb_and_stops(), list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer (+23 more)

### Community 36 - "DrawOp"
Cohesion: 0.13
Nodes (23): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+15 more)

### Community 37 - "models.rs"
Cohesion: 0.15
Nodes (12): find_model(), android_system_roots(), install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), ModelInstallStatus, ModelManager, temp_dir(), verified_copy_installs_matching_file() (+4 more)

### Community 38 - "sender.rs"
Cohesion: 0.07
Nodes (21): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+13 more)

### Community 41 - "media_player/mod.rs"
Cohesion: 0.10
Nodes (13): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, MediaPlayerInfo (+5 more)

### Community 42 - "ServerError"
Cohesion: 0.08
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 43 - "ChannelId"
Cohesion: 0.03
Nodes (51): ClientSession, ChatHistoryPageRaw, ConnectParams, PendingEditHistoryMap, PendingHistoryMap, PendingPosts, ReceivedVideoFrame, SessionEvent (+43 more)

### Community 44 - "SessionId"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 45 - "mumina-audio/src/lib.rs"
Cohesion: 0.06
Nodes (36): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DEFAULT_DPDFNET_MODEL, DenoiserStatus, Bypassed, DpdfNetActive (+28 more)

### Community 46 - "AudioEngine"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 48 - "transfers.rs"
Cohesion: 0.11
Nodes (28): ensure_unzoomed(), focus_native(), GetCursorPos(), hwnd(), in_ptt_channel(), install(), install_native_events(), is_printable() (+20 more)

### Community 49 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 50 - "instant"
Cohesion: 0.10
Nodes (25): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly, ensure_loaded() (+17 more)

### Community 51 - "src/view.rs"
Cohesion: 0.20
Nodes (14): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+6 more)

### Community 52 - "music/window.rs"
Cohesion: 0.13
Nodes (5): DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 53 - "ProtocolError"
Cohesion: 0.10
Nodes (15): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file(), MusicCache (+7 more)

### Community 54 - "SharedFileView"
Cohesion: 0.09
Nodes (38): History, history_groups_typing(), Local, ViewerState, ARCHIVE, AUDIO, CATEGORIES, counts() (+30 more)

### Community 55 - "media.rs"
Cohesion: 0.08
Nodes (31): MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, MAX_DRAW_OPS_PER_BATCH, MAX_DRAW_WORD_CHARS, MAX_SAVEABLE_WORDS, CHOOSE_TIME, CustomWord, MAX_CUSTOM_WORDS_TOTAL (+23 more)

### Community 56 - "music/controller.rs"
Cohesion: 0.16
Nodes (9): MusicBotEngine, Chat, entry_from_cached(), entry_from_resolved(), is_slow(), MAX_CONSECUTIVE_ERRORS, MusicBotEngine, ResolvedLinkPlaylist (+1 more)

### Community 57 - "BotPanelResponse"
Cohesion: 0.25
Nodes (8): MusicBotEngine, done(), failed(), plural(), MusicBotEngine, BotPanelResponse, Done, Failed

### Community 58 - "mumina-bot/src/main.rs"
Cohesion: 0.19
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 59 - "ControlMessage"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.10
Nodes (14): duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), PlaybackStatus, Loading, Paused, Playing, Stopped (+6 more)

### Community 62 - "StreamKind"
Cohesion: 0.18
Nodes (10): StreamKind, BotPanel, Chat, Control, DrawWordLists, Files, MediaDownloadChunked, MediaThumbnail (+2 more)

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.18
Nodes (24): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+16 more)

### Community 64 - "draw_select.rs"
Cohesion: 0.10
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 65 - "ClientError"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 66 - "screen_share.rs"
Cohesion: 0.08
Nodes (12): ShareAudioCapture, ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, SharePipelineParams, CodecRuntimeStatus (+4 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 68 - "MusicSource"
Cohesion: 0.13
Nodes (23): asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install(), install_update() (+15 more)

### Community 69 - "deserialize"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 70 - "updates"
Cohesion: 0.08
Nodes (23): default-days, semver-major-days, semver-minor-days, semver-patch-days, patterns, github-actions, rust-minor-and-patch, slint (+15 more)

### Community 71 - "CachedTrack"
Cohesion: 0.15
Nodes (6): measure_track_loudness_db(), CachedTrack, CacheStats, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 72 - "MusicRequest"
Cohesion: 0.06
Nodes (33): bar_request(), send(), MusicRequest, AddToPlaylist, ChannelReleases, ClearQueue, CreatePlaylist, CreatePlaylistFromLink (+25 more)

### Community 73 - "updater.rs"
Cohesion: 0.08
Nodes (33): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+25 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.12
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 75 - "CameraPreview"
Cohesion: 0.16
Nodes (26): SharedFileDto, chat_attachments_are_listed_while_their_message_lives(), check_manage(), duplicate_uploads_with_same_content_are_listed_once(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions(), LIBRARY_EVENT_CAPACITY (+18 more)

### Community 76 - "MusicSource"
Cohesion: 0.14
Nodes (10): After, MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem (+2 more)

### Community 77 - "MdxCapture"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 78 - "attach.rs"
Cohesion: 0.10
Nodes (29): UiState, add_pending(), attach_path(), attachment_at(), clear_pending(), download_decoded(), find_attachment_by_id(), FULL_H (+21 more)

### Community 79 - "decode_loop"
Cohesion: 0.10
Nodes (23): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+15 more)

### Community 80 - "MuminaFileProvider.java"
Cohesion: 0.12
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 81 - "screenshot.rs"
Cohesion: 0.15
Nodes (25): WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save, DrawWordListResponse (+17 more)

### Community 82 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (83): ChannelReadState, ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory, EditMessage (+75 more)

### Community 83 - "mixer.rs"
Cohesion: 0.07
Nodes (25): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+17 more)

### Community 84 - "CachedTrack"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 85 - "instant"
Cohesion: 0.08
Nodes (21): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+13 more)

### Community 87 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.12
Nodes (28): SORTS, artist(), cached_track_view(), saved_track_view(), track_view(), web_link(), a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame() (+20 more)

### Community 88 - "mumina_camera.cpp"
Cohesion: 0.10
Nodes (14): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, receive_drop() (+6 more)

### Community 90 - "music_bot_e2e.rs"
Cohesion: 0.15
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 91 - "DrawGamePhase"
Cohesion: 0.12
Nodes (18): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+10 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 93 - "ServerState"
Cohesion: 0.34
Nodes (3): event(), Outbound, ServerState

### Community 94 - "encode_cbor_frame"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 95 - "pathbuf"
Cohesion: 0.09
Nodes (10): sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback(), identity_export_import_persists_and_rejects_invalid(), temp_dir(), Cli, Command, HashPassword (+2 more)

### Community 96 - "encode_cbor_frame"
Cohesion: 0.19
Nodes (15): to_view(), a_full_listing_page_fits_in_one_frame(), can_manage_shared_file(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), decode_cbor_payload() (+7 more)

### Community 97 - "share_audio/linux.rs"
Cohesion: 0.15
Nodes (23): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+15 more)

### Community 98 - "release.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 99 - "Callback"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 100 - "duration"
Cohesion: 0.11
Nodes (13): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono() (+5 more)

### Community 101 - "deserialize"
Cohesion: 0.12
Nodes (21): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerCommand, Pause, Play, Seek (+13 more)

### Community 102 - "Callback"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 104 - "mumina-crypto/src/lib.rs"
Cohesion: 0.08
Nodes (12): AEAD_TAG_LEN, ATTACHMENT_META_AAD_PREFIX, auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip(), DEK_AAD_PREFIX, MEDIA_AAD_PREFIX (+4 more)

### Community 105 - "src/session.rs"
Cohesion: 0.11
Nodes (15): download_bytes_chunked(), download_to_path_chunked(), upload_bytes_chunked(), ClientSession, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame() (+7 more)

### Community 106 - "ClientSession"
Cohesion: 0.15
Nodes (5): DrawingSurface, js_round(), DrawingSurface, Rect, js_rounding_matches_math_round()

### Community 107 - "music/library.rs"
Cohesion: 0.11
Nodes (12): host_arch(), VERSION_FILE, android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES (+4 more)

### Community 108 - "x11.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 109 - "desktop/src/main.rs"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 110 - "format_cert_fingerprint"
Cohesion: 0.17
Nodes (24): admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads(), streaming_media_player_plays_and_seeks_over_chunked_download() (+16 more)

### Community 111 - "connect.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 113 - "App"
Cohesion: 0.05
Nodes (50): App, install(), start_event_pump(), on_window_event(), reader(), receive_drops(), shutdown(), back() (+42 more)

### Community 115 - "settings_map.rs"
Cohesion: 0.20
Nodes (18): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), edits_apply(), f() (+10 more)

### Community 116 - "upload.rs"
Cohesion: 0.05
Nodes (42): DownloadedMedia, read_exact_from_recv(), MAX_RESUME_ATTEMPTS, STREAM_BLOCK_BYTES, STREAM_CACHE_BLOCKS, open_chunked_download_stream(), read_range_chunks(), RemoteMediaReader (+34 more)

### Community 117 - "bridge_e2e.rs"
Cohesion: 0.24
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 118 - "ordering"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 119 - "mumina-client-core/src/lib.rs"
Cohesion: 0.07
Nodes (18): ChatHistoryPageView, check_media_compatibility(), decode_still_image_rgba(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av() (+10 more)

### Community 120 - "mumina-server/src/watch_party.rs"
Cohesion: 0.08
Nodes (31): LiveWatchParty, is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause (+23 more)

### Community 121 - "VideoSink"
Cohesion: 0.07
Nodes (33): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, frame(), HW_DECODE_FAILURES_BEFORE_SW (+25 more)

### Community 122 - "Origin"
Cohesion: 0.27
Nodes (3): MusicBotEngine, Origin, Panel

### Community 124 - "ShareAudioCapture"
Cohesion: 0.14
Nodes (24): package-server-linux, steps, steps, if, name, runs-on, steps, steps (+16 more)

### Community 125 - "steps"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, jobs, cargo-audit, name, on, pull_request (+13 more)

### Community 126 - "settings_ui.rs"
Cohesion: 0.16
Nodes (18): open_path(), device_labels(), DPDFNET_MODELS, add_bookmark(), busy(), codec_text(), edit_bookmarks(), install() (+10 more)

### Community 127 - "duration"
Cohesion: 0.10
Nodes (15): SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir(), wait_for(), temp_dir(), wait_for(), DEFAULT_MAX_MEDIA_STORAGE_BYTES (+7 more)

### Community 128 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 129 - "ModelRc"
Cohesion: 0.17
Nodes (7): Catalog, EmojiEntry, ensure_anim_timer(), sync_and_tick_preserve_vec_model_identity(), sync_emoji_model(), tick_chat_rows(), tick_emoji_model()

### Community 130 - "ClientEngine"
Cohesion: 0.12
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 131 - "workers.rs"
Cohesion: 0.07
Nodes (25): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+17 more)

### Community 132 - "BotCommand"
Cohesion: 0.20
Nodes (10): Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run(), Target (+2 more)

### Community 134 - "connect.rs"
Cohesion: 0.20
Nodes (16): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint(), fingerprint_wrapping_preserves_all_digits() (+8 more)

### Community 135 - "artist.rs"
Cohesion: 0.13
Nodes (20): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), MusicChannel (+12 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.16
Nodes (12): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+4 more)

### Community 137 - "VideoError"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 138 - "systemd.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 139 - "handle_chat_stream"
Cohesion: 0.26
Nodes (4): broadcast_chat(), handle_chat_stream(), publish(), roster()

### Community 140 - "bot.rs"
Cohesion: 0.06
Nodes (26): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+18 more)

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
Cohesion: 0.13
Nodes (6): connect_one(), BotConfig, known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget

### Community 146 - "jobs"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 148 - "DrawUi"
Cohesion: 0.05
Nodes (36): DrawUi, FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, DrawUi, HIGHLIGHT (+28 more)

### Community 149 - "ytdlp_channels.rs"
Cohesion: 0.28
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 151 - "sink.rs"
Cohesion: 0.11
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 152 - "mumina_bot_bridge.rs"
Cohesion: 0.21
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 153 - "jvm.rs"
Cohesion: 0.20
Nodes (11): call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES, JniResult, native_back(), native_files_picked(), native_focus_changed() (+3 more)

### Community 154 - "DecodedPixelFormat"
Cohesion: 0.16
Nodes (5): ClientController, DecodedPicture, DecodedPixelFormat, I420, Rgba

### Community 155 - "check_pinned_deps.py"
Cohesion: 0.10
Nodes (30): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase() (+22 more)

### Community 156 - "stats.rs"
Cohesion: 0.27
Nodes (14): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+6 more)

### Community 157 - "pixels.rs"
Cohesion: 0.05
Nodes (31): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles() (+23 more)

### Community 158 - "android/mod.rs"
Cohesion: 0.10
Nodes (19): call_void(), set_activity(), init(), move_to_background(), notify(), on_back(), on_focus_changed(), on_intent() (+11 more)

### Community 159 - "share_audio.rs"
Cohesion: 0.18
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 160 - "IdentityKeypair"
Cohesion: 0.29
Nodes (3): identity_export_import_and_save_round_trip(), IdentityKeypair, write_secret_file()

### Community 162 - "models.rs"
Cohesion: 0.12
Nodes (16): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+8 more)

### Community 165 - "include"
Cohesion: 0.27
Nodes (4): decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, Verifier

### Community 166 - "emoji.rs"
Cohesion: 0.18
Nodes (16): change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), encode_png(), filter_items(), insert_emoji(), install() (+8 more)

### Community 167 - "fuzzy.rs"
Cohesion: 0.18
Nodes (11): jobs, package-android, package-bot-linux, verify, name, runs-on, if, name (+3 more)

### Community 168 - "share_audio_tx.rs"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 169 - "share_audio/windows.rs"
Cohesion: 0.24
Nodes (7): ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 170 - "logging.rs"
Cohesion: 0.14
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 171 - "super"
Cohesion: 0.27
Nodes (7): MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly(), song_file_name(), song_file_names_read_well_and_are_safe(), SongFileSource, MAX_SONG_CHUNK

### Community 172 - "desktop/src/music/mod.rs"
Cohesion: 0.06
Nodes (33): ART_PX, back(), close(), Local, MusicUi, on_changed(), on_snapshot(), parse_thumb_id() (+25 more)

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
Cohesion: 0.22
Nodes (9): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), fuzzy_score_song(), is_word_boundary(), match_token() (+1 more)

### Community 178 - "runtime.rs"
Cohesion: 0.17
Nodes (9): peer_join_channel_cue(), ClientController, DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex() (+1 more)

### Community 179 - "hotkeys/linux.rs"
Cohesion: 0.19
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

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
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 185 - "autosave.rs"
Cohesion: 0.17
Nodes (8): AutoSave, close(), flush(), quit(), SAVE_ERROR, schedule(), Calibration, SettingsUi

### Community 186 - "NetError"
Cohesion: 0.14
Nodes (11): recv_voice_datagram(), send_voice_datagram(), NetError, Connect, Connection, Io, MissingPeerCert, Protocol (+3 more)

### Community 187 - "PasteMask"
Cohesion: 0.18
Nodes (7): PasteMask, Action, Clear, Fill, Paste, Stroke, DrawingSurface

### Community 189 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.09
Nodes (17): Cli, main(), pick_channel(), run_session(), Client, MusicBotCore, MusicEngineConfig, decode_and_scale_to_jpeg() (+9 more)

### Community 190 - ".decrypt_media_chunk"
Cohesion: 0.60
Nodes (3): media_chunk_aad(), media_chunk_aead_detects_reordering_and_truncation(), media_chunk_nonce()

### Community 196 - "draw_surface/tests.rs"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 197 - "duration"
Cohesion: 0.36
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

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

### Community 241 - "ClientSettings"
Cohesion: 0.07
Nodes (28): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_VOICE_MODE, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+20 more)

### Community 243 - "model_install.rs"
Cohesion: 0.34
Nodes (8): after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 244 - "camera.rs"
Cohesion: 0.22
Nodes (4): Bridge, parse_lenses(), call_string(), public_dir()

### Community 273 - "ClientSnapshot"
Cohesion: 0.12
Nodes (4): audio_config(), ClientController, ClientController, ClientSnapshot

### Community 283 - "CueRequest"
Cohesion: 0.09
Nodes (29): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+21 more)

### Community 284 - "Reader"
Cohesion: 0.18
Nodes (5): ClipboardUi, poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 285 - "server/video.rs"
Cohesion: 0.19
Nodes (4): handle_video_track_stream(), is_video_restart(), run_watcher_video_writer(), spawn_watcher_stream()

### Community 286 - "share_audio_tx.rs"
Cohesion: 0.21
Nodes (7): SHARE_AUDIO_CHANNELS, SHARE_AUDIO_RATE_HZ, AUDIO_QUEUE_PACKETS, AudioTxParams, MAX_BACKLOG_SAMPLES, run(), spawn_share_audio()

### Community 287 - "desktop/src/lib.rs"
Cohesion: 0.31
Nodes (6): resources_dir(), resource_dirs(), resource_dirs(), run(), run_android(), run_client()

### Community 288 - "collaboration/draw_game.rs"
Cohesion: 0.54
Nodes (6): DrawGameView, controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 289 - "mumina-update/src/state.rs"
Cohesion: 0.19
Nodes (6): Result, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE, UpdateState

### Community 291 - "Target"
Cohesion: 0.43
Nodes (7): install_apk(), apply(), install_target(), Target, Apk, AppImage, Installer

### Community 293 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

## Knowledge Gaps
- **748 isolated node(s):** `PushPacket`, `RemoveSender`, `SetSenderGain`, `SetSenderMuted`, `SetSenderNormalization` (+743 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2222 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **139 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `files/mod.rs`, `ModelRc`, `super`, `FilesUi`, `connect.rs`, `artist.rs`, `ClientController`, `rc`, `mumina-client-core/src/bot_panel.rs`, `env`, `DrawUi`, `music/window.rs`, `desktop/src/chat.rs`, `stats.rs`, `pixels.rs`, `.state`, `android/mod.rs`, `attach`, `emoji.rs`, `logging.rs`, `desktop/src/music/mod.rs`, `transfers.rs`, `src/view.rs`, `autosave.rs`, `MusicSource`, `MusicRequest`, `MusicSource`, `attach.rs`, `settings_ui.rs`?**
  _High betweenness centrality (0.070) - this node is a cross-community bridge._
- **Are the 51 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 51 INFERRED edges - model-reasoned connections that need verification._
- **What connects `PushPacket`, `RemoveSender`, `SetSenderGain` to the rest of the system?**
  _748 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `files/mod.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.04144869215291751 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ChannelId` to `ClientError`, `capture/linux.rs`, `media_transfer/mod.rs`, `src/controller.rs`, `bot.rs`, `mumina-client-core/src/bot_panel.rs`, `ServerError`, `ClientSnapshot`, `share_audio_rx.rs`, `desktop/src/chat.rs`, `ProtocolError`, `SessionId`, `screen_share.rs`, `share_audio_tx.rs`, `ControlMessage`, `sender.rs`, `src/session.rs`, `desktop/src/music/mod.rs`, `runtime.rs`, `SharedFileView`, `ClientController`, `mumina-bot/src/music/mod.rs`, `screen_share.rs`, `CameraPreview`, `mumina-protocol/src/lib.rs`, `instant`, `ServerState`, `encode_cbor_frame`, `deserialize`, `src/session.rs`, `upload.rs`, `mumina-client-core/src/lib.rs`, `mumina-server/src/watch_party.rs`?**
  _High betweenness centrality (0.067) - this node is a cross-community bridge._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.0781981981981982 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `ClientError`, `src/controller.rs`, `bot.rs`, `mumina-client-core/src/bot_panel.rs`, `share_audio/linux.rs`, `ClientSnapshot`, `share_audio_rx.rs`, `bridge/mod.rs`, `ProtocolError`, `draw_game/engine.rs`, `screen_share.rs`, `AudioEngine`, `share_audio_tx.rs`, `server/video.rs`, `bot_panels.rs`, `ControlMessage`, `sender.rs`, `ChannelId`, `desktop/src/music/mod.rs`, `music/window.rs`, `media.rs`, `screen_share.rs`, `share_audio/mod.rs`, `MuminaFileProvider.java`, `mumina-protocol/src/lib.rs`, `mixer.rs`, `mumina-protocol/src/bot_panel.rs`, `DrawGamePhase`, `ServerState`, `deserialize`, `Callback`, `ClientSettings`, `mumina-client-core/src/lib.rs`, `mumina-server/src/watch_party.rs`, `VideoSink`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._