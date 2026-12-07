# Graph Report - Mumina  (2026-12-07)

## Corpus Check
- 123 files · ~150,779 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 2, .icns 1)

## Summary
- 3349 nodes · 8060 edges · 167 communities (125 shown, 42 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 243 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2c6f51aa`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- sink.rs
- ffmpeg.rs
- src-tauri/src/main.rs
- hotkeys/linux.rs
- store.rs
- mumina_media.cpp
- ClientSession
- env
- mumina-net/src/lib.rs
- dpdfnet.rs
- session.rs
- mumina-client-core/src/lib.rs
- controller.rs
- run_capture_thread
- ServerError
- store.rs
- capture/linux.rs
- ServerState
- mumina-net/src/lib.rs
- ProtocolError
- controller.rs
- diagnostics.rs
- mumina-audio/src/lib.rs
- ClientSession
- MfmPlayer
- run_capture_thread
- Mutex
- controller_mvp.rs
- SessionId
- VorbisStftProcessor
- framing.rs
- MuminaServer
- AudioError
- ChatPane.tsx
- Denoiser
- dpdfnet.rs
- CryptoError
- NetError
- voice_loopback.rs
- mumina-server/src/main.rs
- video_protocol.rs
- NetError
- generate_self_signed_cert
- StreamKind
- bench_dpdfnet.rs
- ControllerEvent
- mumina-server/src/main.rs
- pathbuf
- VideoError
- ConnectResult
- deserialize
- media_player/session.rs
- AtomicBool
- AtomicU16
- HotkeyBackendStatus
- voice_loopback.rs
- Command
- models.rs
- manifest.json
- build.rs
- store.rs
- MffEncoderConfig
- src/session.rs
- media_player/mod.rs
- mumina-bot/src/main.rs
- media_output.rs
- Bot
- controller_mvp.rs
- ConnectDialog.tsx
- ProtocolError
- ChannelInfo
- WatchPartyWindow.tsx
- ScreenCapturer
- ChatFrame
- jobs
- env
- voice.rs
- write_stream_kind
- Mumina Self-Hosting & Packaging Guide
- react
- mumina-client-core/src/watch_party.rs
- mumina-video/build.rs
- model_auto_install.rs
- tests.rs
- tests/media_playback.rs
- verify-windows
- publish-release
- on
- default.json
- MfmInfo
- v0.1.0-alpha.2.md
- media_player/session.rs
- with
- controller/media_playback.rs
- mumina-client-core
- v0.1.0-alpha.1.md
- MffSrcFormat
- manifest.json
- dpdfnet_controller.rs
- BotCommand
- AppState
- StreamKind
- mumina-bot/src/lib.rs
- bot_e2e.rs
- env
- ControllerState
- VideoSink
- duration
- VideoSinkHub
- BotEvent
- diagnostics.rs
- controller/watch_party.rs
- include
- bot.rs
- screen_sharing.rs
- audio_file.rs
- video/mod.rs
- TeeGuard
- VideoPull
- format_cert_fingerprint
- chat_and_media.rs
- serialize
- DelayEstimator
- TofuProbePolicy
- join_watch_party
- MediaPlayerCommand
- package-bot-linux
- media_player_control
- ConnectResult
- update_settings
- export_diagnostic_bundle
- get_video_codec_status
- save_media_to_downloads

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 121 edges
2. `ChannelId` - 103 edges
3. `SessionId` - 102 edges
4. `ClientSession` - 94 edges
5. `ControlMessage` - 71 edges
6. `ClientController` - 66 edges
7. `isTauriRuntime()` - 59 edges
8. `VideoError` - 59 edges
9. `App()` - 53 edges
10. `AppState` - 50 edges

## Surprising Connections (you probably didn't know these)
- `4.6 UI Rules (Windows 7 Aero, Strictly Zero Animations)` --references--> `ClientSettings`  [INFERRED]
  AGENTS.md → apps/desktop/ui/src/types.ts
- `Settings Page: Basic vs. Exhaustive Advanced Mode` --references--> `ClientSettings`  [INFERRED]
  ARCHITECTURE.md → apps/desktop/ui/src/types.ts
- `4.3 Reliable Multiplexed Streams` --references--> `AttachmentMetaDto`  [INFERRED]
  ARCHITECTURE.md → apps/desktop/ui/src/types.ts
- `AppState` --references--> `ClientController`  [EXTRACTED]
  apps/desktop/src-tauri/src/main.rs → crates/mumina-client-core/src/controller.rs
- `PullQuery` --references--> `VideoPullMode`  [EXTRACTED]
  apps/desktop/src-tauri/src/video_protocol.rs → crates/mumina-client-core/src/video/sink.rs

## Import Cycles
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/hw/mod.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/config.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/config.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-server/src/server.rs -> crates/mumina-server/src/watch_party.rs -> crates/mumina-server/src/server.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `crates/mumina-server/src/state.rs -> crates/mumina-server/src/watch_party.rs -> crates/mumina-server/src/state.rs`
- 2-file cycle: `crates/mumina-video/src/encoder.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/encoder.rs`
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`

## Communities (167 total, 42 thin omitted)

### Community 0 - "sink.rs"
Cohesion: 0.14
Nodes (12): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+4 more)

