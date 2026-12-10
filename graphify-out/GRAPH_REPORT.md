# Graph Report - Mumina  (2026-12-10)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 4795 nodes · 12563 edges · 187 communities (163 shown, 24 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 474 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `296db7c8`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- MfmPlayer
- MfmPlayer
- src/engine.rs
- mumina-protocol/src/lib.rs
- capture/linux.rs
- dpdfnet.rs
- mumina_ffmpeg.cpp
- voice.rs
- ClientController
- AudioError
- share_audio/linux.rs
- screen_share.rs
- App
- mumina-net/src/lib.rs
- ClientSettings
- ClientController
- mumina-audio/src/lib.rs
- src/engine.rs
- dpdfnet.rs
- mumina-protocol/src/lib.rs
- mumina-client-core/src/files.rs
- ClientController
- cache.rs
- ffmpeg.rs
- screen_share.rs
- NetError
- video.rs
- media_output.rs
- normalizer.rs
- SessionId
- SessionId
- audio_file.rs
- Playlist
- capture/windows.rs
- hw/mod.rs
- ytdlp.rs
- ChannelId
- share_audio_rx.rs
- VideoError
- video_relay.rs
- jpeg.rs
- mumina-client-core/src/lib.rs
- draw/window.rs
- mixer.rs
- clipboard.rs
- MdxCapture
- jpeg.rs
- JitterBuffer
- Bot
- server.rs
- server.rs
- share_audio/mod.rs
- mumina_ffmpeg.cpp
- instant
- media.rs
- WatchPartyState
- media.rs
- video_relay.rs
- mumina_loopback.cpp
- draw_game/engine.rs
- attach.rs
- BotCommand
- media_player/mod.rs
- media.rs
- pathbuf
- updater.rs
- mumina-client-core/src/clipboard.rs
- mumina-update/src/main.rs
- ControlMessage
- ControlMessage
- draw/view.rs
- draw_game/engine.rs
- src/install.rs
- models.rs
- x11.rs
- mumina-update/src/main.rs
- SessionEvent
- sink.rs
- DrawingSurface
- with
- draw_game/mod.rs
- h264.rs
- bridge_e2e.rs
- Bundle
- mumina-client-core/src/watch_party.rs
- with
- mumina_music_bot.rs
- DecodedPixelFormat
- ClientEngine
- draw_game/mod.rs
- release.rs
- MffEncoder
- bot_e2e.rs
- mumina-bot/src/main.rs
- release.rs
- mumina_music_bot.rs
- mumina-bot/src/main.rs
- encode_cbor_frame
- thumbnails.rs
- sink.rs
- draw_surface.rs
- MffEncoderConfig
- MffEncoderConfig
- music_bot_e2e.rs
- FilesFrame
- encode_cbor_frame
- vad_calibration.rs
- windows_dxgi.rs
- links.rs
- MffEncoder
- MffEncoderConfig
- windows_dxgi.rs
- src/signature.rs
- format_cert_fingerprint
- super
- src/signature.rs
- env
- connect.rs
- env
- ActivateHandler
- music/controller.rs
- jobs
- Input
- env
- connect_cancel.rs
- thumb.rs
- ActivateHandler
- draw_input.rs
- thumbs.rs
- src/view.rs
- VideoSink
- screen_sharing.rs
- mumina-client-core
- screen_sharing.rs
- draw.rs
- X11ScreenCapturer
- env
- tests/media_playback.rs
- Mumina Self-Hosting & Packaging Guide
- include
- mumina-video/build.rs
- ChatFrame
- mumina-protocol
- publish-release
- mumina-client-core
- fuzzy.rs
- ClipboardAttachment
- mumina-client-core
- tests/signature.rs
- Mumina Self-Hosting & Packaging Guide
- tests/signature.rs
- manifest.json
- .drop_party_player_outside
- mumina-video/build.rs
- shared_files.rs
- model_auto_install.rs
- F
- Handle
- publish-release
- on
- on
- v0.1.0-alpha.2.md
- Action
- v0.1.0-alpha.1.md
- matrix
- v0.1.0-alpha.1.md
- matrix
- .drop_party_player_outside
- .drop_party_player_outside

## God Nodes (most connected - your core abstractions)
1. `App` - 186 edges
2. `SessionId` - 167 edges
3. `ChannelId` - 159 edges
4. `ClientError` - 155 edges
5. `ClientSession` - 110 edges
6. `BotError` - 107 edges
7. `ClientController` - 94 edges
8. `Bot` - 82 edges
9. `ControlMessage` - 81 edges
10. `ClientSnapshot` - 80 edges

