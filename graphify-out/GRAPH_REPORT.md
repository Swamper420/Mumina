# Graph Report - Mumina  (2026-12-14)

## Corpus Check
- 246 files · ~320,599 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 134 file(s) not represented in the graph (top: .opus 70, .slint 47, (none) 4)
- WARNING: 134 of 536 files seen (25%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6393 nodes · 17107 edges · 303 communities (192 shown, 111 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 718 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `f19b9cec`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- settings_ui.rs
- .state
- mumina-crypto/src/lib.rs
- super
- capture/linux.rs
- music_bot_e2e.rs
- format_cert_fingerprint
- panel.rs
- mumina-client-core/src/draw_game.rs
- store.rs
- mumina-client-core/src/lib.rs
- pixels.rs
- ClientEngine
- SoundCue
- ClientController
- mixer.rs
- mumina-audio/src/lib.rs
- bot.rs
- voice.rs
- share_audio_rx.rs
- BotError
- mumina_ffmpeg.cpp
- bridge/mod.rs
- ChatMessageDto
- sender.rs
- hotkeys/linux.rs
- draw_game/engine.rs
- framing.rs
- screen_share.rs
- bot_panels.rs
- src/engine.rs
- mumina_ffmpeg.cpp
- song_file.rs
- dpdfnet.rs
- Bot
- hw/mod.rs
- DrawOp
- mumina_media.cpp
- mumina-client-core/src/files.rs
- VideoError
- NetError
- draw_input.rs
- PublicKeyBytes
- SessionId
- SessionId
- instant
- ControlMessage
- ffmpeg.rs
- FilesUi
- Mumina Architecture
- transfers.rs
- share_audio/mod.rs
- App
- server.rs
- audio_file.rs
- media.rs
- media_transfer.rs
- normalizer.rs
- MediaPlayerInfo
- VideoFrame
- draw_game/engine.rs
- media_output.rs
- MusicBotEngine
- mumina-client-core/src/clipboard.rs
- draw_select.rs
- ClientError
- bot_e2e.rs
- capture/windows.rs
- attach.rs
- mumina-client-core/src/chat.rs
- MusicCommand
- SharedFileView
- jpeg.rs
- updater.rs
- share_audio/linux.rs
- video_relay.rs
- ServerError
- MdxCapture
- music_bot_e2e.rs
- DrawingSurface
- JitterBuffer
- screenshot.rs
- ChannelId
- TransferObserver
- music/cache.rs
- cue_player.rs
- mumina-client-core/src/bot_panel.rs
- src/controller.rs
- mumina-protocol/src/bot_panel.rs
- ScreenCapturer
- clipboard_wayland.rs
- cues/mod.rs
- SessionEvent
- draw_surface.rs
- draw/view.rs
- mumina_loopback.cpp
- release.rs
- BotPanelResponse
- settings_map.rs
- engine_tests.rs
- DrawUi
- draw_game/mod.rs
- h264.rs
- receive_drop
- ClientSession
- decode_loop
- x11.rs
- logging.rs
- bridge_e2e.rs
- share.rs
- DelayEstimator
- music/controller.rs
- UpdateError
- with
- src/install.rs
- App
- AudioEngine
- files/mod.rs
- VideoSinkHub
- MusicRequest
- src/window.rs
- StereoResampler
- MffEncoder
- .state
- mumina-update/src/main.rs
- screen_sharing.rs
- tests/install.rs
- model_install.rs
- vad_calibration.rs
- links.rs
- BotCommand
- mumina-protocol/src/lib.rs
- cbor_bytes.rs
- artist.rs
- media_player/mod.rs
- stats.rs
- env
- tests.rs
- share_audio/windows.rs
- mumina-protocol
- mumina-client-core/src/watch_party.rs
- mumina-protocol/src/bot_panel.rs
- env
- Selection
- mumina-net/src/lib.rs
- chat/rows.rs
- ActivateHandler
- DrawGameRequest
- connect.rs
- sink.rs
- Bundle
- VideoSink
- video.rs
- env
- TransferControl
- media_player/tests.rs
- src/signature.rs
- tests/media_playback.rs
- mumina-protocol
- desktop/build.rs
- deserialize
- build_tofu_client_config_with_options
- Mumina Self-Hosting & Packaging Guide
- include
- ui_util.rs
- fuzzy.rs
- mumina-video/build.rs
- TofuPolicy
- blobs.rs
- model_auto_install.rs
- publish-release
- on
- v0.1.0-alpha.2.md
- v0.1.0-alpha.1.md
- matrix
- MffSrcFormat
- manifest.json
- .verify_server_cert
- MffOutFormat
- build-appimage.sh
- ClientController
- ClipboardAttachment
- StreamKind
- ChatFrame
- duration
- dpdfnet_controller.rs
- render.py
- SoundCue
- .render_selection
- DecodedPixelFormat
- CachedTrack
- pages.rs
- share_audio.rs
- draw_surface/tests.rs
- super
- draw/selection.rs
- duration
- mumina-bot/src/main.rs
- PlayerShared
- connect_cancel.rs
- tests/signature.rs
- InstallProgress
- read_cbor_frame
- next_event_matching

## God Nodes (most connected - your core abstractions)
1. `App` - 344 edges
2. `ClientError` - 212 edges
3. `SessionId` - 200 edges
4. `ChannelId` - 153 edges
5. `BotError` - 149 edges
6. `ClientSession` - 123 edges
7. `ClientController` - 113 edges
8. `Bot` - 92 edges
9. `ServerError` - 91 edges
10. `ClientSnapshot` - 89 edges

## Surprising Connections (you probably didn't know these)
- `release_playlist_name()` --calls--> `clip_chars()`  [INFERRED]
  apps/desktop/src/music/window/artist.rs → crates/mumina-protocol/src/bot_panel.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs
- `channel_name()` --references--> `ClientSnapshot`  [EXTRACTED]
  apps/desktop/src/ui_util.rs → crates/mumina-client-core/src/controller.rs
- `flush()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui/autosave.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/bot_panel.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-protocol/src/bot_panel.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/lib.rs`
- 2-file cycle: `crates/mumina-bot/src/music/ytdlp.rs -> crates/mumina-bot/src/music/ytdlp_channels.rs -> crates/mumina-bot/src/music/ytdlp.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/bot_panel.rs`
- 2-file cycle: `crates/mumina-client-core/src/bot_song.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/bot_song.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`

## Communities (303 total, 111 thin omitted)

### Community 0 - "settings_ui.rs"
Cohesion: 0.08
Nodes (36): tab_labels(), DPDFNET_MODELS, add_bookmark(), AutoSave, close(), flush(), quit(), SAVE_ERROR (+28 more)

### Community 1 - ".state"
Cohesion: 0.07
Nodes (17): After, MusicWin, ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin (+9 more)

### Community 2 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 3 - "super"
Cohesion: 0.08
Nodes (37): cancel_edit(), ChannelLog, ChatState, fetch_page(), install(), LOAD_ALL_CAP, load_older(), merge() (+29 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.05
Nodes (40): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+32 more)

### Community 5 - "music_bot_e2e.rs"
Cohesion: 0.08
Nodes (35): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, builds_channel_search_and_releases_urls(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json() (+27 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.15
Nodes (33): DrawGameView, encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads(), streaming_media_player_plays_and_seeks_over_chunked_download(), temp_dir() (+25 more)

### Community 7 - "panel.rs"
Cohesion: 0.08
Nodes (39): status_code(), CacheStats, artist(), build_panel(), cached_track_view(), DRIFT_MS, index(), is_playlist_link() (+31 more)

### Community 8 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.06
Nodes (32): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, sanitize_op(), age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY (+24 more)

### Community 9 - "store.rs"
Cohesion: 0.19
Nodes (23): SharedFileDto, PublicKeyBytes, is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions() (+15 more)

### Community 10 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (28): ParsedInviteUri, ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+20 more)

### Community 11 - "pixels.rs"
Cohesion: 0.08
Nodes (20): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles() (+12 more)

### Community 12 - "ClientEngine"
Cohesion: 0.14
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 13 - "SoundCue"
Cohesion: 0.04
Nodes (42): SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend, ChatSend, Connect (+34 more)

### Community 14 - "ClientController"
Cohesion: 0.10
Nodes (14): on_snapshot(), AudioDeviceInventory, list_audio_devices(), audio_config(), audio_restart_restores_voice_route_without_reviving_old_sender(), ClientController, ClientSnapshot, StateChanged (+6 more)

### Community 15 - "mixer.rs"
Cohesion: 0.11
Nodes (17): JitterBufferConfig, encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss() (+9 more)

### Community 16 - "mumina-audio/src/lib.rs"
Cohesion: 0.09
Nodes (18): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), opus_sine_wave_round_trip_preserves_energy() (+10 more)

### Community 17 - "bot.rs"
Cohesion: 0.05
Nodes (31): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+23 more)

### Community 18 - "voice.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.10
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 20 - "BotError"
Cohesion: 0.07
Nodes (22): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+14 more)

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+13 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.05
Nodes (45): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+37 more)

