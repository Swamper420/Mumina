# Graph Report - Mumina  (2026-12-07)

## Corpus Check
- 99 files · ~119,304 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 8 file(s) not represented in the graph (top: (none) 4, .icns 1, .ico 1)

## Summary
- 2700 nodes · 6291 edges · 101 communities (95 shown, 6 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 188 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `38378959`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ipc.ts
- ffmpeg.rs
- src-tauri/src/main.rs
- settings.rs
- capture/linux.rs
- mumina-protocol/src/lib.rs
- session.rs
- env
- mumina-net/src/lib.rs
- mumina-client-core/src/lib.rs
- ClientSession
- mumina-client-core/src/lib.rs
- engine.rs
- models.rs
- model_install.rs
- ClientError
- capture/linux.rs
- package.json
- bundle
- ProtocolError
- controller.rs
- mumina-audio/src/lib.rs
- ClientSnapshot
- ClientError
- voice_loopback.rs
- session.rs
- compilerOptions
- Denoiser
- SessionId
- dpdfnet.rs
- framing.rs
- ServerError
- types.ts
- SettingsDialog
- App.tsx
- AudioError
- ChannelId
- build_tofu_client_config_with_options
- mixer.rs
- diagnostics.rs
- SessionId
- NetError
- ControlMessage
- mixer.rs
- VoiceDatagram
- hw/mod.rs
- VideoError
- Mumina Self-Hosting & Packaging Guide
- screen_sharing.rs
- X11ScreenCapturer
- ServerError
- VideoError
- BypassDenoiser
- mumina-client-core
- voice_loopback.rs
- dpdfnet.rs
- ChatFrame
- ModelAutoInstallState
- manifest.json
- PixelFormat
- store.rs
- ConnectParams
- handle_connection
- on
- ClientEngine
- NetError
- hw_codec.rs
- build_tofu_client_config_with_options
- TofuProbePolicy
- ChannelId
- ModelAutoInstallState
- BypassDenoiser
- open_linux_capturer
- SessionId
- ServerStore
- env
- DecodedPixelFormat
- write_stream_kind
- ChatHistoryPageRaw
- WaylandPortalCapturer
- X11ScreenCapturer
- .encode
- model_auto_install.rs
- v0.1.0-alpha.1.md
- package-server-linux
- manifest.json
- build.rs
- on
- default.json
- extract_portal_stream
- v0.1.0-alpha.2.md
- Command
- with
- XErrorTrap
- ClientBootstrapState
- v0.1.0-alpha.1.md
- MffSrcFormat
- manifest.json
- MffOutFormat
- VadCalibrationQuality

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 99 edges
2. `SessionId` - 82 edges
3. `ClientSession` - 73 edges
4. `ChannelId` - 66 edges
5. `ClientController` - 60 edges
6. `VideoError` - 59 edges
7. `ControlMessage` - 58 edges
8. `AudioError` - 47 edges
9. `isTauriRuntime()` - 46 edges
10. `ServerError` - 43 edges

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
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/hw/stub.rs -> crates/mumina-video/src/hw/mod.rs`
- 2-file cycle: `crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/hw/mod.rs`
- 2-file cycle: `crates/mumina-video/src/capture/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/capture/mod.rs`
- 2-file cycle: `crates/mumina-video/src/encoder.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/encoder.rs`
- 2-file cycle: `crates/mumina-video/src/lib.rs -> crates/mumina-video/src/screen_encoder.rs -> crates/mumina-video/src/lib.rs`
- 2-file cycle: `crates/mumina-video/src/hw/ffmpeg.rs -> crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/hw/ffmpeg.rs`

## Communities (101 total, 6 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.06
Nodes (38): ReceivedVideoFrame, DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset(), chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread() (+30 more)

### Community 1 - "ffmpeg.rs"
Cohesion: 0.18
Nodes (21): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, H264Decoder, mff_decoder_close(), mff_decoder_convert(), mff_decoder_flush(), mff_decoder_hw_name() (+13 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.06
Nodes (47): AppState, connect_server(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server(), download_media() (+39 more)

### Community 3 - "settings.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 5 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (32): ALPN_PROTOCOL, AttachmentMetaDto, channel_crud_control_messages_round_trip(), ChannelInfo, control_message_cbor_round_trip(), ChannelCreated, ChannelUpdated, ScreenShareStarted (+24 more)

### Community 7 - "env"
Cohesion: 0.07
Nodes (55): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+47 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.10
Nodes (28): requestVideoKeyframe(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile, nalUnits() (+20 more)

### Community 9 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 10 - "ClientSession"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 12 - "engine.rs"
Cohesion: 0.06
Nodes (29): audio_config_from_settings(), ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest (+21 more)

### Community 13 - "models.rs"
Cohesion: 0.07
Nodes (19): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+11 more)

### Community 14 - "model_install.rs"
Cohesion: 0.05
Nodes (42): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+34 more)

### Community 15 - "ClientError"
Cohesion: 0.04
Nodes (20): ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress, InvalidInput (+12 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.11
Nodes (5): PORTAL_TOKEN_SEQ, STDERR_TAIL_LINES, X_TRAP_DISPLAY, X_TRAP_ERROR, x_trap_handler()

### Community 17 - "package.json"
Cohesion: 0.15
Nodes (11): PeerInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS, ServerState, SessionRegistration (+3 more)

### Community 18 - "bundle"
Cohesion: 0.08
Nodes (10): AudioEngine, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain (+2 more)

### Community 19 - "ProtocolError"
Cohesion: 0.11
Nodes (20): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+12 more)

### Community 20 - "controller.rs"
Cohesion: 0.08
Nodes (27): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+19 more)

### Community 21 - "mumina-audio/src/lib.rs"
Cohesion: 0.06
Nodes (38): handle(), MAX_PULL_TIMEOUT_MS, parse_query(), parses_encoded_and_decoded_queries(), PullQuery, respond(), SCHEME, ClientSettings (+30 more)

### Community 22 - "ClientSnapshot"
Cohesion: 0.08
Nodes (25): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), INTERNAL_SAMPLE_RATE_HZ (+17 more)

### Community 23 - "ClientError"
Cohesion: 0.07
Nodes (14): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES, OpusConfig (+6 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.13
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 25 - "session.rs"
Cohesion: 0.10
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 26 - "compilerOptions"
Cohesion: 0.09
Nodes (32): list_screen_sources(), BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC() (+24 more)

### Community 27 - "Denoiser"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 28 - "SessionId"
Cohesion: 0.07
Nodes (25): exportDiagnosticBundle(), exportIdentityKey(), getLogDir(), importIdentityKey(), openLogFolder(), formatMb(), levelDbToPercent(), SettingsDialog() (+17 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.10
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 30 - "framing.rs"
Cohesion: 0.10
Nodes (13): list_audio_devices(), ClientController, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, StateChanged (+5 more)

### Community 31 - "ServerError"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 32 - "types.ts"
Cohesion: 0.10
Nodes (25): codecLabel(), encoderLabel(), ScreenSharePaneProps, StageStream, StageTile(), AttachmentMetaDto, AudioDeviceInfo, ChatHistoryPageView (+17 more)

### Community 33 - "SettingsDialog"
Cohesion: 0.09
Nodes (32): base64ToBlob(), canPlayVideoMime(), ChatPane(), handleComposerKeyDown(), handleConfirmDelete(), handleDrop(), handleLoadVideo(), handlePaste() (+24 more)

### Community 34 - "App.tsx"
Cohesion: 0.10
Nodes (24): av_err(), copy_err(), encoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_convert() (+16 more)

### Community 35 - "AudioError"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 36 - "ChannelId"
Cohesion: 0.13
Nodes (10): CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims(), ScreenEncoder, H264 (+2 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.09
Nodes (26): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+18 more)

### Community 38 - "mixer.rs"
Cohesion: 0.07
Nodes (30): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+22 more)

### Community 39 - "diagnostics.rs"
Cohesion: 0.10
Nodes (15): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+7 more)

### Community 40 - "SessionId"
Cohesion: 0.19
Nodes (5): CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 41 - "NetError"
Cohesion: 0.22
Nodes (7): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 42 - "ControlMessage"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 43 - "mixer.rs"
Cohesion: 0.17
Nodes (10): encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all(), SenderChannel, soft_limit_sample() (+2 more)

### Community 44 - "VoiceDatagram"
Cohesion: 0.12
Nodes (21): getVideoCodecStatus(), listScreenSources(), FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), loadSources(), ScreenShareDialogProps, applyPreset() (+13 more)

### Community 45 - "hw/mod.rs"
Cohesion: 0.14
Nodes (19): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+11 more)

### Community 46 - "VideoError"
Cohesion: 0.10
Nodes (18): decoder_free(), mff_decoder_close(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open(), MffDecoder, ctx, frame (+10 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.12
Nodes (7): bind_client_endpoint_for(), bind_server_endpoint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 48 - "screen_sharing.rs"
Cohesion: 0.07
Nodes (34): auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), temp_dir(), channel_crud_broadcasts_and_evicts_on_delete() (+26 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.12
Nodes (19): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+11 more)

### Community 50 - "ServerError"
Cohesion: 0.09
Nodes (15): init_data_dir(), load_cert_and_key(), ServerConfig, ServerError, Crypto, InvalidConfig, Io, Net (+7 more)

### Community 51 - "VideoError"
Cohesion: 0.11
Nodes (13): H264Encoder, H264EncoderConfig, H264Encoder, VideoError, Cancelled, CaptureFailed, CaptureUnavailable, CodecUnavailable (+5 more)

### Community 52 - "BypassDenoiser"
Cohesion: 0.24
Nodes (14): GH_TOKEN, NO_STRIP, TAG, steps, steps, steps, env, if (+6 more)

### Community 54 - "voice_loopback.rs"
Cohesion: 0.26
Nodes (14): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_DB, NO_SPEECH_SEPARATION_DB, percentile() (+6 more)

### Community 55 - "dpdfnet.rs"
Cohesion: 0.14
Nodes (15): suggestVadThresholds(), VadCalibrationResult, VoiceTelemetry, CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB (+7 more)

### Community 56 - "ChatFrame"
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.18
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 58 - "manifest.json"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 59 - "PixelFormat"
Cohesion: 0.10
Nodes (18): mff_encoder_send(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts, pkt (+10 more)

### Community 60 - "store.rs"
Cohesion: 0.09
Nodes (14): channel_crud_and_persistence(), decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_channel_description() (+6 more)

### Community 61 - "ConnectParams"
Cohesion: 0.22
Nodes (9): MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency, max_bitrate_kbps (+1 more)

### Community 62 - "handle_connection"
Cohesion: 0.16
Nodes (13): write_cbor_frame(), broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream() (+5 more)

### Community 63 - "on"
Cohesion: 0.19
Nodes (6): SharePipelineParams, open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, open_windows_capturer(), CaptureConfig

### Community 64 - "ClientEngine"
Cohesion: 0.16
Nodes (6): ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 65 - "NetError"
Cohesion: 0.13
Nodes (14): peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect, Connection, Io (+6 more)

### Community 66 - "hw_codec.rs"
Cohesion: 0.23
Nodes (7): cfg(), every_available_encoder_honours_forced_idr(), ffmpeg_available(), h264_auto_encoder_round_trip_with_hw_decode(), h264_software_encoder_round_trip(), pattern(), round_trip()

### Community 67 - "build_tofu_client_config_with_options"
Cohesion: 0.13
Nodes (14): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, default_transport_config() (+6 more)

### Community 68 - "TofuProbePolicy"
Cohesion: 0.12
Nodes (16): ChannelDialogMode, ChannelDialogProps, ConnectDialog(), handleParseUri(), runConnect(), ConnectDialogProps, ContextMenuProps, ContextMenuState (+8 more)

### Community 69 - "ChannelId"
Cohesion: 0.15
Nodes (16): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, guess_mime_from_filename(), sanitize_download_filename(), SavedMediaInfo, to_chat_message_view() (+8 more)

### Community 70 - "ModelAutoInstallState"
Cohesion: 0.17
Nodes (12): ort_native, ort_target, os, package-desktop, include, if, name, needs (+4 more)

### Community 71 - "BypassDenoiser"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 72 - "open_linux_capturer"
Cohesion: 0.19
Nodes (9): GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), open_linux_capturer(), parse_ppm_p6() (+1 more)

### Community 73 - "SessionId"
Cohesion: 0.17
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 74 - "ServerStore"
Cohesion: 0.18
Nodes (10): jobs, package-server-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 75 - "env"
Cohesion: 0.20
Nodes (10): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET, FFMPEG_WIN_SHA256, ORT_NUPKG_SHA256 (+2 more)

### Community 76 - "DecodedPixelFormat"
Cohesion: 0.19
Nodes (6): DecodedPicture, DecodedPixelFormat, I420, Rgba, H264Decoder, REASON

### Community 77 - "write_stream_kind"
Cohesion: 0.14
Nodes (8): VideoTrackSender, write_stream_kind(), StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 78 - "ChatHistoryPageRaw"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 79 - "WaylandPortalCapturer"
Cohesion: 0.18
Nodes (5): next_token(), scrub_appimage_env(), spawn_stderr_collector(), StderrTail, WaylandPortalCapturer

### Community 80 - "X11ScreenCapturer"
Cohesion: 0.26
Nodes (5): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 81 - ".encode"
Cohesion: 0.44
Nodes (3): ErrBuf, load(), EncodedPacket

### Community 82 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 83 - "v0.1.0-alpha.1.md"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 85 - "manifest.json"
Cohesion: 0.29
Nodes (7): run, verify-windows, defaults, shell, defaults, name, runs-on

### Community 86 - "build.rs"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 87 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 88 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 89 - "extract_portal_stream"
Cohesion: 0.29
Nodes (8): extract_portal_stream(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel(), portal_stream_parses_node_id_and_size(), portal_stream_without_size_still_yields_node(), PortalResponseData, PortalStream, start_response_roundtrip()

### Community 90 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 91 - "Command"
Cohesion: 0.40
Nodes (5): Cli, Command, HashPassword, Init, Run

### Community 92 - "with"
Cohesion: 0.25
Nodes (8): with, cache, cache-dependency-path, components, if-no-files-found, name, node-version, path

### Community 93 - "XErrorTrap"
Cohesion: 0.29
Nodes (4): X_TRAP_LOCK, X_TRAP_PREV, XErrorHandlerFn, XErrorTrap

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

### Community 100 - "VadCalibrationQuality"
Cohesion: 0.50
Nodes (4): VadCalibrationQuality, Good, LowSeparation, NoSpeechDetected

## Knowledge Gaps
- **222 isolated node(s):** `PushPacket`, `SetSenderGain`, `SetSenderMuted`, `Clear`, `Plc` (+217 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 855 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **6 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `package.json` to `ipc.ts`, `mumina-protocol/src/lib.rs`, `session.rs`, `ClientSession`, `engine.rs`, `models.rs`, `ClientError`, `bundle`, `ProtocolError`, `session.rs`, `dpdfnet.rs`, `framing.rs`, `mixer.rs`, `diagnostics.rs`, `mixer.rs`, `X11ScreenCapturer`, `handle_connection`, `on`, `SessionId`?**
  _High betweenness centrality (0.064) - this node is a cross-community bridge._
- **What connects `PushPacket`, `SetSenderGain`, `SetSenderMuted` to the rest of the system?**
  _222 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.05910364145658263 - nodes in this community are weakly interconnected._
- **Why does `ClientSession` connect `ClientError` to `ipc.ts`, `ChannelId`, `session.rs`, `mixer.rs`, `SessionId`, `SessionId`, `diagnostics.rs`, `mumina-client-core/src/lib.rs`, `engine.rs`, `write_stream_kind`, `X11ScreenCapturer`, `package.json`, `ProtocolError`, `framing.rs`, `on`?**
  _High betweenness centrality (0.031) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.058416139716952725 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientError` to `ClientEngine`, `ChannelId`, `session.rs`, `diagnostics.rs`, `SessionId`, `NetError`, `mumina-client-core/src/lib.rs`, `engine.rs`, `write_stream_kind`, `Mumina Self-Hosting & Packaging Guide`, `X11ScreenCapturer`, `mumina-audio/src/lib.rs`, `voice_loopback.rs`, `voice_loopback.rs`, `ModelAutoInstallState`, `dpdfnet.rs`, `framing.rs`?**
  _High betweenness centrality (0.024) - this node is a cross-community bridge._
- **Should `settings.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06779661016949153 - nodes in this community are weakly interconnected._