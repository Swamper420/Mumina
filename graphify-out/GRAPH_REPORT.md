# Graph Report - Mumina  (2026-12-07)

## Corpus Check
- 133 files · ~161,695 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 2, .icns 1)

## Summary
- 3527 nodes · 8679 edges · 149 communities (138 shown, 11 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 254 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `a6b85016`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- mumina-crypto/src/lib.rs
- mumina-crypto/src/lib.rs
- src-tauri/src/main.rs
- hotkeys/linux.rs
- store.rs
- server.rs
- ClientSession
- env
- mumina-net/src/lib.rs
- server.rs
- engine.rs
- mumina-client-core/src/lib.rs
- media_player/session.rs
- ClientSnapshot
- ServerError
- store.rs
- capture/linux.rs
- encoder.rs
- mumina-net/src/lib.rs
- mumina-audio/src/lib.rs
- MuminaServer
- diagnostics.rs
- mumina-audio/src/lib.rs
- ControlMessage
- MfmPlayer
- run_capture_thread
- Mutex
- controller_mvp.rs
- bot.rs
- controller.rs
- MffEncoder
- ClientController
- AudioError
- ChatPane.tsx
- Denoiser
- dpdfnet.rs
- CryptoError
- NetError
- voice_loopback.rs
- mumina-server/src/main.rs
- video_protocol.rs
- sink.rs
- generate_self_signed_cert
- share_audio/mod.rs
- bench_dpdfnet.rs
- bot.rs
- mumina-server/src/main.rs
- screen_encoder.rs
- H264EncoderConfig
- pipeline.rs
- mixer.rs
- NetError
- advanced_settings_telemetry.rs
- write_cbor_frame
- CryptoError
- voice_loopback.rs
- ServerError
- models.rs
- ClientError
- build.rs
- VideoFrame
- mumina-bot/src/main.rs
- src/session.rs
- media_player/mod.rs
- AVPacket
- sink.rs
- X11ScreenCapturer
- VideoError
- ConnectDialog.tsx
- decode_loop
- ChannelInfo
- WatchPartyWindow.tsx
- ScreenCapturer
- ChatFrame
- h264.rs
- env
- run_capture_thread
- write_stream_kind
- IdentityKeypair
- chat.rs
- model_install.rs
- vad_calibration.rs
- ServerStore
- tests.rs
- VideoError
- verify-windows
- publish-release
- X11ScreenCapturer
- voice_loopback.rs
- MfmInfo
- ChatVideo.tsx
- ScreenSharePane.tsx
- pick_output_config
- H264EncoderConfig
- mumina-protocol/src/watch_party.rs
- path
- mumina-protocol/src/lib.rs
- NetError
- dpdfnet_controller.rs
- mumina-video/build.rs
- BotCommand
- AppState
- chat.rs
- PlayerShared
- File
- ScreenSource
- bot_e2e.rs
- AtomicBool
- AtomicU16
- voice_loopback.rs
- MffOutFormat
- fetch_chat_history
- AVCodecContext
- download_media
- react
- AVFrame
- AVPacket
- AtomicI32
- hw_codec.rs
- BypassDenoiser
- VideoSink
- duration
- get_video_codec_status
- list_screen_sources
- AtomicU16
- controller/watch_party.rs
- H264Encoder
- media_player_control
- AttachmentMetaDto
- media_player_control
- ChatVideo.tsx
- ClientSnapshot
- JoinHandle
- ScreenSource
- SyncSender
- ControllerState
- ChannelInfo
- SwsContext
- .encode
- model_auto_install.rs
- screen_share_audio.rs
- KnownServers
- Command
- pathbuf
- PixelFormat
- get_share_audio_options
- watch_party_control
- MffDecoder

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 124 edges
2. `SessionId` - 115 edges
3. `ChannelId` - 106 edges
4. `ClientSession` - 94 edges
5. `ClientController` - 75 edges
6. `ControlMessage` - 71 edges
7. `AudioError` - 65 edges
8. `isTauriRuntime()` - 62 edges
9. `VideoError` - 59 edges
10. `AppState` - 53 edges

## Surprising Connections (you probably didn't know these)
- `4.6 UI Rules (Windows 7 Aero, Strictly Zero Animations)` --references--> `ClientSettings`  [INFERRED]
  AGENTS.md → apps/desktop/ui/src/types.ts
- `Settings Page: Basic vs. Exhaustive Advanced Mode` --references--> `ClientSettings`  [INFERRED]
  ARCHITECTURE.md → apps/desktop/ui/src/types.ts
- `4.3 Reliable Multiplexed Streams` --references--> `AttachmentMetaDto`  [INFERRED]
  ARCHITECTURE.md → apps/desktop/ui/src/types.ts
- `mumina-desktop` --depends_on--> `mumina-client-core`  [EXTRACTED]
  apps/desktop/src-tauri/Cargo.toml → crates/mumina-client-core/Cargo.toml
- `AppState` --references--> `ClientController`  [EXTRACTED]
  apps/desktop/src-tauri/src/main.rs → crates/mumina-client-core/src/controller.rs

## Import Cycles
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/hw/mod.rs`
- 2-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/media_output.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/video/sender.rs -> crates/mumina-client-core/src/video/share_audio_tx.rs -> crates/mumina-client-core/src/video/sender.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/config.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/config.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`

## Communities (149 total, 11 thin omitted)

### Community 0 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (22): extract_portal_stream(), next_token(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel(), portal_stream_parses_node_id_and_size(), portal_stream_without_size_still_yields_node(), PORTAL_TOKEN_SEQ, PortalResponseData (+14 more)

### Community 1 - "mumina-crypto/src/lib.rs"
Cohesion: 0.05
Nodes (34): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+26 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.09
Nodes (47): ChatPane(), collapsedImageIds, formatBytes(), formatTimestamp(), guessMimeType(), isPreviewableImage(), LightboxImage, PreviewEntry (+39 more)

### Community 3 - "hotkeys/linux.rs"
Cohesion: 0.05
Nodes (45): ALPN_PROTOCOL, AttachmentMetaDto, ChannelInfo, decode_jpeg_tiles(), encode_jpeg_tiles(), MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES (+37 more)

### Community 4 - "store.rs"
Cohesion: 0.07
Nodes (28): ChatMessageDto, PublicKeyBytes, ServerError, Crypto, Io, Net, Protocol, Sqlite (+20 more)

### Community 5 - "server.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 6 - "ClientSession"
Cohesion: 0.05
Nodes (5): ClientSession, ConnectParams, PendingHistoryMap, ReceivedVideoFrame, SessionNetworkStats

### Community 7 - "env"
Cohesion: 0.06
Nodes (54): ChatPaneProps, ConnectDialogProps, ContextMenuProps, ContextMenuState, ContextMenuTarget, exportIdentityKey(), suggestVadThresholds(), BASIC_TABS (+46 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 9 - "server.rs"
Cohesion: 0.12
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+5 more)

### Community 10 - "engine.rs"
Cohesion: 0.20
Nodes (8): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_denoiser(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), DenoiserEngineConfig, non_alsa_buffer_size_enforces_20ms_floor(), SharedAudioState

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.07
Nodes (12): Bot, BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io (+4 more)

### Community 12 - "media_player/session.rs"
Cohesion: 0.13
Nodes (46): App(), levelDbToPercent(), matchesPttEvent(), ChannelDialog(), ContextMenu(), browserPreviewSnapshot, createChannel(), deleteChannel() (+38 more)

### Community 13 - "ClientSnapshot"
Cohesion: 0.06
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 14 - "ServerError"
Cohesion: 0.12
Nodes (17): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+9 more)

