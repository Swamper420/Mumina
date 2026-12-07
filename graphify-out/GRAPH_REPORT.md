# Graph Report - Mumina  (2026-12-07)

## Corpus Check
- 123 files · ~150,779 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 2, .icns 1)

## Summary
- 3347 nodes · 8063 edges · 166 communities (121 shown, 45 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 243 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `58e603a9`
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
- bot.rs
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
- sink.rs
- models.rs
- manifest.json
- build.rs
- pathbuf
- mumina-bot/src/main.rs
- src/session.rs
- media_player/mod.rs
- mumina-bot/src/main.rs
- ServerError
- ClientController
- controller_mvp.rs
- ConnectDialog.tsx
- decode_loop
- ChannelInfo
- WatchPartyWindow.tsx
- ScreenCapturer
- ChatFrame
- handle_connection
- env
- voice.rs
- write_stream_kind
- Mumina Self-Hosting & Packaging Guide
- chat.rs
- mumina-client-core/src/watch_party.rs
- mumina-video/src/lib.rs
- model_auto_install.rs
- tests.rs
- tests/media_playback.rs
- verify-windows
- publish-release
- serialize
- default.json
- MfmInfo
- PartyBot
- ScreenSharePane.tsx
- with
- mumina-video/build.rs
- mumina-client-core
- ServerStore
- MffSrcFormat
- manifest.json
- dpdfnet_controller.rs
- reject_auth
- BotCommand
- AppState
- StreamKind
- mumina-bot/src/lib.rs
- File
- ScreenSource
- bot_e2e.rs
- AtomicBool
- AtomicU16
- voice_loopback.rs
- H264EncoderConfig
- AudioDeviceInventory
- AVCodecContext
- EncoderInfo
- KnownServers
- AVFrame
- AVPacket
- AtomicI32
- AtomicU8
- ControllerState
- VideoSink
- duration
- MediaPlayerCommand
- update_settings
- fetch_chat_history
- controller/watch_party.rs
- H264Encoder
- OnceLock
- list_devices
- Device
- HeapCons
- HeapProd

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 121 edges
2. `ChannelId` - 103 edges
3. `SessionId` - 102 edges
4. `ClientSession` - 94 edges
5. `ControlMessage` - 71 edges
6. `ClientController` - 67 edges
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

## Communities (166 total, 45 thin omitted)

### Community 0 - "sink.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 1 - "ffmpeg.rs"
Cohesion: 0.04
Nodes (19): ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress, InvalidInput (+11 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.06
Nodes (46): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+38 more)

### Community 3 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (22): extract_portal_stream(), next_token(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel(), portal_stream_parses_node_id_and_size(), portal_stream_without_size_still_yields_node(), PORTAL_TOKEN_SEQ, PortalResponseData (+14 more)

### Community 4 - "store.rs"
Cohesion: 0.11
Nodes (10): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type() (+2 more)

### Community 6 - "ClientSession"
Cohesion: 0.05
Nodes (44): ALPN_PROTOCOL, AttachmentMetaDto, decode_jpeg_tiles(), encode_jpeg_tiles(), MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES (+36 more)

### Community 7 - "env"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (56): ChatPaneProps, ConnectDialogProps, ContextMenuProps, ContextMenuState, ContextMenuTarget, exportDiagnosticBundle(), exportIdentityKey(), getLogDir() (+48 more)

### Community 9 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (13): catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter, HOP_16K_SAMPLES (+5 more)

### Community 10 - "session.rs"
Cohesion: 0.09
Nodes (19): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+11 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 12 - "controller.rs"
Cohesion: 0.13
Nodes (13): ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, open_audio(), OpenReply (+5 more)

### Community 13 - "run_capture_thread"
Cohesion: 0.07
Nodes (22): ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectResult, Connected (+14 more)

### Community 14 - "ServerError"
Cohesion: 0.06
Nodes (12): Bot, BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io (+4 more)

### Community 15 - "store.rs"
Cohesion: 0.11
Nodes (24): requestVideoKeyframe(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile, nalUnits() (+16 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.07
Nodes (56): ChannelDialogMode, ChannelDialogProps, ChatPane(), formatBytes(), formatTimestamp(), guessMimeType(), isPreviewableImage(), LightboxImage (+48 more)

### Community 17 - "ServerState"
Cohesion: 0.12
Nodes (16): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+8 more)

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.14
Nodes (43): App(), levelDbToPercent(), matchesPttEvent(), ChannelDialog(), ContextMenu(), browserPreviewSnapshot, createChannel(), deleteChannel() (+35 more)

### Community 19 - "ProtocolError"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 20 - "controller.rs"
Cohesion: 0.08
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 21 - "diagnostics.rs"
Cohesion: 0.06
Nodes (42): bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted (+34 more)

### Community 22 - "mumina-audio/src/lib.rs"
Cohesion: 0.13
Nodes (11): PeerInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS, ServerState, SessionRegistration (+3 more)

### Community 23 - "ClientSession"
Cohesion: 0.10
Nodes (6): DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, tls_crypto_provider(), TofuCertVerifier, TofuPolicy

### Community 24 - "MfmPlayer"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 25 - "run_capture_thread"
Cohesion: 0.07
Nodes (14): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES, OpusConfig (+6 more)

### Community 26 - "Mutex"
Cohesion: 0.08
Nodes (31): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+23 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.09
Nodes (24): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter() (+16 more)

### Community 28 - "bot.rs"
Cohesion: 0.15
Nodes (5): connect_one(), CONNECT_TIMEOUT, BotConfig, ServerTarget, ChatHistoryPageRaw

### Community 29 - "VorbisStftProcessor"
Cohesion: 0.09
Nodes (15): audio_config_from_settings(), ClientController, ConnectRequest, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+7 more)

### Community 30 - "framing.rs"
Cohesion: 0.08
Nodes (21): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_load() (+13 more)

### Community 31 - "MuminaServer"
Cohesion: 0.14
Nodes (31): AppState, close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server(), download_model() (+23 more)

### Community 32 - "AudioError"
Cohesion: 0.09
Nodes (15): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, run_listener(), SEQ_RESTART_WINDOW, SPEAK_FRAME, SPEAK_FRAME_SAMPLES (+7 more)

### Community 33 - "ChatPane.tsx"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 34 - "Denoiser"
Cohesion: 0.08
Nodes (13): connect_server(), download_media(), DownloadedMediaDto, export_diagnostic_bundle(), get_media_playback_support(), get_video_codec_status(), list_models(), list_screen_sources() (+5 more)

### Community 35 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 36 - "CryptoError"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 37 - "NetError"
Cohesion: 0.24
Nodes (7): ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock(), seek_clamps_and_play_after_end_restarts(), ServerState, WatchPartyChange

### Community 38 - "voice_loopback.rs"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 39 - "mumina-server/src/main.rs"
Cohesion: 0.08
Nodes (32): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy() (+24 more)

### Community 40 - "video_protocol.rs"
Cohesion: 0.11
Nodes (22): av_err(), copy_err(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_convert(), mff_decoder_receive() (+14 more)

### Community 41 - "NetError"
Cohesion: 0.12
Nodes (11): SharePipelineParams, CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims(), ScreenEncoder (+3 more)

### Community 42 - "generate_self_signed_cert"
Cohesion: 0.08
Nodes (10): AudioEngine, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain (+2 more)

### Community 43 - "StreamKind"
Cohesion: 0.10
Nodes (15): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+7 more)

### Community 44 - "bench_dpdfnet.rs"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 45 - "ControllerEvent"
Cohesion: 0.15
Nodes (26): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), mediaPlayerControl(), mediaPlayerStatus(), mediaPullBaseUrl() (+18 more)

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 47 - "pathbuf"
Cohesion: 0.13
Nodes (19): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+11 more)

