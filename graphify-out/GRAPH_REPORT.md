# Graph Report - Mumina  (2026-12-10)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 4524 nodes · 11770 edges · 160 communities (149 shown, 11 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 421 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `08937f17`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- mumina-crypto/src/lib.rs
- MfmPlayer
- src/engine.rs
- capture/linux.rs
- capture/linux.rs
- AudioError
- ControlMessage
- voice.rs
- ClientController
- desktop/src/chat.rs
- dpdfnet.rs
- bridge/mod.rs
- mumina_ffmpeg.cpp
- audio_file.rs
- ClientSettings
- Mumina Architecture
- desktop/src/chat.rs
- super
- dpdfnet.rs
- mumina_loopback.cpp
- AudioEngine
- ClientController
- cache.rs
- ffmpeg.rs
- ytdlp.rs
- Bot
- video.rs
- BotError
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
- MusicCommand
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
- engine_tests.rs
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
- sink.rs
- draw_game/engine.rs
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
- VideoSink
- logging.rs
- release.rs
- MffEncoder
- bot_e2e.rs
- tests/install.rs
- tests/install.rs
- model_install.rs
- mumina-bot/src/main.rs
- vad_calibration.rs
- vad_calibration.rs
- draw_input.rs
- draw_surface.rs
- MffEncoderConfig
- MffEncoderConfig
- music_bot_e2e.rs
- music_bot_e2e.rs
- resampler.rs
- model_install.rs
- windows_dxgi.rs
- mumina-update/src/main.rs
- DrawGamePhase
- advanced_settings_telemetry.rs
- windows_dxgi.rs
- src/signature.rs
- with
- share_audio/windows.rs
- src/signature.rs
- env
- connect.rs
- env
- ActivateHandler
- .down
- screen_sharing.rs
- VideoFrame
- .drop
- connect_cancel.rs
- env
- VideoPull
- mumina_bot_bridge.rs
- Tool
- fuzzy.rs
- AppCapture
- pathbuf
- mumina-client-core
- package-desktop
- env
- ClipboardAttachment
- tests/draw_game.rs
- tests/signature.rs
- Mumina Self-Hosting & Packaging Guide
- include
- mumina-video/build.rs
- DelayEstimator
- model_auto_install.rs
- publish-release
- mumina-client-core
- fuzzy.rs
- v0.1.0-alpha.2.md
- systemd.rs
- tests/signature.rs
- Mumina Self-Hosting & Packaging Guide
- include
- manifest.json
- .drop_party_player_outside
- model_auto_install.rs

## God Nodes (most connected - your core abstractions)
1. `SessionId` - 167 edges
2. `App` - 159 edges
3. `ChannelId` - 153 edges
4. `ClientError` - 134 edges
5. `BotError` - 107 edges
6. `ClientSession` - 104 edges
7. `ClientController` - 88 edges
8. `Bot` - 82 edges
9. `ControlMessage` - 81 edges
10. `ClientSnapshot` - 77 edges

## Surprising Connections (you probably didn't know these)
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `set_pending()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/video/sender.rs -> crates/mumina-client-core/src/video/share_audio_tx.rs -> crates/mumina-client-core/src/video/sender.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/screen_share.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`

## Communities (160 total, 11 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.03
Nodes (26): ClientController, ClientController, run_party_sync(), ClientError, Audio, AuthRejected, Cancelled, ChannelClosed (+18 more)

### Community 1 - "mumina-crypto/src/lib.rs"
Cohesion: 0.04
Nodes (68): CanvasReject, Full, NoEffect, ALPN_PROTOCOL, bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip(), ChatFrame (+60 more)

### Community 2 - "MfmPlayer"
Cohesion: 0.03
Nodes (58): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_next() (+50 more)

### Community 3 - "src/engine.rs"
Cohesion: 0.05
Nodes (25): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_capture_stream(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor(), pick_f32_config() (+17 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.05
Nodes (34): DownloadedMedia, ConnectParams, PendingHistoryMap, VideoTrackSender, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame() (+26 more)

### Community 5 - "capture/linux.rs"
Cohesion: 0.05
Nodes (37): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+29 more)

### Community 6 - "AudioError"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 7 - "ControlMessage"
Cohesion: 0.06
Nodes (43): DrawGameSummary, ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError (+35 more)

### Community 8 - "voice.rs"
Cohesion: 0.05
Nodes (30): BotAudioMode, MusicStereo, VoiceMono, ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES (+22 more)

### Community 9 - "ClientController"
Cohesion: 0.09
Nodes (17): audio_config_from_settings(), ClientController, ClientSnapshot, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+9 more)

