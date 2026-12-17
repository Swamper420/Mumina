# Graph Report - Mumina  (2026-12-17)

## Corpus Check
- 275 files · ~358,878 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 142 file(s) not represented in the graph (top: .opus 74, .slint 50, (none) 4)
- WARNING: 142 of 588 files seen (24%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7137 nodes · 19052 edges · 287 communities (202 shown, 85 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 814 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `9d8fa9a3`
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
- ControlMessage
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
- NetError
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
- draw.rs
- clipboard_wayland.rs
- handle_draw_game_request
- encode_cbor_frame
- screenshot.rs
- encode_cbor_frame
- receive_drop
- release.rs
- Callback
- duration
- deserialize
- Callback
- draw_game/mod.rs
- logging.rs
- src/session.rs
- ClientSession
- music/library.rs
- x11.rs
- desktop/src/main.rs
- format_cert_fingerprint
- connect.rs
- DelayEstimator
- super
- AudioEngine
- App
- call_void
- bridge_e2e.rs
- ordering
- src/controller.rs
- mumina-server/src/watch_party.rs
- VideoSink
- src/window.rs
- ShareAudioCapture
- steps
- ordering
- windows_dxgi.rs
- MffEncoder
- music/controller.rs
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
- bot.rs
- jobs
- model_install.rs
- DrawUi
- ytdlp_channels.rs
- sink.rs
- mumina_bot_bridge.rs
- find_model
- DecodedPixelFormat
- check_pinned_deps.py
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
- write_cbor_frame
- hotkeys/windows.rs
- desktop/src/music/mod.rs
- UpdateError
- v0.1.0-alpha.2.md
- VideoSinkHub
- Bundle
- WatchPartyView
- delivery.rs
- protocol.rs
- ServerStore
- AppRun
- ClientController
- SyncSender
- mumina-bot/src/music/mod.rs
- .drop_party_player_outside
- with_activity
- PasteMask
- Action
- thumb.rs
- collaboration/draw_game.rs
- WatchPartyQueueRequest
- call_void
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
- draw_mask.rs
- desktop/src/lib.rs
- CameraPreview.java
- tests/signature.rs
- PlayerShared
- MediaPlayerOptions
- mumina-client-core/src/lib.rs
- CueRequest
- video_emoji.rs
- mumina-update/src/state.rs
- duration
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
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `sync_pending_bar()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-bot/src/music/ytdlp.rs -> crates/mumina-bot/src/music/ytdlp_channels.rs -> crates/mumina-bot/src/music/ytdlp.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/media_output.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`

## Communities (287 total, 85 thin omitted)

### Community 0 - "draw.rs"
Cohesion: 0.04
Nodes (37): W, attach(), back(), invite(), leave(), mark_invited(), on_snapshot(), open_game() (+29 more)

### Community 1 - ".state"
Cohesion: 0.08
Nodes (42): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release() (+34 more)

### Community 2 - "ClientError"
Cohesion: 0.03
Nodes (36): SavedBotSong, ChatHistoryPageView, ClientController, ClientController, ClientController, ClientController, manual_ptt_edges_and_rebinding_cannot_latch_the_microphone(), ClientError (+28 more)

### Community 3 - "super"
Cohesion: 0.12
Nodes (7): ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin, sync()

### Community 4 - "capture/linux.rs"
Cohesion: 0.06
Nodes (35): BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel, Rejected (+27 more)

### Community 5 - "FilesUi"
Cohesion: 0.08
Nodes (46): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+38 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 7 - "panel.rs"
Cohesion: 0.05
Nodes (36): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+28 more)

### Community 8 - "sink.rs"
Cohesion: 0.09
Nodes (22): DecodedFrame, DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_EMPTY (+14 more)

### Community 9 - "ClientController"
Cohesion: 0.07
Nodes (25): to_chat_message_view(), audio_config(), audio_restart_restores_voice_route_without_reviving_old_sender(), ClientSnapshot, ControllerEvent, AvatarChanged, BotPanelsChanged, ChatError (+17 more)

### Community 10 - "desktop/src/media.rs"
Cohesion: 0.10
Nodes (25): clock(), close_all(), close_player(), control(), install(), join_party(), leave_party(), MediaUi (+17 more)

### Community 11 - "transfers.rs"
Cohesion: 0.07
Nodes (31): channels_are_bound_and_controls_independent(), command(), display(), download(), enqueue(), Item, Job, Download (+23 more)

### Community 12 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.07
Nodes (27): empty_text(), BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner (+19 more)

### Community 13 - "SoundCue"
Cohesion: 0.05
Nodes (40): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+32 more)