### Community 15 - "store.rs"
Cohesion: 0.11
Nodes (24): requestVideoKeyframe(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile, nalUnits() (+16 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.12
Nodes (17): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+9 more)

### Community 17 - "encoder.rs"
Cohesion: 0.05
Nodes (42): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+34 more)

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.12
Nodes (16): VoiceChunk, ChannelId, PeerInfo, ScreenShareInfo, SessionId, VoiceDatagram, ActiveSession, ChannelRemoval (+8 more)

### Community 19 - "mumina-audio/src/lib.rs"
Cohesion: 0.10
Nodes (17): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), opus_sine_wave_round_trip_preserves_energy() (+9 more)

### Community 20 - "MuminaServer"
Cohesion: 0.13
Nodes (6): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, main(), MuminaServer

### Community 21 - "diagnostics.rs"
Cohesion: 0.18
Nodes (21): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, H264Decoder, mff_decoder_close(), mff_decoder_convert(), mff_decoder_flush(), mff_decoder_hw_name() (+13 more)

### Community 22 - "mumina-audio/src/lib.rs"
Cohesion: 0.08
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 23 - "ControlMessage"
Cohesion: 0.06
Nodes (42): bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted (+34 more)

### Community 24 - "MfmPlayer"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 25 - "run_capture_thread"
Cohesion: 0.11
Nodes (20): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+12 more)