### Community 10 - "desktop/src/chat.rs"
Cohesion: 0.07
Nodes (31): chat_event(), map_event(), AttachmentMetaDto, ChatMessageDto, PublicKeyBytes, ServerError, Crypto, Io (+23 more)

### Community 11 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 12 - "bridge/mod.rs"
Cohesion: 0.05
Nodes (44): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+36 more)

### Community 13 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 14 - "audio_file.rs"
Cohesion: 0.05
Nodes (30): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+22 more)

### Community 15 - "ClientSettings"
Cohesion: 0.06
Nodes (21): codec_text(), ShareChoices, ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, list_screen_sources() (+13 more)

### Community 16 - "Mumina Architecture"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 17 - "desktop/src/chat.rs"
Cohesion: 0.09
Nodes (43): on_event(), has_pending(), send_with_attachment(), cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS (+35 more)

### Community 18 - "super"
Cohesion: 0.07
Nodes (17): DrawUi, FLUSH_MS, OpQueue, queue_merges_extends(), Local, MAX_CHAT, PAINT_MS, PALETTE (+9 more)

### Community 19 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 20 - "mumina_loopback.cpp"
Cohesion: 0.07
Nodes (32): SharePipelineParams, blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged (+24 more)

### Community 21 - "AudioEngine"
Cohesion: 0.06
Nodes (18): AudioEngine, AudioEngineConfig, build_denoiser(), DenoiserEngineConfig, handle_playback_cmd(), OnePoleHpf, PlaybackCommand, Clear (+10 more)

### Community 22 - "ClientController"
Cohesion: 0.08
Nodes (22): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+14 more)

### Community 23 - "cache.rs"
Cohesion: 0.09
Nodes (18): measure_track_loudness_db(), cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns() (+10 more)

### Community 24 - "ffmpeg.rs"
Cohesion: 0.11
Nodes (29): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+21 more)

### Community 25 - "ytdlp.rs"
Cohesion: 0.07
Nodes (33): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+25 more)

### Community 26 - "Bot"
Cohesion: 0.09
Nodes (18): App, install(), start_event_pump(), shutdown(), install(), open_channel_dialog(), open_channel_menu(), open_peer_menu() (+10 more)

### Community 27 - "video.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 28 - "BotError"
Cohesion: 0.09
Nodes (11): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+3 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.11
Nodes (21): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+13 more)

### Community 30 - "SessionId"
Cohesion: 0.12
Nodes (19): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json() (+11 more)

### Community 31 - "SessionId"
Cohesion: 0.15
Nodes (7): SessionId, CustomWord, DrawGame, Effects, Player, WordPick, compact()

### Community 32 - "audio_file.rs"
Cohesion: 0.09
Nodes (34): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo(), encode_wav_pcm16() (+26 more)

### Community 33 - "Playlist"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 34 - "capture/windows.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.09
Nodes (30): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+22 more)

### Community 36 - "video.rs"
Cohesion: 0.08
Nodes (16): frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), frame(), jpeg(), JpegCompositor, Rgba (+8 more)

### Community 37 - "ChannelId"
Cohesion: 0.08
Nodes (12): BypassDenoiser, Denoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, CaptureFrameOutcome (+4 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): format_progress_bar(), PlaybackStatus, Loading, Paused, Playing, Stopped, Playlist, playlist_navigation_and_repeat_modes() (+3 more)

### Community 39 - "MusicCommand"
Cohesion: 0.10
Nodes (28): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+20 more)

### Community 40 - "video_relay.rs"
Cohesion: 0.20
Nodes (5): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageRaw, ChannelId

### Community 41 - "jpeg.rs"
Cohesion: 0.10
Nodes (24): candidate_ordering_respects_preference_and_forced_name(), encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly, ensure_loaded(), fit_dimensions() (+16 more)

### Community 42 - "mumina-client-core/src/lib.rs"
Cohesion: 0.08
Nodes (17): ChatHistoryPageView, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility (+9 more)

### Community 43 - "mixer.rs"
Cohesion: 0.12
Nodes (15): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss() (+7 more)

### Community 44 - "mixer.rs"
Cohesion: 0.08
Nodes (32): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+24 more)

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
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 50 - "server.rs"
Cohesion: 0.11
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+5 more)

