# Graph Report - Mumina  (2026-12-08)

## Corpus Check
- 152 files · ~205,869 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 4217 nodes · 10451 edges · 146 communities (136 shown, 10 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 303 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `510a0473`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ipc.ts
- MediaAudioShared
- src-tauri/src/main.rs
- settings.rs
- capture/linux.rs
- mumina-protocol/src/lib.rs
- session.rs
- env
- mumina-net/src/lib.rs
- pipeline.rs
- ServerStore
- mumina-client-core/src/lib.rs
- engine.rs
- models.rs
- model_install.rs
- ClientError
- capture/linux.rs
- bundle
- engine.rs
- controller.rs
- App.tsx
- ClientSnapshot
- ClientError
- voice_loopback.rs
- session.rs
- compilerOptions
- clipboard.rs
- VideoError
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
- NetError
- NetError
- ControlMessage
- mixer.rs
- VoiceDatagram
- mumina-net/src/lib.rs
- VideoError
- Mumina Self-Hosting & Packaging Guide
- screen_sharing.rs
- X11ScreenCapturer
- ServerError
- VideoError
- BypassDenoiser
- mumina-client-core
- voice_loopback.rs
- build_tofu_client_config_with_options
- ChatFrame
- ModelAutoInstallState
- manifest.json
- PixelFormat
- store.rs
- VideoSink
- handle_connection
- on
- ClientEngine
- NetError
- updater.rs
- mumina-client-core/src/watch_party.rs
- TofuProbePolicy
- framing.rs
- SettingsDialog
- BypassDenoiser
- mumina-protocol/src/lib.rs
- SessionId
- vad_calibration.rs
- env
- DecodedPixelFormat
- write_stream_kind
- ChatHistoryPageRaw
- ConnectDialog.tsx
- MffEncoder
- .encode
- model_auto_install.rs
- v0.1.0-alpha.1.md
- package-server-linux
- decode_loop
- video_protocol.rs
- on
- store.rs
- extract_portal_stream
- controller/media_playback.rs
- duration
- VadHelper
- XErrorTrap
- ClientBootstrapState
- v0.1.0-alpha.1.md
- MffSrcFormat
- windows_dxgi.rs
- BypassDenoiser
- .update_channel
- VadCalibrationQuality
- ClientEngine
- format_cert_fingerprint
- dpdfnet_controller.rs
- TofuProbePolicy
- pathbuf
- VideoSinkHub
- TeeGuard
- voice_loopback.rs
- ChatFrame
- video/mod.rs
- MffSrcFormat
- list_screen_sources
- tests.rs
- tests/media_playback.rs
- jobs
- bridge_e2e.rs
- MfmInfo
- env
- steps
- with
- chat.rs
- ServerError
- Mumina Self-Hosting & Packaging Guide
- package-server-linux
- mumina-client-core
- pathbuf
- StreamKind
- publish-release
- DelayEstimator
- arc
- screen_share_audio.rs
- verify-windows
- env
- on
- default.json
- join_watch_party
- upload_media
- v0.1.0-alpha.2.md
- include
- v0.1.0-alpha.1.md
- .drop_party_player_outside
- media_player_control
- manifest.json
- src/controller.rs

## God Nodes (most connected - your core abstractions)
1. `ChannelId` - 142 edges
2. `ClientError` - 128 edges
3. `SessionId` - 122 edges
4. `BotError` - 106 edges
5. `ClientSession` - 101 edges
6. `Bot` - 82 edges
7. `ClientController` - 78 edges
8. `isTauriRuntime()` - 75 edges
9. `AudioError` - 73 edges
10. `ControlMessage` - 71 edges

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
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/watch_party.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `crates/mumina-video/src/capture/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/capture/mod.rs`
- 2-file cycle: `crates/mumina-client-core/src/video/sender.rs -> crates/mumina-client-core/src/video/share_audio_tx.rs -> crates/mumina-client-core/src/video/sender.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-bot/src/config.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/config.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`

## Communities (146 total, 10 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.03
Nodes (28): DownloadedMedia, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto (+20 more)

### Community 1 - "MediaAudioShared"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 3 - "settings.rs"
Cohesion: 0.06
Nodes (28): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+20 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.05
Nodes (30): extract_portal_stream(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions(), next_token(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel() (+22 more)

### Community 6 - "session.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 7 - "env"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.04
Nodes (85): base64DecodedLength(), ChatPane(), handleComposerKeyDown(), handleConfirmDelete(), handleSaveAttachment(), handleSaveEdit(), handleSend(), collapsedImageIds (+77 more)

### Community 9 - "pipeline.rs"
Cohesion: 0.11
Nodes (11): bypass_denoiser_validates_frame_size(), compute_peak_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), vad_gate_hysteresis_and_hold(), vad_gate_release_ramp_tapers_before_closing(), VadGate, CaptureFrameOutcome, CaptureProcessor (+3 more)

### Community 10 - "ServerStore"
Cohesion: 0.20
Nodes (10): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), message_crud_pagination_and_encryption_at_rest(), sanitize_filename(), sanitize_mime_type() (+2 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (81): ChatPaneProps, ContextMenuProps, ContextMenuTarget, browserPreviewSnapshot, exportDiagnosticBundle(), exportIdentityKey(), FALLBACK_SETTINGS, getLogDir() (+73 more)

### Community 12 - "engine.rs"
Cohesion: 0.07
Nodes (25): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+17 more)

### Community 13 - "models.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 14 - "model_install.rs"
Cohesion: 0.07
Nodes (19): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, OpusConfig, OpusDecoder (+11 more)

### Community 15 - "ClientError"
Cohesion: 0.11
Nodes (26): requestVideoKeyframe(), videoPullBaseUrl(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile (+18 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.08
Nodes (6): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, ScreenCapturer

### Community 18 - "bundle"
Cohesion: 0.12
Nodes (11): list_audio_devices(), audio_config_from_settings(), ClientController, ClientSnapshot, StateChanged, VoiceTelemetry, ControllerState, live_params_from_settings() (+3 more)

### Community 19 - "engine.rs"
Cohesion: 0.05
Nodes (31): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngine, AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size() (+23 more)

### Community 20 - "controller.rs"
Cohesion: 0.12
Nodes (13): BridgePeer, PeerInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS, ScreenShareRequest (+5 more)

### Community 21 - "App.tsx"
Cohesion: 0.05
Nodes (68): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+60 more)

### Community 22 - "ClientSnapshot"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 23 - "ClientError"
Cohesion: 0.06
Nodes (32): list_screen_sources(), open_screen_capturer(), SyntheticScreenCapturer, open_windows_capturer(), blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly() (+24 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.11
Nodes (29): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+21 more)

### Community 25 - "session.rs"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 26 - "compilerOptions"
Cohesion: 0.07
Nodes (34): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+26 more)

### Community 27 - "clipboard.rs"
Cohesion: 0.12
Nodes (29): CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard(), copy_global_bytes() (+21 more)

### Community 28 - "VideoError"
Cohesion: 0.08
Nodes (21): GrimCapturer, has_command(), has_x11_display(), open_linux_capturer(), parse_ppm_p6(), portal_live_capture_produces_frames(), x11_protocol_error_is_reported_not_fatal(), H264EncoderConfig (+13 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.11
Nodes (19): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json() (+11 more)

### Community 30 - "framing.rs"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 31 - "ServerError"
Cohesion: 0.06
Nodes (19): check_media_compatibility(), connect_server(), download_media(), DownloadedMediaDto, export_diagnostic_bundle(), fetch_chat_history(), get_media_playback_support(), get_share_audio_options() (+11 more)

### Community 32 - "types.ts"
Cohesion: 0.08
Nodes (22): mff_open_library(), emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err() (+14 more)

### Community 33 - "SettingsDialog"
Cohesion: 0.12
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+5 more)

### Community 34 - "App.tsx"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo(), encode_wav_pcm16() (+27 more)

### Community 35 - "AudioError"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 36 - "ChannelId"
Cohesion: 0.14
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 38 - "mixer.rs"
Cohesion: 0.12
Nodes (15): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, after_model_installed(), ClientController, model_settings_changed() (+7 more)

### Community 39 - "diagnostics.rs"
Cohesion: 0.12
Nodes (34): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+26 more)