### Community 14 - "src/controller.rs"
Cohesion: 0.04
Nodes (44): SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend, ChatSend, Connect (+36 more)

### Community 15 - "share_audio/linux.rs"
Cohesion: 0.06
Nodes (48): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+40 more)

### Community 16 - "store.rs"
Cohesion: 0.07
Nodes (33): BridgeAttachment, AttachmentMetaDto, normalize_chunk_size_clamps_and_aligns(), normalize_transfer_chunk_bytes(), AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord, cleanup_blob_if_unreferenced(), commit_new_blob_and_attachment() (+25 more)

### Community 17 - "SharedFileView"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 18 - "panel.rs"
Cohesion: 0.06
Nodes (48): queue_rows(), queue_rows_mark_the_current_song(), status_code(), artist(), build_panel(), cached_track_view(), DRIFT_MS, entry_from_saved() (+40 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.07
Nodes (35): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+27 more)

### Community 20 - "music/window.rs"
Cohesion: 0.05
Nodes (48): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), attach() (+40 more)

### Community 21 - "hotkeys/linux.rs"
Cohesion: 0.17
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 22 - "bridge/mod.rs"
Cohesion: 0.07
Nodes (20): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, OPUS_MIN_FRAME_SAMPLES, OpusConfig (+12 more)

### Community 23 - "desktop/src/chat.rs"
Cohesion: 0.05
Nodes (68): cancel_edit(), ChannelLog, ChatState, ensure_typing_expiry_timer(), fetch_page(), GROUP_MS, latest(), newer() (+60 more)

### Community 24 - "ProtocolError"
Cohesion: 0.08
Nodes (25): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind (+17 more)

### Community 25 - "ControlMessage"
Cohesion: 0.08
Nodes (17): BridgeChannel, BridgePeer, DrawGameSummary, ChannelInfo, PeerInfo, ScreenShareInfo, ActiveSession, ChannelRemoval (+9 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.05
Nodes (29): BotAudioMode, MusicStereo, VoiceMono, ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES (+21 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (11): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, tls_crypto_provider(), tofu_probe_policy_captures_observed_fingerprint() (+3 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.08
Nodes (32): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, canvas_refuses_points_past_the_cap(), CanvasReject, Full (+24 more)

### Community 29 - "bot_panels.rs"
Cohesion: 0.05
Nodes (31): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+23 more)

### Community 30 - ".state"
Cohesion: 0.12
Nodes (8): choose(), FilesUi, range_toggle_and_reverse(), sync_models(), FilesUi, detach(), open(), save()

### Community 31 - "BotCommand"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 32 - "video_relay.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 33 - "bot_panels.rs"
Cohesion: 0.11
Nodes (25): BotPanelFrame, Error, Incoming, Publish, Removed, Reply, Request, Respond (+17 more)

### Community 34 - "server.rs"
Cohesion: 0.11
Nodes (14): read_stream_kind(), read_video_frame(), broadcast_control(), handle_connection(), handle_media_download_chunked_stream(), handle_media_upload_chunked_stream(), handle_video_track_stream(), is_video_restart() (+6 more)

### Community 35 - "instant"
Cohesion: 0.05
Nodes (24): ActiveLocalShare, ClientController, Camera, list(), open(), pipeline_delivers_rgb_and_stops(), open_screen_capturer(), ScreenCapturer (+16 more)

### Community 36 - "DrawOp"
Cohesion: 0.08
Nodes (38): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+30 more)

### Community 37 - "models.rs"
Cohesion: 0.12
Nodes (12): default_model_manifest(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, SharedFilesHandle, to_view(), install_from_file_rejects_wrong_bundled_weights() (+4 more)

### Community 38 - "sender.rs"
Cohesion: 0.05
Nodes (34): SHARE_AUDIO_RATE_HZ, ShareAudioCapture, encoder_config_from_settings(), abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK (+26 more)

### Community 39 - "ControlMessage"
Cohesion: 0.05
Nodes (40): bot_and_watch_party_control_messages_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelDeleted, ChannelsReordered, ClientAuth, ControlError (+32 more)

### Community 41 - "media_player/mod.rs"
Cohesion: 0.10
Nodes (12): ClientController, MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub (+4 more)

### Community 42 - "ServerError"
Cohesion: 0.08
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 43 - "ServerError"
Cohesion: 0.07
Nodes (31): ChatPost, ChatMessageDto, HistoryQuery, After, Around, Pinned, Search, ReplyPreview (+23 more)

### Community 44 - "SessionId"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 45 - "mumina-video/src/lib.rs"
Cohesion: 0.06
Nodes (31): build_denoiser(), bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DEFAULT_DPDFNET_MODEL, DenoiserStatus, Bypassed (+23 more)

### Community 46 - "AudioEngine"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 48 - "transfers.rs"
Cohesion: 0.11
Nodes (30): on_focus_changed(), drop_files(), ensure_unzoomed(), GetCursorPos(), hwnd(), in_ptt_channel(), install(), install_native_events() (+22 more)

### Community 49 - "emoji.rs"
Cohesion: 0.10
Nodes (23): Catalog, change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), EmojiEntry, encode_png(), ensure_anim_timer() (+15 more)

### Community 50 - "instant"
Cohesion: 0.09
Nodes (29): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+21 more)