## Surprising Connections (you probably didn't know these)
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `set_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/screen_share.rs`
- 2-file cycle: `crates/mumina-client-core/src/video/sender.rs -> crates/mumina-client-core/src/video/share_audio_tx.rs -> crates/mumina-client-core/src/video/sender.rs`
- 2-file cycle: `crates/mumina-video/src/lib.rs -> crates/mumina-video/src/screen_encoder.rs -> crates/mumina-video/src/lib.rs`
- 2-file cycle: `crates/mumina-video/src/encoder.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/encoder.rs`

## Communities (187 total, 24 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.03
Nodes (58): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_next() (+50 more)

### Community 1 - "MfmPlayer"
Cohesion: 0.05
Nodes (33): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter, create_linux_backend(), EV_KEY (+25 more)

### Community 2 - "MfmPlayer"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 3 - "src/engine.rs"
Cohesion: 0.07
Nodes (30): chat_event(), map_event(), to_chat_message_view(), AttachmentMetaDto, ChatMessageDto, PublicKeyBytes, ServerError, Crypto (+22 more)

### Community 4 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 5 - "capture/linux.rs"
Cohesion: 0.06
Nodes (33): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), next_token() (+25 more)

### Community 6 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 7 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 8 - "voice.rs"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 9 - "ClientController"
Cohesion: 0.06
Nodes (43): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+35 more)

### Community 10 - "AudioError"
Cohesion: 0.07
Nodes (29): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+21 more)

### Community 11 - "share_audio/linux.rs"
Cohesion: 0.08
Nodes (39): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+31 more)

### Community 12 - "screen_share.rs"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 13 - "App"
Cohesion: 0.08
Nodes (23): App, install(), on_event(), start_event_pump(), on_window_event(), reader(), shutdown(), install() (+15 more)

### Community 14 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (25): an_older_server_is_reported_as_unsupported(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+17 more)

### Community 15 - "ClientSettings"
Cohesion: 0.09
Nodes (22): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+14 more)

### Community 16 - "ClientController"
Cohesion: 0.10
Nodes (26): attachment(), error(), next_upload(), notice(), open(), pick_uploads(), post(), publish() (+18 more)

### Community 17 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (25): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DenoiserStatus, Bypassed, DpdfNetActive (+17 more)

### Community 18 - "src/engine.rs"
Cohesion: 0.08
Nodes (25): ShareAudioCapture, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close() (+17 more)

### Community 19 - "dpdfnet.rs"
Cohesion: 0.12
Nodes (10): audio_config_from_settings(), ClientController, ClientSnapshot, ChatMessageDeleted, ChatMessageUpdated, StateChanged, VoiceTelemetry, ControllerState (+2 more)

### Community 20 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (42): CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_SUBPIXEL, DrawCustomWord, DrawGameSettings (+34 more)

### Community 21 - "mumina-client-core/src/files.rs"
Cohesion: 0.09
Nodes (40): cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, install(), jump_to_hit(), load_all() (+32 more)

### Community 22 - "ClientController"
Cohesion: 0.11
Nodes (18): BridgePeer, to_peer_view(), format_pubkey_fingerprint(), ChannelInfo, PeerInfo, ScreenShareInfo, SessionId, VoiceDatagram (+10 more)

### Community 23 - "cache.rs"
Cohesion: 0.08
Nodes (27): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+19 more)

### Community 24 - "ffmpeg.rs"
Cohesion: 0.07
Nodes (14): PendingHistoryMap, broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream() (+6 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.08
Nodes (33): encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, SharePipelineParams, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates() (+25 more)

### Community 26 - "NetError"
Cohesion: 0.06
Nodes (27): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+19 more)

### Community 27 - "video.rs"
Cohesion: 0.08
Nodes (19): DrawUi, PALETTE, invite(), leave(), mark_invited(), on_snapshot(), open_game(), show_window() (+11 more)

### Community 28 - "media_output.rs"
Cohesion: 0.08
Nodes (21): ClientController, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto (+13 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 30 - "SessionId"
Cohesion: 0.08
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 31 - "SessionId"
Cohesion: 0.11
Nodes (22): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+14 more)

### Community 32 - "audio_file.rs"
Cohesion: 0.12
Nodes (27): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+19 more)

