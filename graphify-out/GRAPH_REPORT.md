# Graph Report - Mumina  (2026-12-10)

## Corpus Check
- 163 files · ~212,317 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 40 file(s) not represented in the graph (top: .slint 23, (none) 4, .service 4)

## Summary
- 4403 nodes · 11464 edges · 171 communities (144 shown, 27 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 401 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `53f093dc`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientSession
- mumina-crypto/src/lib.rs
- mumina-audio/src/lib.rs
- store.rs
- capture/linux.rs
- hotkeys/linux.rs
- AudioError
- draw.rs
- sender.rs
- BotError
- desktop/src/chat.rs
- dpdfnet.rs
- server.rs
- run_bridge
- audio_file.rs
- ClientSettings
- Mumina Architecture
- src/controller.rs
- super
- voice.rs
- mumina_loopback.cpp
- share_audio/linux.rs
- ClientController
- ControlMessage
- ffmpeg.rs
- ytdlp.rs
- Bot
- video.rs
- NetError
- normalizer.rs
- SessionId
- CapturedFrame
- mumina-net/src/lib.rs
- Playlist
- capture/windows.rs
- hw/mod.rs
- MfmPlayer
- ChannelId
- share_audio_rx.rs
- MusicCommand
- video_relay.rs
- jpeg.rs
- protocol.rs
- ChatFrame
- mixer.rs
- clipboard.rs
- MdxCapture
- App
- JitterBuffer
- mumina-client-core/src/watch_party.rs
- AudioEngine
- music/controller.rs
- share_audio/mod.rs
- mumina_ffmpeg.cpp
- ProtocolError
- media.rs
- duration
- mumina-protocol/src/lib.rs
- engine_tests.rs
- BotEvent
- draw/view.rs
- attach.rs
- BotCommand
- VideoSinkHub
- DrawUi
- MuminaServer
- updater.rs
- arc
- advanced_settings_telemetry.rs
- view.rs
- sink.rs
- draw_game/engine.rs
- VideoError
- src/install.rs
- models.rs
- draw_game/mod.rs
- h264.rs
- SessionEvent
- duration
- DrawingSurface
- src/session.rs
- ClientEngine
- src/window.rs
- serialize
- super
- settings_map.rs
- release.rs
- format_cert_fingerprint
- ActiveLocalShare
- draw_surface.rs
- ActivateHandler
- thumb.rs
- MffEncoder
- bridge_e2e.rs
- Bundle
- tests/install.rs
- VideoFrame
- mumina-bot/src/main.rs
- share_audio.rs
- vad_calibration.rs
- write_cbor_frame
- draw_input.rs
- MffEncoderConfig
- screen_sharing.rs
- BridgeEvent
- music_bot_e2e.rs
- resampler.rs
- model_install.rs
- VideoSink
- mumina-update/src/main.rs
- tests/draw_game.rs
- decode_loop
- windows_dxgi.rs
- calibration.rs
- with
- share_audio/windows.rs
- src/signature.rs
- env
- connect.rs
- bridge/mod.rs
- bot_e2e.rs
- connect_cancel.rs
- BridgeCommand
- AppCapture
- .start_screen_share
- mumina_bot_bridge.rs
- screen_share_audio.rs
- OpQueue
- package-desktop
- env
- bot.rs
- tests.rs
- path
- MediaDownloadResponse
- mumina-client-core/src/lib.rs
- matrix
- mumina-client-core
- fuzzy.rs
- MediaUploadResponse
- tests/signature.rs
- Mumina Self-Hosting & Packaging Guide
- include
- mumina-video/build.rs
- DelayEstimator
- model_auto_install.rs
- screen_share.rs
- publish-release
- on
- dpdfnet_controller.rs
- v0.1.0-alpha.2.md
- v0.1.0-alpha.1.md
- manifest.json
- .drop_party_player_outside
- build-appimage.sh

## God Nodes (most connected - your core abstractions)
1. `SessionId` - 167 edges
2. `ChannelId` - 153 edges
3. `App` - 146 edges
4. `ClientError` - 134 edges
5. `BotError` - 107 edges
6. `ClientSession` - 104 edges
7. `ClientController` - 88 edges
8. `Bot` - 82 edges
9. `ControlMessage` - 81 edges
10. `ClientSnapshot` - 74 edges

## Surprising Connections (you probably didn't know these)
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `detail()` --references--> `ScreenShareInfo`  [EXTRACTED]
  apps/desktop/src/video.rs → crates/mumina-protocol/src/lib.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `set_pending()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `crates/mumina-protocol/src/draw_game.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/draw_game.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/screen_share.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`

## Communities (171 total, 27 thin omitted)

### Community 0 - "ClientSession"
Cohesion: 0.04
Nodes (23): DownloadedMedia, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto (+15 more)

### Community 1 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 2 - "mumina-audio/src/lib.rs"
Cohesion: 0.06
Nodes (32): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), DenoiserStatus, Bypassed (+24 more)

### Community 3 - "store.rs"
Cohesion: 0.08
Nodes (28): AttachmentMetaDto, ChatMessageDto, ServerError, Crypto, Io, Net, Protocol, Sqlite (+20 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.05
Nodes (37): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+29 more)

### Community 5 - "hotkeys/linux.rs"
Cohesion: 0.05
Nodes (31): init(), open_log_file(), TeeGuard, TeeLogWriter, create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE (+23 more)

### Community 6 - "AudioError"
Cohesion: 0.06
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 7 - "draw.rs"
Cohesion: 0.10
Nodes (12): FLUSH_MS, MAX_CHAT, PAINT_MS, PALETTE, invite(), leave(), mark_invited(), on_snapshot() (+4 more)

### Community 8 - "sender.rs"
Cohesion: 0.07
Nodes (22): ShareAudioCapture, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close() (+14 more)

### Community 9 - "BotError"
Cohesion: 0.06
Nodes (31): measure_track_loudness_db(), probe_file_duration_ms(), BotError, Audio, Client, Config, Crypto, FingerprintMismatch (+23 more)

### Community 10 - "desktop/src/chat.rs"
Cohesion: 0.08
Nodes (46): on_event(), cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, install(), jump_to_hit() (+38 more)

### Community 11 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 12 - "server.rs"
Cohesion: 0.12
Nodes (14): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+6 more)

### Community 13 - "run_bridge"
Cohesion: 0.19
Nodes (10): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, ready_event(), run_bridge(), serve() (+2 more)

### Community 14 - "audio_file.rs"
Cohesion: 0.09
Nodes (34): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+26 more)

### Community 15 - "ClientSettings"
Cohesion: 0.09
Nodes (27): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+19 more)

### Community 16 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 17 - "src/controller.rs"
Cohesion: 0.10
Nodes (24): LiveAudioParams, audio_config_from_settings(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs() (+16 more)

### Community 18 - "super"
Cohesion: 0.05
Nodes (24): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_capture_stream(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor(), pick_f32_config() (+16 more)

### Community 19 - "voice.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 20 - "mumina_loopback.cpp"
Cohesion: 0.10
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 21 - "share_audio/linux.rs"
Cohesion: 0.26
Nodes (18): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph(), Graph (+10 more)

### Community 22 - "ClientController"
Cohesion: 0.13
Nodes (8): ClientController, ClientSnapshot, ChatMessage, StateChanged, VoiceTelemetry, ControllerState, ReconnectTarget, run_reconnect_loop()

### Community 23 - "ControlMessage"
Cohesion: 0.06
Nodes (45): BridgePeer, DrawGameSummary, ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth (+37 more)

### Community 24 - "ffmpeg.rs"
Cohesion: 0.12
Nodes (27): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+19 more)

### Community 25 - "ytdlp.rs"
Cohesion: 0.12
Nodes (17): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json(), ResolvedPlaylist (+9 more)

### Community 27 - "video.rs"
Cohesion: 0.08
Nodes (17): frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), frame(), jpeg(), JpegCompositor, Rgba (+9 more)

### Community 28 - "NetError"
Cohesion: 0.09
Nodes (20): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, NetError (+12 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 30 - "SessionId"
Cohesion: 0.15
Nodes (7): SessionId, CustomWord, DrawGame, Effects, Player, WordPick, compact()

### Community 31 - "CapturedFrame"
Cohesion: 0.10
Nodes (22): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+14 more)

### Community 32 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (10): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, tofu_probe_policy_captures_observed_fingerprint(), TofuCertVerifier (+2 more)

### Community 33 - "Playlist"
Cohesion: 0.13
Nodes (6): format_progress_bar(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 34 - "capture/windows.rs"
Cohesion: 0.07
Nodes (41): list_screen_sources(), open_screen_capturer(), SyntheticScreenCapturer, BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT (+33 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.09
Nodes (27): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+19 more)

### Community 36 - "MfmPlayer"
Cohesion: 0.03
Nodes (58): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_next() (+50 more)

### Community 37 - "ChannelId"
Cohesion: 0.19
Nodes (5): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageRaw, ChannelId

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 39 - "MusicCommand"
Cohesion: 0.09
Nodes (31): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+23 more)

### Community 40 - "video_relay.rs"
Cohesion: 0.11
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 41 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 42 - "protocol.rs"
Cohesion: 0.27
Nodes (6): BRIDGE_PROTOCOL_VERSION, decode_pcm_s16le_b64(), encode_pcm_s16le_b64(), pcm_decode_rejects_bad_input(), pcm_encode_clips_out_of_range_samples(), pcm_roundtrip_is_exact_for_16_bit_values()

### Community 43 - "ChatFrame"
Cohesion: 0.09
Nodes (28): bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory (+20 more)

### Community 44 - "mixer.rs"
Cohesion: 0.13
Nodes (14): encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all() (+6 more)

### Community 45 - "clipboard.rs"
Cohesion: 0.11
Nodes (29): CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard(), copy_global_bytes() (+21 more)

### Community 46 - "MdxCapture"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 47 - "App"
Cohesion: 0.12
Nodes (13): App, install(), start_event_pump(), install(), load_share_sources(), open_channel_dialog(), open_channel_menu(), open_peer_menu() (+5 more)

### Community 48 - "JitterBuffer"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 49 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.17
Nodes (15): party_status(), ClientController, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerStatus (+7 more)

### Community 50 - "AudioEngine"
Cohesion: 0.06
Nodes (18): AudioEngine, AudioEngineConfig, build_denoiser(), DenoiserEngineConfig, handle_playback_cmd(), OnePoleHpf, PlaybackCommand, Clear (+10 more)

### Community 51 - "music/controller.rs"
Cohesion: 0.18
Nodes (12): MUSIC_HELP_TEXT, MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, PlaybackStatus, Loading (+4 more)

### Community 52 - "share_audio/mod.rs"
Cohesion: 0.11
Nodes (15): open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioDecoder, ShareAudioEncoder (+7 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 54 - "ProtocolError"
Cohesion: 0.09
Nodes (24): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+16 more)

### Community 55 - "media.rs"
Cohesion: 0.12
Nodes (24): ShareChoices, clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install() (+16 more)

### Community 56 - "duration"
Cohesion: 0.20
Nodes (16): add_bookmark(), busy(), codec_text(), edit_bookmarks(), install(), key_name(), on_snapshot(), open() (+8 more)

### Community 57 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (73): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, LocalDrawGame, state(), stroke(), canvas_refuses_points_past_the_cap() (+65 more)

### Community 58 - "engine_tests.rs"
Cohesion: 0.19
Nodes (22): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+14 more)

### Community 59 - "BotEvent"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 60 - "draw/view.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), LOW_TIME_MS (+9 more)

### Community 61 - "attach.rs"
Cohesion: 0.13
Nodes (22): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+14 more)

### Community 62 - "BotCommand"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 65 - "MuminaServer"
Cohesion: 0.12
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 66 - "updater.rs"
Cohesion: 0.16
Nodes (24): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 67 - "arc"
Cohesion: 0.13
Nodes (10): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry (+2 more)

### Community 68 - "advanced_settings_telemetry.rs"
Cohesion: 0.14
Nodes (8): ConnectResult, Connected, TofuMismatch, TofuPrompt, identity_export_import_persists_and_rejects_invalid(), temp_dir(), next_event_matching(), temp_dir()

### Community 69 - "view.rs"
Cohesion: 0.19
Nodes (15): on_telemetry(), sync(), apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected(), meter_level(), meter_maps_db_range() (+7 more)

### Community 70 - "sink.rs"
Cohesion: 0.12
Nodes (16): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+8 more)

### Community 71 - "draw_game/engine.rs"
Cohesion: 0.07
Nodes (35): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, MAX_DRAW_GUESS_CHARS, MAX_DRAW_WORD_CHARS (+27 more)

### Community 72 - "VideoError"
Cohesion: 0.09
Nodes (15): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+7 more)

### Community 73 - "src/install.rs"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 74 - "models.rs"
Cohesion: 0.16
Nodes (13): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy() (+5 more)

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.12
Nodes (20): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+12 more)

### Community 76 - "h264.rs"
Cohesion: 0.13
Nodes (20): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+12 more)

### Community 77 - "SessionEvent"
Cohesion: 0.12
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+13 more)

### Community 78 - "duration"
Cohesion: 0.09
Nodes (18): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry, position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause (+10 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.15
Nodes (6): clamp_u8(), DrawingSurface, Rect, replay_reproduces_identical_pixels(), stroke(), strokes_fill_and_undo_follow_protocol_rules()

### Community 80 - "src/session.rs"
Cohesion: 0.06
Nodes (19): PendingHistoryMap, SessionNetworkStats, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame() (+11 more)

### Community 81 - "ClientEngine"
Cohesion: 0.11
Nodes (9): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings() (+1 more)

### Community 82 - "src/window.rs"
Cohesion: 0.20
Nodes (8): install(), is_printable(), key_event(), matches_hotkey(), ptt(), ptt_allowed(), release_ptt(), start_resize()

### Community 83 - "serialize"
Cohesion: 0.12
Nodes (11): ClientController, DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, MediaPlayerInfo, MediaPlayerOptions, WATCH_PARTY_SEEK_COOLDOWN (+3 more)

### Community 84 - "super"
Cohesion: 0.18
Nodes (3): HALF_WINDOW_MS, MAX_BAD_PER_BUNDLE, STATE_FILE

### Community 85 - "settings_map.rs"
Cohesion: 0.19
Nodes (17): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS, edits_apply() (+9 more)

### Community 86 - "release.rs"
Cohesion: 0.15
Nodes (7): DEFAULT_REPO, Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 87 - "format_cert_fingerprint"
Cohesion: 0.31
Nodes (15): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs() (+7 more)

### Community 88 - "ActiveLocalShare"
Cohesion: 0.13
Nodes (4): ActiveLocalShare, ClientController, encoder_config_from_settings(), ScreenCapturer

### Community 89 - "draw_surface.rs"
Cohesion: 0.11
Nodes (11): Action, Clear, Fill, Stroke, CHECKPOINT_EVERY, FILL_TOLERANCE, js_round(), js_rounding_matches_math_round() (+3 more)

### Community 91 - "thumb.rs"
Cohesion: 0.18
Nodes (14): decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY, playback_available(), plays_raw_video_frames_in_order_with_timestamps() (+6 more)

### Community 92 - "MffEncoder"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 93 - "bridge_e2e.rs"
Cohesion: 0.22
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 94 - "Bundle"
Cohesion: 0.13
Nodes (8): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), bad_versions_round_trip_and_cap(), UpdateState

### Community 95 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 96 - "VideoFrame"
Cohesion: 0.20
Nodes (10): ReceivedVideoFrame, WriterEvent, Audio, Restart, Video, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives() (+2 more)

### Community 97 - "mumina-bot/src/main.rs"
Cohesion: 0.17
Nodes (9): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session(), is_watch_party_mime() (+1 more)

### Community 98 - "share_audio.rs"
Cohesion: 0.25
Nodes (11): list_apps(), support(), tool_on_path(), list_share_audio_apps(), share_audio_support(), ShareAudioApp, ShareAudioMode, Application (+3 more)

### Community 99 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 100 - "write_cbor_frame"
Cohesion: 0.22
Nodes (4): VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 101 - "draw_input.rs"
Cohesion: 0.09
Nodes (33): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+25 more)

### Community 102 - "MffEncoderConfig"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 103 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 104 - "BridgeEvent"
Cohesion: 0.15
Nodes (13): BridgeEvent, Channels, Chat, ConnectFailed, Disconnected, Error, PeerJoined, PeerLeft (+5 more)

### Community 105 - "music_bot_e2e.rs"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 106 - "resampler.rs"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 107 - "model_install.rs"
Cohesion: 0.10
Nodes (20): ControllerEvent, ChatError, ChatMessageDeleted, ChatMessageUpdated, DrawGame, on_draw_game_event(), after_model_installed(), ClientController (+12 more)

### Community 108 - "VideoSink"
Cohesion: 0.19
Nodes (11): DecodedFrame, SinkState, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode (+3 more)

### Community 109 - "mumina-update/src/main.rs"
Cohesion: 0.12
Nodes (21): host_arch(), UpdateError, Bundle, Failed, Http, Io, Manifest, Signature (+13 more)

### Community 110 - "tests/draw_game.rs"
Cohesion: 0.27
Nodes (7): ClientController, DrawGameView, connect(), controller(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 111 - "decode_loop"
Cohesion: 0.10
Nodes (22): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+14 more)

### Community 112 - "windows_dxgi.rs"
Cohesion: 0.27
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 113 - "calibration.rs"
Cohesion: 0.24
Nodes (9): Calibration, finish(), install(), NOISE_SECS, sample(), SPEECH_SECS, start(), stop() (+1 more)

### Community 114 - "with"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 115 - "share_audio/windows.rs"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 116 - "src/signature.rs"
Cohesion: 0.14
Nodes (10): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier, is_active() (+2 more)

### Community 117 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 118 - "connect.rs"
Cohesion: 0.20
Nodes (13): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+5 more)

### Community 119 - "bridge/mod.rs"
Cohesion: 0.18
Nodes (6): chat_event(), COMMAND_QUEUE, EVENT_QUEUE, map_event(), BridgeAttachment, BridgeChannel

### Community 120 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 121 - "connect_cancel.rs"
Cohesion: 0.30
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 122 - "BridgeCommand"
Cohesion: 0.22
Nodes (10): execute(), run_ordered_commands(), BridgeCommand, JoinChannel, Quit, SendFile, SendMessage, SetVoiceState (+2 more)

### Community 125 - ".start_screen_share"
Cohesion: 0.36
Nodes (3): ClientController, OpenedShareAudio, ShareAudioRequest

### Community 128 - "mumina_bot_bridge.rs"
Cohesion: 0.14
Nodes (11): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+3 more)

### Community 132 - "screen_share_audio.rs"
Cohesion: 0.48
Nodes (4): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 134 - "package-desktop"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 135 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 136 - "bot.rs"
Cohesion: 0.07
Nodes (14): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, BotAudioMode, MusicStereo, VoiceMono, BotConfig (+6 more)

### Community 138 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 141 - "MediaDownloadResponse"
Cohesion: 0.67
Nodes (3): MediaDownloadResponse, Err, Ok

### Community 143 - "mumina-client-core/src/lib.rs"
Cohesion: 0.09
Nodes (16): ChatHistoryPageView, guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), PLAYABLE_MEDIA_MIMES, SAFE_IMAGE_PREVIEW_MIMES (+8 more)

### Community 144 - "matrix"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 145 - "mumina-client-core"
Cohesion: 0.49
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 146 - "fuzzy.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 148 - "MediaUploadResponse"
Cohesion: 0.67
Nodes (3): MediaUploadResponse, Err, Ok

### Community 149 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 150 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 151 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 154 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 156 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 158 - "screen_share.rs"
Cohesion: 0.15
Nodes (11): SharePipelineParams, ParameterSetCache, CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, ScreenEncoder (+3 more)

### Community 159 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 160 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 161 - "dpdfnet_controller.rs"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 162 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 164 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 166 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

## Knowledge Gaps
- **475 isolated node(s):** `Loading`, `Ready`, `Failed`, `Stroke`, `Fill` (+470 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1339 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **27 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `SessionId` to `ClientSession`, `bot.rs`, `sender.rs`, `server.rs`, `run_bridge`, `src/controller.rs`, `super`, `voice.rs`, `ClientController`, `ControlMessage`, `screen_share.rs`, `hw/mod.rs`, `share_audio_rx.rs`, `video_relay.rs`, `protocol.rs`, `mixer.rs`, `JitterBuffer`, `mumina-client-core/src/watch_party.rs`, `AudioEngine`, `ProtocolError`, `mumina-protocol/src/lib.rs`, `engine_tests.rs`, `BotEvent`, `VideoSinkHub`, `sink.rs`, `draw_game/engine.rs`, `draw_game/mod.rs`, `SessionEvent`, `duration`, `src/session.rs`, `ActiveLocalShare`, `VideoFrame`, `mumina-bot/src/main.rs`, `share_audio.rs`, `BridgeEvent`, `VideoSink`, `bridge/mod.rs`, `.start_screen_share`?**
  _High betweenness centrality (0.079) - this node is a cross-community bridge._
- **What connects `Loading`, `Ready`, `Failed` to the rest of the system?**
  _475 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientSession` be split into smaller, more focused modules?**
  _Cohesion score 0.03570269393054203 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ChannelId` to `mumina_bot_bridge.rs`, `ClientSession`, `store.rs`, `bot.rs`, `sender.rs`, `desktop/src/chat.rs`, `server.rs`, `mumina-client-core/src/lib.rs`, `src/controller.rs`, `ClientController`, `ControlMessage`, `Bot`, `screen_share.rs`, `CapturedFrame`, `.drop_party_player_outside`, `protocol.rs`, `ChatFrame`, `mumina-client-core/src/watch_party.rs`, `music/controller.rs`, `ProtocolError`, `mumina-protocol/src/lib.rs`, `BotEvent`, `VideoError`, `draw_game/mod.rs`, `SessionEvent`, `duration`, `src/session.rs`, `serialize`, `VideoFrame`, `mumina-bot/src/main.rs`, `write_cbor_frame`, `BridgeEvent`, `bridge/mod.rs`, `BridgeCommand`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.057511737089201875 - nodes in this community are weakly interconnected._
- **Why does `ControlMessage` connect `ControlMessage` to `ClientSession`, `ChannelId`, `video_relay.rs`, `draw_game/mod.rs`, `ChatFrame`, `server.rs`, `duration`, `src/session.rs`, `ProtocolError`, `mumina-protocol/src/lib.rs`, `SessionId`?**
  _High betweenness centrality (0.048) - this node is a cross-community bridge._
- **Should `mumina-audio/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06101190476190476 - nodes in this community are weakly interconnected._