### Community 1 - "ffmpeg.rs"
Cohesion: 0.11
Nodes (29): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+21 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.08
Nodes (13): download_media(), DownloadedMediaDto, fetch_chat_history(), get_media_playback_support(), list_devices(), list_models(), list_screen_sources(), MediaPlaybackSupportDto (+5 more)

### Community 3 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 4 - "store.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 5 - "mumina_media.cpp"
Cohesion: 0.08
Nodes (21): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_load() (+13 more)

### Community 6 - "ClientSession"
Cohesion: 0.05
Nodes (7): ChatMessageDeletedEvent, ControllerState, ChatHistoryPageRaw, ClientSession, ChatError, SessionNetworkStats, ChannelId

### Community 7 - "env"
Cohesion: 0.15
Nodes (41): App(), levelDbToPercent(), matchesPttEvent(), ChannelDialog(), ContextMenu(), browserPreviewSnapshot, createChannel(), deleteChannel() (+33 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.12
Nodes (23): requestVideoKeyframe(), VideoCodec, VideoRenderMode, avcCodecString(), DecodedPictureView, JpegTile, nalUnits(), parseJpegTiles() (+15 more)

### Community 9 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (13): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, Fixed3xRateAdapter, HOP_16K_SAMPLES (+5 more)

### Community 10 - "session.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (9): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings() (+1 more)

### Community 12 - "controller.rs"
Cohesion: 0.06
Nodes (23): sanitize_download_filename(), unique_destination_path(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest (+15 more)

### Community 13 - "run_capture_thread"
Cohesion: 0.19
Nodes (8): build_capture_stream(), build_playback_stream(), OnePoleHpf, pick_f32_config(), pick_input_config(), pick_output_config(), run_capture_thread(), select_input_device()

### Community 14 - "ServerError"
Cohesion: 0.05
Nodes (42): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+34 more)

### Community 15 - "store.rs"
Cohesion: 0.07
Nodes (18): ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress, InvalidInput (+10 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.05
Nodes (35): extract_portal_stream(), GrimCapturer, has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions(), next_token() (+27 more)

### Community 17 - "ServerState"
Cohesion: 0.13
Nodes (11): PeerInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS, ServerState, SessionRegistration (+3 more)

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (13): AudioEngine, AudioEngineConfig, DenoiserEngineConfig, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket (+5 more)

### Community 19 - "ProtocolError"
Cohesion: 0.06
Nodes (38): ALPN_PROTOCOL, AttachmentMetaDto, bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), ChannelInfo, chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated (+30 more)

### Community 20 - "controller.rs"
Cohesion: 0.07
Nodes (29): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+21 more)

### Community 21 - "diagnostics.rs"
Cohesion: 0.08
Nodes (31): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+23 more)

### Community 22 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (27): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), DenoiserStatus (+19 more)

### Community 23 - "ClientSession"
Cohesion: 0.10
Nodes (8): MAX_OPUS_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES, OpusConfig, OpusEncoder, OpusFrameDuration, Ms10, Ms20, Ms40

### Community 24 - "MfmPlayer"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 25 - "run_capture_thread"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 26 - "Mutex"
Cohesion: 0.09
Nodes (32): list_screen_sources(), BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC() (+24 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.10
Nodes (26): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+18 more)

### Community 28 - "SessionId"
Cohesion: 0.06
Nodes (54): ConnectDialogProps, ContextMenuProps, ContextMenuState, ContextMenuTarget, exportDiagnosticBundle(), exportIdentityKey(), getLogDir(), importIdentityKey() (+46 more)

