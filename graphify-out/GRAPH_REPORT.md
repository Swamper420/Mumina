# Graph Report - Mumina  (2026-12-16)

## Corpus Check
- 272 files · ~356,036 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 142 file(s) not represented in the graph (top: .opus 74, .slint 50, (none) 4)
- WARNING: 142 of 583 files seen (24%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7088 nodes · 18880 edges · 278 communities (198 shown, 80 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 827 edges (avg confidence: 0.79)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `4eff69f9`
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
- FilesUi
- mumina-client-core/src/bot_panel.rs
- SoundCue
- src/controller.rs
- ClientError
- store.rs
- SharedFileView
- mumina-protocol/src/bot_panel.rs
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
- diagnostics.rs
- video_relay.rs
- bot_panels.rs
- server.rs
- instant
- DrawOp
- models.rs
- sender.rs
- mumina-client-core/src/lib.rs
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
- App
- VideoError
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
- VideoSinkHub
- CachedTrack
- instant
- SessionEvent
- mumina-protocol/src/lib.rs
- mumina_camera.cpp
- media_transfer.rs
- music_bot_e2e.rs
- draw.rs
- clipboard_wayland.rs
- links.rs
- encode_cbor_frame
- ActiveLocalShare
- draw/view.rs
- ytdlp_channels.rs
- release.rs
- TransferControl
- duration
- deserialize
- Callback
- draw_game/mod.rs
- logging.rs
- framing.rs
- ClientSession
- music/library.rs
- x11.rs
- desktop/src/main.rs
- format_cert_fingerprint
- connect.rs
- DelayEstimator
- attach.rs
- build_tofu_client_config_with_options
- .social_db
- call_void
- android/mod.rs
- ordering
- phone_camera.rs
- mumina-server/src/watch_party.rs
- NetError
- src/window.rs
- chat_and_media.rs
- ShareAudioCapture
- share_audio/linux.rs
- windows_dxgi.rs
- tests/install.rs
- share_audio/mod.rs
- ClientEngine
- model_install.rs
- BotCommand
- mumina-protocol/src/lib.rs
- connect.rs
- settings_ui.rs
- media_player/mod.rs
- write_stream_kind
- systemd.rs
- ChatFrame
- bot.rs
- MediaPlayerInfo
- mumina-client-core/src/watch_party.rs
- env
- .start_screen_share
- jobs
- model_install.rs
- draw.rs
- ytdlp_channels.rs
- sink.rs
- mumina_bot_bridge.rs
- shared_files.rs
- Bundle
- env
- stats.rs
- TofuProbePolicy
- android/mod.rs
- share_audio.rs
- jvm.rs
- NetError
- models.rs
- advanced_settings_telemetry.rs
- files/cache.rs
- include
- draw_mask.rs
- fuzzy.rs
- share_audio_tx.rs
- PlayerShared
- X11ScreenCapturer
- fuzzy.rs
- mumina-bot/src/music/mod.rs
- video.rs
- v0.1.0-alpha.2.md
- VideoFrame
- Target
- Tool
- .drop_party_player_outside
- path
- ServerStore
- AppRun
- ClientController
- SyncSender
- screen_share_audio.rs
- DecodedPixelFormat
- music/controller.rs
- delivery.rs
- tests/media_playback.rs
- draw_surface/tests.rs
- duration
- settings_ui.rs
- AudioDeviceInventory
- attach
- AtomicI32
- desktop/build.rs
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
- format_cert_fingerprint
- duration
- ClientSettings
- Reader
- handle_chat_stream

## God Nodes (most connected - your core abstractions)
1. `App` - 382 edges
2. `ClientError` - 246 edges
3. `SessionId` - 210 edges
4. `ChannelId` - 169 edges
5. `BotError` - 151 edges
6. `ClientSession` - 145 edges
7. `ClientController` - 130 edges
8. `ServerError` - 118 edges
9. `ControlMessage` - 94 edges
10. `ClientSnapshot` - 91 edges

## Surprising Connections (you probably didn't know these)
- `sync_pending_bar()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs
- `channel_name()` --references--> `ClientSnapshot`  [EXTRACTED]
  apps/desktop/src/ui_util.rs → crates/mumina-client-core/src/controller.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-protocol/src/chat.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/chat.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`

## Communities (278 total, 80 thin omitted)

### Community 0 - "draw.rs"
Cohesion: 0.05
Nodes (23): FLUSH_MS, MAX_CHAT, PAINT_MS, PALETTE, W, detach(), invite(), mark_invited() (+15 more)

### Community 1 - ".state"
Cohesion: 0.11
Nodes (19): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_search_results_json(), parse_single_track_json() (+11 more)

### Community 2 - "ClientError"
Cohesion: 0.04
Nodes (29): ChatHistoryPageView, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel (+21 more)

### Community 3 - "super"
Cohesion: 0.12
Nodes (7): ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin, sync()

### Community 4 - "capture/linux.rs"
Cohesion: 0.06
Nodes (35): BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel, Rejected (+27 more)

### Community 5 - "FilesUi"
Cohesion: 0.06
Nodes (63): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+55 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 7 - "panel.rs"
Cohesion: 0.05
Nodes (36): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+28 more)

### Community 8 - "sink.rs"
Cohesion: 0.13
Nodes (18): DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN (+10 more)

### Community 9 - "ClientController"
Cohesion: 0.05
Nodes (41): peer_row(), tree_rows(), LiveAudioParams, to_chat_message_view(), audio_config(), audio_restart_restores_voice_route_without_reviving_old_sender(), ClientController, ClientSnapshot (+33 more)

### Community 10 - "desktop/src/media.rs"
Cohesion: 0.08
Nodes (33): Local, apply_status(), seek(), seek_relative(), start_pump(), ViewerState, clock(), close_all() (+25 more)

### Community 11 - "FilesUi"
Cohesion: 0.09
Nodes (34): ART_PX, bar_request(), install(), Local, MusicUi, on_changed(), on_snapshot(), parse_thumb_id() (+26 more)

### Community 12 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.10
Nodes (16): BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner, live() (+8 more)

### Community 13 - "SoundCue"
Cohesion: 0.06
Nodes (33): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+25 more)