### Community 51 - "src/view.rs"
Cohesion: 0.12
Nodes (25): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+17 more)

### Community 52 - "music/window.rs"
Cohesion: 0.14
Nodes (8): SessionId, CustomWord, DrawGame, Effects, Player, remaining_ms(), WordPick, builtin_words()

### Community 53 - "ProtocolError"
Cohesion: 0.10
Nodes (14): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns(), move_file(), MusicCache (+6 more)

### Community 54 - "SharedFileView"
Cohesion: 0.09
Nodes (38): History, history_groups_typing(), Local, ViewerState, ARCHIVE, AUDIO, CATEGORIES, counts() (+30 more)

### Community 55 - "media.rs"
Cohesion: 0.07
Nodes (37): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS (+29 more)

### Community 56 - "media_transfer.rs"
Cohesion: 0.18
Nodes (5): is_slow(), MusicBotEngine, Origin, Chat, Panel

### Community 57 - "normalizer.rs"
Cohesion: 0.16
Nodes (15): done(), failed(), is_quick(), MusicBotEngine, plural(), MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly() (+7 more)

### Community 58 - "mumina-bot/src/main.rs"
Cohesion: 0.20
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 59 - "ControlMessage"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.11
Nodes (14): format_timestamp(), duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), PlaybackStatus, Loading, Paused, Playing (+6 more)

### Community 62 - "StreamKind"
Cohesion: 0.20
Nodes (9): StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownloadChunked, MediaThumbnail, MediaUploadChunked (+1 more)

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.12
Nodes (33): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+25 more)

### Community 64 - "draw_select.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 65 - "ClientError"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 66 - "NetError"
Cohesion: 0.10
Nodes (19): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, NetError (+11 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.11
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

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
Nodes (6): probe_file_duration_ms(), CachedTrack, safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 72 - "MusicRequest"
Cohesion: 0.05
Nodes (37): SORTS, MusicLibrarySort, Added, MostPlayed, Recent, Title, MusicRequest, AddToPlaylist (+29 more)

### Community 73 - "updater.rs"
Cohesion: 0.08
Nodes (32): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+24 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.12
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 75 - "CameraPreview"
Cohesion: 0.15
Nodes (26): SharedFileDto, chat_attachments_are_listed_while_their_message_lives(), check_manage(), duplicate_uploads_with_same_content_are_listed_once(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions(), LIBRARY_EVENT_CAPACITY (+18 more)

### Community 76 - "MusicSource"
Cohesion: 0.14
Nodes (10): After, MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem (+2 more)

### Community 77 - "MdxCapture"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 78 - "MuminaActivity"
Cohesion: 0.11
Nodes (29): UiState, add_pending(), attach_path(), attachment_at(), clear_pending(), download_decoded(), find_attachment_by_id(), FULL_H (+21 more)

### Community 79 - "decode_loop"
Cohesion: 0.24
Nodes (9): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+1 more)

### Community 80 - "MuminaFileProvider.java"
Cohesion: 0.11
Nodes (12): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+4 more)