### Community 29 - "VorbisStftProcessor"
Cohesion: 0.10
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 30 - "framing.rs"
Cohesion: 0.17
Nodes (4): ClientController, ClientSnapshot, StateChanged, live_params_from_settings()

### Community 31 - "MuminaServer"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 32 - "AudioError"
Cohesion: 0.08
Nodes (15): ensure_ort_initialized(), parse_csv_f32(), AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, Denoiser (+7 more)

### Community 33 - "ChatPane.tsx"
Cohesion: 0.07
Nodes (60): ChannelDialogMode, ChannelDialogProps, ChatPane(), ChatPaneProps, formatBytes(), formatTimestamp(), guessMimeType(), isPreviewableImage() (+52 more)

### Community 34 - "Denoiser"
Cohesion: 0.11
Nodes (22): av_err(), copy_err(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_convert(), mff_decoder_receive() (+14 more)

### Community 35 - "dpdfnet.rs"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 36 - "CryptoError"
Cohesion: 0.12
Nodes (11): SharePipelineParams, CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims(), ScreenEncoder (+3 more)

### Community 37 - "NetError"
Cohesion: 0.12
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 38 - "voice_loopback.rs"
Cohesion: 0.07
Nodes (28): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+20 more)

### Community 39 - "mumina-server/src/main.rs"
Cohesion: 0.13
Nodes (10): ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot, MIN_FORCED_IDR_SPACING, ShareControl, SharePipeline, spawn_share_pipeline() (+2 more)

### Community 40 - "video_protocol.rs"
Cohesion: 0.18
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 41 - "NetError"
Cohesion: 0.24
Nodes (7): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 42 - "generate_self_signed_cert"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 43 - "StreamKind"
Cohesion: 0.16
Nodes (11): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all(), SenderChannel (+3 more)

### Community 44 - "bench_dpdfnet.rs"
Cohesion: 0.15
Nodes (20): RefreshIcon(), getVideoCodecStatus(), listScreenSources(), FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), ScreenShareDialogProps, applyPreset() (+12 more)

### Community 45 - "ControllerEvent"
Cohesion: 0.09
Nodes (26): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+18 more)

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.11
Nodes (18): decoder_free(), mff_decoder_close(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open(), MffDecoder, ctx, frame (+10 more)

### Community 47 - "pathbuf"
Cohesion: 0.08
Nodes (21): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+13 more)

### Community 48 - "VideoError"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 49 - "ConnectResult"
Cohesion: 0.12
Nodes (20): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, ControlError (+12 more)

### Community 50 - "deserialize"
Cohesion: 0.11
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 51 - "media_player/session.rs"
Cohesion: 0.19
Nodes (9): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), open_audio(), PlaybackClock (+1 more)

### Community 52 - "AtomicBool"
Cohesion: 0.40
Nodes (10): steps, steps, steps, if, name, run, uses, working-directory (+2 more)

### Community 53 - "AtomicU16"
Cohesion: 0.08
Nodes (16): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_PORT (+8 more)

### Community 54 - "HotkeyBackendStatus"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 55 - "voice_loopback.rs"
Cohesion: 0.18
Nodes (3): sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback()

### Community 56 - "Command"
Cohesion: 0.24
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 57 - "models.rs"
Cohesion: 0.13
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 58 - "manifest.json"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 59 - "build.rs"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 60 - "store.rs"
Cohesion: 0.06
Nodes (34): ChatHistoryPageView, ChatMessageView, DownloadedMedia, SavedMediaInfo, to_chat_message_view(), format_pubkey_fingerprint(), ChatMessageDto, PublicKeyBytes (+26 more)

### Community 61 - "MffEncoderConfig"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 62 - "src/session.rs"
Cohesion: 0.06
Nodes (14): PendingHistoryMap, broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream() (+6 more)

### Community 63 - "media_player/mod.rs"
Cohesion: 0.13
Nodes (12): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, MediaPlayerInfo (+4 more)