### Community 14 - "src/controller.rs"
Cohesion: 0.04
Nodes (46): cue_for_id(), wire(), SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend (+38 more)

### Community 15 - "ClientError"
Cohesion: 0.03
Nodes (12): EncodedVoiceFrame, ClientSession, ConnectParams, PendingEditHistoryMap, PendingHistoryMap, PendingPosts, SessionNetworkStats, VideoTrackSender (+4 more)

### Community 16 - "store.rs"
Cohesion: 0.06
Nodes (34): ChunkUploadAck, Accepted, Err, DownloadChunkHeader, normalize_chunk_size_clamps_and_aligns(), normalize_transfer_chunk_bytes(), AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord (+26 more)

### Community 17 - "SharedFileView"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 18 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.11
Nodes (25): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+17 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.05
Nodes (46): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+38 more)

### Community 20 - "BotError"
Cohesion: 0.05
Nodes (47): finish(), next(), show(), back(), update_timer(), channel_name(), empty_text(), GEN_HISTORY (+39 more)

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (26): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+18 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 23 - "desktop/src/chat.rs"
Cohesion: 0.04
Nodes (80): has_pending(), cancel_edit(), ChannelLog, ChatState, ensure_typing_expiry_timer(), fetch_page(), GROUP_MS, latest() (+72 more)

### Community 24 - "ProtocolError"
Cohesion: 0.08
Nodes (25): VideoStreamTelemetry, decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind (+17 more)

### Community 25 - "ControlMessage"
Cohesion: 0.05
Nodes (50): DrawGameSummary, ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ChannelsReordered, ClientAuth (+42 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.06
Nodes (26): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), soft_limit_sample(), soft_limit_stereo() (+18 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.10
Nodes (6): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, TofuCertVerifier

### Community 28 - "screen_share.rs"
Cohesion: 0.06
Nodes (39): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, MAX_DIAMETER_PX, MAX_OP_POINTS, sanitize_op() (+31 more)

### Community 29 - "bot_panels.rs"
Cohesion: 0.05
Nodes (34): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngine, AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size() (+26 more)

### Community 30 - ".state"
Cohesion: 0.08
Nodes (14): choose(), FilesUi, range_toggle_and_reverse(), sync_models(), FilesUi, drop_on_page(), install(), on_changed() (+6 more)

### Community 31 - "diagnostics.rs"
Cohesion: 0.36
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 32 - "video_relay.rs"
Cohesion: 0.06
Nodes (13): catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter, HOP_16K_SAMPLES (+5 more)

### Community 33 - "bot_panels.rs"
Cohesion: 0.10
Nodes (25): BotPanelFrame, Error, Incoming, Publish, Removed, Reply, Request, Respond (+17 more)

### Community 34 - "server.rs"
Cohesion: 0.06
Nodes (24): read_cbor_frame(), write_cbor_frame(), handle_word_lists_stream(), answer(), handle_files_stream(), broadcast_control(), handle_connection(), handle_media_download_chunked_stream() (+16 more)

### Community 35 - "instant"
Cohesion: 0.08
Nodes (25): Camera, list(), open(), pipeline_delivers_rgb_and_stops(), open_linux_capturer(), list_screen_sources(), open_screen_capturer(), ScreenCapturer (+17 more)

### Community 36 - "DrawOp"
Cohesion: 0.13
Nodes (23): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+15 more)

