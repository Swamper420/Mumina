# Graph Report - Mumina  (2026-12-07)

## Corpus Check
- 100 files · ~122,816 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 9 file(s) not represented in the graph (top: (none) 4, .icns 1, .ico 1)

## Summary
- 2685 nodes · 6393 edges · 135 communities (111 shown, 24 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 191 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `eac9a4d0`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- sink.rs
- ffmpeg.rs
- voice_loopback.rs
- hotkeys/linux.rs
- store.rs
- session.rs
- ClientSession
- env
- mumina-net/src/lib.rs
- dpdfnet.rs
- session.rs
- mumina-client-core/src/lib.rs
- controller.rs
- model_manifest.rs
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
- find_model
- run_capture_thread
- Mutex
- controller_mvp.rs
- SessionId
- VorbisStftProcessor
- framing.rs
- MuminaServer
- ScreenSharePane.tsx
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
- MuminaServer
- ServerError
- AtomicBool
- AtomicU16
- HotkeyBackendStatus
- voice_loopback.rs
- Command
- package-desktop
- manifest.json
- build.rs
- store.rs
- MffEncoderConfig
- publish-release
- mumina-video/src/lib.rs
- chat.rs
- arc
- package-server-linux
- duration
- react
- pipeline.rs
- ChannelInfo
- hotkeys/windows.rs
- open_linux_capturer
- ChatFrame
- jobs
- env
- PublicKeyBytes
- write_stream_kind
- Mumina Self-Hosting & Packaging Guide
- pathbuf
- X11ScreenCapturer
- mumina-video/build.rs
- model_auto_install.rs
- extract_portal_stream
- VadHelper.tsx
- verify-windows
- publish-release
- on
- default.json
- WaylandPortalCapturer
- v0.1.0-alpha.2.md
- .encode
- with
- mumina-client-core
- v0.1.0-alpha.1.md
- MffSrcFormat
- manifest.json
- MffOutFormat
- models.rs
- StreamKind
- MuminaServer
- env
- model_manifest.rs
- .update_channel
- ModelAutoInstallState
- ConnectDialog.tsx
- include
- connect_resolved_addrs
- LinuxHotkeyMode
- ConnectResult
- OpusFrameDurationMs
- VideoRenderMode
- DenoiserBackend

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 99 edges
2. `SessionId` - 82 edges
3. `ClientSession` - 73 edges
4. `ChannelId` - 66 edges
5. `ClientController` - 62 edges
6. `VideoError` - 59 edges
7. `ControlMessage` - 58 edges
8. `App()` - 51 edges
9. `isTauriRuntime()` - 50 edges
10. `AudioError` - 47 edges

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
- 2-file cycle: `crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/hw/mod.rs`
- 2-file cycle: `crates/mumina-video/src/lib.rs -> crates/mumina-video/src/screen_encoder.rs -> crates/mumina-video/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-video/src/encoder.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/encoder.rs`
- 2-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 2-file cycle: `crates/mumina-video/src/capture/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/capture/mod.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`

## Communities (135 total, 24 thin omitted)

### Community 0 - "sink.rs"
Cohesion: 0.06
Nodes (38): ReceivedVideoFrame, DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset(), chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread() (+30 more)

### Community 1 - "ffmpeg.rs"
Cohesion: 0.18
Nodes (21): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, H264Decoder, mff_decoder_close(), mff_decoder_convert(), mff_decoder_flush(), mff_decoder_hw_name() (+13 more)

### Community 2 - "voice_loopback.rs"
Cohesion: 0.06
Nodes (47): AppState, connect_server(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server(), download_media() (+39 more)

### Community 3 - "hotkeys/linux.rs"
Cohesion: 0.13
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 4 - "store.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 5 - "session.rs"
Cohesion: 0.09
Nodes (6): guess_mime_from_filename(), ConnectParams, PendingHistoryMap, SessionNetworkStats, VideoTrackSender, write_video_frame()

### Community 6 - "ClientSession"
Cohesion: 0.06
Nodes (7): ChatHistoryPageRaw, ClientSession, ChatError, SharePipelineParams, ChannelId, ChannelInfo, MediaUploadRequest

### Community 7 - "env"
Cohesion: 0.16
Nodes (38): App(), levelDbToPercent(), matchesPttEvent(), ChannelDialog(), ContextMenu(), browserPreviewSnapshot, createChannel(), deleteChannel() (+30 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.10
Nodes (28): requestVideoKeyframe(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile, nalUnits() (+20 more)

### Community 9 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 10 - "session.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.13
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 12 - "controller.rs"
Cohesion: 0.06
Nodes (8): ConnectRequest, parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, PeerAudioOverride, controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 13 - "model_manifest.rs"
Cohesion: 0.08
Nodes (19): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+11 more)

### Community 14 - "ServerError"
Cohesion: 0.05
Nodes (42): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+34 more)

### Community 15 - "store.rs"
Cohesion: 0.06
Nodes (19): DownloadedMedia, ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress (+11 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.10
Nodes (9): PORTAL_TOKEN_SEQ, scrub_appimage_env(), STDERR_TAIL_LINES, X_TRAP_DISPLAY, X_TRAP_ERROR, x_trap_handler(), X_TRAP_LOCK, X_TRAP_PREV (+1 more)

### Community 17 - "ServerState"
Cohesion: 0.12
Nodes (14): PeerView, to_peer_view(), format_pubkey_fingerprint(), PeerInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate (+6 more)

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (10): AudioEngine, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain (+2 more)

### Community 19 - "ProtocolError"
Cohesion: 0.05
Nodes (44): ALPN_PROTOCOL, AttachmentMetaDto, decode_jpeg_tiles(), encode_jpeg_tiles(), MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES (+36 more)

### Community 20 - "controller.rs"
Cohesion: 0.10
Nodes (21): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+13 more)

### Community 21 - "diagnostics.rs"
Cohesion: 0.15
Nodes (15): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated(), legacy_jpeg_era_screen_share_defaults_upgrade_to_1080p60(), MAX_OPUS_BITRATE_KBPS, saved_passwords_are_redacted_and_settings_file_is_user_only() (+7 more)

### Community 22 - "mumina-audio/src/lib.rs"
Cohesion: 0.08
Nodes (23): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DenoiserStatus, Bypassed (+15 more)

### Community 23 - "ClientSession"
Cohesion: 0.07
Nodes (14): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES, OpusConfig (+6 more)

### Community 24 - "find_model"
Cohesion: 0.42
Nodes (3): find_model(), ModelInstallStatus, ModelManager

### Community 25 - "run_capture_thread"
Cohesion: 0.12
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 26 - "Mutex"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 28 - "SessionId"
Cohesion: 0.08
Nodes (40): ChatPaneProps, ConnectDialogProps, exportDiagnosticBundle(), exportIdentityKey(), getLogDir(), importIdentityKey(), openLogFolder(), BASIC_TABS (+32 more)

### Community 29 - "VorbisStftProcessor"
Cohesion: 0.10
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 30 - "framing.rs"
Cohesion: 0.12
Nodes (10): audio_config_from_settings(), ClientController, ClientSnapshot, StateChanged, VoiceTelemetry, ControllerState, live_params_from_settings(), ReconnectTarget (+2 more)

### Community 31 - "MuminaServer"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 32 - "ScreenSharePane.tsx"
Cohesion: 0.27
Nodes (12): codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), ScreenSharePaneProps, setViewerFullscreen(), StageStream, StageTile() (+4 more)

### Community 33 - "ChatPane.tsx"
Cohesion: 0.08
Nodes (52): base64ToBlob(), canPlayVideoMime(), ChatPane(), formatBytes(), formatTimestamp(), guessMimeType(), INLINE_VIDEO_MIMES, isInlineVideo() (+44 more)

### Community 34 - "Denoiser"
Cohesion: 0.11
Nodes (17): av_err(), copy_err(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_convert(), mff_decoder_receive() (+9 more)

### Community 35 - "dpdfnet.rs"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 36 - "CryptoError"
Cohesion: 0.13
Nodes (10): CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims(), ScreenEncoder, H264 (+2 more)

### Community 37 - "NetError"
Cohesion: 0.09
Nodes (26): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+18 more)

### Community 38 - "voice_loopback.rs"
Cohesion: 0.06
Nodes (36): channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted, ChannelUpdated (+28 more)

### Community 39 - "mumina-server/src/main.rs"
Cohesion: 0.10
Nodes (14): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+6 more)