### Community 81 - "screenshot.rs"
Cohesion: 0.14
Nodes (29): label(), WordLists, chat_event(), map_event(), DrawWordListDraft, DrawWordListRequest, Edit, List (+21 more)

### Community 82 - "interactions.rs"
Cohesion: 0.09
Nodes (30): on_read_state(), ChannelReadState, EMOJI_SIDE, EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES, MAX_EMOJI_VIDEO_SOURCE_MS (+22 more)

### Community 83 - "mixer.rs"
Cohesion: 0.05
Nodes (33): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+25 more)

### Community 84 - "CachedTrack"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 85 - "instant"
Cohesion: 0.09
Nodes (21): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+13 more)

### Community 86 - "SessionEvent"
Cohesion: 0.10
Nodes (25): SessionEvent, AvatarChanged, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated, ChatMessage, ChatMessageDeleted (+17 more)

### Community 87 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (46): DownloadedMedia, MAX_RESUME_ATTEMPTS, probe_details(), STREAM_BLOCK_BYTES, STREAM_CACHE_BLOCKS, ALPN_PROTOCOL, AVATAR_BYTES, AVATAR_SIDE (+38 more)

### Community 88 - "mumina_camera.cpp"
Cohesion: 0.10
Nodes (9): MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, Shared, State, surface_id() (+1 more)

### Community 89 - "media_transfer.rs"
Cohesion: 0.11
Nodes (18): download_to_path_chunked(), hash_file_with_progress(), open_chunked_download_stream(), RateLimiter, read_exact_from_recv(), read_exact_throttled(), read_range_chunks(), RemoteMediaReader (+10 more)

### Community 90 - "music_bot_e2e.rs"
Cohesion: 0.15
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 91 - "draw.rs"
Cohesion: 0.05
Nodes (42): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, MAX_DIAMETER_PX, age_phase(), canvas_follows_turns_and_view_ages_timers() (+34 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.09
Nodes (19): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+11 more)

### Community 93 - "handle_draw_game_request"
Cohesion: 0.10
Nodes (24): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+16 more)

### Community 94 - "encode_cbor_frame"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 95 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 96 - "encode_cbor_frame"
Cohesion: 0.12
Nodes (26): a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame(), Music, frames_cbor_round_trip(), round_trip(), thumbnails_are_cbor_byte_strings(), track(), a_full_listing_page_fits_in_one_frame() (+18 more)

### Community 97 - "receive_drop"
Cohesion: 0.15
Nodes (9): Dropped, is_would_block(), poll_readable(), read_with_timeout(), Reader, receive_drop(), run(), setup() (+1 more)

### Community 98 - "release.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 99 - "Callback"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 100 - "duration"
Cohesion: 0.11
Nodes (14): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, INTERNAL_SAMPLE_RATE_HZ, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact() (+6 more)

### Community 101 - "deserialize"
Cohesion: 0.13
Nodes (21): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerCommand, Pause, Play, Seek (+13 more)

### Community 102 - "Callback"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 104 - "logging.rs"
Cohesion: 0.14
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 105 - "src/session.rs"
Cohesion: 0.07
Nodes (15): PendingEditHistoryMap, PendingHistoryMap, PendingPosts, SessionNetworkStats, VideoTrackSender, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint() (+7 more)

### Community 106 - "ClientSession"
Cohesion: 0.16
Nodes (3): DrawingSurface, DrawingSurface, Rect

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
Cohesion: 0.12
Nodes (31): parses_plain_hosts_and_invites(), ConnectResult, Connected, TofuMismatch, TofuPrompt, parse_invite_uri(), admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence() (+23 more)

### Community 111 - "connect.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 113 - "super"
Cohesion: 0.11
Nodes (10): wire(), wire_window(), CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification() (+2 more)

### Community 114 - "AudioEngine"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 115 - "App"
Cohesion: 0.05
Nodes (51): App, install(), on_event(), start_event_pump(), on_updated(), on_window_event(), reader(), receive_drops() (+43 more)

### Community 116 - "call_void"
Cohesion: 0.24
Nodes (4): Bridge, parse_lenses(), call_string(), public_dir()