### Community 37 - "models.rs"
Cohesion: 0.16
Nodes (14): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, android_system_roots(), install_from_file_rejects_wrong_bundled_weights() (+6 more)

### Community 38 - "sender.rs"
Cohesion: 0.07
Nodes (24): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+16 more)

### Community 39 - "mumina-client-core/src/lib.rs"
Cohesion: 0.07
Nodes (15): check_media_compatibility(), decode_still_image_rgba(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible (+7 more)

### Community 41 - "media_player/mod.rs"
Cohesion: 0.13
Nodes (10): MAX_MEDIA_PLAYERS, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerHub, PlayerEntry (+2 more)

### Community 42 - "ServerError"
Cohesion: 0.09
Nodes (22): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+14 more)

### Community 43 - "ServerError"
Cohesion: 0.07
Nodes (26): Mention, ChatMessageDto, ServerError, Crypto, Io, Net, Protocol, Sqlite (+18 more)

### Community 44 - "SessionId"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 45 - "mumina-video/src/lib.rs"
Cohesion: 0.05
Nodes (31): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DEFAULT_DPDFNET_MODEL, Denoiser, DenoiserStatus (+23 more)

### Community 46 - "AudioEngine"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.13
Nodes (26): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+18 more)

### Community 48 - "transfers.rs"
Cohesion: 0.12
Nodes (26): ensure_unzoomed(), focus_native(), GetCursorPos(), hwnd(), in_ptt_channel(), install(), install_native_events(), is_printable() (+18 more)

### Community 49 - "emoji.rs"
Cohesion: 0.06
Nodes (33): Catalog, change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), EmojiEntry, encode_png(), ensure_anim_timer() (+25 more)

### Community 50 - "instant"
Cohesion: 0.07
Nodes (32): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+24 more)

### Community 51 - "share.rs"
Cohesion: 0.07
Nodes (29): UiState, MediaUi, NotifyUi, Calibration, SettingsUi, apply_quality(), codec_text(), FRAME_RATES (+21 more)

### Community 52 - "music/window.rs"
Cohesion: 0.13
Nodes (7): SessionId, DrawGame, Effects, Player, remaining_ms(), WordPick, compact()

### Community 53 - "ProtocolError"
Cohesion: 0.07
Nodes (19): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns() (+11 more)

### Community 54 - "SharedFileView"
Cohesion: 0.10
Nodes (36): History, history_groups_typing(), ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension() (+28 more)

### Community 55 - "media.rs"
Cohesion: 0.06
Nodes (39): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS (+31 more)

### Community 56 - "media_transfer.rs"
Cohesion: 0.18
Nodes (4): MusicBotEngine, Origin, Chat, Panel

### Community 57 - "normalizer.rs"
Cohesion: 0.08
Nodes (43): artist(), build_panel(), cached_track_view(), done(), DRIFT_MS, entry_from_saved(), failed(), index() (+35 more)

### Community 58 - "mumina-bot/src/main.rs"
Cohesion: 0.17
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
Nodes (12): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+4 more)

### Community 65 - "ClientError"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 66 - "cues/mod.rs"
Cohesion: 0.10
Nodes (28): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+20 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.11
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 68 - "MusicSource"
Cohesion: 0.11
Nodes (25): on_snapshot(), apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release() (+17 more)

### Community 69 - "deserialize"
Cohesion: 0.09
Nodes (34): PostMessageW(), ShowWindow(), attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image (+26 more)

