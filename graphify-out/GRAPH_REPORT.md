# Graph Report - Mumina  (2026-12-07)

## Corpus Check
- 142 files · ~180,909 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 11 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 3863 nodes · 9670 edges · 153 communities (142 shown, 11 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 281 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `b8df4730`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientSession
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
- model_install.rs
- mumina-server/src/main.rs
- NetError
- sink.rs
- generate_self_signed_cert
- share_audio/mod.rs
- bench_dpdfnet.rs
- bot.rs
- mumina-server/src/main.rs
- screen_encoder.rs
- H264EncoderConfig
- pipeline.rs
- ClientError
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
- share_audio_rx.rs
- publish-release
- X11ScreenCapturer
- screen_share_audio.rs
- MfmInfo
- ChatVideo.tsx
- ScreenSharePane.tsx
- pick_output_config
- H264EncoderConfig
- mumina-protocol/src/watch_party.rs
- mumina_music_bot.rs
- mumina-protocol/src/lib.rs
- NetError
- engine.rs
- mumina-bot/src/lib.rs
- BotCommand
- pipeline.rs
- chat.rs
- advanced_settings_telemetry.rs
- ChatVideo.tsx
- ScreenSource
- VideoFrame
- AtomicBool
- MffOutFormat
- fetch_chat_history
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
- controller/watch_party.rs
- H264Encoder
- media_player_control
- AttachmentMetaDto
- media_player_control
- ChatVideo.tsx
- JoinHandle
- ScreenSource
- SampleFormat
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
- media_player_control
- MffSrcFormat
- manifest.json
- update_settings
- MffDecoder
- download_media
- get_share_audio_options
- list_devices
- start_screen_share
- watch_party_control

## God Nodes (most connected - your core abstractions)
1. `ChannelId` - 134 edges
2. `ClientError` - 124 edges
3. `SessionId` - 115 edges
4. `ClientSession` - 97 edges
5. `BotError` - 94 edges
6. `ClientController` - 75 edges
7. `AudioError` - 73 edges
8. `ControlMessage` - 71 edges
9. `Bot` - 69 edges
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

## Communities (153 total, 11 thin omitted)

### Community 0 - "ClientSession"
Cohesion: 0.05
Nodes (4): ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 1 - "mumina-crypto/src/lib.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.05
Nodes (34): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+26 more)

### Community 3 - "hotkeys/linux.rs"
Cohesion: 0.06
Nodes (29): probe_file_duration_ms(), BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io (+21 more)

### Community 4 - "store.rs"
Cohesion: 0.04
Nodes (36): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+28 more)

### Community 5 - "server.rs"
Cohesion: 0.05
Nodes (6): Bot, connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, guess_mime_from_filename(), ChatHistoryPageRaw

### Community 6 - "ClientSession"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 7 - "env"
Cohesion: 0.05
Nodes (25): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, SPEAK_FRAME (+17 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (49): ChannelDialog(), ChannelDialogMode, ChannelDialogProps, ChatPane(), collapsedImageIds, formatBytes(), formatTimestamp(), guessMimeType() (+41 more)

### Community 9 - "server.rs"
Cohesion: 0.07
Nodes (27): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), DenoiserStatus (+19 more)

### Community 10 - "engine.rs"
Cohesion: 0.07
Nodes (28): ChatMessageDto, ServerError, Crypto, Io, Net, Protocol, Sqlite, Store (+20 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (59): ChatPaneProps, ConnectDialogProps, ContextMenuProps, ContextMenuState, ContextMenuTarget, RefreshIcon(), exportDiagnosticBundle(), exportIdentityKey() (+51 more)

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
Cohesion: 0.08
Nodes (11): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, open_linux_capturer(), open_screen_capturer(), ScreenCapturer (+3 more)

### Community 17 - "encoder.rs"
Cohesion: 0.06
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (13): audio_config_from_settings(), ClientController, ConnectRequest, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+5 more)

### Community 19 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (13): AudioEngine, AudioEngineConfig, DenoiserEngineConfig, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket (+5 more)

### Community 20 - "MuminaServer"
Cohesion: 0.09
Nodes (21): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage (+13 more)

### Community 21 - "diagnostics.rs"
Cohesion: 0.14
Nodes (44): App(), levelDbToPercent(), matchesPttEvent(), ConnectDialog(), formatAddress(), resolveAddress(), Target, ContextMenu() (+36 more)

### Community 22 - "mumina-audio/src/lib.rs"
Cohesion: 0.05
Nodes (42): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+34 more)

### Community 23 - "ControlMessage"
Cohesion: 0.09
Nodes (23): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+15 more)

### Community 24 - "MfmPlayer"
Cohesion: 0.11
Nodes (29): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+21 more)