### Community 23 - "ChatMessageDto"
Cohesion: 0.18
Nodes (9): to_chat_message_view(), ChatMessageDto, HistoryQuery, After, Around, Search, ServerStore, message_crud_pagination_and_encryption_at_rest() (+1 more)

### Community 24 - "sender.rs"
Cohesion: 0.07
Nodes (32): ShareAudioCapture, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision (+24 more)

### Community 25 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (27): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+19 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.08
Nodes (27): MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, CHOOSE_TIME, CustomWord, MAX_CUSTOM_WORDS_TOTAL, MAX_PLAYERS, REVEAL_TIME, builtin_list_is_clean_and_unique() (+19 more)

### Community 27 - "framing.rs"
Cohesion: 0.13
Nodes (6): bind_client_endpoint_for(), bind_server_endpoint(), read_stream_kind(), read_video_frame(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 28 - "screen_share.rs"
Cohesion: 0.10
Nodes (26): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+18 more)

### Community 29 - "bot_panels.rs"
Cohesion: 0.11
Nodes (23): BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond, Retract (+15 more)

### Community 30 - "src/engine.rs"
Cohesion: 0.10
Nodes (21): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+13 more)

### Community 31 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 32 - "song_file.rs"
Cohesion: 0.38
Nodes (5): read_song_chunk(), song_chunks_cover_the_file_exactly(), song_file_name(), song_file_names_read_well_and_are_safe(), SongFileSource