### Community 117 - "bridge_e2e.rs"
Cohesion: 0.12
Nodes (10): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone(), ConnectParams, sine_frame() (+2 more)

### Community 118 - "ordering"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 119 - "src/controller.rs"
Cohesion: 0.06
Nodes (36): LiveAudioParams, check_media_compatibility(), decode_still_image_rgba(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av() (+28 more)

### Community 120 - "mumina-server/src/watch_party.rs"
Cohesion: 0.13
Nodes (22): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+14 more)

### Community 121 - "VideoSink"
Cohesion: 0.25
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 122 - "src/window.rs"
Cohesion: 0.13
Nodes (8): camera_and_application_sound_selection(), chat_scroll_and_prepend(), chat_social_actions(), draw_tools_stay_reachable(), Headless, message(), mobile_navigation_and_video_actions(), server_emoji_picker()

### Community 124 - "ShareAudioCapture"
Cohesion: 0.14
Nodes (24): package-server-linux, steps, steps, if, name, runs-on, steps, steps (+16 more)

### Community 125 - "steps"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, jobs, cargo-audit, name, on, pull_request (+13 more)

### Community 126 - "ordering"
Cohesion: 0.16
Nodes (9): create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend (+1 more)

### Community 127 - "windows_dxgi.rs"
Cohesion: 0.10
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 128 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 129 - "music/controller.rs"
Cohesion: 0.16
Nodes (7): entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, QUEUE_PAGE_SIZE, ResolvedLinkPlaylist, TrackEntry, PreviewThumbCache

### Community 130 - "ClientEngine"
Cohesion: 0.11
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 131 - "model_install.rs"
Cohesion: 0.19
Nodes (15): after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet() (+7 more)

### Community 132 - "BotCommand"
Cohesion: 0.17
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 134 - "connect.rs"
Cohesion: 0.17
Nodes (18): on_intent(), addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint() (+10 more)

### Community 135 - "settings_ui.rs"
Cohesion: 0.18
Nodes (20): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS (+12 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.16
Nodes (12): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+4 more)

### Community 137 - "VideoError"
Cohesion: 0.07
Nodes (18): FallbackCapturer, H264EncoderConfig, H264Decoder, H264Encoder, REASON, CapturedFrame, VideoError, Cancelled (+10 more)

### Community 138 - "systemd.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 139 - "ChatFrame"
Cohesion: 0.07
Nodes (31): Mention, chat_and_media_frames_cbor_round_trip(), ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory (+23 more)

### Community 140 - "bot.rs"
Cohesion: 0.07
Nodes (20): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+12 more)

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
Cohesion: 0.12
Nodes (7): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, BotConfig, known_servers_round_trip(), KnownServers, ServerTarget

### Community 146 - "jobs"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 148 - "DrawUi"
Cohesion: 0.09
Nodes (13): DrawUi, DrawUi, HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands(), lasso_loop_closes_and_highlight_follows_the_mask() (+5 more)

### Community 149 - "ytdlp_channels.rs"
Cohesion: 0.28
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 151 - "sink.rs"
Cohesion: 0.11
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 152 - "mumina_bot_bridge.rs"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 153 - "find_model"
Cohesion: 0.21
Nodes (7): find_model(), android_system_roots(), ModelInstallStatus, ModelManager, controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 154 - "DecodedPixelFormat"
Cohesion: 0.18
Nodes (7): MediaPlayerInfo, MediaPlayerOptions, poisoned(), spawn_bytes(), DecodedPixelFormat, I420, Rgba

### Community 155 - "check_pinned_deps.py"
Cohesion: 0.10
Nodes (30): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase() (+22 more)

### Community 156 - "stats.rs"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 157 - "pixels.rs"
Cohesion: 0.06
Nodes (28): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles() (+20 more)

### Community 158 - "android/mod.rs"
Cohesion: 0.15
Nodes (14): call_with_string(), init(), install_apk(), move_to_background(), notify(), on_back(), on_snapshot(), open_path() (+6 more)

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
Cohesion: 0.23
Nodes (4): app_project_dirs(), channel_name(), string_model(), sync_model()