### Community 48 - "VideoError"
Cohesion: 0.12
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 49 - "ConnectResult"
Cohesion: 0.13
Nodes (11): H264Decoder, VideoError, Cancelled, CaptureFailed, CaptureUnavailable, CodecUnavailable, DecodeFailed, EncodeFailed (+3 more)

### Community 50 - "deserialize"
Cohesion: 0.09
Nodes (16): JitterBuffer, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats, PlayoutState (+8 more)

### Community 51 - "media_player/session.rs"
Cohesion: 0.09
Nodes (17): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+9 more)

### Community 52 - "AtomicBool"
Cohesion: 0.10
Nodes (19): VoiceChunk, ControllerState, drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player() (+11 more)

### Community 53 - "AtomicU16"
Cohesion: 0.19
Nodes (6): DPDFNET_HOP_SAMPLES, CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 54 - "HotkeyBackendStatus"
Cohesion: 0.14
Nodes (12): JitterBufferConfig, INTERNAL_SAMPLE_RATE_HZ, encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all() (+4 more)

### Community 55 - "voice_loopback.rs"
Cohesion: 0.10
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 56 - "sink.rs"
Cohesion: 0.06
Nodes (39): ReceivedVideoFrame, DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset(), chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread() (+31 more)

### Community 57 - "models.rs"
Cohesion: 0.10
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+13 more)

### Community 58 - "manifest.json"
Cohesion: 0.10
Nodes (16): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, MediaPlayerInfo (+8 more)