### Community 33 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.15
Nodes (18): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyQueueItem, WatchPartyState, ActiveWatchParty (+10 more)

### Community 36 - "DrawOp"
Cohesion: 0.10
Nodes (20): clockwise_and_reflected(), Mapping, canvas_refuses_points_past_the_cap(), DrawCanvas, DrawOp, Clear, Extend, Fill (+12 more)

### Community 37 - "mumina_media.cpp"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 38 - "mumina-client-core/src/files.rs"
Cohesion: 0.07
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 39 - "VideoError"
Cohesion: 0.07
Nodes (19): FallbackCapturer, H264EncoderConfig, H264Encoder, CapturedFrame, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+11 more)

### Community 40 - "NetError"
Cohesion: 0.13
Nodes (14): peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect, Connection, Io (+6 more)

### Community 41 - "draw_input.rs"
Cohesion: 0.08
Nodes (35): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+27 more)

### Community 42 - "PublicKeyBytes"
Cohesion: 0.08
Nodes (39): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+31 more)

### Community 43 - "SessionId"
Cohesion: 0.13
Nodes (6): DrawGame, Effects, Player, remaining_ms(), WordPick, compact()

### Community 44 - "SessionId"
Cohesion: 0.13
Nodes (16): BridgePeer, ChannelInfo, PeerInfo, ScreenShareInfo, SessionId, VoiceDatagram, ActiveSession, ChannelRemoval (+8 more)

### Community 45 - "instant"
Cohesion: 0.09
Nodes (22): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+14 more)

### Community 46 - "ControlMessage"
Cohesion: 0.06
Nodes (33): bot_and_watch_party_control_messages_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel (+25 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.11
Nodes (29): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+21 more)

### Community 48 - "FilesUi"
Cohesion: 0.07
Nodes (52): apply_status(), close_all(), close_image(), close_media(), control(), file_subtitle(), MAX_VIEWER_IMAGE_BYTES, neighbors() (+44 more)

### Community 49 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 50 - "transfers.rs"
Cohesion: 0.16
Nodes (21): channels_are_bound_and_controls_independent(), command(), display(), download(), enqueue(), Item, Job, Download (+13 more)

### Community 51 - "share_audio/mod.rs"
Cohesion: 0.08
Nodes (20): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, INTERNAL_SAMPLE_RATE_HZ, open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN (+12 more)

