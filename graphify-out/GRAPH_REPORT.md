# Graph Report - Mumina  (2026-12-07)

## Corpus Check
- 109 files · ~133,642 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 9 file(s) not represented in the graph (top: (none) 4, .icns 1, .ico 1)

## Summary
- 2965 nodes · 7036 edges · 139 communities (103 shown, 36 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 202 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `554245c1`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- sink.rs
- ffmpeg.rs
- voice_loopback.rs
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
- MfmPlayer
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
- publish-release
- media_player/mod.rs
- chat.rs
- media_output.rs
- package-server-linux
- duration
- ConnectDialog.tsx
- ProtocolError
- ChannelInfo
- MediaPlayer.tsx
- ScreenCapturer
- ChatFrame
- jobs
- env
- PublicKeyBytes
- write_stream_kind
- Mumina Self-Hosting & Packaging Guide
- react
- X11ScreenCapturer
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
- PlayerShared
- with
- run
- mumina-client-core
- v0.1.0-alpha.1.md
- MffSrcFormat
- manifest.json
- dpdfnet_controller.rs
- Command
- StreamKind
- MuminaServer
- env
- .update_channel
- include

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 111 edges
2. `SessionId` - 82 edges
3. `ClientSession` - 73 edges
4. `ChannelId` - 66 edges
5. `ClientController` - 64 edges
6. `VideoError` - 59 edges
7. `ControlMessage` - 58 edges
8. `isTauriRuntime()` - 54 edges
9. `App()` - 51 edges
10. `AudioError` - 50 edges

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
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/hw/mod.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/media_output.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `crates/mumina-video/src/capture/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/capture/mod.rs`
- 2-file cycle: `crates/mumina-video/src/lib.rs -> crates/mumina-video/src/screen_encoder.rs -> crates/mumina-video/src/lib.rs`

## Communities (139 total, 36 thin omitted)

### Community 0 - "sink.rs"
Cohesion: 0.05
Nodes (38): ReceivedVideoFrame, DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset(), chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread() (+30 more)

### Community 1 - "ffmpeg.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 2 - "voice_loopback.rs"
Cohesion: 0.05
Nodes (55): AppState, close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server(), download_media() (+47 more)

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
Nodes (4): ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 7 - "env"
Cohesion: 0.14
Nodes (43): App(), levelDbToPercent(), matchesPttEvent(), ContextMenu(), browserPreviewSnapshot, createChannel(), deleteChannel(), deleteModel() (+35 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.10
Nodes (27): requestVideoKeyframe(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile, nalUnits() (+19 more)

### Community 9 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 10 - "session.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 12 - "controller.rs"
Cohesion: 0.06
Nodes (27): LiveAudioParams, audio_config_from_settings(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest (+19 more)

### Community 13 - "model_manifest.rs"
Cohesion: 0.08
Nodes (19): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+11 more)

### Community 14 - "ServerError"
Cohesion: 0.05
Nodes (42): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+34 more)

### Community 15 - "store.rs"
Cohesion: 0.06
Nodes (19): ClientController, ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress (+11 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.07
Nodes (21): extract_portal_stream(), next_token(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel(), portal_stream_parses_node_id_and_size(), portal_stream_without_size_still_yields_node(), PORTAL_TOKEN_SEQ, PortalResponseData (+13 more)

### Community 17 - "ServerState"
Cohesion: 0.11
Nodes (17): PeerView, to_peer_view(), format_pubkey_fingerprint(), ChannelId, ChannelInfo, MediaUploadRequest, PeerInfo, SessionId (+9 more)

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (9): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain, SetSenderMuted (+1 more)

### Community 19 - "ProtocolError"
Cohesion: 0.06
Nodes (30): ALPN_PROTOCOL, AttachmentMetaDto, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES, MAX_SCREEN_SOURCE_NAME_CHARS, MAX_VIDEO_FRAME_BYTES (+22 more)

### Community 20 - "controller.rs"
Cohesion: 0.08
Nodes (23): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+15 more)

### Community 21 - "diagnostics.rs"
Cohesion: 0.08
Nodes (31): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+23 more)

### Community 22 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (25): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DenoiserStatus, Bypassed (+17 more)

### Community 23 - "ClientSession"
Cohesion: 0.07
Nodes (14): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES, OpusConfig (+6 more)

### Community 24 - "MfmPlayer"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 25 - "run_capture_thread"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 26 - "Mutex"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 28 - "SessionId"
Cohesion: 0.08
Nodes (39): ChatPaneProps, suggestVadThresholds(), BASIC_TABS, SettingsDialogProps, SettingsTab, AudioDeviceInfo, AudioDeviceInventory, ChatHistoryPageView (+31 more)

### Community 29 - "VorbisStftProcessor"
Cohesion: 0.10
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 30 - "framing.rs"
Cohesion: 0.11
Nodes (13): ClientController, ClientSnapshot, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, StateChanged (+5 more)

### Community 31 - "MuminaServer"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 32 - "ScreenSharePane.tsx"
Cohesion: 0.27
Nodes (12): codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), ScreenSharePaneProps, setViewerFullscreen(), StageStream, StageTile() (+4 more)

### Community 33 - "ChatPane.tsx"
Cohesion: 0.10
Nodes (44): ChatPane(), formatBytes(), formatTimestamp(), guessMimeType(), isPreviewableImage(), LightboxImage, PreviewEntry, readFileAsBase64() (+36 more)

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
Nodes (31): channel_crud_control_messages_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted, ChannelUpdated, ClientAuth (+23 more)

### Community 39 - "mumina-server/src/main.rs"
Cohesion: 0.10
Nodes (15): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+7 more)