### Community 33 - "Playlist"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 34 - "capture/windows.rs"
Cohesion: 0.08
Nodes (19): frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_video_thumb(), frame(), jpeg(), JpegCompositor (+11 more)

### Community 36 - "ytdlp.rs"
Cohesion: 0.13
Nodes (18): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json() (+10 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 39 - "VideoError"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 40 - "video_relay.rs"
Cohesion: 0.11
Nodes (29): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+21 more)

### Community 41 - "jpeg.rs"
Cohesion: 0.19
Nodes (5): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageRaw, ChannelId

### Community 42 - "mumina-client-core/src/lib.rs"
Cohesion: 0.15
Nodes (5): DrawGame, Effects, Player, WordPick, compact()

### Community 43 - "draw/window.rs"
Cohesion: 0.08
Nodes (12): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, BotAudioMode, MusicStereo, VoiceMono, BotConfig (+4 more)

### Community 44 - "mixer.rs"
Cohesion: 0.10
Nodes (23): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated(), legacy_jpeg_era_screen_share_defaults_upgrade_to_1080p60(), legacy_keepalive_migrates_to_fast_dead_peer_detection(), OpusFrameDurationMs (+15 more)

### Community 45 - "clipboard.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 46 - "MdxCapture"
Cohesion: 0.10
Nodes (27): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+19 more)

### Community 47 - "jpeg.rs"
Cohesion: 0.11
Nodes (8): is_would_block(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, run(), setup(), Shared, State

### Community 48 - "JitterBuffer"
Cohesion: 0.11
Nodes (13): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 49 - "Bot"
Cohesion: 0.11
Nodes (17): list_screen_sources(), open_screen_capturer(), SyntheticScreenCapturer, DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open() (+9 more)

### Community 50 - "server.rs"
Cohesion: 0.07
Nodes (13): AudioEngine, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket, RemoveSender, SetNormalizer (+5 more)

### Community 51 - "server.rs"
Cohesion: 0.12
Nodes (15): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss() (+7 more)

### Community 52 - "share_audio/mod.rs"
Cohesion: 0.09
Nodes (31): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+23 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.09
Nodes (24): Local, age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, LocalDrawGame, state(), stroke() (+16 more)

### Community 54 - "instant"
Cohesion: 0.09
Nodes (17): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), interleave_addrs_alternates_families(), LAST_ADDR_CONNECT_TIMEOUT (+9 more)

### Community 55 - "media.rs"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 56 - "WatchPartyState"
Cohesion: 0.12
Nodes (26): clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install(), join_party() (+18 more)

### Community 57 - "media.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 58 - "video_relay.rs"
Cohesion: 0.13
Nodes (6): format_progress_bar(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 59 - "mumina_loopback.cpp"
Cohesion: 0.16
Nodes (24): SharedFileDto, chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions(), LIBRARY_EVENT_CAPACITY, LibraryRemoval (+16 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.08
Nodes (15): ChatHistoryPageView, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible (+7 more)

### Community 61 - "attach.rs"
Cohesion: 0.14
Nodes (6): measure_track_loudness_db(), CachedTrack, safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 62 - "BotCommand"
Cohesion: 0.10
Nodes (21): ControllerEvent, ChatError, ChatMessage, DrawGame, SharedFilesChanged, on_draw_game_event(), after_model_installed(), ClientController (+13 more)

### Community 63 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (19): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+11 more)

### Community 64 - "media.rs"
Cohesion: 0.10
Nodes (23): MAX_DRAW_WORD_CHARS, CHOOSE_TIME, CustomWord, MAX_CUSTOM_WORDS_TOTAL, MAX_PLAYERS, remaining_ms(), REVEAL_TIME, builtin_list_is_clean_and_unique() (+15 more)

### Community 65 - "pathbuf"
Cohesion: 0.09
Nodes (10): main(), resource_dirs(), Bundle, .ALL, Bot, Server, bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE (+2 more)

### Community 66 - "updater.rs"
Cohesion: 0.10
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 67 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 68 - "mumina-update/src/main.rs"
Cohesion: 0.15
Nodes (14): position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek, WatchPartyState, ActiveWatchParty (+6 more)

### Community 69 - "ControlMessage"
Cohesion: 0.07
Nodes (29): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+21 more)

### Community 70 - "ControlMessage"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), LOW_TIME_MS (+9 more)

### Community 71 - "draw/view.rs"
Cohesion: 0.16
Nodes (26): ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension(), file(), filtering_sorting_and_counts() (+18 more)

### Community 72 - "draw_game/engine.rs"
Cohesion: 0.15
Nodes (24): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 73 - "src/install.rs"
Cohesion: 0.13
Nodes (22): CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES, from_hex() (+14 more)

### Community 74 - "models.rs"
Cohesion: 0.10
Nodes (23): ConnectParams, SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted (+15 more)

### Community 75 - "x11.rs"
Cohesion: 0.12
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 76 - "mumina-update/src/main.rs"
Cohesion: 0.12
Nodes (21): host_arch(), UpdateError, Bundle, Failed, Http, Io, Manifest, Signature (+13 more)

### Community 77 - "SessionEvent"
Cohesion: 0.13
Nodes (15): OpQueue, queue_merges_extends(), canvas_refuses_points_past_the_cap(), DrawCanvas, DrawOp, Clear, Extend, Fill (+7 more)

### Community 78 - "sink.rs"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.11
Nodes (11): ConnectResult, Connected, TofuMismatch, TofuPrompt, identity_export_import_persists_and_rejects_invalid(), temp_dir(), next_event_matching(), connect() (+3 more)

### Community 80 - "with"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 81 - "draw_game/mod.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 82 - "h264.rs"
Cohesion: 0.13
Nodes (12): MAX_MEDIA_PLAYERS, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerHub, PlayerEntry (+4 more)

### Community 83 - "bridge_e2e.rs"
Cohesion: 0.15
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 84 - "Bundle"
Cohesion: 0.12
Nodes (4): ActiveLocalShare, ClientController, SharePipeline, ScreenCapturer

### Community 85 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.15
Nodes (12): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+4 more)