### Community 26 - "Mutex"
Cohesion: 0.10
Nodes (17): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+9 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.08
Nodes (31): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+23 more)

### Community 28 - "bot.rs"
Cohesion: 0.11
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 29 - "controller.rs"
Cohesion: 0.08
Nodes (8): DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, tls_crypto_provider(), tofu_probe_policy_captures_observed_fingerprint(), TofuCertVerifier, TofuPolicy, TofuProbePolicy

### Community 30 - "MffEncoder"
Cohesion: 0.10
Nodes (19): encoder_free(), mff_encoder_close(), mff_encoder_send(), MffEncoder, ctx, hw_device, hw_frame, hw_frames (+11 more)

### Community 31 - "ClientController"
Cohesion: 0.08
Nodes (16): audio_config_from_settings(), ClientController, ConnectRequest, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+8 more)

### Community 32 - "AudioError"
Cohesion: 0.08
Nodes (22): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+14 more)

### Community 33 - "ChatPane.tsx"
Cohesion: 0.09
Nodes (20): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_next() (+12 more)

### Community 34 - "Denoiser"
Cohesion: 0.13
Nodes (32): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+24 more)

### Community 35 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (34): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+26 more)

### Community 36 - "CryptoError"
Cohesion: 0.11
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 37 - "NetError"
Cohesion: 0.12
Nodes (17): is_watch_party_mime(), mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek (+9 more)

### Community 38 - "voice_loopback.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 39 - "mumina-server/src/main.rs"
Cohesion: 0.08
Nodes (13): connect_server(), export_diagnostic_bundle(), fetch_chat_history(), get_media_playback_support(), get_video_codec_status(), list_models(), list_screen_sources(), MediaPlaybackSupportDto (+5 more)

### Community 40 - "video_protocol.rs"
Cohesion: 0.10
Nodes (14): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, run_listener(), SEQ_RESTART_WINDOW, SPEAK_FRAME, SPEAK_FRAME_SAMPLES (+6 more)

### Community 41 - "sink.rs"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 42 - "generate_self_signed_cert"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 43 - "share_audio/mod.rs"
Cohesion: 0.07
Nodes (26): list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, share_audio_support(), ShareAudioApp (+18 more)

### Community 44 - "bench_dpdfnet.rs"
Cohesion: 0.16
Nodes (25): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), mediaPlayerControl(), mediaPlayerStatus(), mediaPullBaseUrl() (+17 more)

### Community 45 - "bot.rs"
Cohesion: 0.12
Nodes (6): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, BotConfig, ServerTarget, ChatHistoryPageRaw

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.08
Nodes (10): AudioEngine, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain (+2 more)

### Community 47 - "screen_encoder.rs"
Cohesion: 0.10
Nodes (26): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+18 more)

### Community 48 - "H264EncoderConfig"
Cohesion: 0.13
Nodes (5): H264Encoder, H264EncoderConfig, H264Decoder, H264Encoder, REASON

### Community 49 - "pipeline.rs"
Cohesion: 0.13
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 50 - "mixer.rs"
Cohesion: 0.08
Nodes (24): ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectResult, Connected (+16 more)

### Community 51 - "NetError"
Cohesion: 0.08
Nodes (15): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, OPUS_MIN_FRAME_SAMPLES, OpusConfig (+7 more)

### Community 52 - "advanced_settings_telemetry.rs"
Cohesion: 0.14
Nodes (4): identity_export_import_persists_and_rejects_invalid(), temp_dir(), next_event_matching(), temp_dir()