### Community 64 - "mumina-bot/src/main.rs"
Cohesion: 0.17
Nodes (9): Cli, display_name(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session(), guess_mime_from_filename(), is_watch_party_mime() (+1 more)

### Community 65 - "media_output.rs"
Cohesion: 0.06
Nodes (19): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_denoiser(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor(), select_output_device(), SharedAudioState (+11 more)

### Community 66 - "Bot"
Cohesion: 0.07
Nodes (11): Bot, BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io (+3 more)

### Community 67 - "controller_mvp.rs"
Cohesion: 0.16
Nodes (3): connect_server(), identity_export_import_persists_and_rejects_invalid(), temp_dir()

### Community 68 - "ConnectDialog.tsx"
Cohesion: 0.36
Nodes (8): ConnectDialog(), formatAddress(), resolveAddress(), Target, ConnectIcon(), connectServer(), parseInviteUri(), ConnectResult

### Community 69 - "ProtocolError"
Cohesion: 0.09
Nodes (24): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownVideoCodec, UnsupportedVersion (+16 more)

### Community 70 - "ChannelInfo"
Cohesion: 0.25
Nodes (9): package-desktop, if, name, needs, runs-on, strategy, strategy, fail-fast (+1 more)

### Community 71 - "WatchPartyWindow.tsx"
Cohesion: 0.15
Nodes (25): PauseIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), mediaPlayerControl(), mediaPlayerStatus(), mediaPullBaseUrl(), openMediaPlayer() (+17 more)

### Community 72 - "ScreenCapturer"
Cohesion: 0.24
Nodes (7): has_command(), open_linux_capturer(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, open_windows_capturer(), CaptureConfig

### Community 73 - "ChatFrame"
Cohesion: 0.25
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 74 - "jobs"
Cohesion: 0.18
Nodes (10): jobs, package-server-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 75 - "env"
Cohesion: 0.20
Nodes (10): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET, FFMPEG_WIN_SHA256, ORT_NUPKG_SHA256 (+2 more)

### Community 76 - "voice.rs"
Cohesion: 0.09
Nodes (15): VoiceChunk, ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, run_listener(), SEQ_RESTART_WINDOW, SPEAK_FRAME (+7 more)

### Community 77 - "write_stream_kind"
Cohesion: 0.25
Nodes (3): VideoTrackSender, write_cbor_frame(), write_stream_kind()

### Community 78 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 79 - "react"
Cohesion: 0.11
Nodes (21): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePaneProps (+13 more)

### Community 80 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.12
Nodes (13): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+5 more)

### Community 81 - "mumina-video/build.rs"
Cohesion: 0.60
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 82 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 83 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 84 - "tests/media_playback.rs"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 85 - "verify-windows"
Cohesion: 0.29
Nodes (7): run, verify-windows, defaults, shell, defaults, name, runs-on

### Community 86 - "publish-release"
Cohesion: 0.25
Nodes (8): publish-release, contents, if, name, needs, permissions, runs-on, steps

### Community 87 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 88 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 89 - "MfmInfo"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 90 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 91 - "media_player/session.rs"
Cohesion: 0.14
Nodes (13): ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, OpenReply, PlayerShared (+5 more)

### Community 92 - "with"
Cohesion: 0.20
Nodes (10): with, cache, cache-dependency-path, components, if-no-files-found, key, name, node-version (+2 more)

### Community 94 - "mumina-client-core"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 95 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 96 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 97 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 98 - "dpdfnet_controller.rs"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 100 - "BotCommand"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 101 - "AppState"
Cohesion: 0.14
Nodes (31): AppState, close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server(), download_model() (+23 more)

### Community 102 - "StreamKind"
Cohesion: 0.22
Nodes (7): UnknownStreamKind, StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 103 - "mumina-bot/src/lib.rs"
Cohesion: 0.10
Nodes (5): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget, BOT_SAMPLE_RATE_HZ

### Community 106 - "bot_e2e.rs"
Cohesion: 0.13
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 109 - "env"
Cohesion: 0.29
Nodes (7): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, NO_STRIP, TAG, env

### Community 119 - "ControllerState"
Cohesion: 0.14
Nodes (11): audio_config_from_settings(), ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, VoiceTelemetry, ControllerState (+3 more)

### Community 120 - "VideoSink"
Cohesion: 0.23
Nodes (3): SinkState, VideoSink, VideoStreamTelemetry

### Community 121 - "duration"
Cohesion: 0.22
Nodes (7): ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock(), seek_clamps_and_play_after_end_restarts(), ServerState, WatchPartyChange

### Community 122 - "VideoSinkHub"
Cohesion: 0.19
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 123 - "BotEvent"
Cohesion: 0.13
Nodes (15): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+7 more)

### Community 124 - "diagnostics.rs"
Cohesion: 0.18
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 125 - "controller/watch_party.rs"
Cohesion: 0.18
Nodes (6): ClientController, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 128 - "include"
Cohesion: 0.33
Nodes (6): arch, ort_native, ort_target, os, target, include