### Community 59 - "build.rs"
Cohesion: 0.16
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 60 - "pathbuf"
Cohesion: 0.11
Nodes (5): identity_export_import_persists_and_rejects_invalid(), temp_dir(), next_event_matching(), temp_dir(), REASON

### Community 61 - "mumina-bot/src/main.rs"
Cohesion: 0.10
Nodes (7): main(), BOT_SAMPLE_RATE_HZ, Cli, main(), MAX_ECHO_SECONDS, pick_channel(), run_session()

### Community 62 - "src/session.rs"
Cohesion: 0.11
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 63 - "media_player/mod.rs"
Cohesion: 0.16
Nodes (17): FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), ScreenShareDialogProps, applyPreset(), FPS_CHOICES, matchPreset(), Props (+9 more)

### Community 64 - "mumina-bot/src/main.rs"
Cohesion: 0.11
Nodes (18): decoder_free(), mff_decoder_close(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open(), MffDecoder, ctx, frame (+10 more)

### Community 65 - "ServerError"
Cohesion: 0.13
Nodes (13): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+5 more)

### Community 67 - "controller_mvp.rs"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 68 - "ConnectDialog.tsx"
Cohesion: 0.19
Nodes (5): ClientController, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView

### Community 69 - "decode_loop"
Cohesion: 0.22
Nodes (9): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+1 more)

### Community 70 - "ChannelInfo"
Cohesion: 0.18
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 71 - "WatchPartyWindow.tsx"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 72 - "ScreenCapturer"
Cohesion: 0.13
Nodes (15): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+7 more)

### Community 73 - "ChatFrame"
Cohesion: 0.18
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 74 - "handle_connection"
Cohesion: 0.21
Nodes (10): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+2 more)

### Community 75 - "env"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 76 - "voice.rs"
Cohesion: 0.25
Nodes (7): cfg(), every_available_encoder_honours_forced_idr(), ffmpeg_available(), h264_auto_encoder_round_trip_with_hw_decode(), h264_software_encoder_round_trip(), pattern(), round_trip()

### Community 77 - "write_stream_kind"
Cohesion: 0.24
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 78 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.10
Nodes (19): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, default_transport_config() (+11 more)

### Community 79 - "chat.rs"
Cohesion: 0.18
Nodes (9): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, sanitize_download_filename(), SavedMediaInfo, to_chat_message_view(), unique_destination_path() (+1 more)

### Community 80 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.24
Nodes (7): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 81 - "mumina-video/src/lib.rs"
Cohesion: 0.14
Nodes (11): TILE_SIZE, set_ffmpeg_search_dirs(), PixelFormat, Bgra, Rgb24, Rgba, ScreenSource, ScreenSourceKind (+3 more)

### Community 82 - "model_auto_install.rs"
Cohesion: 0.22
Nodes (4): VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 83 - "tests.rs"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 84 - "tests/media_playback.rs"
Cohesion: 0.13
Nodes (15): GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), open_linux_capturer(), parse_ppm_p6(), portal_live_capture_produces_frames() (+7 more)

### Community 85 - "verify-windows"
Cohesion: 0.31
Nodes (13): decode_audio_bytes(), decode_audio_file(), decode_with_ffmpeg(), encode_wav_pcm16(), is_wav(), MAX_SPEAK_SAMPLES, MAX_SPEAK_SECONDS, parse_wav() (+5 more)

### Community 86 - "publish-release"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 87 - "serialize"
Cohesion: 0.22
Nodes (8): is_watch_party_mime(), mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek

### Community 88 - "default.json"
Cohesion: 0.29
Nodes (15): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete() (+7 more)

### Community 89 - "MfmInfo"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 91 - "ScreenSharePane.tsx"
Cohesion: 0.11
Nodes (21): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane() (+13 more)

### Community 92 - "with"
Cohesion: 0.18
Nodes (6): list_x11_monitors(), list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 93 - "mumina-video/build.rs"
Cohesion: 0.60
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 94 - "mumina-client-core"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 95 - "ServerStore"
Cohesion: 0.47
Nodes (5): ChatMessageDto, PublicKeyBytes, message_crud_pagination_and_encryption_at_rest(), ServerStore, unix_now_ms()

### Community 96 - "MffSrcFormat"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 97 - "manifest.json"
Cohesion: 0.29
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 98 - "dpdfnet_controller.rs"
Cohesion: 0.18
Nodes (10): jobs, package-server-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 99 - "reject_auth"
Cohesion: 0.22
Nodes (3): reject_auth(), run_watcher_video_writer(), spawn_watcher_stream()

### Community 100 - "BotCommand"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 101 - "AppState"
Cohesion: 0.20
Nodes (10): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET, FFMPEG_WIN_SHA256, ORT_NUPKG_SHA256 (+2 more)