### Community 40 - "video_protocol.rs"
Cohesion: 0.18
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 41 - "NetError"
Cohesion: 0.30
Nodes (7): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 42 - "generate_self_signed_cert"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 43 - "StreamKind"
Cohesion: 0.14
Nodes (11): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all(), SenderChannel (+3 more)

### Community 44 - "bench_dpdfnet.rs"
Cohesion: 0.15
Nodes (20): RefreshIcon(), getVideoCodecStatus(), listScreenSources(), FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), ScreenShareDialogProps, applyPreset() (+12 more)

### Community 45 - "ControllerEvent"
Cohesion: 0.12
Nodes (19): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+11 more)

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.11
Nodes (18): decoder_free(), mff_decoder_close(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open(), MffDecoder, ctx, frame (+10 more)

### Community 47 - "pathbuf"
Cohesion: 0.08
Nodes (17): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen (+9 more)

### Community 48 - "VideoError"
Cohesion: 0.08
Nodes (18): DecodedPicture, DecodedPixelFormat, I420, Rgba, H264EncoderConfig, H264Decoder, H264Encoder, REASON (+10 more)

### Community 49 - "ConnectResult"
Cohesion: 0.11
Nodes (20): ChatHistoryPageRaw, SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted (+12 more)

### Community 50 - "MuminaServer"
Cohesion: 0.12
Nodes (14): init_data_dir(), load_cert_and_key(), ServerConfig, ServerError, Crypto, InvalidConfig, Io, Net (+6 more)

### Community 51 - "media_player/session.rs"
Cohesion: 0.12
Nodes (16): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, decode_loop(), decode_one(), Decoding, flush_pending_audio(), HARD_MAX_BYTES (+8 more)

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
Cohesion: 0.15
Nodes (11): compute_rms_db(), catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy() (+3 more)

### Community 56 - "Command"
Cohesion: 0.24
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 57 - "models.rs"
Cohesion: 0.08
Nodes (22): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+14 more)

### Community 58 - "manifest.json"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 59 - "build.rs"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 60 - "store.rs"
Cohesion: 0.12
Nodes (10): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type() (+2 more)

### Community 61 - "MffEncoderConfig"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 62 - "publish-release"
Cohesion: 0.11
Nodes (12): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+4 more)

### Community 63 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (17): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand, Pause (+9 more)

### Community 64 - "chat.rs"
Cohesion: 0.20
Nodes (9): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, guess_mime_from_filename(), sanitize_download_filename(), SavedMediaInfo, to_chat_message_view() (+1 more)

### Community 65 - "media_output.rs"
Cohesion: 0.08
Nodes (12): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+4 more)

### Community 66 - "package-server-linux"
Cohesion: 0.16
Nodes (11): PixelFormat, Bgra, Rgb24, Rgba, cfg(), every_available_encoder_honours_forced_idr(), ffmpeg_available(), h264_auto_encoder_round_trip_with_hw_decode() (+3 more)

### Community 67 - "duration"
Cohesion: 0.08
Nodes (25): connect_server(), auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), temp_dir() (+17 more)

### Community 68 - "ConnectDialog.tsx"
Cohesion: 0.15
Nodes (18): ChannelDialog(), ChannelDialogMode, ChannelDialogProps, ConnectDialog(), ConnectDialogProps, formatAddress(), resolveAddress(), Target (+10 more)

### Community 69 - "ProtocolError"
Cohesion: 0.12
Nodes (19): control_message_cbor_round_trip(), decode_cbor_payload(), decode_jpeg_tiles(), encode_cbor_frame(), encode_jpeg_tiles(), ProtocolError, CborDecode, CborEncode (+11 more)