### Community 70 - "App"
Cohesion: 0.06
Nodes (49): on_intent(), App, install(), on_event(), start_event_pump(), on_updated(), on_window_event(), reader() (+41 more)

### Community 71 - "VideoError"
Cohesion: 0.08
Nodes (17): SlotState, FallbackCapturer, H264EncoderConfig, H264Decoder, H264Encoder, REASON, CapturedFrame, VideoError (+9 more)

### Community 72 - "MusicRequest"
Cohesion: 0.05
Nodes (43): PANEL_REQUEST_TIMEOUT, PANEL_SLOW_REQUEST_TIMEOUT, BotPanels, SavedBotSong, SONG_DOWNLOAD_CANCELLED, SongFileInfo, BotPanelsHandle, link_and_search_requests_wait_longer() (+35 more)

### Community 73 - "updater.rs"
Cohesion: 0.07
Nodes (37): SeekTarget, Absolute, Backward, Forward, MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist (+29 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.12
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 75 - "CameraPreview"
Cohesion: 0.16
Nodes (28): to_view(), can_manage_shared_file(), SharedFileDto, chat_attachments_are_listed_while_their_message_lives(), check_manage(), duplicate_uploads_with_same_content_are_listed_once(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column() (+20 more)

### Community 76 - "MusicSource"
Cohesion: 0.14
Nodes (10): After, MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem (+2 more)

### Community 77 - "MdxCapture"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 78 - "MuminaActivity"
Cohesion: 0.11
Nodes (24): add_pending(), attach_path(), attachment_at(), clear_pending(), download_decoded(), find_attachment_by_id(), FULL_H, FULL_W (+16 more)

### Community 79 - "decode_loop"
Cohesion: 0.14
Nodes (17): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+9 more)

### Community 80 - "MuminaFileProvider.java"
Cohesion: 0.12
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 81 - "screenshot.rs"
Cohesion: 0.16
Nodes (27): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+19 more)

### Community 82 - "interactions.rs"
Cohesion: 0.08
Nodes (32): ChannelReadState, EMOJI_SIDE, EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES, MAX_EMOJI_VIDEO_SOURCE_MS, MAX_MESSAGE_ATTACHMENTS (+24 more)

### Community 83 - "VideoSinkHub"
Cohesion: 0.06
Nodes (31): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+23 more)

### Community 84 - "CachedTrack"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 85 - "instant"
Cohesion: 0.07
Nodes (25): main(), blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged (+17 more)

### Community 86 - "SessionEvent"
Cohesion: 0.08
Nodes (27): SessionEvent, AvatarChanged, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated, ChatError, ChatMessage (+19 more)

### Community 87 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (60): a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, Upsert, only_the_uploader_or_an_admin_manages_a_file(), sample(), ALPN_PROTOCOL, AVATAR_BYTES (+52 more)

### Community 88 - "mumina_camera.cpp"
Cohesion: 0.10
Nodes (14): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, receive_drop() (+6 more)

### Community 89 - "media_transfer.rs"
Cohesion: 0.09
Nodes (25): DownloadedMedia, download_bytes_chunked(), download_to_path_chunked(), hash_file_with_progress(), MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), probe_details(), RateLimiter (+17 more)

### Community 90 - "music_bot_e2e.rs"
Cohesion: 0.10
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 91 - "draw.rs"
Cohesion: 0.08
Nodes (30): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DRAW_CRITICAL_TIME_MS, DrawGameChange, DrawGameEnvelope, DrawGameView, LocalDrawGame (+22 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 93 - "links.rs"
Cohesion: 0.11
Nodes (23): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+15 more)

### Community 94 - "encode_cbor_frame"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 95 - "ActiveLocalShare"
Cohesion: 0.11
Nodes (3): ActiveLocalShare, ClientController, encoder_config_from_settings()

### Community 96 - "draw/view.rs"
Cohesion: 0.13
Nodes (23): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+15 more)

### Community 97 - "ytdlp_channels.rs"
Cohesion: 0.21
Nodes (21): builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json(), parse_channel_search_json() (+13 more)

### Community 98 - "release.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 99 - "TransferControl"
Cohesion: 0.15
Nodes (6): cancel(), Downloads, enqueue(), Job, TransferControl, TransferProgress

### Community 100 - "duration"
Cohesion: 0.11
Nodes (14): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, INTERNAL_SAMPLE_RATE_HZ, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact() (+6 more)