### Community 40 - "video_protocol.rs"
Cohesion: 0.20
Nodes (7): handle(), MAX_PULL_TIMEOUT_MS, parse_query(), parses_encoded_and_decoded_queries(), PullQuery, respond(), SCHEME

### Community 41 - "NetError"
Cohesion: 0.18
Nodes (12): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, after_model_installed(), ClientController, model_settings_changed() (+4 more)

### Community 42 - "generate_self_signed_cert"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 43 - "StreamKind"
Cohesion: 0.17
Nodes (10): encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all(), SenderChannel, soft_limit_sample() (+2 more)

### Community 44 - "bench_dpdfnet.rs"
Cohesion: 0.16
Nodes (17): FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), ScreenShareDialogProps, applyPreset(), FPS_CHOICES, matchPreset(), Props (+9 more)

### Community 45 - "ControllerEvent"
Cohesion: 0.12
Nodes (20): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+12 more)

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.10
Nodes (18): decoder_free(), mff_decoder_close(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open(), MffDecoder, ctx, frame (+10 more)

### Community 47 - "pathbuf"
Cohesion: 0.09
Nodes (17): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen (+9 more)

### Community 48 - "VideoError"
Cohesion: 0.11
Nodes (13): H264Encoder, H264EncoderConfig, H264Encoder, VideoError, Cancelled, CaptureFailed, CaptureUnavailable, CodecUnavailable (+5 more)

### Community 49 - "ConnectResult"
Cohesion: 0.13
Nodes (18): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, ControlError (+10 more)

### Community 50 - "MuminaServer"
Cohesion: 0.13
Nodes (10): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+2 more)