### Community 40 - "NetError"
Cohesion: 0.13
Nodes (14): peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect, Connection, Io (+6 more)

### Community 41 - "NetError"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 42 - "ControlMessage"
Cohesion: 0.11
Nodes (11): format_progress_bar(), PlaybackStatus, Loading, Paused, Playing, Stopped, Playlist, playlist_navigation_and_repeat_modes() (+3 more)

### Community 43 - "mixer.rs"
Cohesion: 0.06
Nodes (39): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+31 more)

### Community 44 - "VoiceDatagram"
Cohesion: 0.19
Nodes (5): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageRaw, ChannelId

### Community 45 - "mumina-net/src/lib.rs"
Cohesion: 0.11
Nodes (5): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS

### Community 46 - "VideoError"
Cohesion: 0.13
Nodes (14): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all(), SenderChannel (+6 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.12
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 48 - "screen_sharing.rs"
Cohesion: 0.06
Nodes (34): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+26 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.08
Nodes (31): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+23 more)

### Community 50 - "ServerError"
Cohesion: 0.12
Nodes (14): MediaPlayerOptions, ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, OpenReply (+6 more)

### Community 51 - "VideoError"
Cohesion: 0.05
Nodes (43): read_cbor_frame(), bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelCreated (+35 more)