### Community 25 - "run_capture_thread"
Cohesion: 0.09
Nodes (32): list_screen_sources(), BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC() (+24 more)

### Community 26 - "Mutex"
Cohesion: 0.08
Nodes (31): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+23 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.06
Nodes (29): ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectResult, Connected (+21 more)

### Community 28 - "bot.rs"
Cohesion: 0.08
Nodes (22): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+14 more)

### Community 29 - "controller.rs"
Cohesion: 0.13
Nodes (15): BoxFuture, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json(), ResolvedPlaylist, ResolvedTrack (+7 more)

### Community 30 - "MffEncoder"
Cohesion: 0.10
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 31 - "ClientController"
Cohesion: 0.08
Nodes (13): connect_server(), export_diagnostic_bundle(), fetch_chat_history(), get_media_playback_support(), get_video_codec_status(), list_models(), list_screen_sources(), MediaPlaybackSupportDto (+5 more)

### Community 32 - "AudioError"
Cohesion: 0.09
Nodes (20): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_next() (+12 more)

### Community 33 - "ChatPane.tsx"
Cohesion: 0.11
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart(), read_exact_chunk() (+5 more)

### Community 34 - "Denoiser"
Cohesion: 0.11
Nodes (28): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+20 more)

### Community 35 - "dpdfnet.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 36 - "CryptoError"
Cohesion: 0.14
Nodes (13): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy() (+5 more)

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
Cohesion: 0.07
Nodes (21): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+13 more)

### Community 41 - "sink.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 42 - "generate_self_signed_cert"
Cohesion: 0.13
Nodes (6): format_progress_bar(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 43 - "share_audio/mod.rs"
Cohesion: 0.10
Nodes (26): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+18 more)

### Community 44 - "bench_dpdfnet.rs"
Cohesion: 0.23
Nodes (4): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChannelId

### Community 45 - "bot.rs"
Cohesion: 0.08
Nodes (16): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_PORT (+8 more)

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.19
Nodes (12): encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all(), SenderChannel (+4 more)

### Community 47 - "screen_encoder.rs"
Cohesion: 0.10
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 48 - "H264EncoderConfig"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 49 - "pipeline.rs"
Cohesion: 0.08
Nodes (32): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+24 more)

### Community 50 - "ClientError"
Cohesion: 0.07
Nodes (20): ClientController, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto (+12 more)

### Community 51 - "NetError"
Cohesion: 0.07
Nodes (28): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+20 more)

### Community 52 - "advanced_settings_telemetry.rs"
Cohesion: 0.15
Nodes (28): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), leaveWatchParty(), mediaPlayerControl(), mediaPlayerStatus() (+20 more)

### Community 53 - "write_cbor_frame"
Cohesion: 0.09
Nodes (26): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+18 more)

### Community 54 - "CryptoError"
Cohesion: 0.11
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+13 more)

### Community 55 - "voice_loopback.rs"
Cohesion: 0.12
Nodes (18): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+10 more)

### Community 56 - "ServerError"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 57 - "models.rs"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 58 - "ClientError"
Cohesion: 0.11
Nodes (14): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioCapture, ShareAudioDecoder, ShareAudioEncoder (+6 more)

### Community 59 - "build.rs"
Cohesion: 0.14
Nodes (13): run_party_sync(), MAX_MEDIA_PLAYERS, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerHub (+5 more)

### Community 60 - "VideoFrame"
Cohesion: 0.14
Nodes (11): SharePipelineParams, CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims(), ScreenEncoder (+3 more)

### Community 61 - "mumina-bot/src/main.rs"
Cohesion: 0.19
Nodes (10): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+2 more)

### Community 62 - "src/session.rs"
Cohesion: 0.24
Nodes (7): ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock(), seek_clamps_and_play_after_end_restarts(), ServerState, WatchPartyChange

### Community 63 - "media_player/mod.rs"
Cohesion: 0.27
Nodes (17): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph(), Graph (+9 more)

### Community 64 - "AVPacket"
Cohesion: 0.18
Nodes (8): BOT_SAMPLE_RATE_HZ, Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 65 - "sink.rs"
Cohesion: 0.07
Nodes (30): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+22 more)

### Community 66 - "X11ScreenCapturer"
Cohesion: 0.13
Nodes (22): getShareAudioOptions(), getVideoCodecStatus(), listScreenSources(), FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), ScreenShareDialogProps, applyPreset() (+14 more)

### Community 67 - "VideoError"
Cohesion: 0.12
Nodes (14): mff_decoder_flush(), mff_decoder_hw_name(), MffDecoder, ctx, frame, hw_device, hw_failed, hw_fmt (+6 more)

