# Graph Report - Mumina  (2026-12-16)

## Corpus Check
- 272 files · ~356,644 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 142 file(s) not represented in the graph (top: .opus 74, .slint 50, (none) 4)
- WARNING: 142 of 585 files seen (24%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7055 nodes · 18906 edges · 289 communities (202 shown, 87 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 814 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `3c43643b`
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
- panel.rs
- sink.rs
- ClientController
- desktop/src/media.rs
- BotError
- mumina-client-core/src/bot_panel.rs
- SoundCue
- src/controller.rs
- share_audio/linux.rs
- store.rs
- SharedFileView
- panel.rs
- share_audio_rx.rs
- BotError
- mumina_ffmpeg.cpp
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
- ControlMessage
- src/session.rs
- media_player/mod.rs
- ServerError
- PublicKeyBytes
- SessionId
- mumina-video/src/lib.rs
- AudioEngine
- ffmpeg.rs
- transfers.rs
- emoji.rs
- instant
- share.rs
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
- cues/mod.rs
- capture/windows.rs
- MusicSource
- deserialize
- src/session.rs
- CachedTrack
- MusicRequest
- updater.rs
- share_audio/mod.rs
- CameraPreview
- MusicSource
- MdxCapture
- MuminaActivity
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
- media_transfer.rs
- music_bot_e2e.rs
- mumina-client-core/src/draw_game.rs
- clipboard_wayland.rs
- handle_draw_game_request
- encode_cbor_frame
- screenshot.rs
- mumina-protocol/src/bot_panel.rs
- DrawTurnEndReason
- release.rs
- Callback
- duration
- deserialize
- Callback
- draw_game/mod.rs
- logging.rs
- NetError
- ClientSession
- music/library.rs
- x11.rs
- desktop/src/main.rs
- format_cert_fingerprint
- connect.rs
- DelayEstimator
- VoiceSpeaker
- AudioEngine
- componenthandle
- call_void
- bridge_e2e.rs
- ordering
- mumina-client-core/src/lib.rs
- mumina-server/src/watch_party.rs
- VideoPull
- src/window.rs
- ShareAudioCapture
- artist.rs
- video.rs
- windows_dxgi.rs
- MffEncoder
- share_audio/linux.rs
- ClientEngine
- model_install.rs
- BotCommand
- mumina-protocol/src/lib.rs
- connect.rs
- settings_ui.rs
- media_player/mod.rs
- VideoError
- systemd.rs
- ChatFrame
- bot.rs
- MffEncoderConfig
- mumina-client-core/src/watch_party.rs
- env
- mumina-bot/src/config.rs
- jobs
- model_install.rs
- DrawUi
- ytdlp_channels.rs
- sink.rs
- mumina_bot_bridge.rs
- ytdlp_channels.rs
- write_stream_kind
- env
- stats.rs
- pixels.rs
- android/mod.rs
- share_audio.rs
- jvm.rs
- NetError
- models.rs
- advanced_settings_telemetry.rs
- files/cache.rs
- include
- media_player/session.rs
- fuzzy.rs
- share_audio_tx.rs
- share_audio/windows.rs
- read_cbor_frame
- fuzzy.rs
- hashmap
- UpdateError
- v0.1.0-alpha.2.md
- VideoSinkHub
- X11ScreenCapturer
- WatchPartyView
- DrawGameRequest
- desktop/src/clipboard.rs
- ServerStore
- AppRun
- ClientController
- SyncSender
- mumina_music_bot.rs
- .drop_party_player_outside
- with_activity
- call_string
- .draw_word_list_request
- music/controller.rs
- MediaPlayerCommand
- tests/media_playback.rs
- pick_files
- draw_surface/tests.rs
- duration
- settings_ui.rs
- AudioDeviceInventory
- attach
- AtomicI32
- pathbuf
- AtomicUsize
- draw_surface/tests.rs
- AVFrame
- AVPacket
- c_int
- ui/lib.rs
- D
- PasteMask
- desktop/src/lib.rs
- CameraPreview.java
- tests/signature.rs
- PlayerShared
- MediaPlayerOptions
- mumina-client-core/src/lib.rs
- CueRequest
- CueRouter
- video_emoji.rs
- path
- duration
- desktop/build.rs
- sound.rs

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
- `change()` --calls--> `guess_mime_from_filename()`  [INFERRED]
  apps/desktop/src/chat/emoji.rs → crates/mumina-client-core/src/chat.rs
- `channel_name()` --references--> `ClientSnapshot`  [EXTRACTED]
  apps/desktop/src/ui_util.rs → crates/mumina-client-core/src/controller.rs
- `start_pump()` --calls--> `on_frame()`  [INFERRED]
  apps/desktop/src/media.rs → crates/mumina-server/src/bot_panels.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `sync_pending_bar()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-protocol/src/chat.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/chat.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `crates/mumina-bot/src/music/ytdlp.rs -> crates/mumina-bot/src/music/ytdlp_channels.rs -> crates/mumina-bot/src/music/ytdlp.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`

## Communities (289 total, 87 thin omitted)

### Community 0 - "draw.rs"
Cohesion: 0.06
Nodes (23): W, back(), attach(), back(), detach(), drop_on_page(), install(), on_changed() (+15 more)

### Community 1 - ".state"
Cohesion: 0.11
Nodes (20): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_search_results_json(), parse_single_track_json() (+12 more)

### Community 2 - "ClientError"
Cohesion: 0.03
Nodes (33): EncodedVoiceFrame, ChatHistoryPageView, ClientController, ClientController, ClientController, manual_ptt_edges_and_rebinding_cannot_latch_the_microphone(), ClientError, Audio (+25 more)

### Community 3 - "super"
Cohesion: 0.09
Nodes (14): now_ms(), ImportRun, MusicWin, MusicWin, links_and_searches_are_told_apart(), MusicWin, looks_like_link(), placement_of() (+6 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.08
Nodes (20): clean_playlist_name(), create_library_tables(), HistoryRow, LIBRARY_COLUMNS, LibraryCandidate, LibraryRow, Cached, PlaylistItem (+12 more)

### Community 5 - "FilesUi"
Cohesion: 0.07
Nodes (64): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+56 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 7 - "panel.rs"
Cohesion: 0.05
Nodes (36): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+28 more)

### Community 8 - "sink.rs"
Cohesion: 0.10
Nodes (24): ReceivedVideoFrame, DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER (+16 more)

### Community 9 - "ClientController"
Cohesion: 0.08
Nodes (24): on_snapshot(), LiveAudioParams, to_chat_message_view(), audio_config(), audio_restart_restores_voice_route_without_reviving_old_sender(), ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome (+16 more)

### Community 10 - "desktop/src/media.rs"
Cohesion: 0.11
Nodes (28): apply_status(), clock(), close_all(), close_player(), control(), install(), join_party(), leave_party() (+20 more)

### Community 11 - "BotError"
Cohesion: 0.10
Nodes (16): BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel, Rejected (+8 more)

### Community 12 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.08
Nodes (23): BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner, live() (+15 more)

### Community 13 - "SoundCue"
Cohesion: 0.06
Nodes (34): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+26 more)

### Community 14 - "src/controller.rs"
Cohesion: 0.05
Nodes (42): SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend, ChatSend, Connect (+34 more)

### Community 15 - "share_audio/linux.rs"
Cohesion: 0.08
Nodes (39): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+31 more)

### Community 16 - "store.rs"
Cohesion: 0.05
Nodes (44): AttachmentMetaDto, DownloadChunkHeader, ServerError, Crypto, InvalidConfig, Io, Net, Protocol (+36 more)

### Community 17 - "SharedFileView"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 18 - "panel.rs"
Cohesion: 0.10
Nodes (32): CacheStats, artist(), build_panel(), cached_track_view(), DRIFT_MS, entry_from_saved(), is_playlist_link(), LIBRARY_COUNT_EVERY (+24 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.05
Nodes (46): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+38 more)

### Community 20 - "BotError"
Cohesion: 0.04
Nodes (68): ART_PX, back(), bar_request(), close(), install(), Local, MusicUi, on_changed() (+60 more)

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (26): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+18 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.07
Nodes (20): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, OPUS_MIN_FRAME_SAMPLES, OpusConfig (+12 more)

### Community 23 - "desktop/src/chat.rs"
Cohesion: 0.04
Nodes (82): App, install(), on_event(), start_event_pump(), load_thumb(), send_with_attachment(), cancel_edit(), ChannelLog (+74 more)

### Community 24 - "ProtocolError"
Cohesion: 0.09
Nodes (24): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+16 more)

### Community 25 - "ControlMessage"
Cohesion: 0.12
Nodes (14): ChannelInfo, PeerInfo, ScreenShareInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS (+6 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.10
Nodes (16): BotAudioMode, MusicStereo, VoiceMono, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), soft_limit_sample(), soft_limit_stereo() (+8 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.06
Nodes (38): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, MAX_OP_POINTS, Rect, SUB (+30 more)

### Community 29 - "bot_panels.rs"
Cohesion: 0.05
Nodes (32): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+24 more)

### Community 30 - ".state"
Cohesion: 0.10
Nodes (11): choose(), FilesUi, range_toggle_and_reverse(), sync_models(), FilesUi, on_snapshot(), open(), Layout (+3 more)

### Community 31 - "BotCommand"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 32 - "video_relay.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 33 - "bot_panels.rs"
Cohesion: 0.11
Nodes (23): BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond, Retract (+15 more)

### Community 34 - "server.rs"
Cohesion: 0.10
Nodes (14): read_video_frame(), write_cbor_frame(), answer(), handle_files_stream(), broadcast_control(), handle_connection(), handle_media_upload_chunked_stream(), handle_video_track_stream() (+6 more)

### Community 35 - "instant"
Cohesion: 0.05
Nodes (27): ActiveLocalShare, ClientController, encoder_config_from_settings(), Camera, list(), open(), pipeline_delivers_rgb_and_stops(), list_screen_sources() (+19 more)

### Community 36 - "DrawOp"
Cohesion: 0.08
Nodes (34): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+26 more)

### Community 37 - "models.rs"
Cohesion: 0.14
Nodes (17): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+9 more)

### Community 38 - "sender.rs"
Cohesion: 0.06
Nodes (31): SHARE_AUDIO_RATE_HZ, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close() (+23 more)

### Community 39 - "ControlMessage"
Cohesion: 0.05
Nodes (40): bot_and_watch_party_control_messages_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelDeleted, ChannelsReordered, ClientAuth, ControlError (+32 more)

### Community 41 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (13): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, MediaPlayerInfo (+5 more)

### Community 42 - "ServerError"
Cohesion: 0.08
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 43 - "PublicKeyBytes"
Cohesion: 0.16
Nodes (14): ChatPost, Mention, ChatMessageDto, PublicKeyBytes, ReplyPreview, handle_media_download_chunked_stream(), ServerStore, mentions() (+6 more)

### Community 44 - "SessionId"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 45 - "mumina-video/src/lib.rs"
Cohesion: 0.06
Nodes (22): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DEFAULT_DPDFNET_MODEL, Denoiser, dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter() (+14 more)

### Community 46 - "AudioEngine"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 48 - "transfers.rs"
Cohesion: 0.07
Nodes (42): on_focus_changed(), on_intent(), open_with_address(), apply_snapshot(), hotkey_warning(), is_connected(), meter_level(), meter_maps_db_range() (+34 more)

### Community 49 - "emoji.rs"
Cohesion: 0.10
Nodes (24): Catalog, change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), EmojiEntry, encode_png(), ensure_anim_timer() (+16 more)

### Community 50 - "instant"
Cohesion: 0.09
Nodes (28): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+20 more)

### Community 51 - "share.rs"
Cohesion: 0.24
Nodes (13): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+5 more)

### Community 52 - "music/window.rs"
Cohesion: 0.13
Nodes (6): DrawGame, Effects, Player, remaining_ms(), WordPick, compact()

### Community 53 - "ProtocolError"
Cohesion: 0.12
Nodes (13): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file(), MusicCache (+5 more)

### Community 54 - "SharedFileView"
Cohesion: 0.09
Nodes (38): History, history_groups_typing(), Local, ViewerState, ARCHIVE, AUDIO, CATEGORIES, counts() (+30 more)

### Community 55 - "media.rs"
Cohesion: 0.08
Nodes (30): MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, MAX_DRAW_OPS_PER_BATCH, MAX_DRAW_WORD_CHARS, MAX_SAVEABLE_WORDS, CHOOSE_TIME, CustomWord, MAX_CUSTOM_WORDS_TOTAL (+22 more)

### Community 56 - "media_transfer.rs"
Cohesion: 0.18
Nodes (4): MusicBotEngine, Origin, Chat, Panel

### Community 57 - "normalizer.rs"
Cohesion: 0.17
Nodes (14): done(), failed(), index(), MusicBotEngine, plural(), MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly() (+6 more)

### Community 58 - "mumina-bot/src/main.rs"
Cohesion: 0.19
Nodes (8): BOT_SAMPLE_RATE_HZ, Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 59 - "ControlMessage"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.10
Nodes (13): format_timestamp(), entry_from_cached(), entry_from_resolved(), ResolvedLinkPlaylist, duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist (+5 more)

### Community 62 - "StreamKind"
Cohesion: 0.20
Nodes (9): StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownloadChunked, MediaThumbnail, MediaUploadChunked (+1 more)

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.18
Nodes (23): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+15 more)

### Community 64 - "draw_select.rs"
Cohesion: 0.09
Nodes (12): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+4 more)

### Community 65 - "ClientError"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 66 - "cues/mod.rs"
Cohesion: 0.18
Nodes (14): all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), ClipBank, CUSTOM_SOUND_DIR, decode(), load_cue_stereo(), load_cue_variant_stereo(), MAX_CUSTOM_SOUND_BYTES, multi_variant_cues_are_distinct_from_each_other() (+6 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 68 - "MusicSource"
Cohesion: 0.11
Nodes (29): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+21 more)

### Community 69 - "deserialize"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 70 - "src/session.rs"
Cohesion: 0.12
Nodes (5): ConnectParams, PendingEditHistoryMap, PendingHistoryMap, PendingPosts, SessionNetworkStats

### Community 71 - "CachedTrack"
Cohesion: 0.14
Nodes (5): CachedTrack, NewCachedTrack, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 72 - "MusicRequest"
Cohesion: 0.06
Nodes (32): is_quick(), MusicRequest, AddToPlaylist, ChannelReleases, ClearQueue, CreatePlaylist, CreatePlaylistFromLink, DeletePlaylist (+24 more)

### Community 73 - "updater.rs"
Cohesion: 0.08
Nodes (33): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+25 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.12
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 75 - "CameraPreview"
Cohesion: 0.16
Nodes (27): SharedFileDto, chat_attachments_are_listed_while_their_message_lives(), check_manage(), duplicate_uploads_with_same_content_are_listed_once(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions(), LIBRARY_EVENT_CAPACITY (+19 more)

### Community 76 - "MusicSource"
Cohesion: 0.14
Nodes (10): After, MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem (+2 more)

### Community 77 - "MdxCapture"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 78 - "MuminaActivity"
Cohesion: 0.11
Nodes (27): UiState, add_pending(), attach_path(), attachment_at(), clear_pending(), find_attachment_by_id(), FULL_H, FULL_W (+19 more)

### Community 79 - "decode_loop"
Cohesion: 0.23
Nodes (8): apply_command(), decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState, seek()

### Community 80 - "MuminaFileProvider.java"
Cohesion: 0.12
Nodes (13): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 81 - "screenshot.rs"
Cohesion: 0.13
Nodes (27): label(), models(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove (+19 more)

### Community 82 - "interactions.rs"
Cohesion: 0.08
Nodes (32): on_read_state(), ChannelReadState, EMOJI_SIDE, EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES, MAX_EMOJI_VIDEO_SOURCE_MS (+24 more)

### Community 83 - "mixer.rs"
Cohesion: 0.05
Nodes (33): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+25 more)

### Community 84 - "CachedTrack"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 85 - "instant"
Cohesion: 0.10
Nodes (24): SlotState, blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged (+16 more)

### Community 86 - "SessionEvent"
Cohesion: 0.10
Nodes (26): SessionEvent, AvatarChanged, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated, ChatMessage, ChatMessageDeleted (+18 more)

### Community 87 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (61): a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), ALPN_PROTOCOL, AVATAR_BYTES, AVATAR_SIDE (+53 more)

### Community 88 - "mumina_camera.cpp"
Cohesion: 0.08
Nodes (18): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, poll_readable(), READ_TIMEOUT (+10 more)

### Community 89 - "media_transfer.rs"
Cohesion: 0.06
Nodes (29): BotPanels, SavedBotSong, SONG_DOWNLOAD_CANCELLED, SongFileInfo, download_to_path_chunked(), hash_file_with_progress(), MAX_RESUME_ATTEMPTS, open_chunked_download_stream() (+21 more)

### Community 90 - "music_bot_e2e.rs"
Cohesion: 0.15
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 91 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.12
Nodes (18): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DRAW_CRITICAL_TIME_MS, DrawGameChange, LocalDrawGame, low_time_cue_does_not_repeat_when_state_refreshes(), state() (+10 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.11
Nodes (18): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+10 more)

### Community 93 - "handle_draw_game_request"
Cohesion: 0.16
Nodes (10): DrawGameSummary, deliver(), event(), handle_draw_game_request(), handle_word_lists_stream(), Outbound, ServerState, spawn_draw_game_ticker() (+2 more)

### Community 94 - "encode_cbor_frame"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 95 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 96 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.11
Nodes (22): SORTS, a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame(), Publish, Updated, Music, clipping_respects_char_boundaries(), frames_cbor_round_trip() (+14 more)

### Community 97 - "DrawTurnEndReason"
Cohesion: 0.17
Nodes (12): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, Phase, Choosing (+4 more)

### Community 98 - "release.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 99 - "Callback"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 100 - "duration"
Cohesion: 0.18
Nodes (10): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+2 more)

### Community 101 - "deserialize"
Cohesion: 0.14
Nodes (16): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone() (+8 more)

### Community 102 - "Callback"
Cohesion: 0.12
Nodes (35): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System (+27 more)

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 104 - "logging.rs"
Cohesion: 0.13
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 105 - "NetError"
Cohesion: 0.09
Nodes (18): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_stream_kind(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen (+10 more)

### Community 106 - "ClientSession"
Cohesion: 0.15
Nodes (4): DrawingSurface, js_round(), DrawingSurface, js_rounding_matches_math_round()

### Community 107 - "music/library.rs"
Cohesion: 0.12
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 108 - "x11.rs"
Cohesion: 0.14
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 109 - "desktop/src/main.rs"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 110 - "format_cert_fingerprint"
Cohesion: 0.14
Nodes (31): DrawGameView, admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads() (+23 more)

### Community 111 - "connect.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 113 - "VoiceSpeaker"
Cohesion: 0.10
Nodes (9): SpeakCmd, Pause, PcmMono, PcmStereo, PlayTrack, Resume, Seek, Stop (+1 more)

### Community 114 - "AudioEngine"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 115 - "componenthandle"
Cohesion: 0.08
Nodes (23): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars() (+15 more)

### Community 117 - "bridge_e2e.rs"
Cohesion: 0.16
Nodes (9): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone(), sine_frame(), temp_client_dir() (+1 more)

### Community 118 - "ordering"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 119 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (19): check_media_compatibility(), decode_still_image_rgba(), DownloadedMedia, guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av() (+11 more)

### Community 120 - "mumina-server/src/watch_party.rs"
Cohesion: 0.09
Nodes (30): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+22 more)

### Community 121 - "VideoPull"
Cohesion: 0.24
Nodes (8): VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded, Encoded

### Community 122 - "src/window.rs"
Cohesion: 0.14
Nodes (8): camera_and_application_sound_selection(), chat_scroll_and_prepend(), chat_social_actions(), draw_tools_stay_reachable(), Headless, message(), mobile_navigation_and_video_actions(), server_emoji_picker()

### Community 124 - "ShareAudioCapture"
Cohesion: 0.14
Nodes (24): package-server-linux, steps, steps, if, name, runs-on, steps, steps (+16 more)

### Community 125 - "artist.rs"
Cohesion: 0.12
Nodes (21): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+13 more)

### Community 126 - "video.rs"
Cohesion: 0.14
Nodes (10): spawn_rgba_watch(), MAX_H, MAX_W, pull_loop(), set_focus(), show_frame(), start_viewer(), sync() (+2 more)

### Community 127 - "windows_dxgi.rs"
Cohesion: 0.12
Nodes (12): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, Cli, Command, HashPassword (+4 more)

### Community 128 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 129 - "share_audio/linux.rs"
Cohesion: 0.09
Nodes (14): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, INTERNAL_SAMPLE_RATE_HZ, SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES (+6 more)

### Community 130 - "ClientEngine"
Cohesion: 0.07
Nodes (20): DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, list_audio_devices(), DiagnosticBundle, DiagnosticBundleInfo (+12 more)

### Community 131 - "model_install.rs"
Cohesion: 0.07
Nodes (35): ControllerEvent, AvatarChanged, BotPanelsChanged, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, DrawGame (+27 more)

### Community 132 - "BotCommand"
Cohesion: 0.15
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 134 - "connect.rs"
Cohesion: 0.19
Nodes (18): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint(), fingerprint_wrapping_preserves_all_digits() (+10 more)

### Community 135 - "settings_ui.rs"
Cohesion: 0.10
Nodes (37): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS (+29 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.16
Nodes (12): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+4 more)

### Community 137 - "VideoError"
Cohesion: 0.08
Nodes (16): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+8 more)

### Community 138 - "systemd.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 139 - "ChatFrame"
Cohesion: 0.06
Nodes (35): chat_and_media_frames_cbor_round_trip(), ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory, EditMessage (+27 more)

### Community 140 - "bot.rs"
Cohesion: 0.08
Nodes (23): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+15 more)

### Community 141 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 142 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 144 - "env"
Cohesion: 0.18
Nodes (18): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+10 more)

### Community 145 - "mumina-bot/src/config.rs"
Cohesion: 0.27
Nodes (4): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget

### Community 146 - "jobs"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 148 - "DrawUi"
Cohesion: 0.06
Nodes (29): DrawUi, FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, DrawUi, HIGHLIGHT (+21 more)

### Community 149 - "ytdlp_channels.rs"
Cohesion: 0.25
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 151 - "sink.rs"
Cohesion: 0.12
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 152 - "mumina_bot_bridge.rs"
Cohesion: 0.11
Nodes (9): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), connect_one() (+1 more)

### Community 153 - "ytdlp_channels.rs"
Cohesion: 0.21
Nodes (21): builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json(), parse_channel_search_json() (+13 more)

### Community 154 - "write_stream_kind"
Cohesion: 0.15
Nodes (6): download_bytes_chunked(), upload_bytes_chunked(), VideoTrackSender, write_stream_kind(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 155 - "env"
Cohesion: 0.27
Nodes (8): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase()

### Community 156 - "stats.rs"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 157 - "pixels.rs"
Cohesion: 0.09
Nodes (19): download_decoded(), budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), composites_full_jpeg_then_tiles() (+11 more)

### Community 158 - "android/mod.rs"
Cohesion: 0.16
Nodes (14): call_void(), call_with_string(), init(), install_apk(), move_to_background(), notify(), on_back(), on_snapshot() (+6 more)

### Community 159 - "share_audio.rs"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 160 - "jvm.rs"
Cohesion: 0.23
Nodes (6): HANDLES, native_back(), native_files_picked(), native_focus_changed(), native_intent(), set_activity()

### Community 162 - "models.rs"
Cohesion: 0.12
Nodes (16): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+8 more)

### Community 164 - "files/cache.rs"
Cohesion: 0.19
Nodes (6): open_path(), app_project_dirs(), channel_name(), open_path_in_os(), string_model(), sync_model()

### Community 165 - "include"
Cohesion: 0.20
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 166 - "media_player/session.rs"
Cohesion: 0.13
Nodes (13): ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, OpenReply, PlayerShared (+5 more)

### Community 167 - "fuzzy.rs"
Cohesion: 0.18
Nodes (11): jobs, package-android, package-bot-linux, verify, name, runs-on, if, name (+3 more)

### Community 168 - "share_audio_tx.rs"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 169 - "share_audio/windows.rs"
Cohesion: 0.19
Nodes (9): SHARE_AUDIO_CHANNELS, ShareAudioCapture, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open() (+1 more)

### Community 170 - "read_cbor_frame"
Cohesion: 0.15
Nodes (8): read_cbor_frame(), generate(), handle_thumbnail_stream(), MAX_CACHED, MAX_SOURCE_BYTES, REQUEST_TIMEOUT, ServerStore, ThumbnailCache

### Community 171 - "fuzzy.rs"
Cohesion: 0.12
Nodes (11): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), VoiceChunk, EXIT_SERVER_NEWER, fuzzy_score_song() (+3 more)

### Community 172 - "hashmap"
Cohesion: 0.11
Nodes (15): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), show_download() (+7 more)

### Community 173 - "UpdateError"
Cohesion: 0.15
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 174 - "v0.1.0-alpha.2.md"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 175 - "VideoSinkHub"
Cohesion: 0.15
Nodes (7): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), SinkState, VideoSink, VideoSinkHub, VideoStreamTelemetry

### Community 176 - "X11ScreenCapturer"
Cohesion: 0.22
Nodes (5): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 177 - "WatchPartyView"
Cohesion: 0.23
Nodes (3): LiveWatchParty, WatchPartyRegistry, WatchPartyView

### Community 178 - "DrawGameRequest"
Cohesion: 0.15
Nodes (13): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+5 more)

### Community 179 - "desktop/src/clipboard.rs"
Cohesion: 0.25
Nodes (6): ClipboardUi, on_window_event(), reader(), receive_drops(), shutdown(), drop_on_surface()

### Community 180 - "ServerStore"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, steps (+4 more)

### Community 181 - "AppRun"
Cohesion: 0.35
Nodes (12): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+4 more)

### Community 183 - "SyncSender"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 184 - "mumina_music_bot.rs"
Cohesion: 0.39
Nodes (4): Cli, main(), pick_channel(), run_session()

### Community 186 - "with_activity"
Cohesion: 0.53
Nodes (5): call_with_bool_string(), call_with_strings(), JniResult, register_natives(), with_activity()

### Community 187 - "call_string"
Cohesion: 0.40
Nodes (4): call_string(), public_dir(), resources_dir(), resource_dirs()

### Community 189 - "music/controller.rs"
Cohesion: 0.09
Nodes (22): Client, MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, PlaybackStatus, Loading (+14 more)

### Community 190 - "MediaPlayerCommand"
Cohesion: 0.40
Nodes (5): MediaPlayerCommand, Pause, Play, Seek, SetVolume

### Community 191 - "tests/media_playback.rs"
Cohesion: 0.29
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 193 - "pick_files"
Cohesion: 0.67
Nodes (3): pick_files(), pick_file(), pick_files()

### Community 196 - "draw_surface/tests.rs"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 197 - "duration"
Cohesion: 0.42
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

### Community 216 - "PasteMask"
Cohesion: 0.13
Nodes (15): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+7 more)

### Community 217 - "desktop/src/lib.rs"
Cohesion: 0.43
Nodes (4): resource_dirs(), run(), run_android(), run_client()

### Community 219 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 241 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (34): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_VOICE_MODE, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+26 more)

### Community 283 - "CueRequest"
Cohesion: 0.16
Nodes (14): ActiveVoice, changing_pack_keeps_active_voices_on_their_original_clips(), cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest, load_cue_random_stereo(), pick_non_repeating_variant() (+6 more)

### Community 284 - "CueRouter"
Cohesion: 0.20
Nodes (3): AudioCueHandle, CueRouter, router_syncs_sound_cues_flag_and_ignores_when_disabled()

### Community 288 - "video_emoji.rs"
Cohesion: 0.24
Nodes (7): CONVERT_TIMEOUT, MAX_VIDEO_EMOJI_SOURCE_BYTES, probe_duration_secs(), ServerStore, split_mjpeg_frames(), splits_concatenated_mjpeg_frames(), transcode_video_emoji()

### Community 289 - "path"
Cohesion: 0.10
Nodes (11): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), save_state(), bad_versions_round_trip_and_cap() (+3 more)

### Community 291 - "duration"
Cohesion: 0.15
Nodes (15): ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt, SharedFilesView, find(), shared_files_library_end_to_end() (+7 more)

### Community 293 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

## Knowledge Gaps
- **707 isolated node(s):** `Canvas`, `Chat`, `Draw`, `State`, `Summary` (+702 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2060 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **87 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `desktop/src/chat.rs` to `draw.rs`, `ClientError`, `super`, `FilesUi`, `connect.rs`, `settings_ui.rs`, `ClientController`, `desktop/src/media.rs`, `env`, `DrawUi`, `BotError`, `stats.rs`, `pixels.rs`, `.state`, `android/mod.rs`, `sound.rs`, `hashmap`, `transfers.rs`, `emoji.rs`, `desktop/src/clipboard.rs`, `share.rs`, `MusicSource`, `attach`, `MusicSource`, `MuminaActivity`, `screenshot.rs`, `interactions.rs`, `logging.rs`, `componenthandle`, `artist.rs`, `video.rs`?**
  _High betweenness centrality (0.067) - this node is a cross-community bridge._
- **Are the 51 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 51 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Canvas`, `Chat`, `Draw` to the rest of the system?**
  _707 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `draw.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06290471785383904 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `ControlMessage` to `ClientError`, `sink.rs`, `ClientController`, `bot.rs`, `mumina-client-core/src/bot_panel.rs`, `share_audio/linux.rs`, `share_audio_rx.rs`, `BotError`, `DrawUi`, `ProtocolError`, `draw_game/engine.rs`, `stats.rs`, `bot_panels.rs`, `screen_share.rs`, `bot_panels.rs`, `server.rs`, `instant`, `sender.rs`, `ControlMessage`, `fuzzy.rs`, `VideoSinkHub`, `WatchPartyView`, `instant`, `music/window.rs`, `media.rs`, `src/session.rs`, `share_audio/mod.rs`, `MuminaFileProvider.java`, `mixer.rs`, `SessionEvent`, `mumina-protocol/src/lib.rs`, `media_transfer.rs`, `mumina-client-core/src/draw_game.rs`, `handle_draw_game_request`, `mumina-protocol/src/bot_panel.rs`, `DrawTurnEndReason`, `deserialize`, `Callback`, `NetError`, `AudioEngine`, `mumina-server/src/watch_party.rs`, `VideoPull`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.10666666666666667 - nodes in this community are weakly interconnected._
- **Why does `ClientSession` connect `ClientError` to `media_player/mod.rs`, `ClientController`, `sink.rs`, `ChatFrame`, `bot.rs`, `mumina-client-core/src/bot_panel.rs`, `mumina_bot_bridge.rs`, `ControlMessage`, `write_stream_kind`, `draw_game/engine.rs`, `sender.rs`, `ControlMessage`, `src/session.rs`, `ServerError`, `VideoSinkHub`, `WatchPartyView`, `ClientController`, `src/session.rs`, `SessionEvent`, `media_transfer.rs`, `music_bot_e2e.rs`, `handle_draw_game_request`, `deserialize`, `NetError`, `bridge_e2e.rs`, `mumina-client-core/src/lib.rs`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._