### Community 51 - "ServerError"
Cohesion: 0.17
Nodes (9): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+1 more)

### Community 52 - "AtomicBool"
Cohesion: 0.40
Nodes (10): steps, steps, steps, if, name, run, uses, working-directory (+2 more)

### Community 53 - "AtomicU16"
Cohesion: 0.07
Nodes (18): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_PORT (+10 more)

### Community 54 - "HotkeyBackendStatus"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 55 - "voice_loopback.rs"
Cohesion: 0.13
Nodes (12): compute_rms_db(), INTERNAL_SAMPLE_RATE_HZ, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved() (+4 more)

### Community 56 - "Command"
Cohesion: 0.22
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 57 - "package-desktop"
Cohesion: 0.18
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 58 - "manifest.json"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 59 - "build.rs"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 60 - "store.rs"
Cohesion: 0.11
Nodes (10): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type() (+2 more)

### Community 61 - "MffEncoderConfig"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 62 - "publish-release"
Cohesion: 0.12
Nodes (12): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+4 more)

### Community 63 - "mumina-video/src/lib.rs"
Cohesion: 0.12
Nodes (13): list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, list_windows_sources(), open_windows_capturer(), TILE_SIZE, CaptureConfig (+5 more)

### Community 64 - "chat.rs"
Cohesion: 0.22
Nodes (6): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, sanitize_download_filename(), SavedMediaInfo, unique_destination_path()

### Community 65 - "arc"
Cohesion: 0.16
Nodes (10): create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend (+2 more)