### Community 102 - "StreamKind"
Cohesion: 0.40
Nodes (10): steps, steps, steps, if, name, run, uses, working-directory (+2 more)

### Community 103 - "mumina-bot/src/lib.rs"
Cohesion: 0.20
Nodes (10): with, cache, cache-dependency-path, components, if-no-files-found, key, name, node-version (+2 more)

### Community 104 - "File"
Cohesion: 0.51
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 105 - "ScreenSource"
Cohesion: 0.36
Nodes (8): ConnectDialog(), formatAddress(), resolveAddress(), Target, ConnectIcon(), connectServer(), parseInviteUri(), ConnectResult

### Community 106 - "bot_e2e.rs"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 107 - "AtomicBool"
Cohesion: 0.25
Nodes (9): package-desktop, if, name, needs, runs-on, strategy, strategy, fail-fast (+1 more)

### Community 108 - "AtomicU16"
Cohesion: 0.25
Nodes (8): publish-release, contents, if, name, needs, permissions, runs-on, steps

### Community 109 - "voice_loopback.rs"
Cohesion: 0.13
Nodes (4): ConnectParams, sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback()

### Community 111 - "AudioDeviceInventory"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 112 - "AVCodecContext"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 115 - "AVFrame"
Cohesion: 0.29
Nodes (7): run, verify-windows, defaults, shell, defaults, name, runs-on

### Community 116 - "AVPacket"
Cohesion: 0.29
Nodes (7): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, NO_STRIP, TAG, env

### Community 117 - "AtomicI32"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 118 - "AtomicU8"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 119 - "ControllerState"
Cohesion: 0.40
Nodes (5): join_watch_party(), open_media_player(), PictureFormatDto, I420, Rgba

### Community 120 - "VideoSink"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 121 - "duration"
Cohesion: 0.33
Nodes (6): arch, ort_native, ort_target, os, target, include

### Community 122 - "MediaPlayerCommand"
Cohesion: 0.40
Nodes (5): MediaPlayerCommand, Pause, Play, Seek, SetVolume

### Community 125 - "controller/watch_party.rs"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 126 - "H264Encoder"
Cohesion: 0.40
Nodes (5): package-bot-linux, if, name, needs, runs-on

### Community 129 - "Device"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 130 - "HeapCons"
Cohesion: 0.50
Nodes (3): models, note, schema_version

## Knowledge Gaps
- **313 isolated node(s):** `I420`, `Rgba`, `ChatDeleted`, `PeerLeft`, `ChannelsChanged` (+308 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1056 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **45 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `mumina-audio/src/lib.rs` to `ffmpeg.rs`, `mumina_media.cpp`, `ClientSession`, `session.rs`, `run_capture_thread`, `diagnostics.rs`, `bot.rs`, `VorbisStftProcessor`, `AudioError`, `CryptoError`, `NetError`, `NetError`, `generate_self_signed_cert`, `StreamKind`, `deserialize`, `AtomicBool`, `HotkeyBackendStatus`, `voice_loopback.rs`, `sink.rs`, `models.rs`, `mumina-bot/src/main.rs`, `ScreenCapturer`, `handle_connection`, `serialize`, `PartyBot`?**
  _High betweenness centrality (0.047) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `ChatDeleted` to the rest of the system?**
  _313 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `sink.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05516475379489078 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `AtomicBool` to `ffmpeg.rs`, `store.rs`, `mumina_media.cpp`, `ClientSession`, `run_capture_thread`, `ServerError`, `ServerState`, `diagnostics.rs`, `mumina-audio/src/lib.rs`, `bot.rs`, `VorbisStftProcessor`, `NetError`, `NetError`, `StreamKind`, `media_player/session.rs`, `sink.rs`, `models.rs`, `mumina-bot/src/main.rs`, `ServerError`, `ConnectDialog.tsx`, `ScreenCapturer`, `ChatFrame`, `handle_connection`, `chat.rs`, `model_auto_install.rs`, `serialize`, `PartyBot`, `ServerStore`, `MffSrcFormat`?**
  _High betweenness centrality (0.046) - this node is a cross-community bridge._
- **Should `ffmpeg.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0395738203957382 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ffmpeg.rs` to `mumina_media.cpp`, `mumina-client-core/src/lib.rs`, `controller.rs`, `run_capture_thread`, `Mutex`, `VorbisStftProcessor`, `mumina-server/src/main.rs`, `StreamKind`, `media_player/session.rs`, `voice_loopback.rs`, `models.rs`, `manifest.json`, `ClientController`, `ConnectDialog.tsx`, `ChatFrame`, `chat.rs`, `mumina-client-core/src/watch_party.rs`, `model_auto_install.rs`, `default.json`, `voice_loopback.rs`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0647887323943662 - nodes in this community are weakly interconnected._