### Community 51 - "DrawOp"
Cohesion: 0.10
Nodes (24): canvas_refuses_points_past_the_cap(), DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_SUBPIXEL, DrawCanvas, DrawOp, Clear, Extend (+16 more)

### Community 52 - "share_audio/mod.rs"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.12
Nodes (8): is_would_block(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, run(), setup(), Shared, State

### Community 54 - "src/controller.rs"
Cohesion: 0.10
Nodes (22): LiveAudioParams, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), interleave_addrs_alternates_families() (+14 more)

### Community 55 - "media.rs"
Cohesion: 0.12
Nodes (31): DrawChatEntry, DrawChatKind, Chat, Close, Correct, Error, Guess, Insider (+23 more)

### Community 56 - "WatchPartyState"
Cohesion: 0.14
Nodes (16): is_watch_party_mime(), mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek (+8 more)

### Community 57 - "media.rs"
Cohesion: 0.13
Nodes (25): clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install(), join_party() (+17 more)

### Community 58 - "engine_tests.rs"
Cohesion: 0.12
Nodes (12): create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend (+4 more)

### Community 59 - "mumina_loopback.cpp"
Cohesion: 0.10
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 60 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.10
Nodes (18): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, LocalDrawGame, state(), stroke(), DrawCustomWord (+10 more)

### Community 61 - "attach.rs"
Cohesion: 0.09
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 62 - "BotCommand"
Cohesion: 0.13
Nodes (21): device_labels(), RESOLUTIONS, add_bookmark(), busy(), edit_bookmarks(), install(), key_name(), on_snapshot() (+13 more)

### Community 63 - "media_player/mod.rs"
Cohesion: 0.12
Nodes (13): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, MediaPlayerInfo (+5 more)

### Community 64 - "draw/view.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), LOW_TIME_MS (+9 more)

### Community 65 - "MuminaServer"
Cohesion: 0.12
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 66 - "updater.rs"
Cohesion: 0.16
Nodes (24): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 67 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.14
Nodes (22): CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES, from_hex() (+14 more)

### Community 68 - "mumina-update/src/main.rs"
Cohesion: 0.12
Nodes (19): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+11 more)

### Community 69 - "duration"
Cohesion: 0.13
Nodes (16): DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, SYNC_INTERVAL, MediaPlayerCommand, Pause, Play, Seek, SetVolume (+8 more)

### Community 70 - "sink.rs"
Cohesion: 0.14
Nodes (14): bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), model_manifest_has_verified_entries_and_sha256_check(), opus_sine_wave_round_trip_preserves_energy(), sine_frame() (+6 more)

### Community 71 - "draw_game/engine.rs"
Cohesion: 0.18
Nodes (13): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy() (+5 more)

### Community 72 - "draw_game/engine.rs"
Cohesion: 0.12
Nodes (19): MAX_DRAW_WORD_CHARS, MAX_CUSTOM_WORDS_TOTAL, remaining_ms(), builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word(), custom_words_are_tidied_and_validated() (+11 more)

### Community 73 - "src/install.rs"
Cohesion: 0.15
Nodes (20): attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, install(), load_thumb(), open_attachment() (+12 more)

### Community 74 - "models.rs"
Cohesion: 0.14
Nodes (19): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), DPDFNET_MODELS, edits_apply(), f() (+11 more)

### Community 75 - "x11.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 76 - "h264.rs"
Cohesion: 0.15
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 77 - "SessionEvent"
Cohesion: 0.11
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+13 more)

### Community 78 - "sink.rs"
Cohesion: 0.10
Nodes (18): DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED, PULL_KIND_EMPTY (+10 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.20
Nodes (10): CHOOSE_TIME, MAX_PLAYERS, REVEAL_TIME, deliver(), event(), handle_draw_game_request(), Outbound, ServerState (+2 more)

### Community 80 - "with"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 81 - "ClientEngine"
Cohesion: 0.13
Nodes (11): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioCapture, ShareAudioDecoder, ShareAudioEncoder (+3 more)

### Community 82 - "h264.rs"
Cohesion: 0.13
Nodes (20): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+12 more)

### Community 83 - "bridge_e2e.rs"
Cohesion: 0.15
Nodes (10): compute_rms_db(), bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone(), sine_frame() (+2 more)