### Community 68 - "ConnectDialog.tsx"
Cohesion: 0.14
Nodes (16): list_apps(), support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), share_audio_support(), ShareAudioApp, ShareAudioSource (+8 more)

### Community 69 - "decode_loop"
Cohesion: 0.20
Nodes (10): MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, PlaybackStatus, Loading, Paused (+2 more)

### Community 70 - "ChannelInfo"
Cohesion: 0.11
Nodes (14): MediaPlayerOptions, ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, open_audio() (+6 more)

### Community 71 - "WatchPartyWindow.tsx"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 72 - "ScreenCapturer"
Cohesion: 0.10
Nodes (14): ALPN_PROTOCOL, ChannelInfo, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES, MAX_SCREEN_SOURCE_NAME_CHARS, MAX_VIDEO_FRAME_BYTES (+6 more)

### Community 73 - "ChatFrame"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 74 - "h264.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 75 - "env"
Cohesion: 0.18
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 76 - "run_capture_thread"
Cohesion: 0.15
Nodes (13): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+5 more)

### Community 77 - "write_stream_kind"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 78 - "IdentityKeypair"
Cohesion: 0.18
Nodes (9): PartyPlayer, SYNC_INTERVAL, WatchPartyPlayerView, auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported() (+1 more)

### Community 79 - "chat.rs"
Cohesion: 0.22
Nodes (9): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+1 more)

### Community 80 - "model_install.rs"
Cohesion: 0.10
Nodes (19): encoder_free(), mff_encoder_close(), mff_encoder_send(), MffEncoder, ctx, hw_device, hw_frame, hw_frames (+11 more)

### Community 81 - "vad_calibration.rs"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 82 - "ServerStore"
Cohesion: 0.20
Nodes (12): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbCapture, capture, client (+4 more)

### Community 83 - "tests.rs"
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 84 - "VideoError"
Cohesion: 0.20
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 85 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 86 - "publish-release"
Cohesion: 0.14
Nodes (17): bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), ChannelCreated, ChannelUpdated (+9 more)

### Community 87 - "X11ScreenCapturer"
Cohesion: 0.11
Nodes (11): MdxCapture, context, device, dup, height, holding_frame, left, output (+3 more)

### Community 88 - "screen_share_audio.rs"
Cohesion: 0.31
Nodes (4): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 89 - "MfmInfo"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 90 - "ChatVideo.tsx"
Cohesion: 0.14
Nodes (6): ClientController, MediaFrame, MediaFramePull, Empty, Frame, Gone

### Community 91 - "ScreenSharePane.tsx"
Cohesion: 0.19
Nodes (11): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, VideoFrameTooLarge (+3 more)

### Community 92 - "pick_output_config"
Cohesion: 0.22
Nodes (9): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), safe_release() (+1 more)

### Community 93 - "H264EncoderConfig"
Cohesion: 0.23
Nodes (14): setScreenShareVolume(), codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), ScreenSharePaneProps, setViewerFullscreen(), ShareVolume() (+6 more)

### Community 94 - "mumina-protocol/src/watch_party.rs"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 95 - "mumina_music_bot.rs"
Cohesion: 0.48
Nodes (4): Cli, main(), pick_channel(), run_session()

### Community 96 - "mumina-protocol/src/lib.rs"
Cohesion: 0.41
Nodes (11): auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs(), controller_tofu_lifecycle_channel_roster_and_controls(), reconnecting_with_approved_replacement_certificate_updates_saved_pin(), temp_dir() (+3 more)

### Community 97 - "NetError"
Cohesion: 0.22
Nodes (4): VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 98 - "engine.rs"
Cohesion: 0.10
Nodes (17): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor() (+9 more)

### Community 99 - "mumina-bot/src/lib.rs"
Cohesion: 0.08
Nodes (9): VoiceChunk, BotAudioMode, MusicStereo, VoiceMono, BotConfig, known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites() (+1 more)

### Community 101 - "pipeline.rs"
Cohesion: 0.20
Nodes (5): CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 102 - "chat.rs"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 103 - "advanced_settings_telemetry.rs"
Cohesion: 0.16
Nodes (4): identity_export_import_persists_and_rejects_invalid(), temp_dir(), next_event_matching(), temp_dir()

### Community 104 - "ChatVideo.tsx"
Cohesion: 0.23
Nodes (12): base64ToBlob(), ChatVideo(), CollapseButton(), formatBytes(), Mode, PLAYABLE_MIMES, webviewCanPlay(), downloadMedia() (+4 more)

### Community 105 - "ScreenSource"
Cohesion: 0.22
Nodes (8): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, sanitize_download_filename(), SavedMediaInfo, to_chat_message_view(), unique_destination_path()