### Community 53 - "write_cbor_frame"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 54 - "CryptoError"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 55 - "voice_loopback.rs"
Cohesion: 0.12
Nodes (15): MAX_MEDIA_PLAYERS, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerHub, MediaPlayerInfo (+7 more)

### Community 56 - "ServerError"
Cohesion: 0.14
Nodes (15): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+7 more)

### Community 57 - "models.rs"
Cohesion: 0.09
Nodes (25): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+17 more)

### Community 58 - "ClientError"
Cohesion: 0.07
Nodes (19): ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto, InvalidAddress (+11 more)

### Community 59 - "build.rs"
Cohesion: 0.14
Nodes (12): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+4 more)

### Community 60 - "VideoFrame"
Cohesion: 0.13
Nodes (12): SharePipelineParams, VideoFrame, CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims() (+4 more)

### Community 61 - "mumina-bot/src/main.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 62 - "src/session.rs"
Cohesion: 0.15
Nodes (12): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all(), SenderChannel (+4 more)

### Community 63 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+13 more)

### Community 64 - "AVPacket"
Cohesion: 0.12
Nodes (6): BOT_SAMPLE_RATE_HZ, Cli, main(), MAX_ECHO_SECONDS, pick_channel(), run_session()

### Community 65 - "sink.rs"
Cohesion: 0.09
Nodes (25): DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN (+17 more)

### Community 66 - "X11ScreenCapturer"
Cohesion: 0.14
Nodes (10): has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions(), x11_protocol_error_is_reported_not_fatal(), X11Region, X11ScreenCapturer (+2 more)

### Community 67 - "VideoError"
Cohesion: 0.12
Nodes (14): GrimCapturer, has_command(), parse_ppm_p6(), portal_live_capture_produces_frames(), VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 68 - "ConnectDialog.tsx"
Cohesion: 0.16
Nodes (5): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub

### Community 69 - "decode_loop"
Cohesion: 0.14
Nodes (20): listScreenSources(), FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), ScreenShareDialogProps, applyPreset(), FPS_CHOICES, matchPreset() (+12 more)

### Community 70 - "ChannelInfo"
Cohesion: 0.15
Nodes (13): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+5 more)

### Community 71 - "WatchPartyWindow.tsx"
Cohesion: 0.24
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 72 - "ScreenCapturer"
Cohesion: 0.15
Nodes (6): ClientController, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 73 - "ChatFrame"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 74 - "h264.rs"
Cohesion: 0.15
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 75 - "env"
Cohesion: 0.20
Nodes (12): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbCapture, capture, client (+4 more)

### Community 76 - "run_capture_thread"
Cohesion: 0.20
Nodes (5): AudioEngineConfig, OnePoleHpf, run_capture_thread(), run_playback_thread(), EncodedVoiceFrame

### Community 77 - "write_stream_kind"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 78 - "IdentityKeypair"
Cohesion: 0.18
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 79 - "chat.rs"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 80 - "model_install.rs"
Cohesion: 0.24
Nodes (7): ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 81 - "vad_calibration.rs"
Cohesion: 0.41
Nodes (11): auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs(), controller_tofu_lifecycle_channel_roster_and_controls(), reconnecting_with_approved_replacement_certificate_updates_saved_pin(), temp_dir() (+3 more)

### Community 82 - "ServerStore"
Cohesion: 0.24
Nodes (7): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 83 - "tests.rs"
Cohesion: 0.11
Nodes (11): MdxCapture, context, device, dup, height, holding_frame, left, output (+3 more)

### Community 84 - "VideoError"
Cohesion: 0.11
Nodes (9): ClientController, MediaFrame, MediaFramePull, Empty, Frame, Gone, DecodedPixelFormat, I420 (+1 more)

### Community 85 - "verify-windows"
Cohesion: 0.20
Nodes (4): VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 86 - "publish-release"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 87 - "X11ScreenCapturer"
Cohesion: 0.23
Nodes (14): setScreenShareVolume(), codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), ScreenSharePaneProps, setViewerFullscreen(), ShareVolume() (+6 more)