### Community 165 - "include"
Cohesion: 0.21
Nodes (6): VERSION_FILE, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 166 - "media_player/session.rs"
Cohesion: 0.13
Nodes (14): ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, open_audio(), OpenReply (+6 more)

### Community 167 - "fuzzy.rs"
Cohesion: 0.18
Nodes (11): jobs, package-android, package-bot-linux, verify, name, runs-on, if, name (+3 more)

### Community 168 - "share_audio_tx.rs"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 169 - "share_audio/windows.rs"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 170 - "write_cbor_frame"
Cohesion: 0.08
Nodes (15): download_bytes_chunked(), upload_bytes_chunked(), read_cbor_frame(), write_cbor_frame(), write_stream_kind(), handle_word_lists_stream(), answer(), handle_files_stream() (+7 more)

### Community 171 - "hotkeys/windows.rs"
Cohesion: 0.30
Nodes (4): create_windows_backend(), GetAsyncKeyState(), keybind_to_vk(), Win32HotkeyBackend

### Community 172 - "desktop/src/music/mod.rs"
Cohesion: 0.08
Nodes (33): ART_PX, back(), bar_request(), close(), install(), Local, MusicUi, on_changed() (+25 more)

### Community 173 - "UpdateError"
Cohesion: 0.15
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 174 - "v0.1.0-alpha.2.md"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 175 - "VideoSinkHub"
Cohesion: 0.17
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 176 - "Bundle"
Cohesion: 0.20
Nodes (6): Bundle, .ALL, Bot, Server, bundle_relative(), extract()

### Community 177 - "WatchPartyView"
Cohesion: 0.21
Nodes (3): LiveWatchParty, WatchPartyRegistry, WatchPartyView

### Community 178 - "delivery.rs"
Cohesion: 0.38
Nodes (8): Delivery, install(), Outgoing, prepare(), remember(), submit(), sync(), take_failed()

### Community 179 - "protocol.rs"
Cohesion: 0.27
Nodes (6): BRIDGE_PROTOCOL_VERSION, decode_pcm_s16le_b64(), encode_pcm_s16le_b64(), pcm_decode_rejects_bad_input(), pcm_encode_clips_out_of_range_samples(), pcm_roundtrip_is_exact_for_16_bit_values()

### Community 180 - "ServerStore"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, steps (+4 more)

### Community 181 - "AppRun"
Cohesion: 0.35
Nodes (12): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+4 more)

### Community 183 - "SyncSender"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 184 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.23
Nodes (7): Cli, main(), pick_channel(), run_session(), MusicBotCore, MusicEngineConfig, PlaybackState

### Community 186 - "with_activity"
Cohesion: 0.53
Nodes (5): call_with_bool_string(), call_with_strings(), JniResult, register_natives(), with_activity()

### Community 188 - "Action"
Cohesion: 0.25
Nodes (5): Action, Clear, Fill, Paste, Stroke

### Community 189 - "thumb.rs"
Cohesion: 0.12
Nodes (18): Client, decode_and_scale_to_jpeg(), fetch_preview_thumbnail(), MAX_PASSTHROUGH_BYTES, MAX_PREVIEW_DOWNLOAD_BYTES, MAX_PREVIEW_ENTRIES, MAX_THUMBNAIL_PX, PREVIEW_FETCH_TIMEOUT (+10 more)

### Community 190 - "collaboration/draw_game.rs"
Cohesion: 0.54
Nodes (6): DrawGameView, controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 191 - "WatchPartyQueueRequest"
Cohesion: 0.25
Nodes (8): WatchPartyQueueRequest, Add, Advance, Clear, Move, PlayNow, Remove, Viewer

### Community 193 - "call_void"
Cohesion: 0.29
Nodes (5): call_void(), pick_files(), set_immersive(), pick_file(), pick_files()

### Community 196 - "draw_surface/tests.rs"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 197 - "duration"
Cohesion: 0.38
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
Cohesion: 0.29
Nodes (9): js_round(), cut_rotate_and_resize_are_one_replayable_action(), js_rounding_matches_math_round(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke(), strokes_fill_and_undo_follow_protocol_rules() (+1 more)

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

### Community 217 - "desktop/src/lib.rs"
Cohesion: 0.31
Nodes (6): resources_dir(), resource_dirs(), resource_dirs(), run(), run_android(), run_client()

### Community 219 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 241 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (36): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_VOICE_MODE, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+28 more)

### Community 283 - "CueRequest"
Cohesion: 0.10
Nodes (28): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+20 more)

