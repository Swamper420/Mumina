# Graph Report - Mumina  (2026-12-08)

## Corpus Check
- 151 files · ~203,376 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 4164 nodes · 10366 edges · 153 communities (139 shown, 14 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 298 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `55c394e3`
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
- App.tsx
- ClientSnapshot
- ClientError
- voice_loopback.rs
- session.rs
- compilerOptions
- clipboard.rs
- chat_and_media.rs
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
- src/session.rs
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
- VideoFrame
- ChatFrame
- ModelAutoInstallState
- manifest.json
- PixelFormat
- store.rs
- SinkState
- handle_connection
- on
- ClientEngine
- NetError
- hw_codec.rs
- mumina-client-core/src/watch_party.rs
- TofuProbePolicy
- music/controller.rs
- engine.rs
- BypassDenoiser
- mumina-protocol/src/lib.rs
- SessionId
- vad_calibration.rs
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
- PlaybackClock
- video_protocol.rs
- on
- react
- extract_portal_stream
- v0.1.0-alpha.2.md
- duration
- VadHelper
- XErrorTrap
- ClientBootstrapState
- v0.1.0-alpha.1.md
- MffSrcFormat
- windows_dxgi.rs
- MffOutFormat
- src-tauri/build.rs
- VadCalibrationQuality
- ClientEngine
- format_cert_fingerprint
- MlbProcessLoopbackParams
- ProtocolError
- music/mod.rs
- VideoSinkHub
- TeeGuard
- decode_cbor_payload
- ChatFrame
- video/mod.rs
- ChatVideo.tsx
- run_capture_thread
- build_playback_stream
- tests.rs
- tests/media_playback.rs
- jobs
- VideoCodec
- bridge_e2e.rs
- MfmInfo
- env
- steps
- with
- chat.rs
- VideoFlags
- MuminaServer
- Mumina Self-Hosting & Packaging Guide
- package-desktop
- mumina-client-core
- pathbuf
- StreamKind
- apply_buffer_hint
- publish-release
- DelayEstimator
- mumina_bot_bridge.rs
- screen_share_audio.rs
- AttachmentMetaDto
- MediaPlayerOptions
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
- export_diagnostic_bundle
- manifest.json
- src/controller.rs

## God Nodes (most connected - your core abstractions)
1. `ChannelId` - 142 edges
2. `ClientError` - 128 edges
3. `SessionId` - 122 edges
4. `BotError` - 106 edges
5. `ClientSession` - 101 edges
6. `Bot` - 82 edges
7. `ClientController` - 76 edges
8. `AudioError` - 73 edges
9. `isTauriRuntime()` - 72 edges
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
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/hw/stub.rs -> crates/mumina-video/src/hw/mod.rs`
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

## Communities (153 total, 14 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.04
Nodes (21): DownloadedMedia, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto (+13 more)

### Community 1 - "MediaAudioShared"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.05
Nodes (34): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+26 more)

### Community 3 - "settings.rs"
Cohesion: 0.06
Nodes (28): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+20 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.04
Nodes (38): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+30 more)

### Community 6 - "session.rs"
Cohesion: 0.05
Nodes (12): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, Fixed3xRateAdapter, HOP_16K_SAMPLES (+4 more)

### Community 7 - "env"
Cohesion: 0.05
Nodes (28): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+20 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (64): base64DecodedLength(), ChatPane(), handleComposerKeyDown(), handleConfirmDelete(), handleSaveAttachment(), handleSaveEdit(), handleSend(), collapsedImageIds (+56 more)

### Community 9 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (26): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), Denoiser, DenoiserStatus (+18 more)

### Community 10 - "ClientSession"
Cohesion: 0.08
Nodes (31): chat_event(), map_event(), to_chat_message_view(), ChatMessageDto, PublicKeyBytes, ServerError, Crypto, Io (+23 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.04
Nodes (75): ConnectDialog(), closeDialog(), runConnect(), selectBookmark(), stopConnecting(), submitOnEnter(), ConnectDialogProps, formatAddress() (+67 more)

### Community 12 - "engine.rs"
Cohesion: 0.07
Nodes (24): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+16 more)

### Community 13 - "models.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 14 - "model_install.rs"
Cohesion: 0.06
Nodes (21): ensure_ort_initialized(), parse_csv_f32(), AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength (+13 more)

### Community 15 - "ClientError"
Cohesion: 0.11
Nodes (25): requestVideoKeyframe(), videoPullBaseUrl(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile (+17 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.08
Nodes (8): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer

### Community 18 - "bundle"
Cohesion: 0.10
Nodes (14): audio_config_from_settings(), ClientController, ClientSnapshot, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+6 more)

### Community 19 - "ProtocolError"
Cohesion: 0.09
Nodes (6): AudioEngine, AudioEngineConfig, DenoiserEngineConfig, handle_playback_cmd(), RemoveSender, run_playback_thread()

### Community 20 - "controller.rs"
Cohesion: 0.12
Nodes (13): BridgePeer, PeerInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS, ScreenShareRequest (+5 more)

### Community 21 - "App.tsx"
Cohesion: 0.05
Nodes (70): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+62 more)

### Community 22 - "ClientSnapshot"
Cohesion: 0.05
Nodes (42): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+34 more)

### Community 23 - "ClientError"
Cohesion: 0.07
Nodes (28): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+20 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.09
Nodes (31): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+23 more)

### Community 25 - "session.rs"
Cohesion: 0.09
Nodes (33): list_screen_sources(), BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC() (+25 more)

### Community 26 - "compilerOptions"
Cohesion: 0.08
Nodes (34): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+26 more)

### Community 27 - "clipboard.rs"
Cohesion: 0.11
Nodes (29): CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard(), copy_global_bytes() (+21 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.12
Nodes (19): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json() (+11 more)

### Community 30 - "framing.rs"
Cohesion: 0.11
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 31 - "ServerError"
Cohesion: 0.06
Nodes (18): check_media_compatibility(), connect_server(), download_media(), DownloadedMediaDto, fetch_chat_history(), get_media_playback_support(), get_share_audio_options(), get_video_codec_status() (+10 more)

### Community 32 - "types.ts"
Cohesion: 0.08
Nodes (22): mff_open_library(), emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err() (+14 more)

### Community 33 - "SettingsDialog"
Cohesion: 0.12
Nodes (18): read_cbor_frame(), read_stream_kind(), read_video_frame(), quic_video_track_uni_stream_round_trip(), broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection() (+10 more)

### Community 34 - "App.tsx"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 35 - "AudioError"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 36 - "ChannelId"
Cohesion: 0.09
Nodes (24): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+16 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 38 - "mixer.rs"
Cohesion: 0.15
Nodes (10): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), controller_tracks_denoiser_status_and_loopback_safely() (+2 more)

### Community 39 - "diagnostics.rs"
Cohesion: 0.12
Nodes (35): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+27 more)

### Community 40 - "src/session.rs"
Cohesion: 0.04
Nodes (25): ConnectParams, PendingHistoryMap, SessionNetworkStats, VideoTrackSender, SharePipelineParams, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint() (+17 more)

### Community 41 - "NetError"
Cohesion: 0.09
Nodes (16): JitterBuffer, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats, PlayoutState (+8 more)

### Community 42 - "ControlMessage"
Cohesion: 0.13
Nodes (6): format_progress_bar(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 43 - "mixer.rs"
Cohesion: 0.09
Nodes (27): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+19 more)

### Community 44 - "VoiceDatagram"
Cohesion: 0.20
Nodes (4): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChannelId

### Community 45 - "hw/mod.rs"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 46 - "VideoError"
Cohesion: 0.11
Nodes (16): JitterBufferConfig, INTERNAL_SAMPLE_RATE_HZ, encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry (+8 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.12
Nodes (10): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+2 more)

### Community 48 - "screen_sharing.rs"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.07
Nodes (36): SeekTarget, Absolute, Backward, Forward, MusicCommand, AddLocal, AddPlaylist, AddUrl (+28 more)

### Community 50 - "ServerError"
Cohesion: 0.14
Nodes (15): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, Decoding, flush_pending_audio(), HARD_MAX_BYTES, HARD_MAX_FRAMES (+7 more)

### Community 51 - "VideoError"
Cohesion: 0.07
Nodes (28): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+20 more)

### Community 52 - "BypassDenoiser"
Cohesion: 0.10
Nodes (37): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), leaveWatchParty(), mediaPlayerControl(), mediaPlayerStatus() (+29 more)

### Community 53 - "mumina-client-core"
Cohesion: 0.09
Nodes (26): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+18 more)

### Community 54 - "voice_loopback.rs"
Cohesion: 0.11
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+13 more)

### Community 55 - "VideoFrame"
Cohesion: 0.31
Nodes (6): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoFrame

### Community 56 - "ChatFrame"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.05
Nodes (43): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+35 more)

### Community 58 - "manifest.json"
Cohesion: 0.07
Nodes (27): list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, share_audio_support() (+19 more)

### Community 59 - "PixelFormat"
Cohesion: 0.15
Nodes (12): MAX_MEDIA_PLAYERS, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerHub, MediaPlayerInfo (+4 more)

### Community 60 - "store.rs"
Cohesion: 0.08
Nodes (21): H264Decoder, VideoError, Cancelled, CaptureFailed, CaptureUnavailable, CodecUnavailable, DecodeFailed, EncodeFailed (+13 more)

### Community 62 - "handle_connection"
Cohesion: 0.18
Nodes (8): WatchPartyState, ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock(), seek_clamps_and_play_after_end_restarts(), ServerState, WatchPartyChange

### Community 63 - "on"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 64 - "ClientEngine"
Cohesion: 0.21
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 65 - "NetError"
Cohesion: 0.12
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 66 - "hw_codec.rs"
Cohesion: 0.12
Nodes (22): getShareAudioOptions(), getVideoCodecStatus(), listScreenSources(), FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), loadAudioOptions(), loadSources() (+14 more)

### Community 67 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.13
Nodes (13): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+5 more)

### Community 68 - "TofuProbePolicy"
Cohesion: 0.13
Nodes (16): DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN (+8 more)

### Community 69 - "music/controller.rs"
Cohesion: 0.21
Nodes (9): MAX_CONSECUTIVE_ERRORS, MusicBotCore, PlaybackState, QUEUE_PAGE_SIZE, PlaybackStatus, Loading, Paused, Playing (+1 more)

### Community 70 - "engine.rs"
Cohesion: 0.14
Nodes (4): build_denoiser(), select_output_device(), SharedAudioState, RING_SECONDS

### Community 71 - "BypassDenoiser"
Cohesion: 0.14
Nodes (15): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+7 more)

### Community 72 - "mumina-protocol/src/lib.rs"
Cohesion: 0.10
Nodes (14): ALPN_PROTOCOL, ChannelInfo, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES, MAX_SCREEN_SOURCE_NAME_CHARS, MAX_VIDEO_FRAME_BYTES (+6 more)

### Community 73 - "SessionId"
Cohesion: 0.05
Nodes (28): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+20 more)

### Community 74 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 75 - "env"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 76 - "DecodedPixelFormat"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 77 - "write_stream_kind"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 78 - "ChatHistoryPageRaw"
Cohesion: 0.18
Nodes (6): ClientController, DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView

### Community 79 - "WaylandPortalCapturer"
Cohesion: 0.22
Nodes (9): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), safe_release() (+1 more)

### Community 80 - "X11ScreenCapturer"
Cohesion: 0.06
Nodes (34): encoder_free(), mff_decoder_flush(), mff_decoder_hw_name(), mff_encoder_close(), mff_encoder_send(), MffDecoder, ctx, frame (+26 more)

### Community 81 - ".encode"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 82 - "model_auto_install.rs"
Cohesion: 0.20
Nodes (12): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbCapture, capture, client (+4 more)

### Community 84 - "package-server-linux"
Cohesion: 0.26
Nodes (6): DiagnosticBundle, DiagnosticBundleInfo, read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 86 - "video_protocol.rs"
Cohesion: 0.18
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 87 - "on"
Cohesion: 0.11
Nodes (11): MdxCapture, context, device, dup, height, holding_frame, left, output (+3 more)

### Community 88 - "react"
Cohesion: 0.11
Nodes (16): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, ChannelDialogMode, ChannelDialogProps, ChatPaneProps, ContextMenuProps (+8 more)

### Community 89 - "extract_portal_stream"
Cohesion: 0.13
Nodes (23): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+15 more)

### Community 90 - "v0.1.0-alpha.2.md"
Cohesion: 0.17
Nodes (6): ClientController, MediaFrame, MediaFramePull, Empty, Frame, Gone

### Community 91 - "duration"
Cohesion: 0.29
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 92 - "VadHelper"
Cohesion: 0.15
Nodes (14): suggestVadThresholds(), VoiceTelemetry, CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB, VadHelper() (+6 more)

### Community 93 - "XErrorTrap"
Cohesion: 0.17
Nodes (15): setScreenShareVolume(), codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), ScreenSharePaneProps, setViewerFullscreen(), ShareVolume() (+7 more)

### Community 94 - "ClientBootstrapState"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 95 - "v0.1.0-alpha.1.md"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 96 - "MffSrcFormat"
Cohesion: 0.44
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 97 - "windows_dxgi.rs"
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 98 - "MffOutFormat"
Cohesion: 0.31
Nodes (4): decode_loop(), decode_one(), PlayerShared, run()

### Community 100 - "VadCalibrationQuality"
Cohesion: 0.15
Nodes (23): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+15 more)

### Community 101 - "ClientEngine"
Cohesion: 0.16
Nodes (6): ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 102 - "format_cert_fingerprint"
Cohesion: 0.21
Nodes (16): parses_plain_hosts_and_invites(), parse_invite_uri(), auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete() (+8 more)

### Community 103 - "MlbProcessLoopbackParams"
Cohesion: 0.18
Nodes (10): MlbActivationParams, ActivationType, ProcessLoopbackParams, MlbActivationType, MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK, MlbLoopbackMode, MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, MlbProcessLoopbackParams (+2 more)

### Community 104 - "ProtocolError"
Cohesion: 0.22
Nodes (11): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnsupportedVersion, VideoFrameTooLarge (+3 more)

### Community 105 - "music/mod.rs"
Cohesion: 0.15
Nodes (12): Cli, main(), pick_channel(), run_session(), MUSIC_HELP_TEXT, MusicEngineConfig, decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES (+4 more)

### Community 107 - "TeeGuard"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 108 - "decode_cbor_payload"
Cohesion: 0.15
Nodes (17): bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), ChannelCreated, ChannelUpdated (+9 more)

### Community 109 - "ChatFrame"
Cohesion: 0.25
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 110 - "video/mod.rs"
Cohesion: 0.17
Nodes (12): PULL_KIND_DECODED, PULL_KIND_EMPTY, PULL_KIND_ENCODED, PULL_KIND_GONE, VideoPull, Decoded, Empty, Encoded (+4 more)

### Community 111 - "ChatVideo.tsx"
Cohesion: 0.22
Nodes (12): base64ToBlob(), ChatVideo(), playInWebview(), start(), CollapseButton(), formatBytes(), isPlayableMedia(), Mode (+4 more)

### Community 112 - "run_capture_thread"
Cohesion: 0.18
Nodes (10): LiveAudioParams, OnePoleHpf, PlaybackCommand, Clear, PushPacket, SetSenderGain, SetSenderMuted, SetSoftLimiter (+2 more)

### Community 113 - "build_playback_stream"
Cohesion: 0.25
Nodes (6): build_capture_stream(), build_playback_stream(), pick_f32_config(), pick_input_config(), pick_output_config(), write_stereo_frame()

### Community 114 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 115 - "tests/media_playback.rs"
Cohesion: 0.44
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 116 - "jobs"
Cohesion: 0.15
Nodes (12): jobs, package-bot-linux, package-server-linux, name, if, name, needs, runs-on (+4 more)

### Community 117 - "VideoCodec"
Cohesion: 0.20
Nodes (7): UnknownVideoCodec, ScreenShareInfo, VideoCodec, H264, Jpeg, JpegTiles, Opus

### Community 118 - "bridge_e2e.rs"
Cohesion: 0.23
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 119 - "MfmInfo"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 120 - "env"
Cohesion: 0.20
Nodes (10): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET, FFMPEG_WIN_SHA256, ORT_NUPKG_SHA256 (+2 more)

### Community 121 - "steps"
Cohesion: 0.26
Nodes (14): verify, steps, steps, steps, steps, if, name, run (+6 more)

### Community 122 - "with"
Cohesion: 0.20
Nodes (10): with, cache, cache-dependency-path, components, if-no-files-found, key, name, node-version (+2 more)

### Community 123 - "chat.rs"
Cohesion: 0.13
Nodes (17): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES (+9 more)

### Community 124 - "VideoFlags"
Cohesion: 0.22
Nodes (6): VideoFlags, .END_OF_TRACK, .KEYFRAME, .NONE, VideoFrameHeader, voice_datagram_round_trip()

### Community 126 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 127 - "package-desktop"
Cohesion: 0.25
Nodes (9): package-desktop, if, name, needs, runs-on, strategy, strategy, fail-fast (+1 more)

### Community 128 - "mumina-client-core"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 129 - "pathbuf"
Cohesion: 0.60
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 130 - "StreamKind"
Cohesion: 0.22
Nodes (7): UnknownStreamKind, StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 131 - "apply_buffer_hint"
Cohesion: 0.43
Nodes (5): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor()

### Community 132 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 133 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 134 - "mumina_bot_bridge.rs"
Cohesion: 0.23
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 135 - "screen_share_audio.rs"
Cohesion: 0.52
Nodes (4): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 136 - "AttachmentMetaDto"
Cohesion: 0.29
Nodes (7): AttachmentMetaDto, MediaDownloadResponse, Err, Ok, MediaUploadResponse, Err, Ok

### Community 138 - "verify-windows"
Cohesion: 0.29
Nodes (7): run, verify-windows, defaults, shell, defaults, name, runs-on

### Community 139 - "env"
Cohesion: 0.29
Nodes (7): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, NO_STRIP, TAG, env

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
Cohesion: 0.05
Nodes (27): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest, ConnectResult, Connected (+19 more)

## Knowledge Gaps
- **390 isolated node(s):** `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK`, `MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE`, `TargetProcessId` (+385 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1226 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **14 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `controller.rs` to `ipc.ts`, `env`, `ClientSession`, `engine.rs`, `capture/linux.rs`, `bundle`, `ProtocolError`, `framing.rs`, `SettingsDialog`, `ChannelId`, `src/session.rs`, `NetError`, `src/controller.rs`, `VideoError`, `VideoError`, `voice_loopback.rs`, `VideoFrame`, `ModelAutoInstallState`, `manifest.json`, `handle_connection`, `on`, `ClientEngine`, `mumina-client-core/src/watch_party.rs`, `TofuProbePolicy`, `engine.rs`, `mumina-protocol/src/lib.rs`, `SessionId`, `VideoSinkHub`, `video/mod.rs`, `run_capture_thread`, `VideoCodec`, `VideoFlags`?**
  _High betweenness centrality (0.062) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK` to the rest of the system?**
  _390 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.03700097370983447 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `VoiceDatagram` to `ipc.ts`, `mumina-protocol/src/lib.rs`, `ClientSession`, `engine.rs`, `bundle`, `.drop_party_player_outside`, `controller.rs`, `ClientError`, `SettingsDialog`, `ChannelId`, `src/session.rs`, `src/controller.rs`, `VideoError`, `voice_loopback.rs`, `VideoFrame`, `ModelAutoInstallState`, `store.rs`, `handle_connection`, `ClientEngine`, `mumina-client-core/src/watch_party.rs`, `music/controller.rs`, `mumina-protocol/src/lib.rs`, `SessionId`, `ChatHistoryPageRaw`, `package-server-linux`, `music/mod.rs`, `ChatFrame`, `VideoCodec`, `chat.rs`, `VideoFlags`?**
  _High betweenness centrality (0.050) - this node is a cross-community bridge._
- **Should `MediaAudioShared` be split into smaller, more focused modules?**
  _Cohesion score 0.08907563025210084 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ipc.ts` to `MediaPlayerOptions`, `engine.rs`, `capture/linux.rs`, `package.json`, `bundle`, `compilerOptions`, `ChannelId`, `mixer.rs`, `src/session.rs`, `src/controller.rs`, `ServerError`, `voice_loopback.rs`, `PixelFormat`, `vad_calibration.rs`, `ChatHistoryPageRaw`, `package-server-linux`, `v0.1.0-alpha.2.md`, `duration`, `ClientEngine`, `format_cert_fingerprint`, `chat.rs`?**
  _High betweenness centrality (0.035) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.052289815447710185 - nodes in this community are weakly interconnected._