### Community 86 - "with"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 87 - "mumina_music_bot.rs"
Cohesion: 0.12
Nodes (9): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, ShareAudioDecoder, ShareAudioEncoder, stereo_opus_round_trip_keeps_the_tone(), synthetic_source_is_paced_in_real_time() (+1 more)

### Community 88 - "DecodedPixelFormat"
Cohesion: 0.11
Nodes (11): ClientController, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerInfo, MediaPlayerOptions (+3 more)

### Community 89 - "ClientEngine"
Cohesion: 0.17
Nodes (3): VideoSink, VideoSinkHub, VideoStreamTelemetry

### Community 90 - "draw_game/mod.rs"
Cohesion: 0.22
Nodes (8): DrawGameSummary, deliver(), event(), handle_draw_game_request(), Outbound, ServerState, spawn_draw_game_ticker(), TICK_INTERVAL

### Community 91 - "release.rs"
Cohesion: 0.18
Nodes (3): clamp_u8(), DrawingSurface, Rect

### Community 92 - "MffEncoder"
Cohesion: 0.15
Nodes (10): compute_rms_db(), bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone(), sine_frame() (+2 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.13
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 94 - "mumina-bot/src/main.rs"
Cohesion: 0.17
Nodes (10): BOT_SAMPLE_RATE_HZ, Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session() (+2 more)

### Community 95 - "release.rs"
Cohesion: 0.19
Nodes (22): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+14 more)

### Community 96 - "mumina_music_bot.rs"
Cohesion: 0.13
Nodes (11): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+3 more)

### Community 97 - "mumina-bot/src/main.rs"
Cohesion: 0.15
Nodes (7): DEFAULT_REPO, Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 98 - "encode_cbor_frame"
Cohesion: 0.13
Nodes (8): SHARE_AUDIO_RATE_HZ, CUSHION_MS, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player, ShareAudioStats, spawn_player()

### Community 99 - "thumbnails.rs"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 100 - "sink.rs"
Cohesion: 0.15
Nodes (14): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+6 more)

### Community 101 - "draw_surface.rs"
Cohesion: 0.12
Nodes (9): answer(), handle_files_stream(), generate(), handle_thumbnail_stream(), MAX_CACHED, MAX_SOURCE_BYTES, REQUEST_TIMEOUT, ServerStore (+1 more)

### Community 102 - "MffEncoderConfig"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 103 - "MffEncoderConfig"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 104 - "music_bot_e2e.rs"
Cohesion: 0.17
Nodes (10): DecodedFrame, SinkState, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode (+2 more)

### Community 105 - "FilesFrame"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 106 - "encode_cbor_frame"
Cohesion: 0.13
Nodes (19): a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ChannelCreated, ChannelUpdated, DrawGame (+11 more)