### Community 52 - "App"
Cohesion: 0.05
Nodes (51): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), install() (+43 more)

### Community 53 - "server.rs"
Cohesion: 0.08
Nodes (25): write_cbor_frame(), handle_word_lists_stream(), answer(), handle_files_stream(), broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection() (+17 more)

### Community 54 - "audio_file.rs"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 55 - "media.rs"
Cohesion: 0.12
Nodes (9): duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), titles() (+1 more)

### Community 56 - "media_transfer.rs"
Cohesion: 0.13
Nodes (11): DownloadedMedia, download_bytes_chunked(), MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), probe_details(), read_exact_from_recv(), read_range_chunks(), RemoteMediaReader (+3 more)

### Community 57 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 58 - "MediaPlayerInfo"
Cohesion: 0.23
Nodes (8): MediaPlayerInfo, MediaPlayerOptions, open_audio(), OpenReply, run(), spawn_bytes(), spawn_reader(), spawn_with()

### Community 59 - "VideoFrame"
Cohesion: 0.08
Nodes (25): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind (+17 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 61 - "media_output.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 62 - "MusicBotEngine"
Cohesion: 0.18
Nodes (5): is_slow(), MusicBotEngine, Origin, Chat, Panel

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.13
Nodes (23): CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES, from_hex() (+15 more)

### Community 64 - "draw_select.rs"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 65 - "ClientError"
Cohesion: 0.06
Nodes (25): ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel, Cancelled (+17 more)

### Community 66 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (12): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+4 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.11
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 68 - "attach.rs"
Cohesion: 0.11
Nodes (25): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+17 more)

### Community 69 - "mumina-client-core/src/chat.rs"
Cohesion: 0.16
Nodes (14): check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible (+6 more)

### Community 70 - "MusicCommand"
Cohesion: 0.08
Nodes (32): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+24 more)

### Community 71 - "SharedFileView"
Cohesion: 0.11
Nodes (33): ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension(), file(), filtering_sorting_and_counts() (+25 more)

### Community 72 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 73 - "updater.rs"
Cohesion: 0.13
Nodes (24): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 74 - "share_audio/linux.rs"
Cohesion: 0.11
Nodes (31): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+23 more)

### Community 75 - "video_relay.rs"
Cohesion: 0.12
Nodes (13): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 76 - "ServerError"
Cohesion: 0.09
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 77 - "MdxCapture"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 78 - "music_bot_e2e.rs"
Cohesion: 0.12
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.10
Nodes (10): Action, Clear, Fill, Paste, Stroke, DrawingSurface, js_round(), DrawingSurface (+2 more)

### Community 80 - "JitterBuffer"
Cohesion: 0.08
Nodes (16): JitterBuffer, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats, PlayoutState (+8 more)

### Community 81 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 82 - "ChannelId"
Cohesion: 0.10
Nodes (7): ChatHistoryPageView, ControllerState, upload_bytes_chunked(), UploadOutcome, ChatHistoryPageRaw, ChatError, ChannelId

### Community 83 - "TransferObserver"
Cohesion: 0.18
Nodes (14): download_to_path_chunked(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver, TransferPhase, Deduplicated (+6 more)

### Community 84 - "music/cache.rs"
Cohesion: 0.06
Nodes (31): SORTS, cache_stores_hits_across_urls_self_heals_and_evicts_lru(), canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns(), move_file(), MusicCache (+23 more)

### Community 87 - "cue_player.rs"
Cohesion: 0.10
Nodes (10): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+2 more)

### Community 88 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.07
Nodes (28): BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner, live() (+20 more)

### Community 89 - "src/controller.rs"
Cohesion: 0.08
Nodes (27): LiveAudioParams, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, connect_resolved_addrs(), ConnectAttemptOutcome (+19 more)

### Community 90 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.08
Nodes (39): a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame(), Publish, Updated, Music, clipping_respects_char_boundaries(), frames_cbor_round_trip(), MAX_ARTIST_RELEASES (+31 more)

### Community 91 - "ScreenCapturer"
Cohesion: 0.08
Nodes (12): ActiveLocalShare, ClientController, open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, open_windows_capturer(), CaptureConfig, ScreenSource (+4 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.09
Nodes (15): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, Reader (+7 more)

### Community 93 - "cues/mod.rs"
Cohesion: 0.11
Nodes (28): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+20 more)