### Community 88 - "voice_loopback.rs"
Cohesion: 0.16
Nodes (11): compute_rms_db(), catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy() (+3 more)

### Community 89 - "MfmInfo"
Cohesion: 0.21
Nodes (7): SHARE_AUDIO_CHANNELS, SHARE_AUDIO_RATE_HZ, AUDIO_QUEUE_PACKETS, AudioTxParams, MAX_BACKLOG_SAMPLES, run(), spawn_share_audio()

### Community 90 - "ChatVideo.tsx"
Cohesion: 0.33
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 92 - "pick_output_config"
Cohesion: 0.23
Nodes (7): build_capture_stream(), build_playback_stream(), pick_f32_config(), pick_input_config(), pick_output_config(), select_input_device(), select_output_device()

### Community 93 - "H264EncoderConfig"
Cohesion: 0.22
Nodes (9): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), safe_release() (+1 more)

### Community 94 - "mumina-protocol/src/watch_party.rs"
Cohesion: 0.31
Nodes (13): decode_audio_bytes(), decode_audio_file(), decode_with_ffmpeg(), encode_wav_pcm16(), is_wav(), MAX_SPEAK_SAMPLES, MAX_SPEAK_SECONDS, parse_wav() (+5 more)

### Community 95 - "path"
Cohesion: 0.22
Nodes (4): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri

### Community 97 - "NetError"
Cohesion: 0.10
Nodes (19): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, default_transport_config() (+11 more)

### Community 98 - "dpdfnet_controller.rs"
Cohesion: 0.13
Nodes (13): open_linux_capturer(), list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, list_windows_sources(), open_windows_capturer(), CaptureConfig (+5 more)

### Community 99 - "mumina-video/build.rs"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 100 - "BotCommand"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 101 - "AppState"
Cohesion: 0.18
Nodes (10): MlbActivationParams, ActivationType, ProcessLoopbackParams, MlbActivationType, MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK, MlbLoopbackMode, MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, MlbProcessLoopbackParams (+2 more)

### Community 102 - "chat.rs"
Cohesion: 0.20
Nodes (8): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, sanitize_download_filename(), SavedMediaInfo, to_chat_message_view(), unique_destination_path()

### Community 103 - "PlayerShared"
Cohesion: 0.22
Nodes (5): open_audio(), OpenReply, PlayerShared, run(), spawn()

### Community 104 - "File"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 105 - "ScreenSource"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 106 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (10): jobs, package-server-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 107 - "AtomicBool"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 108 - "AtomicU16"
Cohesion: 0.20
Nodes (10): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET, FFMPEG_WIN_SHA256, ORT_NUPKG_SHA256 (+2 more)

### Community 109 - "voice_loopback.rs"
Cohesion: 0.40
Nodes (10): steps, steps, steps, if, name, run, uses, working-directory (+2 more)

### Community 110 - "MffOutFormat"
Cohesion: 0.20
Nodes (10): with, cache, cache-dependency-path, components, if-no-files-found, key, name, node-version (+2 more)

### Community 111 - "fetch_chat_history"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 112 - "AVCodecContext"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 113 - "download_media"
Cohesion: 0.25
Nodes (9): package-desktop, if, name, needs, runs-on, strategy, strategy, fail-fast (+1 more)

### Community 114 - "react"
Cohesion: 0.13
Nodes (15): ChannelDialogMode, ChannelDialogProps, ConnectDialog(), formatAddress(), resolveAddress(), Target, CloseIcon(), cancelConnect() (+7 more)

### Community 115 - "AVFrame"
Cohesion: 0.25
Nodes (8): publish-release, contents, if, name, needs, permissions, runs-on, steps

### Community 116 - "AVPacket"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 117 - "AtomicI32"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 118 - "hw_codec.rs"
Cohesion: 0.28
Nodes (7): cfg(), every_available_encoder_honours_forced_idr(), ffmpeg_available(), h264_auto_encoder_round_trip_with_hw_decode(), h264_software_encoder_round_trip(), pattern(), round_trip()

### Community 119 - "BypassDenoiser"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 120 - "VideoSink"
Cohesion: 0.29
Nodes (7): run, verify-windows, defaults, shell, defaults, name, runs-on