### Community 66 - "package-server-linux"
Cohesion: 0.23
Nodes (7): cfg(), every_available_encoder_honours_forced_idr(), ffmpeg_available(), h264_auto_encoder_round_trip_with_hw_decode(), h264_software_encoder_round_trip(), pattern(), round_trip()

### Community 67 - "duration"
Cohesion: 0.08
Nodes (26): interleave_addrs(), interleave_addrs_alternates_families(), auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching() (+18 more)

### Community 68 - "react"
Cohesion: 0.15
Nodes (10): ChannelDialogMode, ChannelDialogProps, ContextMenuProps, ContextMenuState, ContextMenuTarget, findTooltipTarget(), TooltipLayer(), TooltipState (+2 more)

### Community 69 - "pipeline.rs"
Cohesion: 0.19
Nodes (5): CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 70 - "ChannelInfo"
Cohesion: 0.25
Nodes (9): package-desktop, if, name, needs, runs-on, strategy, strategy, fail-fast (+1 more)

### Community 71 - "hotkeys/windows.rs"
Cohesion: 0.23
Nodes (4): create_windows_backend(), GetAsyncKeyState(), keybind_to_vk(), Win32HotkeyBackend

### Community 72 - "open_linux_capturer"
Cohesion: 0.18
Nodes (9): GrimCapturer, has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), open_linux_capturer(), parse_ppm_p6(), portal_live_capture_produces_frames() (+1 more)

### Community 73 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 74 - "jobs"
Cohesion: 0.18
Nodes (10): jobs, package-server-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 75 - "env"
Cohesion: 0.20
Nodes (10): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET, FFMPEG_WIN_SHA256, ORT_NUPKG_SHA256 (+2 more)

### Community 76 - "PublicKeyBytes"
Cohesion: 0.36
Nodes (6): to_chat_message_view(), ChatMessageDto, PublicKeyBytes, message_crud_pagination_and_encryption_at_rest(), ServerStore, unix_now_ms()

### Community 78 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 79 - "pathbuf"
Cohesion: 0.18
Nodes (6): DecodedPicture, DecodedPixelFormat, I420, Rgba, H264Decoder, REASON

### Community 80 - "X11ScreenCapturer"
Cohesion: 0.19
Nodes (6): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap, XErrorTrap<'a>

### Community 81 - "mumina-video/build.rs"
Cohesion: 0.60
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 82 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 83 - "extract_portal_stream"
Cohesion: 0.25
Nodes (8): extract_portal_stream(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel(), portal_stream_parses_node_id_and_size(), portal_stream_without_size_still_yields_node(), PortalResponseData, PortalStream, start_response_roundtrip()

### Community 84 - "VadHelper.tsx"
Cohesion: 0.27
Nodes (10): suggestVadThresholds(), VadCalibrationResult, VoiceTelemetry, CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB (+2 more)

### Community 85 - "verify-windows"
Cohesion: 0.29
Nodes (7): run, verify-windows, defaults, shell, defaults, name, runs-on

### Community 86 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 87 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 88 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 89 - "WaylandPortalCapturer"
Cohesion: 0.20
Nodes (5): has_command(), next_token(), spawn_stderr_collector(), StderrTail, WaylandPortalCapturer

### Community 90 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 91 - ".encode"
Cohesion: 0.44
Nodes (3): ErrBuf, load(), EncodedPacket

### Community 92 - "with"
Cohesion: 0.20
Nodes (10): with, cache, cache-dependency-path, components, if-no-files-found, key, name, node-version (+2 more)

### Community 94 - "mumina-client-core"
Cohesion: 0.50
Nodes (8): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server, mumina-video

### Community 95 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 96 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 97 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 98 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 100 - "models.rs"
Cohesion: 0.31
Nodes (5): install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), temp_dir(), verified_copy_installs_matching_file(), verified_copy_rejects_checksum_mismatch_without_leaving_files()