### Community 94 - "SessionEvent"
Cohesion: 0.11
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, ControlError (+13 more)

### Community 95 - "draw_surface.rs"
Cohesion: 0.09
Nodes (17): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+9 more)

### Community 96 - "draw/view.rs"
Cohesion: 0.10
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 97 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 98 - "release.rs"
Cohesion: 0.12
Nodes (8): DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 99 - "BotPanelResponse"
Cohesion: 0.23
Nodes (9): done(), failed(), is_quick(), MusicBotEngine, plural(), MusicBotEngine, BotPanelResponse, Done (+1 more)

### Community 100 - "settings_map.rs"
Cohesion: 0.21
Nodes (17): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), edits_apply() (+9 more)

### Community 101 - "engine_tests.rs"
Cohesion: 0.12
Nodes (35): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System (+27 more)

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.25
Nodes (7): deliver(), event(), handle_draw_game_request(), Outbound, ServerState, spawn_draw_game_ticker(), TICK_INTERVAL

### Community 104 - "h264.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 105 - "receive_drop"
Cohesion: 0.36
Nodes (3): poll_readable(), read_with_timeout(), receive_drop()

### Community 106 - "ClientSession"
Cohesion: 0.04
Nodes (18): ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats, VideoTrackSender, DrawGameSummary, WatchPartyAction, Pause (+10 more)

### Community 107 - "decode_loop"
Cohesion: 0.15
Nodes (16): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, decode_loop(), decode_one(), Decoding, flush_pending_audio(), HARD_MAX_BYTES (+8 more)

### Community 108 - "x11.rs"
Cohesion: 0.14
Nodes (7): write_stereo_frame(), MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 109 - "logging.rs"
Cohesion: 0.13
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 110 - "bridge_e2e.rs"
Cohesion: 0.18
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 111 - "share.rs"
Cohesion: 0.18
Nodes (14): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+6 more)

### Community 112 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 113 - "music/controller.rs"
Cohesion: 0.17
Nodes (12): entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, entry_from_saved(), PlaybackState, QUEUE_PAGE_SIZE, ResolvedLinkPlaylist, PlaybackStatus (+4 more)

### Community 114 - "UpdateError"
Cohesion: 0.16
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 115 - "with"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 116 - "src/install.rs"
Cohesion: 0.15
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 117 - "App"
Cohesion: 0.05
Nodes (45): App, install(), on_event(), start_event_pump(), on_updated(), ClipboardUi, on_window_event(), receive_drops() (+37 more)

### Community 118 - "AudioEngine"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 119 - "files/mod.rs"
Cohesion: 0.05
Nodes (44): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+36 more)

### Community 120 - "VideoSinkHub"
Cohesion: 0.15
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 121 - "MusicRequest"
Cohesion: 0.04
Nodes (59): ART_PX, bar_request(), Local, on_changed(), on_snapshot(), parse_thumb_id(), pump_thumbs(), reload() (+51 more)

### Community 122 - "src/window.rs"
Cohesion: 0.19
Nodes (15): drop_files(), install(), is_printable(), key_event(), matches_hotkey(), minimize(), ptt(), ptt_allowed() (+7 more)

### Community 123 - "StereoResampler"
Cohesion: 0.18
Nodes (10): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+2 more)

### Community 124 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 125 - ".state"
Cohesion: 0.25
Nodes (3): DrawUi, models(), wire()

### Community 126 - "mumina-update/src/main.rs"
Cohesion: 0.20
Nodes (12): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+4 more)

### Community 127 - "screen_sharing.rs"
Cohesion: 0.12
Nodes (16): ConnectResult, Connected, TofuMismatch, TofuPrompt, connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound() (+8 more)

### Community 128 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 129 - "model_install.rs"
Cohesion: 0.10
Nodes (24): ControllerEvent, BotPanelsChanged, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, DrawGame, SharedFilesChanged (+16 more)

### Community 130 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 131 - "links.rs"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 132 - "BotCommand"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 133 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (57): CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_LOW_TIME_MS, DRAW_SUBPIXEL, DrawGameSettings (+49 more)

### Community 134 - "cbor_bytes.rs"
Cohesion: 0.13
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 135 - "artist.rs"
Cohesion: 0.12
Nodes (21): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+13 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (10): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry (+2 more)