### Community 121 - "duration"
Cohesion: 0.29
Nodes (7): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, NO_STRIP, TAG, env

### Community 122 - "get_video_codec_status"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 123 - "list_screen_sources"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 124 - "AtomicU16"
Cohesion: 0.40
Nodes (5): join_watch_party(), open_media_player(), PictureFormatDto, I420, Rgba

### Community 125 - "controller/watch_party.rs"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 126 - "H264Encoder"
Cohesion: 0.33
Nodes (6): arch, ort_native, ort_target, os, target, include

### Community 127 - "media_player_control"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 128 - "AttachmentMetaDto"
Cohesion: 0.40
Nodes (5): package-bot-linux, if, name, needs, runs-on

### Community 130 - "ChatVideo.tsx"
Cohesion: 0.23
Nodes (12): base64ToBlob(), ChatVideo(), CollapseButton(), formatBytes(), Mode, PLAYABLE_MIMES, webviewCanPlay(), downloadMedia() (+4 more)

### Community 131 - "ClientSnapshot"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 132 - "JoinHandle"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 134 - "SyncSender"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 139 - ".encode"
Cohesion: 0.44
Nodes (3): ErrBuf, load(), EncodedPacket

### Community 140 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 141 - "screen_share_audio.rs"
Cohesion: 0.43
Nodes (4): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 143 - "Command"
Cohesion: 0.40
Nodes (5): Cli, Command, HashPassword, Init, Run

### Community 144 - "pathbuf"
Cohesion: 0.60
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 145 - "PixelFormat"
Cohesion: 0.40
Nodes (4): PixelFormat, Bgra, Rgb24, Rgba

### Community 152 - "MffDecoder"
Cohesion: 0.12
Nodes (14): mff_decoder_flush(), mff_decoder_hw_name(), MffDecoder, ctx, frame, hw_device, hw_failed, hw_fmt (+6 more)

## Knowledge Gaps
- **335 isolated node(s):** `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK`, `MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE`, `TargetProcessId` (+330 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1068 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `mumina-net/src/lib.rs` to `hotkeys/linux.rs`, `ClientSession`, `server.rs`, `engine.rs`, `ControlMessage`, `bot.rs`, `ClientController`, `AudioError`, `dpdfnet.rs`, `CryptoError`, `NetError`, `video_protocol.rs`, `generate_self_signed_cert`, `share_audio/mod.rs`, `bot.rs`, `mumina-server/src/main.rs`, `mixer.rs`, `ServerError`, `build.rs`, `VideoFrame`, `src/session.rs`, `media_player/mod.rs`, `AVPacket`, `sink.rs`, `ConnectDialog.tsx`, `run_capture_thread`, `MfmInfo`, `mumina-protocol/src/lib.rs`?**
  _High betweenness centrality (0.063) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK` to the rest of the system?**
  _335 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0602322206095791 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientError` to `ClientSession`, `ClientSnapshot`, `ServerError`, `controller_mvp.rs`, `bot.rs`, `ClientController`, `AudioError`, `bot.rs`, `pipeline.rs`, `mixer.rs`, `voice_loopback.rs`, `media_player/mod.rs`, `ScreenCapturer`, `ChatFrame`, `run_capture_thread`, `IdentityKeypair`, `ServerStore`, `VideoError`, `verify-windows`, `path`, `chat.rs`, `PlayerShared`?**
  _High betweenness centrality (0.042) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.054414414414414414 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `mumina-net/src/lib.rs` to `hotkeys/linux.rs`, `store.rs`, `ClientSession`, `mumina-client-core/src/lib.rs`, `capture/linux.rs`, `ControlMessage`, `ClientController`, `AudioError`, `NetError`, `bot.rs`, `mixer.rs`, `ServerError`, `ClientError`, `build.rs`, `VideoFrame`, `media_player/mod.rs`, `AVPacket`, `ScreenCapturer`, `run_capture_thread`, `IdentityKeypair`, `verify-windows`, `MfmInfo`, `mumina-protocol/src/lib.rs`, `chat.rs`, `ScreenSource`?**
  _High betweenness centrality (0.038) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.09061224489795919 - nodes in this community are weakly interconnected._