### Community 107 - "vad_calibration.rs"
Cohesion: 0.15
Nodes (10): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier, is_active() (+2 more)

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 109 - "links.rs"
Cohesion: 0.21
Nodes (16): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS, edits_apply() (+8 more)

### Community 110 - "MffEncoder"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 111 - "MffEncoderConfig"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 112 - "windows_dxgi.rs"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 113 - "src/signature.rs"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 114 - "format_cert_fingerprint"
Cohesion: 0.27
Nodes (17): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir() (+9 more)

### Community 115 - "super"
Cohesion: 0.16
Nodes (10): DownloadedMedia, MAX_INLINE_IMAGE_PREVIEW_BYTES, PLAYABLE_MEDIA_MIMES, SAFE_IMAGE_PREVIEW_MIMES, SharedFilesHandle, to_view(), can_manage_shared_file(), FILES_LIST_PAGE (+2 more)

### Community 116 - "src/signature.rs"
Cohesion: 0.16
Nodes (9): CHECKPOINT_EVERY, FILL_TOLERANCE, js_round(), js_rounding_matches_math_round(), MAX_CHECKPOINTS, q(), replay_reproduces_identical_pixels(), stroke() (+1 more)

### Community 117 - "env"
Cohesion: 0.12
Nodes (18): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+10 more)

### Community 118 - "connect.rs"
Cohesion: 0.20
Nodes (13): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+5 more)

### Community 119 - "env"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 120 - "ActivateHandler"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 121 - "music/controller.rs"
Cohesion: 0.24
Nodes (4): decodes_packets_and_tracks_levels(), Inner, Level, ShareAudioRx

### Community 122 - "jobs"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 123 - "Input"
Cohesion: 0.23
Nodes (11): Action, Emit, None, Pick, Preview, clamp_point(), eraser_fill_and_picker(), Input (+3 more)

### Community 124 - "env"
Cohesion: 0.22
Nodes (4): VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 125 - "connect_cancel.rs"
Cohesion: 0.22
Nodes (10): default_model_manifest(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), temp_dir() (+2 more)

### Community 126 - "thumb.rs"
Cohesion: 0.20
Nodes (11): MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, THUMB_JPEG_QUALITY, playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate() (+3 more)

### Community 127 - "ActivateHandler"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 128 - "draw_input.rs"
Cohesion: 0.21
Nodes (13): constrain(), LiveStroke, MIN_POINT_SPACING, preview_path(), shape_points(), ShapeDrag, shapes_constrain_and_double_corners(), SMOOTHING_FOLLOW (+5 more)

### Community 129 - "thumbs.rs"
Cohesion: 0.18
Nodes (7): Local, MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 130 - "src/view.rs"
Cohesion: 0.28
Nodes (13): apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected(), meter_level(), meter_maps_db_range(), on_disconnected(), peer_row() (+5 more)

### Community 132 - "screen_sharing.rs"
Cohesion: 0.18
Nodes (11): MUSIC_HELP_TEXT, MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, PlaybackStatus, Loading (+3 more)

### Community 133 - "mumina-client-core"
Cohesion: 0.14
Nodes (13): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+5 more)

### Community 134 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 135 - "draw.rs"
Cohesion: 0.15
Nodes (6): FLUSH_MS, MAX_CHAT, PAINT_MS, MAX_DIAMETER_PX, sanitize_op(), W

### Community 136 - "X11ScreenCapturer"
Cohesion: 0.23
Nodes (5): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 137 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 138 - "tests/media_playback.rs"
Cohesion: 0.35
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 139 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.42
Nodes (3): find_model(), ModelInstallStatus, ModelManager

### Community 140 - "include"
Cohesion: 0.22
Nodes (6): DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 141 - "mumina-video/build.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 142 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 143 - "mumina-protocol"
Cohesion: 0.45
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 144 - "publish-release"
Cohesion: 0.24
Nodes (4): poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 145 - "mumina-client-core"
Cohesion: 0.20
Nodes (8): Tool, Brush, Ellipse, Eraser, Fill, Line, Picker, Rect

### Community 146 - "fuzzy.rs"
Cohesion: 0.44
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 147 - "ClipboardAttachment"
Cohesion: 0.25
Nodes (8): attachment_from_offers(), ClipboardAttachment, FilePath, Image, offers_prefer_existing_files_then_images(), oversized_or_empty_images_are_skipped(), read_with_tool(), run_cmd()

