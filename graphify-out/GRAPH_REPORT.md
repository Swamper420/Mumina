# Graph Report - Mumina  (2026-12-07)

## Corpus Check
- 147 files · ~189,258 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 11 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 3984 nodes · 10026 edges · 149 communities (135 shown, 14 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 296 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2ce435be`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- engine.rs
- src-tauri/src/main.rs
- hotkeys/linux.rs
- store.rs
- server.rs
- ClientSession
- voice.rs
- mumina-net/src/lib.rs
- mumina-audio/src/lib.rs
- store.rs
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
- ClientSession
- screen_share_audio.rs
- controller.rs
- MffEncoder
- ClientController
- AudioError
- ChatPane.tsx
- Denoiser
- dpdfnet.rs
- serialize
- NetError
- model_install.rs
- mumina-server/src/main.rs
- NetError
- sink.rs
- generate_self_signed_cert
- share_audio/mod.rs
- bench_dpdfnet.rs
- bot.rs
- mumina-server/src/main.rs
- ServerConfig
- H264EncoderConfig
- pipeline.rs
- media_player/session.rs
- NetError
- advanced_settings_telemetry.rs
- write_cbor_frame
- CryptoError
- VideoFrame
- ServerError
- bridge/mod.rs
- share_audio/mod.rs
- build.rs
- VideoFrame
- VideoSink
- src/session.rs
- share_audio_rx.rs
- AVPacket
- sink.rs
- X11ScreenCapturer
- VideoError
- sink.rs
- music/controller.rs
- ControllerState
- WatchPartyWindow.tsx
- mumina-protocol/src/lib.rs
- bot.rs
- super
- music_bot_e2e.rs
- run_capture_thread
- write_stream_kind
- controller/watch_party.rs
- mumina_dxgi.cpp
- model_install.rs
- vad_calibration.rs
- mumina_loopback.cpp
- ActivateHandler
- VideoError
- decode_loop
- playlist.rs
- X11ScreenCapturer
- react
- MfmInfo
- ChatVideo.tsx
- duration
- share_audio.rs
- H264EncoderConfig
- ShareAudioCapture
- screen_sharing.rs
- connect_cancel.rs
- write_cbor_frame
- PlayerShared
- mumina-bot/src/config.rs
- share_audio/linux.rs
- connect_resolved_addrs
- format_cert_fingerprint
- MlbProcessLoopbackParams
- RepeatMode
- thumb.rs
- VideoSinkHub
- AtomicBool
- H264EncoderConfig
- ChatFrame
- dpdfnet_controller.rs
- PlaybackStatus
- AppCapture
- react
- mumina-video/src/lib.rs
- AVPacket
- bridge_e2e.rs
- BypassDenoiser
- VideoSink
- duration
- get_video_codec_status
- serialize
- MffOutFormat
- H264Encoder
- media_player_control
- AttachmentMetaDto
- pathbuf
- connect_server
- JoinHandle
- fetch_chat_history
- mumina_music_bot.rs
- get_video_codec_status
- SwsContext
- .encode
- model_auto_install.rs
- screen_share_audio.rs
- KnownServers
- pathbuf
- PixelFormat
- get_share_audio_options
- watch_party_control
- media_player_control
- MffSrcFormat
- manifest.json
- update_settings
- start_screen_share
- watch_party_control
- src/controller.rs

## God Nodes (most connected - your core abstractions)
1. `ChannelId` - 142 edges
2. `ClientError` - 124 edges
3. `SessionId` - 122 edges
4. `BotError` - 106 edges
5. `ClientSession` - 100 edges
6. `Bot` - 82 edges
7. `ClientController` - 75 edges
8. `AudioError` - 73 edges
9. `ControlMessage` - 71 edges
10. `isTauriRuntime()` - 62 edges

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
- 2-file cycle: `crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/lib.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/config.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/config.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`

## Communities (149 total, 14 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.06
Nodes (19): ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto, InvalidAddress (+11 more)

### Community 1 - "engine.rs"
Cohesion: 0.05
Nodes (28): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor() (+20 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.05
Nodes (34): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+26 more)

### Community 3 - "hotkeys/linux.rs"
Cohesion: 0.08
Nodes (23): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+15 more)

### Community 4 - "store.rs"
Cohesion: 0.05
Nodes (37): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+29 more)

### Community 6 - "ClientSession"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 7 - "voice.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (63): ChannelDialog(), ChannelDialogMode, ChannelDialogProps, ChatPane(), ChatPaneProps, collapsedImageIds, formatBytes(), formatTimestamp() (+55 more)

### Community 9 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (24): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DenoiserStatus, Bypassed (+16 more)

### Community 10 - "store.rs"
Cohesion: 0.07
Nodes (31): chat_event(), map_event(), to_chat_message_view(), ChatMessageDto, PublicKeyBytes, ServerError, Crypto, Io (+23 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (56): ConnectDialogProps, ContextMenuProps, ContextMenuState, ContextMenuTarget, exportDiagnosticBundle(), exportIdentityKey(), getLogDir(), importIdentityKey() (+48 more)

### Community 12 - "media_player/session.rs"
Cohesion: 0.07
Nodes (25): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+17 more)

### Community 13 - "ClientSnapshot"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 14 - "ServerError"
Cohesion: 0.06
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 15 - "store.rs"
Cohesion: 0.11
Nodes (24): requestVideoKeyframe(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile, nalUnits() (+16 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.07
Nodes (15): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, list_screen_sources(), open_screen_capturer(), ScreenCapturer (+7 more)

### Community 17 - "encoder.rs"
Cohesion: 0.06
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.13
Nodes (5): audio_config_from_settings(), ClientController, ConnectRequest, StateChanged, live_params_from_settings()

### Community 19 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (13): AudioEngine, AudioEngineConfig, DenoiserEngineConfig, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket (+5 more)

### Community 20 - "MuminaServer"
Cohesion: 0.12
Nodes (13): BridgePeer, PeerInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS, ScreenShareRequest (+5 more)

### Community 21 - "diagnostics.rs"
Cohesion: 0.12
Nodes (48): App(), levelDbToPercent(), matchesPttEvent(), ConnectDialog(), formatAddress(), resolveAddress(), Target, ContextMenu() (+40 more)

### Community 22 - "mumina-audio/src/lib.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 23 - "ControlMessage"
Cohesion: 0.12
Nodes (17): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+9 more)

### Community 24 - "MfmPlayer"
Cohesion: 0.12
Nodes (27): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+19 more)

### Community 25 - "run_capture_thread"
Cohesion: 0.07
Nodes (39): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+31 more)

### Community 26 - "Mutex"
Cohesion: 0.08
Nodes (31): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+23 more)

### Community 27 - "ClientSession"
Cohesion: 0.05
Nodes (4): ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 28 - "screen_share_audio.rs"
Cohesion: 0.11
Nodes (7): identity_export_import_persists_and_rejects_invalid(), temp_dir(), next_event_matching(), temp_dir(), connect(), temp_dir(), wait_for()

### Community 29 - "controller.rs"
Cohesion: 0.12
Nodes (19): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json() (+11 more)

### Community 30 - "MffEncoder"
Cohesion: 0.12
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 31 - "ClientController"
Cohesion: 0.08
Nodes (14): download_media(), DownloadedMediaDto, export_diagnostic_bundle(), get_media_playback_support(), get_share_audio_options(), list_devices(), list_models(), list_screen_sources() (+6 more)

### Community 32 - "AudioError"
Cohesion: 0.09
Nodes (20): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_next() (+12 more)

### Community 33 - "ChatPane.tsx"
Cohesion: 0.11
Nodes (14): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+6 more)

### Community 34 - "Denoiser"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 35 - "dpdfnet.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 36 - "serialize"
Cohesion: 0.15
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 37 - "NetError"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 38 - "model_install.rs"
Cohesion: 0.24
Nodes (7): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 39 - "mumina-server/src/main.rs"
Cohesion: 0.13
Nodes (32): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+24 more)

### Community 40 - "NetError"
Cohesion: 0.06
Nodes (26): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+18 more)

### Community 41 - "sink.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 42 - "generate_self_signed_cert"
Cohesion: 0.14
Nodes (5): Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 43 - "share_audio/mod.rs"
Cohesion: 0.10
Nodes (26): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+18 more)

### Community 44 - "bench_dpdfnet.rs"
Cohesion: 0.09
Nodes (18): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ControllerState, drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty (+10 more)

### Community 45 - "bot.rs"
Cohesion: 0.07
Nodes (18): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_PORT (+10 more)

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.14
Nodes (13): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all() (+5 more)

### Community 47 - "ServerConfig"
Cohesion: 0.11
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 48 - "H264EncoderConfig"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 49 - "pipeline.rs"
Cohesion: 0.10
Nodes (28): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+20 more)

### Community 50 - "media_player/session.rs"
Cohesion: 0.12
Nodes (13): MediaPlayerOptions, ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, open_audio() (+5 more)

### Community 51 - "NetError"
Cohesion: 0.06
Nodes (42): bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted (+34 more)

### Community 52 - "advanced_settings_telemetry.rs"
Cohesion: 0.15
Nodes (28): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), leaveWatchParty(), mediaPlayerControl(), mediaPlayerStatus() (+20 more)

### Community 53 - "write_cbor_frame"
Cohesion: 0.09
Nodes (25): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+17 more)

### Community 54 - "CryptoError"
Cohesion: 0.10
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+13 more)

### Community 55 - "VideoFrame"
Cohesion: 0.15
Nodes (15): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoPull, Decoded (+7 more)

### Community 56 - "ServerError"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 57 - "bridge/mod.rs"
Cohesion: 0.05
Nodes (43): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+35 more)

### Community 58 - "share_audio/mod.rs"
Cohesion: 0.12
Nodes (13): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioDecoder, ShareAudioEncoder, ShareAudioMode (+5 more)

### Community 59 - "build.rs"
Cohesion: 0.13
Nodes (12): MAX_MEDIA_PLAYERS, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerHub, MediaPlayerInfo (+4 more)

### Community 60 - "VideoFrame"
Cohesion: 0.13
Nodes (11): SharePipelineParams, CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims(), ScreenEncoder (+3 more)

### Community 61 - "VideoSink"
Cohesion: 0.31
Nodes (3): SinkState, VideoSink, VideoStreamTelemetry

### Community 62 - "src/session.rs"
Cohesion: 0.22
Nodes (7): ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock(), seek_clamps_and_play_after_end_restarts(), ServerState, WatchPartyChange

### Community 63 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 64 - "AVPacket"
Cohesion: 0.18
Nodes (9): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session(), is_watch_party_mime() (+1 more)

### Community 65 - "sink.rs"
Cohesion: 0.09
Nodes (25): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+17 more)

### Community 66 - "X11ScreenCapturer"
Cohesion: 0.15
Nodes (19): FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), ScreenShareDialogProps, applyPreset(), FPS_CHOICES, matchPreset(), Props (+11 more)

### Community 67 - "VideoError"
Cohesion: 0.12
Nodes (14): mff_decoder_flush(), mff_decoder_hw_name(), MffDecoder, ctx, frame, hw_device, hw_failed, hw_fmt (+6 more)

### Community 68 - "sink.rs"
Cohesion: 0.12
Nodes (16): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+8 more)

### Community 69 - "music/controller.rs"
Cohesion: 0.11
Nodes (10): CachedTrack, safe_file_stem(), MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, AsyncMusicCache (+2 more)

### Community 70 - "ControllerState"
Cohesion: 0.14
Nodes (10): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, VoiceTelemetry, ControllerState, ReconnectTarget (+2 more)

### Community 71 - "WatchPartyWindow.tsx"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 72 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (47): ALPN_PROTOCOL, AttachmentMetaDto, ChannelInfo, decode_jpeg_tiles(), encode_jpeg_tiles(), MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES (+39 more)

### Community 73 - "bot.rs"
Cohesion: 0.05
Nodes (28): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+20 more)

### Community 74 - "super"
Cohesion: 0.07
Nodes (32): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+24 more)

### Community 75 - "music_bot_e2e.rs"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 76 - "run_capture_thread"
Cohesion: 0.15
Nodes (13): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+5 more)

### Community 77 - "write_stream_kind"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 78 - "controller/watch_party.rs"
Cohesion: 0.18
Nodes (6): ClientController, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 79 - "mumina_dxgi.cpp"
Cohesion: 0.22
Nodes (9): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), safe_release() (+1 more)

### Community 80 - "model_install.rs"
Cohesion: 0.10
Nodes (19): encoder_free(), mff_encoder_close(), mff_encoder_send(), MffEncoder, ctx, hw_device, hw_frame, hw_frames (+11 more)

### Community 81 - "vad_calibration.rs"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 82 - "mumina_loopback.cpp"
Cohesion: 0.20
Nodes (12): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbCapture, capture, client (+4 more)

### Community 84 - "VideoError"
Cohesion: 0.21
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 85 - "decode_loop"
Cohesion: 0.23
Nodes (9): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+1 more)

### Community 86 - "playlist.rs"
Cohesion: 0.17
Nodes (12): format_timestamp(), HELP_TEXT, parse_seek(), parse_timestamp(), parses_commands_and_ignores_chatter(), SeekTarget, Absolute, Backward (+4 more)

### Community 87 - "X11ScreenCapturer"
Cohesion: 0.11
Nodes (11): MdxCapture, context, device, dup, height, holding_frame, left, output (+3 more)

### Community 88 - "react"
Cohesion: 0.29
Nodes (4): findTooltipTarget(), TooltipLayer(), TooltipState, react

### Community 89 - "MfmInfo"
Cohesion: 0.15
Nodes (17): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+9 more)

### Community 90 - "ChatVideo.tsx"
Cohesion: 0.15
Nodes (6): ClientController, MediaFrame, MediaFramePull, Empty, Frame, Gone

### Community 91 - "duration"
Cohesion: 0.19
Nodes (12): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state() (+4 more)

### Community 92 - "share_audio.rs"
Cohesion: 0.14
Nodes (16): list_apps(), support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), share_audio_support(), ShareAudioApp, ShareAudioSource (+8 more)

### Community 93 - "H264EncoderConfig"
Cohesion: 0.23
Nodes (14): setScreenShareVolume(), codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), ScreenSharePaneProps, setViewerFullscreen(), ShareVolume() (+6 more)

### Community 94 - "ShareAudioCapture"
Cohesion: 0.18
Nodes (9): SHARE_AUDIO_CHANNELS, ShareAudioCapture, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open() (+1 more)

### Community 95 - "screen_sharing.rs"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 96 - "connect_cancel.rs"
Cohesion: 0.33
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 97 - "write_cbor_frame"
Cohesion: 0.22
Nodes (4): VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 100 - "share_audio/linux.rs"
Cohesion: 0.26
Nodes (18): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph(), Graph (+10 more)

### Community 101 - "connect_resolved_addrs"
Cohesion: 0.29
Nodes (7): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), interleave_addrs_alternates_families()

### Community 102 - "format_cert_fingerprint"
Cohesion: 0.27
Nodes (16): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete() (+8 more)

### Community 103 - "MlbProcessLoopbackParams"
Cohesion: 0.18
Nodes (10): MlbActivationParams, ActivationType, ProcessLoopbackParams, MlbActivationType, MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK, MlbLoopbackMode, MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, MlbProcessLoopbackParams (+2 more)

### Community 104 - "RepeatMode"
Cohesion: 0.33
Nodes (4): RepeatMode, All, Off, One

### Community 105 - "thumb.rs"
Cohesion: 0.38
Nodes (6): decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY

### Community 107 - "AtomicBool"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 108 - "H264EncoderConfig"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 109 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 110 - "dpdfnet_controller.rs"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 111 - "PlaybackStatus"
Cohesion: 0.40
Nodes (5): PlaybackStatus, Loading, Paused, Playing, Stopped

### Community 114 - "react"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 115 - "mumina-video/src/lib.rs"
Cohesion: 0.11
Nodes (17): DecodedPixelFormat, I420, Rgba, set_ffmpeg_search_dirs(), ScreenSource, ScreenSourceKind, Monitor, Portal (+9 more)

### Community 116 - "AVPacket"
Cohesion: 0.18
Nodes (10): jobs, package-server-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 118 - "bridge_e2e.rs"
Cohesion: 0.17
Nodes (10): compute_rms_db(), bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone(), sine_frame() (+2 more)

### Community 119 - "BypassDenoiser"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 120 - "VideoSink"
Cohesion: 0.20
Nodes (10): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET, FFMPEG_WIN_SHA256, ORT_NUPKG_SHA256 (+2 more)

### Community 121 - "duration"
Cohesion: 0.40
Nodes (10): steps, steps, steps, if, name, run, uses, working-directory (+2 more)

### Community 122 - "get_video_codec_status"
Cohesion: 0.20
Nodes (10): with, cache, cache-dependency-path, components, if-no-files-found, key, name, node-version (+2 more)

### Community 123 - "serialize"
Cohesion: 0.36
Nodes (5): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, SavedMediaInfo

### Community 124 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 126 - "H264Encoder"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 127 - "media_player_control"
Cohesion: 0.25
Nodes (9): package-desktop, if, name, needs, runs-on, strategy, strategy, fail-fast (+1 more)

### Community 128 - "AttachmentMetaDto"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 129 - "pathbuf"
Cohesion: 0.32
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 132 - "JoinHandle"
Cohesion: 0.25
Nodes (8): publish-release, contents, if, name, needs, permissions, runs-on, steps

### Community 134 - "mumina_music_bot.rs"
Cohesion: 0.14
Nodes (11): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+3 more)

### Community 138 - "SwsContext"
Cohesion: 0.29
Nodes (7): run, verify-windows, defaults, shell, defaults, name, runs-on

### Community 139 - ".encode"
Cohesion: 0.29
Nodes (7): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, NO_STRIP, TAG, env

### Community 140 - "model_auto_install.rs"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 141 - "screen_share_audio.rs"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 142 - "KnownServers"
Cohesion: 0.40
Nodes (5): join_watch_party(), open_media_player(), PictureFormatDto, I420, Rgba

### Community 144 - "pathbuf"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 145 - "PixelFormat"
Cohesion: 0.33
Nodes (6): arch, ort_native, ort_target, os, target, include

### Community 146 - "get_share_audio_options"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 147 - "watch_party_control"
Cohesion: 0.40
Nodes (5): package-bot-linux, if, name, needs, runs-on

### Community 149 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 150 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 173 - "src/controller.rs"
Cohesion: 0.08
Nodes (19): sanitize_download_filename(), unique_destination_path(), ClientSnapshot, ConnectResult, Connected, TofuMismatch, TofuPrompt, LAST_ADDR_CONNECT_TIMEOUT (+11 more)

## Knowledge Gaps
- **386 isolated node(s):** `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK`, `MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE`, `TargetProcessId` (+381 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1175 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **14 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `bench_dpdfnet.rs` to `ClientError`, `server.rs`, `mumina_music_bot.rs`, `mumina-audio/src/lib.rs`, `store.rs`, `media_player/session.rs`, `mumina-net/src/lib.rs`, `MuminaServer`, `ControlMessage`, `ClientSession`, `ChatPane.tsx`, `src/controller.rs`, `NetError`, `CryptoError`, `VideoFrame`, `bridge/mod.rs`, `VideoFrame`, `src/session.rs`, `AVPacket`, `music/controller.rs`, `ControllerState`, `mumina-protocol/src/lib.rs`, `bot.rs`, `controller/watch_party.rs`, `VideoError`, `duration`, `write_cbor_frame`, `ChatFrame`, `serialize`?**
  _High betweenness centrality (0.060) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK` to the rest of the system?**
  _386 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.05975609756097561 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `MuminaServer` to `engine.rs`, `voice.rs`, `store.rs`, `media_player/session.rs`, `capture/linux.rs`, `mumina-net/src/lib.rs`, `mumina-audio/src/lib.rs`, `ClientSession`, `MffEncoder`, `ChatPane.tsx`, `sink.rs`, `bench_dpdfnet.rs`, `src/controller.rs`, `mumina-server/src/main.rs`, `NetError`, `CryptoError`, `VideoFrame`, `bridge/mod.rs`, `VideoFrame`, `VideoSink`, `src/session.rs`, `share_audio_rx.rs`, `AVPacket`, `sink.rs`, `ControllerState`, `mumina-protocol/src/lib.rs`, `bot.rs`, `duration`, `share_audio.rs`, `VideoSinkHub`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Should `engine.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.04957983193277311 - nodes in this community are weakly interconnected._
- **Why does `ClientSession` connect `ClientSession` to `ClientError`, `server.rs`, `voice.rs`, `mumina-audio/src/lib.rs`, `media_player/session.rs`, `encoder.rs`, `mumina-net/src/lib.rs`, `MuminaServer`, `bench_dpdfnet.rs`, `src/controller.rs`, `NetError`, `CryptoError`, `VideoFrame`, `VideoFrame`, `VideoSink`, `sink.rs`, `ControllerState`, `WatchPartyWindow.tsx`, `mumina-protocol/src/lib.rs`, `bot.rs`, `music_bot_e2e.rs`, `controller/watch_party.rs`, `write_cbor_frame`, `connect_resolved_addrs`, `VideoSinkHub`, `ChatFrame`, `bridge_e2e.rs`?**
  _High betweenness centrality (0.027) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.054414414414414414 - nodes in this community are weakly interconnected._