### Community 52 - "BypassDenoiser"
Cohesion: 0.10
Nodes (35): CloseIcon(), PauseIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), leaveWatchParty(), mediaPlayerControl(), mediaPlayerStatus() (+27 more)

### Community 53 - "mumina-client-core"
Cohesion: 0.11
Nodes (26): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+18 more)

### Community 54 - "voice_loopback.rs"
Cohesion: 0.10
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+13 more)

### Community 55 - "build_tofu_client_config_with_options"
Cohesion: 0.13
Nodes (14): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+6 more)

### Community 56 - "ChatFrame"
Cohesion: 0.12
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.05
Nodes (46): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+38 more)

### Community 58 - "manifest.json"
Cohesion: 0.05
Nodes (36): AudioDeviceInfo, AudioDeviceInventory, capture_processor_emits_eos_on_speaking_to_silent(), mixer_sums_multiple_senders_with_soft_limiter(), opus_sine_wave_round_trip_preserves_energy(), sine_frame(), vorbis_stft_perfect_reconstruction_48khz(), OPUS_MIN_FRAME_SAMPLES (+28 more)

### Community 59 - "PixelFormat"
Cohesion: 0.08
Nodes (22): run_party_sync(), MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand (+14 more)

### Community 60 - "store.rs"
Cohesion: 0.13
Nodes (11): SharePipelineParams, CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims(), ScreenEncoder (+3 more)

### Community 61 - "VideoSink"
Cohesion: 0.34
Nodes (3): SinkState, VideoSink, VideoStreamTelemetry

### Community 62 - "handle_connection"
Cohesion: 0.13
Nodes (16): is_watch_party_mime(), mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek (+8 more)

### Community 63 - "on"
Cohesion: 0.12
Nodes (12): SHARE_AUDIO_RATE_HZ, CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE (+4 more)

### Community 65 - "NetError"
Cohesion: 0.12
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 66 - "updater.rs"
Cohesion: 0.15
Nodes (11): check_for_update(), install_update(), check_for_update(), configured_pubkey(), install_update(), UpdateCheckResult, Available, Unconfigured (+3 more)

### Community 67 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.14
Nodes (12): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+4 more)

### Community 68 - "TofuProbePolicy"
Cohesion: 0.12
Nodes (12): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+4 more)

### Community 69 - "framing.rs"
Cohesion: 0.14
Nodes (5): bind_client_endpoint_for(), bind_server_endpoint(), read_stream_kind(), read_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 70 - "SettingsDialog"
Cohesion: 0.11
Nodes (9): formatMb(), levelDbToPercent(), SettingsDialog(), handleExportDiagnostics(), handleExportIdentity(), handleImportIdentity(), handleOpenLogFolder(), handleToggleAdvanced() (+1 more)