### Community 288 - "video_emoji.rs"
Cohesion: 0.24
Nodes (7): CONVERT_TIMEOUT, MAX_VIDEO_EMOJI_SOURCE_BYTES, probe_duration_secs(), ServerStore, split_mjpeg_frames(), splits_concatenated_mjpeg_frames(), transcode_video_emoji()

### Community 289 - "mumina-update/src/state.rs"
Cohesion: 0.19
Nodes (6): Result, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE, UpdateState

### Community 291 - "duration"
Cohesion: 0.17
Nodes (8): SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir(), wait_for(), temp_dir(), identity_export_import_persists_and_rejects_invalid(), temp_dir()

### Community 293 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

## Knowledge Gaps
- **707 isolated node(s):** `Chat`, `Close`, `Correct`, `Error`, `Guess` (+702 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2093 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **85 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `ClientError` to `ClientController`, `VideoError`, `ChatFrame`, `bot.rs`, `mumina-client-core/src/bot_panel.rs`, `store.rs`, `bot.rs`, `share_audio_rx.rs`, `desktop/src/chat.rs`, `ProtocolError`, `ControlMessage`, `screen_share.rs`, `server.rs`, `models.rs`, `sender.rs`, `ControlMessage`, `src/session.rs`, `write_cbor_frame`, `ServerError`, `desktop/src/music/mod.rs`, `VideoSinkHub`, `WatchPartyView`, `protocol.rs`, `SharedFileView`, `ClientController`, `mumina-bot/src/music/mod.rs`, `.drop_party_player_outside`, `CameraPreview`, `interactions.rs`, `instant`, `SessionEvent`, `mumina-protocol/src/lib.rs`, `media_transfer.rs`, `draw.rs`, `handle_draw_game_request`, `encode_cbor_frame`, `deserialize`, `src/session.rs`, `src/controller.rs`, `mumina-server/src/watch_party.rs`?**
  _High betweenness centrality (0.072) - this node is a cross-community bridge._
- **Are the 51 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 51 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Chat`, `Close`, `Correct` to the rest of the system?**
  _707 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `draw.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.04426559356136821 - nodes in this community are weakly interconnected._
- **Why does `App` connect `App` to `draw.rs`, `ClientError`, `super`, `FilesUi`, `connect.rs`, `desktop/src/media.rs`, `transfers.rs`, `mumina-client-core/src/bot_panel.rs`, `env`, `DrawUi`, `music/window.rs`, `desktop/src/chat.rs`, `stats.rs`, `pixels.rs`, `.state`, `android/mod.rs`, `duration`, `desktop/src/music/mod.rs`, `transfers.rs`, `emoji.rs`, `delivery.rs`, `src/view.rs`, `MusicSource`, `attach`, `MusicSource`, `MuminaActivity`, `screenshot.rs`, `interactions.rs`, `draw.rs`, `logging.rs`, `super`?**
  _High betweenness centrality (0.072) - this node is a cross-community bridge._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.07684210526315789 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `music/window.rs` to `ClientError`, `sink.rs`, `ClientController`, `bot.rs`, `mumina-client-core/src/bot_panel.rs`, `share_audio/linux.rs`, `bot.rs`, `panel.rs`, `share_audio_rx.rs`, `ProtocolError`, `ControlMessage`, `draw_game/engine.rs`, `stats.rs`, `bot_panels.rs`, `screen_share.rs`, `bot_panels.rs`, `server.rs`, `instant`, `sender.rs`, `ControlMessage`, `desktop/src/music/mod.rs`, `VideoSinkHub`, `WatchPartyView`, `protocol.rs`, `media.rs`, `share_audio/mod.rs`, `MuminaFileProvider.java`, `screenshot.rs`, `mixer.rs`, `SessionEvent`, `mumina-protocol/src/lib.rs`, `draw.rs`, `handle_draw_game_request`, `deserialize`, `Callback`, `src/session.rs`, `AudioEngine`, `src/controller.rs`, `mumina-server/src/watch_party.rs`, `VideoSink`?**
  _High betweenness centrality (0.069) - this node is a cross-community bridge._