### Community 84 - "Bundle"
Cohesion: 0.11
Nodes (9): Bundle, .ALL, Bot, Server, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE (+1 more)

### Community 85 - "src/window.rs"
Cohesion: 0.16
Nodes (14): UiState, ClipboardUi, on_window_event(), install(), is_printable(), key_event(), KeyState, matches_hotkey() (+6 more)

### Community 86 - "release.rs"
Cohesion: 0.19
Nodes (3): clamp_u8(), DrawingSurface, Rect

### Community 87 - "mumina_music_bot.rs"
Cohesion: 0.13
Nodes (11): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+3 more)

### Community 88 - "VideoSinkHub"
Cohesion: 0.17
Nodes (4): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), VideoSinkHub

### Community 89 - "VideoSink"
Cohesion: 0.25
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 90 - "logging.rs"
Cohesion: 0.14
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 91 - "release.rs"
Cohesion: 0.15
Nodes (7): DEFAULT_REPO, Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 92 - "MffEncoder"
Cohesion: 0.25
Nodes (18): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph(), Graph (+10 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 94 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 95 - "tests/install.rs"
Cohesion: 0.17
Nodes (17): list_apps(), support(), list_share_audio_apps(), open_share_audio(), share_audio_support(), ShareAudioApp, ShareAudioMode, Application (+9 more)

### Community 96 - "model_install.rs"
Cohesion: 0.17
Nodes (14): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), ModelAutoInstallState (+6 more)

### Community 97 - "mumina-bot/src/main.rs"
Cohesion: 0.14
Nodes (6): ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 98 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 99 - "vad_calibration.rs"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 100 - "draw_input.rs"
Cohesion: 0.17
Nodes (15): constrain(), Input, LiveStroke, MIN_POINT_SPACING, preview_path(), shape_points(), ShapeDrag, shapes_constrain_and_double_corners() (+7 more)

### Community 101 - "draw_surface.rs"
Cohesion: 0.13
Nodes (9): CHECKPOINT_EVERY, FILL_TOLERANCE, js_round(), js_rounding_matches_math_round(), MAX_CHECKPOINTS, MAX_DIAMETER_PX, replay_reproduces_identical_pixels(), stroke() (+1 more)

### Community 102 - "MffEncoderConfig"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 103 - "MffEncoderConfig"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 104 - "music_bot_e2e.rs"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 105 - "music_bot_e2e.rs"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 106 - "resampler.rs"
Cohesion: 0.17
Nodes (14): decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY, playback_available(), plays_raw_video_frames_in_order_with_timestamps() (+6 more)

### Community 107 - "model_install.rs"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.27
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 109 - "mumina-update/src/main.rs"
Cohesion: 0.20
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 110 - "DrawGamePhase"
Cohesion: 0.12
Nodes (18): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+10 more)

### Community 111 - "advanced_settings_telemetry.rs"
Cohesion: 0.15
Nodes (9): ConnectResult, Connected, TofuMismatch, TofuPrompt, identity_export_import_persists_and_rejects_invalid(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching() (+1 more)

### Community 112 - "windows_dxgi.rs"
Cohesion: 0.17
Nodes (5): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry, WatchPartyView

### Community 113 - "src/signature.rs"
Cohesion: 0.17
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 114 - "with"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 115 - "share_audio/windows.rs"
Cohesion: 0.26
Nodes (14): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+6 more)

### Community 116 - "src/signature.rs"
Cohesion: 0.28
Nodes (14): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+6 more)

### Community 117 - "env"
Cohesion: 0.24
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 118 - "connect.rs"
Cohesion: 0.33
Nodes (14): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs(), controller_tofu_lifecycle_channel_roster_and_controls() (+6 more)

### Community 119 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 121 - ".down"
Cohesion: 0.26
Nodes (11): Action, Emit, None, Pick, Preview, clamp_point(), eraser_fill_and_picker(), stroke_gesture_emits_stroke_extends_and_final_repeat() (+3 more)

### Community 122 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 123 - "VideoFrame"
Cohesion: 0.22
Nodes (7): ReceivedVideoFrame, AudioTxParams, MAX_BACKLOG_SAMPLES, run(), spawn_share_audio(), rx(), VideoFrame

### Community 124 - ".drop"
Cohesion: 0.21
Nodes (4): poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 125 - "connect_cancel.rs"
Cohesion: 0.30
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 126 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 127 - "VideoPull"
Cohesion: 0.18
Nodes (9): DecodedFrame, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded (+1 more)