### Community 137 - "stats.rs"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 138 - "env"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 139 - "tests.rs"
Cohesion: 0.28
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 140 - "share_audio/windows.rs"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 141 - "mumina-protocol"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 142 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.10
Nodes (19): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone() (+11 more)

### Community 143 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.17
Nodes (24): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+16 more)

### Community 144 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 145 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 146 - "mumina-net/src/lib.rs"
Cohesion: 0.12
Nodes (5): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS

### Community 147 - "chat/rows.rs"
Cohesion: 0.18
Nodes (12): GROUP_MS, newer(), apply_rows(), attachment_kind(), format_time(), invite_body(), invite_round_trip(), kinds_and_sizes() (+4 more)

### Community 149 - "DrawGameRequest"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 150 - "connect.rs"
Cohesion: 0.27
Nodes (14): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+6 more)

### Community 151 - "sink.rs"
Cohesion: 0.09
Nodes (22): DecodedFrame, DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED (+14 more)

### Community 152 - "Bundle"
Cohesion: 0.11
Nodes (9): Bundle, .ALL, Bot, Server, Result, bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE (+1 more)

### Community 153 - "VideoSink"
Cohesion: 0.25
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 154 - "video.rs"
Cohesion: 0.20
Nodes (8): MAX_H, MAX_W, set_focus(), show_frame(), start_viewer(), sync(), VideoUi, Viewer

### Community 155 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 157 - "media_player/tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 158 - "src/signature.rs"
Cohesion: 0.21
Nodes (6): VERSION_FILE, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 159 - "tests/media_playback.rs"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 160 - "mumina-protocol"
Cohesion: 0.40
Nodes (11): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net, mumina-protocol (+3 more)

### Community 161 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 162 - "deserialize"
Cohesion: 0.17
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 163 - "build_tofu_client_config_with_options"
Cohesion: 0.21
Nodes (10): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+2 more)

### Community 164 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 165 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 166 - "ui_util.rs"
Cohesion: 0.21
Nodes (5): app_project_dirs(), channel_name(), open_path_in_os(), string_model(), sync_model()

### Community 167 - "fuzzy.rs"
Cohesion: 0.24
Nodes (8): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), is_word_boundary(), match_token(), within_one_edit()

### Community 168 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 169 - "TofuPolicy"
Cohesion: 0.22
Nodes (4): PinnedFingerprintPolicy, tls_crypto_provider(), TofuCertVerifier, TofuPolicy

### Community 170 - "blobs.rs"
Cohesion: 0.05
Nodes (41): AttachmentMetaDto, chunked_media_frames_round_trip(), ChunkedUploadInitResponse, Deduplicated, Err, Ready, ChunkUploadAck, Accepted (+33 more)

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

### Community 176 - "matrix"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 177 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 178 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 180 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 193 - "ClipboardAttachment"
Cohesion: 0.22
Nodes (9): reader(), attachment_from_offers(), ClipboardAttachment, FilePath, Image, offers_prefer_existing_files_then_images(), oversized_or_empty_images_are_skipped(), read_with_tool() (+1 more)

### Community 196 - "StreamKind"
Cohesion: 0.20
Nodes (9): StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownloadChunked, MediaThumbnail, MediaUploadChunked (+1 more)

### Community 197 - "ChatFrame"
Cohesion: 0.25
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 202 - "duration"
Cohesion: 0.19
Nodes (6): SharedFilesView, find(), wait_for(), sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback()

### Community 203 - "dpdfnet_controller.rs"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 204 - "render.py"
Cohesion: 0.27
Nodes (8): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase()

### Community 205 - "SoundCue"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 218 - "DecodedPixelFormat"
Cohesion: 0.18
Nodes (5): DecodedPixelFormat, I420, Rgba, H264Decoder, REASON

### Community 250 - "CachedTrack"
Cohesion: 0.08
Nodes (19): measure_track_loudness_db(), Cli, main(), pick_channel(), run_session(), CachedTrack, NewCachedTrack, safe_file_stem() (+11 more)

### Community 252 - "pages.rs"
Cohesion: 0.06
Nodes (16): W, back(), DRAW, FILES, focus(), hide(), Host, Host<W> (+8 more)