### Community 139 - "bot.rs"
Cohesion: 0.15
Nodes (3): connect_one(), CONNECT_TIMEOUT, BotConfig

### Community 140 - "screen_sharing.rs"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 141 - "audio_file.rs"
Cohesion: 0.31
Nodes (13): decode_audio_bytes(), decode_audio_file(), decode_with_ffmpeg(), encode_wav_pcm16(), is_wav(), MAX_SPEAK_SAMPLES, MAX_SPEAK_SECONDS, parse_wav() (+5 more)

### Community 142 - "video/mod.rs"
Cohesion: 0.20
Nodes (8): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, PULL_KIND_DECODED, PULL_KIND_EMPTY, PULL_KIND_ENCODED, PULL_KIND_GONE

### Community 143 - "TeeGuard"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 144 - "VideoPull"
Cohesion: 0.18
Nodes (9): DecodedFrame, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded (+1 more)

### Community 145 - "format_cert_fingerprint"
Cohesion: 0.47
Nodes (11): auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs(), controller_tofu_lifecycle_channel_roster_and_controls(), reconnecting_with_approved_replacement_certificate_updates_saved_pin(), temp_dir() (+3 more)

### Community 147 - "serialize"
Cohesion: 0.29
Nodes (6): position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek

### Community 148 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 150 - "join_watch_party"
Cohesion: 0.40
Nodes (5): join_watch_party(), open_media_player(), PictureFormatDto, I420, Rgba

### Community 151 - "MediaPlayerCommand"
Cohesion: 0.40
Nodes (5): MediaPlayerCommand, Pause, Play, Seek, SetVolume

### Community 152 - "package-bot-linux"
Cohesion: 0.40
Nodes (5): package-bot-linux, if, name, needs, runs-on

### Community 154 - "ConnectResult"
Cohesion: 0.50
Nodes (4): ConnectResult, Connected, TofuMismatch, TofuPrompt

## Knowledge Gaps
- **313 isolated node(s):** `I420`, `Rgba`, `ChatDeleted`, `PeerLeft`, `ChannelsChanged` (+308 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1060 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **42 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `ClientSession` to `bot.rs`, `controller.rs`, `store.rs`, `ServerState`, `ProtocolError`, `serialize`, `controller.rs`, `framing.rs`, `AudioError`, `CryptoError`, `voice_loopback.rs`, `mumina-server/src/main.rs`, `ConnectResult`, `store.rs`, `src/session.rs`, `mumina-bot/src/main.rs`, `Bot`, `ProtocolError`, `ChatFrame`, `voice.rs`, `write_stream_kind`, `mumina-client-core/src/watch_party.rs`, `ControllerState`, `duration`, `VideoSinkHub`, `BotEvent`, `diagnostics.rs`, `controller/watch_party.rs`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `ChatDeleted` to the rest of the system?**
  _313 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `sink.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.13852813852813853 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `ServerState` to `sink.rs`, `ClientSession`, `session.rs`, `bot.rs`, `controller.rs`, `VideoPull`, `mumina-net/src/lib.rs`, `ProtocolError`, `serialize`, `run_capture_thread`, `VorbisStftProcessor`, `framing.rs`, `CryptoError`, `voice_loopback.rs`, `mumina-server/src/main.rs`, `StreamKind`, `ConnectResult`, `src/session.rs`, `mumina-bot/src/main.rs`, `media_output.rs`, `ProtocolError`, `voice.rs`, `mumina-client-core/src/watch_party.rs`, `ControllerState`, `VideoSink`, `duration`, `VideoSinkHub`, `BotEvent`?**
  _High betweenness centrality (0.048) - this node is a cross-community bridge._
- **Should `ffmpeg.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.1099290780141844 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `store.rs` to `ClientSession`, `mumina-client-core/src/lib.rs`, `controller.rs`, `diagnostics.rs`, `VorbisStftProcessor`, `framing.rs`, `AudioError`, `mumina-server/src/main.rs`, `NetError`, `pathbuf`, `ConnectResult`, `HotkeyBackendStatus`, `models.rs`, `src/session.rs`, `media_player/mod.rs`, `write_stream_kind`, `media_player/session.rs`, `controller/media_playback.rs`, `diagnostics.rs`, `controller/watch_party.rs`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08143939393939394 - nodes in this community are weakly interconnected._