### Community 128 - "mumina_bot_bridge.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 129 - "Tool"
Cohesion: 0.20
Nodes (8): Tool, Brush, Ellipse, Eraser, Fill, Line, Picker, Rect

### Community 130 - "fuzzy.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 131 - "AppCapture"
Cohesion: 0.22
Nodes (3): AppCapture, link_app(), real_pipewire_app_capture()

### Community 132 - "pathbuf"
Cohesion: 0.29
Nodes (5): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound(), host_arch()

### Community 133 - "mumina-client-core"
Cohesion: 0.49
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 135 - "env"
Cohesion: 0.33
Nodes (5): MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE

### Community 136 - "ClipboardAttachment"
Cohesion: 0.25
Nodes (8): attachment_from_offers(), ClipboardAttachment, FilePath, Image, offers_prefer_existing_files_then_images(), oversized_or_empty_images_are_skipped(), read_with_tool(), run_cmd()

### Community 137 - "tests/draw_game.rs"
Cohesion: 0.39
Nodes (6): DrawGameView, connect(), controller(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 138 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 139 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 140 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 141 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 142 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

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
Cohesion: 0.33
Nodes (4): Action, Clear, Fill, Stroke

### Community 147 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 148 - "systemd.rs"
Cohesion: 0.60
Nodes (3): is_active(), restart_count(), unhealthy()

### Community 149 - "tests/signature.rs"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 150 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 152 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

## Knowledge Gaps
- **475 isolated node(s):** `Audio`, `AuthRejected`, `Cancelled`, `ChannelClosed`, `ChatError` (+470 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1363 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `SessionId` to `ClientError`, `mumina-crypto/src/lib.rs`, `src/engine.rs`, `capture/linux.rs`, `ControlMessage`, `voice.rs`, `ClientController`, `desktop/src/chat.rs`, `bridge/mod.rs`, `audio_file.rs`, `ClientSettings`, `mumina_loopback.cpp`, `AudioEngine`, `ClientController`, `hw/mod.rs`, `mixer.rs`, `clipboard.rs`, `MdxCapture`, `JitterBuffer`, `server.rs`, `DrawOp`, `src/controller.rs`, `media.rs`, `WatchPartyState`, `mumina-client-core/src/draw_game.rs`, `duration`, `draw_game/engine.rs`, `SessionEvent`, `sink.rs`, `DrawingSurface`, `VideoSinkHub`, `VideoSink`, `tests/install.rs`, `DrawGamePhase`, `windows_dxgi.rs`, `src/signature.rs`, `VideoFrame`, `VideoPull`?**
  _High betweenness centrality (0.076) - this node is a cross-community bridge._
- **What connects `Audio`, `AuthRejected`, `Cancelled` to the rest of the system?**
  _475 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.032491818606825616 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `video_relay.rs` to `ClientError`, `mumina-crypto/src/lib.rs`, `capture/linux.rs`, `env`, `ControlMessage`, `ClientController`, `desktop/src/chat.rs`, `bridge/mod.rs`, `audio_file.rs`, `desktop/src/chat.rs`, `mumina_loopback.cpp`, `ClientController`, `.drop_party_player_outside`, `BotError`, `hw/mod.rs`, `ChannelId`, `mumina-client-core/src/lib.rs`, `Bot`, `server.rs`, `DrawOp`, `src/controller.rs`, `WatchPartyState`, `mumina-client-core/src/draw_game.rs`, `attach.rs`, `duration`, `SessionEvent`, `DrawingSurface`, `mumina_music_bot.rs`, `model_install.rs`, `windows_dxgi.rs`, `VideoFrame`?**
  _High betweenness centrality (0.075) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.036935704514363885 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientError` to `model_install.rs`, `mumina-bot/src/main.rs`, `vad_calibration.rs`, `capture/linux.rs`, `duration`, `ChannelId`, `draw_game/engine.rs`, `ClientController`, `mumina-client-core/src/lib.rs`, `model_install.rs`, `SessionEvent`, `ClientSettings`, `src/controller.rs`, `connect.rs`, `ClientController`, `ytdlp.rs`, `normalizer.rs`, `media_player/mod.rs`?**
  _High betweenness centrality (0.036) - this node is a cross-community bridge._
- **Should `MfmPlayer` be split into smaller, more focused modules?**
  _Cohesion score 0.03364197530864198 - nodes in this community are weakly interconnected._