### Community 71 - "BypassDenoiser"
Cohesion: 0.19
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 72 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (47): ALPN_PROTOCOL, AttachmentMetaDto, ChannelInfo, decode_jpeg_tiles(), encode_jpeg_tiles(), MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES (+39 more)

### Community 73 - "SessionId"
Cohesion: 0.04
Nodes (32): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+24 more)

### Community 74 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 75 - "env"
Cohesion: 0.21
Nodes (12): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+4 more)

### Community 76 - "DecodedPixelFormat"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 77 - "write_stream_kind"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 78 - "ChatHistoryPageRaw"
Cohesion: 0.17
Nodes (6): ClientController, DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 79 - "ConnectDialog.tsx"
Cohesion: 0.22
Nodes (14): ConnectDialog(), closeDialog(), runConnect(), selectBookmark(), stopConnecting(), submitOnEnter(), ConnectDialogProps, formatAddress() (+6 more)

### Community 80 - "MffEncoder"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 81 - ".encode"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 82 - "model_auto_install.rs"
Cohesion: 0.09
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 84 - "package-server-linux"
Cohesion: 0.21
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 85 - "decode_loop"
Cohesion: 0.19
Nodes (9): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), open_audio(), PlaybackClock (+1 more)

### Community 86 - "video_protocol.rs"
Cohesion: 0.18
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 87 - "on"
Cohesion: 0.11
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 88 - "store.rs"
Cohesion: 0.16
Nodes (3): RawMessageRow, ServerStoreInner, StoredAttachmentMeta

### Community 89 - "extract_portal_stream"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 91 - "duration"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 92 - "VadHelper"
Cohesion: 0.16
Nodes (13): suggestVadThresholds(), CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB, VadHelper(), cancelCalibration() (+5 more)

### Community 93 - "XErrorTrap"
Cohesion: 0.09
Nodes (23): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, ChannelDialogMode, ChannelDialogProps, setScreenShareVolume(), codecLabel() (+15 more)

### Community 94 - "ClientBootstrapState"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 95 - "v0.1.0-alpha.1.md"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 96 - "MffSrcFormat"
Cohesion: 0.40
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 97 - "windows_dxgi.rs"
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 98 - "BypassDenoiser"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 99 - ".update_channel"
Cohesion: 0.33
Nodes (4): channel_crud_and_persistence(), sanitize_channel_description(), sanitize_channel_name(), temp_dir()

### Community 100 - "VadCalibrationQuality"
Cohesion: 0.15
Nodes (21): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+13 more)

### Community 101 - "ClientEngine"
Cohesion: 0.13
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 102 - "format_cert_fingerprint"
Cohesion: 0.29
Nodes (15): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs() (+7 more)

### Community 103 - "dpdfnet_controller.rs"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 105 - "pathbuf"
Cohesion: 0.15
Nodes (8): known_servers_round_trip(), KnownServers, decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY

### Community 106 - "VideoSinkHub"
Cohesion: 0.18
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 107 - "TeeGuard"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 108 - "voice_loopback.rs"
Cohesion: 0.53
Nodes (4): compute_rms_db(), sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback()

### Community 109 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 110 - "video/mod.rs"
Cohesion: 0.18
Nodes (9): DecodedFrame, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded (+1 more)

### Community 111 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 114 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 115 - "tests/media_playback.rs"
Cohesion: 0.44
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 116 - "jobs"
Cohesion: 0.18
Nodes (10): jobs, package-bot-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 118 - "bridge_e2e.rs"
Cohesion: 0.25
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 119 - "MfmInfo"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 120 - "env"
Cohesion: 0.20
Nodes (10): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET, FFMPEG_WIN_SHA256, ORT_NUPKG_SHA256 (+2 more)

### Community 121 - "steps"
Cohesion: 0.40
Nodes (10): steps, steps, steps, if, name, run, uses, working-directory (+2 more)

### Community 122 - "with"
Cohesion: 0.20
Nodes (10): with, cache, cache-dependency-path, components, if-no-files-found, key, name, node-version (+2 more)