### Community 106 - "VideoFrame"
Cohesion: 0.18
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 107 - "AtomicBool"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 108 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 111 - "fetch_chat_history"
Cohesion: 0.17
Nodes (8): UnknownVideoCodec, UnsupportedVersion, VideoFlags, .END_OF_TRACK, .KEYFRAME, .NONE, VideoFrameHeader, voice_datagram_round_trip()

### Community 113 - "download_media"
Cohesion: 0.18
Nodes (10): MlbActivationParams, ActivationType, ProcessLoopbackParams, MlbActivationType, MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK, MlbLoopbackMode, MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, MlbProcessLoopbackParams (+2 more)

### Community 114 - "react"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 115 - "AVFrame"
Cohesion: 0.29
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 116 - "AVPacket"
Cohesion: 0.18
Nodes (10): jobs, package-server-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 117 - "AtomicI32"
Cohesion: 0.18
Nodes (9): SinkState, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded (+1 more)

### Community 118 - "hw_codec.rs"
Cohesion: 0.25
Nodes (6): ScreenShareInfo, VideoCodec, H264, Jpeg, JpegTiles, Opus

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

### Community 123 - "list_screen_sources"
Cohesion: 0.22
Nodes (3): AppCapture, link_app(), real_pipewire_app_capture()

### Community 125 - "controller/watch_party.rs"
Cohesion: 0.33
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 126 - "H264Encoder"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 127 - "media_player_control"
Cohesion: 0.25
Nodes (9): package-desktop, if, name, needs, runs-on, strategy, strategy, fail-fast (+1 more)

### Community 128 - "AttachmentMetaDto"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 129 - "media_player_control"
Cohesion: 0.60
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 130 - "ChatVideo.tsx"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 132 - "JoinHandle"
Cohesion: 0.25
Nodes (8): publish-release, contents, if, name, needs, permissions, runs-on, steps

### Community 133 - "ScreenSource"
Cohesion: 0.33
Nodes (5): DecodedFrame, DecodedPicture, DecodedPixelFormat, I420, Rgba

### Community 136 - "ControllerState"
Cohesion: 0.29
Nodes (7): AttachmentMetaDto, MediaDownloadResponse, Err, Ok, MediaUploadResponse, Err, Ok

### Community 137 - "ChannelInfo"
Cohesion: 0.29
Nodes (6): StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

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

### Community 143 - "Command"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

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

## Knowledge Gaps
- **363 isolated node(s):** `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK`, `MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE`, `TargetProcessId` (+358 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1131 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `bench_dpdfnet.rs` to `ClientSession`, `server.rs`, `engine.rs`, `media_player/session.rs`, `mumina-net/src/lib.rs`, `MuminaServer`, `ControlMessage`, `MffDecoder`, `controller_mvp.rs`, `bot.rs`, `ChatPane.tsx`, `NetError`, `ClientError`, `NetError`, `CryptoError`, `build.rs`, `VideoFrame`, `src/session.rs`, `AVPacket`, `decode_loop`, `ScreenCapturer`, `ChatFrame`, `IdentityKeypair`, `VideoError`, `mumina_music_bot.rs`, `NetError`, `mumina-bot/src/lib.rs`, `ScreenSource`, `VideoFrame`, `fetch_chat_history`, `hw_codec.rs`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK` to the rest of the system?**
  _363 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientSession` be split into smaller, more focused modules?**
  _Cohesion score 0.046365914786967416 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `MuminaServer` to `ClientSession`, `server.rs`, `env`, `media_player/session.rs`, `capture/linux.rs`, `mumina-net/src/lib.rs`, `mumina-audio/src/lib.rs`, `controller_mvp.rs`, `bot.rs`, `MffEncoder`, `ChatPane.tsx`, `NetError`, `sink.rs`, `mumina-server/src/main.rs`, `NetError`, `CryptoError`, `voice_loopback.rs`, `VideoFrame`, `src/session.rs`, `AVPacket`, `ConnectDialog.tsx`, `ScreenCapturer`, `ChatFrame`, `share_audio_rx.rs`, `engine.rs`, `mumina-bot/src/lib.rs`, `VideoFrame`, `fetch_chat_history`, `AtomicI32`, `hw_codec.rs`?**
  _High betweenness centrality (0.050) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08826945412311266 - nodes in this community are weakly interconnected._
- **Why does `DecodedPixelFormat` connect `ScreenSource` to `Denoiser`, `ChannelInfo`, `chat.rs`, `env`, `IdentityKeypair`, `encoder.rs`, `ClientError`, `AVFrame`, `ControlMessage`, `AtomicI32`, `write_cbor_frame`, `voice_loopback.rs`, `MfmPlayer`, `models.rs`, `ChatVideo.tsx`, `build.rs`, `ClientController`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.054414414414414414 - nodes in this community are weakly interconnected._