### Community 70 - "ChannelInfo"
Cohesion: 0.25
Nodes (9): package-desktop, if, name, needs, runs-on, strategy, strategy, fail-fast (+1 more)

### Community 71 - "MediaPlayer.tsx"
Cohesion: 0.12
Nodes (26): base64ToBlob(), ChatVideo(), formatBytes(), Mode, PLAYABLE_MIMES, webviewCanPlay(), PauseIcon(), PlayIcon() (+18 more)

### Community 72 - "ScreenCapturer"
Cohesion: 0.11
Nodes (17): GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), open_linux_capturer(), parse_ppm_p6() (+9 more)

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
Cohesion: 0.47
Nodes (5): ChatMessageDto, PublicKeyBytes, message_crud_pagination_and_encryption_at_rest(), ServerStore, unix_now_ms()

### Community 77 - "write_stream_kind"
Cohesion: 0.22
Nodes (4): VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 78 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 79 - "react"
Cohesion: 0.16
Nodes (10): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, findTooltipTarget(), TooltipLayer(), TooltipState, react (+2 more)

### Community 80 - "X11ScreenCapturer"
Cohesion: 0.19
Nodes (6): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap, XErrorTrap<'a>

### Community 81 - "mumina-video/build.rs"
Cohesion: 0.60
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 82 - "model_auto_install.rs"
Cohesion: 0.50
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
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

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

### Community 92 - "with"
Cohesion: 0.20
Nodes (10): with, cache, cache-dependency-path, components, if-no-files-found, key, name, node-version (+2 more)

### Community 93 - "run"
Cohesion: 0.28
Nodes (5): MediaPlayerOptions, open_audio(), OpenReply, run(), spawn()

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

### Community 98 - "dpdfnet_controller.rs"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 100 - "Command"
Cohesion: 0.40
Nodes (5): Cli, Command, HashPassword, Init, Run

### Community 102 - "StreamKind"
Cohesion: 0.20
Nodes (9): read_stream_kind(), read_video_frame(), quic_video_track_uni_stream_round_trip(), StreamKind, Chat, Control, MediaDownload, MediaUpload (+1 more)

### Community 109 - "env"
Cohesion: 0.29
Nodes (7): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, NO_STRIP, TAG, env

### Community 125 - ".update_channel"
Cohesion: 0.33
Nodes (4): channel_crud_and_persistence(), sanitize_channel_description(), sanitize_channel_name(), temp_dir()

### Community 128 - "include"
Cohesion: 0.33
Nodes (6): arch, ort_native, ort_target, os, target, include

## Knowledge Gaps
- **274 isolated node(s):** `I420`, `Rgba`, `PushPacket`, `SetSenderGain`, `SetSenderMuted` (+269 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 951 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **36 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ClientError` connect `store.rs` to `chat.rs`, `ClientSession`, `mumina-server/src/main.rs`, `NetError`, `mumina-client-core/src/lib.rs`, `controller.rs`, `write_stream_kind`, `pathbuf`, `ConnectResult`, `media_player/session.rs`, `run`, `diagnostics.rs`, `HotkeyBackendStatus`, `models.rs`, `VorbisStftProcessor`, `framing.rs`, `media_player/mod.rs`?**
  _High betweenness centrality (0.046) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `PushPacket` to the rest of the system?**
  _274 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `sink.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05418227215980025 - nodes in this community are weakly interconnected._
- **Why does `DecodedPixelFormat` connect `VideoError` to `sink.rs`, `ffmpeg.rs`, `voice_loopback.rs`, `duration`, `package-server-linux`, `video_protocol.rs`, `mumina-client-core/src/lib.rs`, `ControllerEvent`, `store.rs`, `media_player/session.rs`, `controller.rs`, `tests/media_playback.rs`, `PlayerShared`, `run`, `media_player/mod.rs`?**
  _High betweenness centrality (0.038) - this node is a cross-community bridge._
- **Should `ffmpeg.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12846068660022147 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `ServerState` to `sink.rs`, `CryptoError`, `ProtocolError`, `ClientSession`, `mumina-server/src/main.rs`, `voice_loopback.rs`, `session.rs`, `StreamKind`, `controller.rs`, `model_manifest.rs`, `ConnectResult`, `mumina-net/src/lib.rs`, `ProtocolError`, `publish-release`, `run_capture_thread`, `VorbisStftProcessor`, `framing.rs`?**
  _High betweenness centrality (0.035) - this node is a cross-community bridge._
- **Should `voice_loopback.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05201465201465202 - nodes in this community are weakly interconnected._