### Community 148 - "mumina-client-core"
Cohesion: 0.28
Nodes (6): DenoiserBackend, Bypass, DpdfNet, controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 149 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 150 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 151 - "tests/signature.rs"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 152 - "manifest.json"
Cohesion: 0.46
Nodes (6): DrawGameView, connect(), controller(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 153 - ".drop_party_player_outside"
Cohesion: 0.43
Nodes (5): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx()

### Community 154 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 155 - "shared_files.rs"
Cohesion: 0.57
Nodes (6): SharedFilesView, connect(), find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 157 - "F"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 158 - "Handle"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 159 - "publish-release"
Cohesion: 0.29
Nodes (5): VideoCodec, H264, Jpeg, JpegTiles, Opus

### Community 160 - "on"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 161 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 162 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 163 - "Action"
Cohesion: 0.40
Nodes (4): Action, Clear, Fill, Stroke

### Community 164 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 165 - "matrix"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 167 - "matrix"
Cohesion: 0.50
Nodes (3): models, note, schema_version

## Knowledge Gaps
- **494 isolated node(s):** `audio_codec`, `duration_ms`, `has_audio`, `has_video`, `height` (+489 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1438 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **24 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `jpeg.rs` to `src/view.rs`, `src/engine.rs`, `screen_sharing.rs`, `mumina-client-core`, `ClientController`, `AudioError`, `include`, `ChatFrame`, `src/engine.rs`, `dpdfnet.rs`, `mumina-protocol/src/lib.rs`, `mumina-client-core/src/files.rs`, `ClientController`, `ffmpeg.rs`, `screen_share.rs`, `NetError`, `media_output.rs`, `model_auto_install.rs`, `hw/mod.rs`, `ChannelId`, `.drop_party_player_outside`, `draw/window.rs`, `mumina_ffmpeg.cpp`, `instant`, `mumina_loopback.cpp`, `draw_game/engine.rs`, `media_player/mod.rs`, `mumina-update/src/main.rs`, `ControlMessage`, `draw/view.rs`, `models.rs`, `mumina-client-core/src/watch_party.rs`, `draw_game/mod.rs`, `mumina-bot/src/main.rs`, `mumina_music_bot.rs`, `thumbnails.rs`, `super`, `env`?**
  _High betweenness centrality (0.067) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `audio_codec`, `duration_ms`, `has_audio` to the rest of the system?**
  _494 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.03364197530864198 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `ClientController` to `src/view.rs`, `src/engine.rs`, `mumina-protocol/src/lib.rs`, `ClientController`, `share_audio/linux.rs`, `ClientSettings`, `src/engine.rs`, `dpdfnet.rs`, `mumina-protocol/src/lib.rs`, `ffmpeg.rs`, `screen_share.rs`, `.drop_party_player_outside`, `media_output.rs`, `ChannelId`, `mumina-client-core/src/lib.rs`, `draw/window.rs`, `JitterBuffer`, `server.rs`, `server.rs`, `mumina_ffmpeg.cpp`, `instant`, `media.rs`, `media_player/mod.rs`, `media.rs`, `mumina-update/src/main.rs`, `ControlMessage`, `models.rs`, `Bundle`, `mumina-client-core/src/watch_party.rs`, `ClientEngine`, `draw_game/mod.rs`, `mumina-bot/src/main.rs`, `release.rs`, `encode_cbor_frame`, `thumbnails.rs`, `sink.rs`, `music_bot_e2e.rs`, `env`, `env`, `music/controller.rs`?**
  _High betweenness centrality (0.061) - this node is a cross-community bridge._
- **Should `MfmPlayer` be split into smaller, more focused modules?**
  _Cohesion score 0.05017543859649123 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `media_output.rs` to `share_audio/linux.rs`, `include`, `Mumina Self-Hosting & Packaging Guide`, `mumina-net/src/lib.rs`, `src/engine.rs`, `dpdfnet.rs`, `ffmpeg.rs`, `screen_share.rs`, `NetError`, `model_auto_install.rs`, `SessionId`, `ChannelId`, `v0.1.0-alpha.1.md`, `jpeg.rs`, `mixer.rs`, `instant`, `draw_game/engine.rs`, `BotCommand`, `models.rs`, `h264.rs`, `Bundle`, `DecodedPixelFormat`, `bot_e2e.rs`, `FilesFrame`, `format_cert_fingerprint`, `super`, `env`, `connect_cancel.rs`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._