### Community 101 - "deserialize"
Cohesion: 0.10
Nodes (19): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone() (+11 more)

### Community 102 - "Callback"
Cohesion: 0.12
Nodes (35): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System (+27 more)

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 104 - "logging.rs"
Cohesion: 0.14
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 105 - "framing.rs"
Cohesion: 0.16
Nodes (8): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), Connection, quic_tofu_cbor_and_datagram_round_trip(), VoiceDatagram

### Community 106 - "ClientSession"
Cohesion: 0.15
Nodes (5): DrawingSurface, js_round(), DrawingSurface, Rect, js_rounding_matches_math_round()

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
Cohesion: 0.20
Nodes (24): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads(), streaming_media_player_plays_and_seeks_over_chunked_download(), temp_dir(), controller() (+16 more)

### Community 111 - "connect.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 113 - "attach.rs"
Cohesion: 0.10
Nodes (10): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+2 more)

### Community 114 - "build_tofu_client_config_with_options"
Cohesion: 0.15
Nodes (13): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+5 more)

### Community 115 - ".social_db"
Cohesion: 0.19
Nodes (5): ReplyPreview, pinned(), preview(), references_require_live_messages_in_the_same_channel(), ServerStore

### Community 116 - "call_void"
Cohesion: 0.20
Nodes (5): Bridge, parse_lenses(), call_string(), resources_dir(), resource_dirs()

### Community 117 - "android/mod.rs"
Cohesion: 0.11
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 118 - "ordering"
Cohesion: 0.15
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 119 - "phone_camera.rs"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 120 - "mumina-server/src/watch_party.rs"
Cohesion: 0.15
Nodes (16): AttachmentMetaDto, is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, WatchPartyQueueItem, WatchPartyState, ActiveWatchParty, handle_watch_party_message(), party() (+8 more)

### Community 121 - "NetError"
Cohesion: 0.14
Nodes (9): NetError, CertGen, Connect, Io, MissingPeerCert, Protocol, ReadExact, SendDatagram (+1 more)

### Community 122 - "src/window.rs"
Cohesion: 0.13
Nodes (8): camera_and_application_sound_selection(), chat_scroll_and_prepend(), chat_social_actions(), draw_tools_stay_reachable(), Headless, message(), mobile_navigation_and_video_actions(), server_emoji_picker()

### Community 123 - "chat_and_media.rs"
Cohesion: 0.23
Nodes (5): admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), server_generates_jpeg_for_an_uploaded_video(), temp_dir()

### Community 124 - "ShareAudioCapture"
Cohesion: 0.16
Nodes (23): verify, steps, steps, steps, steps, steps, id, if (+15 more)

### Community 126 - "share_audio/linux.rs"
Cohesion: 0.16
Nodes (21): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+13 more)

### Community 127 - "windows_dxgi.rs"
Cohesion: 0.09
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 128 - "tests/install.rs"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 129 - "share_audio/mod.rs"
Cohesion: 0.06
Nodes (35): support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_CHANNELS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES (+27 more)

### Community 130 - "ClientEngine"
Cohesion: 0.13
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 131 - "model_install.rs"
Cohesion: 0.19
Nodes (15): after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet() (+7 more)

### Community 132 - "BotCommand"
Cohesion: 0.12
Nodes (20): host_arch(), UpdateError, Bundle, Failed, Http, Io, Manifest, Signature (+12 more)

### Community 134 - "connect.rs"
Cohesion: 0.20
Nodes (16): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint(), fingerprint_wrapping_preserves_all_digits() (+8 more)

### Community 135 - "settings_ui.rs"
Cohesion: 0.09
Nodes (40): open_path(), apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels() (+32 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.18
Nodes (12): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+4 more)

### Community 137 - "write_stream_kind"
Cohesion: 0.28
Nodes (5): read_stream_kind(), read_video_frame(), write_stream_kind(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 138 - "systemd.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 139 - "ChatFrame"
Cohesion: 0.07
Nodes (31): chat_and_media_frames_cbor_round_trip(), ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory, EditMessage (+23 more)

### Community 140 - "bot.rs"
Cohesion: 0.05
Nodes (32): Cli, main(), pick_channel(), run_session(), BotEvent, ChannelsChanged, Chat, ChatDeleted (+24 more)

### Community 141 - "MediaPlayerInfo"
Cohesion: 0.28
Nodes (5): MediaPlayerInfo, MediaPlayerOptions, spawn_bytes(), spawn_reader(), spawn_with()

### Community 142 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 144 - "env"
Cohesion: 0.18
Nodes (18): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+10 more)