### Community 102 - "StreamKind"
Cohesion: 0.20
Nodes (9): read_stream_kind(), read_video_frame(), quic_video_track_uni_stream_round_trip(), StreamKind, Chat, Control, MediaDownload, MediaUpload (+1 more)

### Community 109 - "env"
Cohesion: 0.29
Nodes (7): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, NO_STRIP, TAG, env

### Community 124 - "model_manifest.rs"
Cohesion: 0.33
Nodes (5): default_model_manifest(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry

### Community 125 - ".update_channel"
Cohesion: 0.33
Nodes (4): channel_crud_and_persistence(), sanitize_channel_description(), sanitize_channel_name(), temp_dir()

### Community 126 - "ModelAutoInstallState"
Cohesion: 0.29
Nodes (7): ModelAutoInstallState, Failed, Idle, Installing, ModelInstallSource, Bundled, Download

### Community 127 - "ConnectDialog.tsx"
Cohesion: 0.53
Nodes (5): ConnectDialog(), ConnectIcon(), connectServer(), parseInviteUri(), ConnectResult

### Community 128 - "include"
Cohesion: 0.33
Nodes (6): arch, ort_native, ort_target, os, target, include

### Community 129 - "connect_resolved_addrs"
Cohesion: 0.50
Nodes (5): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt

### Community 130 - "LinuxHotkeyMode"
Cohesion: 0.40
Nodes (5): LinuxHotkeyMode, Auto, Evdev, WaylandPortal, X11

### Community 131 - "ConnectResult"
Cohesion: 0.50
Nodes (4): ConnectResult, Connected, TofuMismatch, TofuPrompt

### Community 132 - "OpusFrameDurationMs"
Cohesion: 0.50
Nodes (4): OpusFrameDurationMs, Ms10, Ms20, Ms40

### Community 133 - "VideoRenderMode"
Cohesion: 0.50
Nodes (4): VideoRenderMode, Auto, Browser, Native

### Community 134 - "DenoiserBackend"
Cohesion: 0.67
Nodes (3): DenoiserBackend, Bypass, DpdfNet

## Knowledge Gaps
- **222 isolated node(s):** `I420`, `Rgba`, `Plc`, `Silence`, `Buffering` (+217 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 852 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **24 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `ServerState` to `sink.rs`, `session.rs`, `ClientSession`, `mumina-server/src/main.rs`, `voice_loopback.rs`, `session.rs`, `StreamKind`, `controller.rs`, `model_manifest.rs`, `ConnectResult`, `mumina-net/src/lib.rs`, `ProtocolError`, `publish-release`, `run_capture_thread`, `VorbisStftProcessor`, `framing.rs`?**
  _High betweenness centrality (0.055) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `Plc` to the rest of the system?**
  _222 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `sink.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05515832482124617 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `store.rs` to `connect_resolved_addrs`, `models.rs`, `session.rs`, `ClientSession`, `pipeline.rs`, `mumina-server/src/main.rs`, `NetError`, `mumina-client-core/src/lib.rs`, `controller.rs`, `write_stream_kind`, `ConnectResult`, `diagnostics.rs`, `HotkeyBackendStatus`, `find_model`, `package-desktop`, `VorbisStftProcessor`, `framing.rs`?**
  _High betweenness centrality (0.039) - this node is a cross-community bridge._
- **Should `voice_loopback.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.058416139716952725 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ClientSession` to `sink.rs`, `session.rs`, `controller.rs`, `store.rs`, `ServerState`, `ProtocolError`, `controller.rs`, `framing.rs`, `CryptoError`, `voice_loopback.rs`, `mumina-server/src/main.rs`, `ConnectResult`, `package-desktop`, `store.rs`, `chat.rs`, `pipeline.rs`, `ChatFrame`, `PublicKeyBytes`, `write_stream_kind`, `.update_channel`?**
  _High betweenness centrality (0.032) - this node is a cross-community bridge._
- **Should `hotkeys/linux.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.13333333333333333 - nodes in this community are weakly interconnected._