### Community 253 - "share_audio.rs"
Cohesion: 0.11
Nodes (5): SharedFilesHandle, to_view(), ClientController, OpenedShareAudio, ShareAudioRequest

### Community 259 - "draw_surface/tests.rs"
Cohesion: 0.39
Nodes (7): cut_rotate_and_resize_are_one_replayable_action(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke(), strokes_fill_and_undo_follow_protocol_rules(), transparent_paste_leaves_out_the_white_background()

### Community 264 - "draw/selection.rs"
Cohesion: 0.24
Nodes (6): HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands(), lasso_loop_closes_and_highlight_follows_the_mask()

### Community 276 - "duration"
Cohesion: 0.14
Nodes (9): main(), resource_dirs(), Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable() (+1 more)

### Community 280 - "mumina-bot/src/main.rs"
Cohesion: 0.19
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 292 - "connect_cancel.rs"
Cohesion: 0.44
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 293 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 294 - "InstallProgress"
Cohesion: 0.29
Nodes (4): InstallProgress, Downloading, Installing, Verifying

## Knowledge Gaps
- **660 isolated node(s):** `Music`, `Music`, `Done`, `Failed`, `Retract` (+655 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1903 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **111 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `settings_ui.rs`, `.state`, `super`, `links.rs`, `super`, `mumina-client-core/src/draw_game.rs`, `draw/selection.rs`, `artist.rs`, `pixels.rs`, `stats.rs`, `ClientController`, `chat/rows.rs`, `connect.rs`, `video.rs`, `PublicKeyBytes`, `FilesUi`, `transfers.rs`, `App`, `ClipboardAttachment`, `attach.rs`, `updater.rs`, `.render_selection`, `DrawUi`, `logging.rs`, `share.rs`, `files/mod.rs`, `MusicRequest`, `src/window.rs`, `pages.rs`, `.state`?**
  _High betweenness centrality (0.072) - this node is a cross-community bridge._
- **Are the 31 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 31 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Music`, `Music`, `Done` to the rest of the system?**
  _660 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `settings_ui.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07541478129713423 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `mumina-protocol/src/lib.rs`, `mumina-client-core/src/draw_game.rs`, `stats.rs`, `ClientController`, `mixer.rs`, `mumina-client-core/src/watch_party.rs`, `bot.rs`, `voice.rs`, `share_audio_rx.rs`, `bridge/mod.rs`, `sink.rs`, `sender.rs`, `mumina-bot/src/main.rs`, `VideoSink`, `draw_game/engine.rs`, `bot_panels.rs`, `src/engine.rs`, `hw/mod.rs`, `SessionId`, `ControlMessage`, `server.rs`, `VideoFrame`, `ClientError`, `video_relay.rs`, `JitterBuffer`, `mumina-client-core/src/bot_panel.rs`, `src/controller.rs`, `mumina-protocol/src/bot_panel.rs`, `ScreenCapturer`, `SessionEvent`, `engine_tests.rs`, `draw_game/mod.rs`, `ClientSession`, `AudioEngine`, `VideoSinkHub`, `MusicRequest`, `share_audio.rs`?**
  _High betweenness centrality (0.045) - this node is a cross-community bridge._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.07120253164556962 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ChannelId` to `super`, `mumina-protocol/src/lib.rs`, `mumina-client-core/src/draw_game.rs`, `store.rs`, `ClientController`, `mumina-client-core/src/watch_party.rs`, `bot.rs`, `DrawGameRequest`, `bridge/mod.rs`, `ChatMessageDto`, `mumina-bot/src/main.rs`, `sender.rs`, `Bot`, `hw/mod.rs`, `VideoError`, `blobs.rs`, `PublicKeyBytes`, `SessionId`, `instant`, `ControlMessage`, `server.rs`, `media_transfer.rs`, `VideoFrame`, `ClientController`, `ClientError`, `mumina-client-core/src/chat.rs`, `ChatFrame`, `SharedFileView`, `TransferObserver`, `mumina-client-core/src/bot_panel.rs`, `src/controller.rs`, `mumina-protocol/src/bot_panel.rs`, `SessionEvent`, `draw_game/mod.rs`, `ClientSession`, `VideoSinkHub`, `MusicRequest`, `CachedTrack`, `share_audio.rs`?**
  _High betweenness centrality (0.043) - this node is a cross-community bridge._