### Community 145 - ".start_screen_share"
Cohesion: 0.36
Nodes (3): ClientController, OpenedShareAudio, ShareAudioRequest

### Community 146 - "jobs"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 148 - "draw.rs"
Cohesion: 0.08
Nodes (12): DrawUi, Local, DrawUi, HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands() (+4 more)

### Community 149 - "ytdlp_channels.rs"
Cohesion: 0.27
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 151 - "sink.rs"
Cohesion: 0.13
Nodes (3): BytesVisitor, deserialize(), Item

### Community 152 - "mumina_bot_bridge.rs"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 153 - "shared_files.rs"
Cohesion: 0.67
Nodes (5): SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 154 - "Bundle"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 155 - "env"
Cohesion: 0.27
Nodes (8): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase()

### Community 156 - "stats.rs"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 158 - "android/mod.rs"
Cohesion: 0.12
Nodes (16): call_void(), public_dir(), set_activity(), init(), move_to_background(), notify(), on_back(), on_focus_changed() (+8 more)

### Community 159 - "share_audio.rs"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 160 - "jvm.rs"
Cohesion: 0.18
Nodes (13): call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES, JniResult, native_back(), native_files_picked(), native_focus_changed() (+5 more)

### Community 162 - "models.rs"
Cohesion: 0.13
Nodes (15): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+7 more)

### Community 164 - "files/cache.rs"
Cohesion: 0.15
Nodes (7): app_project_dirs(), channel_name(), string_model(), sync_model(), is_active(), restart_count(), unhealthy()

### Community 165 - "include"
Cohesion: 0.18
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 166 - "draw_mask.rs"
Cohesion: 0.38
Nodes (8): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws(), white_cut_off_by_the_lasso_is_background_too()

### Community 167 - "fuzzy.rs"
Cohesion: 0.14
Nodes (13): jobs, package-android, package-bot-linux, package-server-linux, name, name, runs-on, if (+5 more)

### Community 168 - "share_audio_tx.rs"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 169 - "PlayerShared"
Cohesion: 0.26
Nodes (3): OpenReply, PlayerShared, run()

### Community 170 - "X11ScreenCapturer"
Cohesion: 0.22
Nodes (5): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 171 - "fuzzy.rs"
Cohesion: 0.24
Nodes (9): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), fuzzy_score_song(), is_word_boundary(), match_token() (+1 more)

### Community 172 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.09
Nodes (17): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs, Client, decode_and_scale_to_jpeg() (+9 more)

### Community 173 - "video.rs"
Cohesion: 0.09
Nodes (19): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), composites_full_jpeg_then_tiles(), decode_image() (+11 more)

### Community 174 - "v0.1.0-alpha.2.md"
Cohesion: 0.27
Nodes (8): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), temp_dir(), TestServer, wait_for_snapshot()

### Community 175 - "VideoFrame"
Cohesion: 0.11
Nodes (17): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), SinkState, VideoPull, Decoded (+9 more)

### Community 176 - "Target"
Cohesion: 0.70
Nodes (5): install_target(), Target, Apk, AppImage, Installer

### Community 177 - "Tool"
Cohesion: 0.15
Nodes (11): Tool, Brush, Ellipse, Eraser, Fill, Lasso, Line, Picker (+3 more)

### Community 179 - "path"
Cohesion: 0.08
Nodes (9): Bundle, .ALL, Bot, Server, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE (+1 more)

### Community 180 - "ServerStore"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, shell (+4 more)

### Community 181 - "AppRun"
Cohesion: 0.35
Nodes (12): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+4 more)

### Community 182 - "ClientController"
Cohesion: 0.15
Nodes (9): ClientController, WatchPartyQueueRequest, Add, Advance, Clear, Move, PlayNow, Remove (+1 more)

### Community 183 - "SyncSender"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 184 - "screen_share_audio.rs"
Cohesion: 0.19
Nodes (11): ConnectResult, Connected, TofuMismatch, TofuPrompt, connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound() (+3 more)