### Community 123 - "chat.rs"
Cohesion: 0.14
Nodes (17): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES (+9 more)

### Community 125 - "ServerError"
Cohesion: 0.12
Nodes (9): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+1 more)

### Community 126 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 127 - "package-server-linux"
Cohesion: 0.25
Nodes (9): package-server-linux, strategy, if, name, needs, runs-on, strategy, fail-fast (+1 more)

### Community 128 - "mumina-client-core"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 129 - "pathbuf"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 130 - "StreamKind"
Cohesion: 0.29
Nodes (6): StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 132 - "publish-release"
Cohesion: 0.25
Nodes (8): publish-release, contents, if, name, needs, permissions, runs-on, steps

### Community 133 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 134 - "arc"
Cohesion: 0.09
Nodes (17): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+9 more)

### Community 135 - "screen_share_audio.rs"
Cohesion: 0.19
Nodes (6): identity_export_import_persists_and_rejects_invalid(), temp_dir(), connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 138 - "verify-windows"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, needs, runs-on (+4 more)

### Community 139 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, HAS_SIGNING_KEY, NO_STRIP, REPO, TAG (+4 more)

### Community 140 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 141 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 142 - "join_watch_party"
Cohesion: 0.40
Nodes (5): join_watch_party(), open_media_player(), PictureFormatDto, I420, Rgba

### Community 143 - "upload_media"
Cohesion: 0.50
Nodes (3): upload_media(), upload_media_file(), UploadMediaRequest

### Community 144 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 145 - "include"
Cohesion: 0.33
Nodes (6): arch, ort_native, ort_target, os, target, include

### Community 146 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 150 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 173 - "src/controller.rs"
Cohesion: 0.04
Nodes (25): to_chat_message_view(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest, ConnectResult (+17 more)

## Knowledge Gaps
- **393 isolated node(s):** `I420`, `Rgba`, `UpToDate`, `Available`, `Unconfigured` (+388 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1257 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **10 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `VoiceDatagram` to `ipc.ts`, `mumina-protocol/src/lib.rs`, `arc`, `pipeline.rs`, `ServerStore`, `engine.rs`, `bundle`, `.drop_party_player_outside`, `controller.rs`, `ClientError`, `SettingsDialog`, `src/controller.rs`, `VideoError`, `voice_loopback.rs`, `ModelAutoInstallState`, `PixelFormat`, `store.rs`, `handle_connection`, `ClientEngine`, `mumina-client-core/src/watch_party.rs`, `mumina-protocol/src/lib.rs`, `SessionId`, `env`, `ChatHistoryPageRaw`, `package-server-linux`, `store.rs`, `.update_channel`, `VideoSinkHub`, `ChatFrame`, `chat.rs`?**
  _High betweenness centrality (0.086) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `UpToDate` to the rest of the system?**
  _393 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.030692243536280233 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `controller.rs` to `ipc.ts`, `env`, `engine.rs`, `capture/linux.rs`, `bundle`, `engine.rs`, `framing.rs`, `SettingsDialog`, `NetError`, `src/controller.rs`, `VideoError`, `VideoError`, `voice_loopback.rs`, `ModelAutoInstallState`, `manifest.json`, `store.rs`, `VideoSink`, `handle_connection`, `on`, `ClientEngine`, `mumina-client-core/src/watch_party.rs`, `TofuProbePolicy`, `mumina-protocol/src/lib.rs`, `SessionId`, `VideoSinkHub`, `video/mod.rs`?**
  _High betweenness centrality (0.046) - this node is a cross-community bridge._
- **Should `MediaAudioShared` be split into smaller, more focused modules?**
  _Cohesion score 0.08710801393728224 - nodes in this community are weakly interconnected._
- **Why does `BotError` connect `settings.rs` to `ClientEngine`, `App.tsx`, `mumina-protocol/src/lib.rs`, `arc`, `format_cert_fingerprint`, `env`, `SessionId`, `pathbuf`, `VoiceDatagram`, `ModelAutoInstallState`?**
  _High betweenness centrality (0.038) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05516475379489078 - nodes in this community are weakly interconnected._