### Community 185 - "DecodedPixelFormat"
Cohesion: 0.12
Nodes (9): ClientController, MediaFrame, MediaFramePull, Empty, Frame, Gone, DecodedPixelFormat, I420 (+1 more)

### Community 189 - "music/controller.rs"
Cohesion: 0.11
Nodes (15): entry_from_cached(), entry_from_resolved(), is_slow(), MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE (+7 more)

### Community 190 - "delivery.rs"
Cohesion: 0.35
Nodes (9): Delivery, install(), Outgoing, prepare(), remember(), submit(), sync(), take_failed() (+1 more)

### Community 191 - "tests/media_playback.rs"
Cohesion: 0.29
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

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

### Community 203 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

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
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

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
Cohesion: 0.18
Nodes (7): PasteMask, Action, Clear, Fill, Paste, Stroke, DrawingSurface

### Community 217 - "desktop/src/lib.rs"
Cohesion: 0.36
Nodes (4): resource_dirs(), run(), run_android(), run_client()

### Community 219 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 237 - "duration"
Cohesion: 0.11
Nodes (12): pick_files(), temp_dir(), wait_for(), watch_party_queue_end_to_end(), sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback(), identity_export_import_persists_and_rejects_invalid() (+4 more)

### Community 241 - "ClientSettings"
Cohesion: 0.08
Nodes (28): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_VOICE_MODE, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+20 more)

### Community 270 - "Reader"
Cohesion: 0.18
Nodes (5): ClipboardUi, poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 278 - "handle_chat_stream"
Cohesion: 0.26
Nodes (4): broadcast_chat(), handle_chat_stream(), publish(), roster()

## Knowledge Gaps
- **707 isolated node(s):** `File`, `Bytes`, `Loading`, `Ready`, `Failed` (+702 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2076 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **80 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `draw.rs`, `super`, `FilesUi`, `connect.rs`, `settings_ui.rs`, `ClientController`, `desktop/src/media.rs`, `FilesUi`, `src/controller.rs`, `env`, `mumina-protocol/src/bot_panel.rs`, `draw.rs`, `BotError`, `desktop/src/chat.rs`, `stats.rs`, `.state`, `android/mod.rs`, `video.rs`, `transfers.rs`, `emoji.rs`, `share.rs`, `delivery.rs`, `MusicSource`, `attach`, `MusicSource`, `MuminaActivity`, `screenshot.rs`, `TransferControl`, `logging.rs`?**
  _High betweenness centrality (0.092) - this node is a cross-community bridge._
- **Are the 51 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 51 INFERRED edges - model-reasoned connections that need verification._
- **What connects `File`, `Bytes`, `Loading` to the rest of the system?**
  _707 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `draw.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.04807692307692308 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `music/window.rs` to `share_audio/mod.rs`, `ClientError`, `sink.rs`, `ClientController`, `FilesUi`, `bot.rs`, `mumina-client-core/src/bot_panel.rs`, `ClientError`, `.start_screen_share`, `mumina-protocol/src/bot_panel.rs`, `share_audio_rx.rs`, `ProtocolError`, `ControlMessage`, `draw_game/engine.rs`, `stats.rs`, `bot_panels.rs`, `screen_share.rs`, `bot_panels.rs`, `server.rs`, `sender.rs`, `VideoFrame`, `instant`, `media.rs`, `MusicRequest`, `share_audio/mod.rs`, `MuminaFileProvider.java`, `VideoSinkHub`, `SessionEvent`, `mumina-protocol/src/lib.rs`, `draw.rs`, `links.rs`, `ActiveLocalShare`, `deserialize`, `Callback`, `framing.rs`, `duration`, `mumina-server/src/watch_party.rs`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.11020408163265306 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientError` to `ClientEngine`, `model_install.rs`, `ClientController`, `write_stream_kind`, `mumina-client-core/src/bot_panel.rs`, `MediaPlayerInfo`, `mumina-client-core/src/watch_party.rs`, `ClientError`, `.start_screen_share`, `diagnostics.rs`, `models.rs`, `sender.rs`, `mumina-client-core/src/lib.rs`, `media_player/mod.rs`, `ServerError`, `instant`, `ClientController`, `DecodedPixelFormat`, `MusicRequest`, `decode_loop`, `SessionEvent`, `media_transfer.rs`, `ActiveLocalShare`, `deserialize`, `format_cert_fingerprint`, `ClientSettings`, `mumina-server/src/watch_party.rs`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._