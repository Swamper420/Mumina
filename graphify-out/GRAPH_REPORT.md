# Graph Report - Mumina  (2026-12-09)

## Corpus Check
- 155 files · ~210,697 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 4291 nodes · 10656 edges · 154 communities (148 shown, 6 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 301 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `28c4867f`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ipc.ts
- MediaAudioShared
- ClientSession
- settings.rs
- normalizer.rs
- mumina-crypto/src/lib.rs
- session.rs
- env
- AudioEngine
- pipeline.rs
- ServerStore
- mumina-client-core/src/lib.rs
- src/controller.rs
- server.rs
- model_install.rs
- MffDecoder
- store.rs
- package.json
- src/session.rs
- engine.rs
- controller.rs
- App.tsx
- settings.rs
- ClientError
- voice_loopback.rs
- session.rs
- compilerOptions
- clipboard.rs
- encoder.rs
- dpdfnet.rs
- framing.rs
- ServerError
- types.ts
- src/controller.rs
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
- engine.rs
- Mumina Self-Hosting & Packaging Guide
- screen_sharing.rs
- X11ScreenCapturer
- mumina-bot/src/config.rs
- VideoError
- VideoError
- mumina-client-core
- voice_loopback.rs
- screen_share_audio.rs
- share_audio/linux.rs
- ModelAutoInstallState
- manifest.json
- build_tofu_client_config_with_options
- store.rs
- VideoSink
- handle_connection
- on
- ClientEngine
- NetError
- SessionEvent
- voice.rs
- ClientError
- framing.rs
- CryptoError
- BypassDenoiser
- hotkeys/linux.rs
- SessionId
- vad_calibration.rs
- deserialize
- mumina-protocol/src/lib.rs
- write_stream_kind
- music/controller.rs
- bot.rs
- MffEncoder
- .encode
- model_auto_install.rs
- v0.1.0-alpha.1.md
- package-server-linux
- decode_loop
- resampler.rs
- on
- mumina_ffmpeg.cpp
- extract_portal_stream
- protocol.rs
- mumina-audio/src/lib.rs
- BridgeEvent
- XErrorTrap
- ClientBootstrapState
- SettingsDialog
- PlayerShared
- windows_dxgi.rs
- BypassDenoiser
- IdentityKeypair
- VideoPull
- ControlMessage
- format_cert_fingerprint
- dpdfnet_controller.rs
- mumina_bot_bridge.rs
- pathbuf
- VideoSinkHub
- TeeGuard
- TofuCertVerifier
- ChatFrame
- linux_desktop.rs
- MffEncoderConfig
- VoiceFlags
- tests.rs
- tests/media_playback.rs
- .mix_frame_stereo
- package-desktop
- bridge_e2e.rs
- mumina-client-core/src/lib.rs
- ContextMenu.tsx
- steps
- with
- package-bot-linux
- duration
- DelayEstimator
- Mumina Self-Hosting & Packaging Guide
- package-server-linux
- with
- dpdfnet_controller.rs
- MediaPlayerCommand
- main.tsx
- publish-release
- DelayEstimator
- arc
- model_auto_install.rs
- AttachmentMetaDto
- publish-release
- pathbuf
- WriterEvent
- default.json
- join_watch_party
- upload_media
- v0.1.0-alpha.2.md
- include
- v0.1.0-alpha.1.md
- .drop_party_player_outside
- media_player_control
- upload_media
- manifest.json
- manifest.json
- StreamKind
- src-tauri/build.rs

## God Nodes (most connected - your core abstractions)
1. `ChannelId` - 142 edges
2. `ClientError` - 128 edges
3. `SessionId` - 123 edges
4. `BotError` - 106 edges
5. `ClientSession` - 101 edges
6. `Bot` - 82 edges
7. `ClientController` - 78 edges
8. `isTauriRuntime()` - 77 edges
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
- `try_next_candidate()` --calls--> `parse_file_uri_list()`  [INFERRED]
  apps/desktop/src-tauri/src/linux_desktop.rs → crates/mumina-client-core/src/clipboard.rs

## Import Cycles
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/hw/stub.rs -> crates/mumina-video/src/hw/mod.rs`
- 2-file cycle: `crates/mumina-video/src/hw/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/hw/mod.rs`
- 2-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/media_output.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/normalizer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/video/sender.rs -> crates/mumina-client-core/src/video/share_audio_tx.rs -> crates/mumina-client-core/src/video/sender.rs`
- 2-file cycle: `crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/lib.rs`

## Communities (154 total, 6 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.06
Nodes (26): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram(), write_video_frame() (+18 more)

### Community 1 - "MediaAudioShared"
Cohesion: 0.05
Nodes (79): base64DecodedLength(), ChatPane(), handleComposerKeyDown(), handleConfirmDelete(), handleSaveAttachment(), handleSaveEdit(), handleSend(), collapsedImageIds (+71 more)

### Community 3 - "settings.rs"
Cohesion: 0.05
Nodes (82): ChatPaneProps, ConnectDialogProps, RefreshIcon(), browserPreviewSnapshot, exportDiagnosticBundle(), exportIdentityKey(), FALLBACK_SETTINGS, getLogDir() (+74 more)

### Community 4 - "normalizer.rs"
Cohesion: 0.11
Nodes (29): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+21 more)

### Community 5 - "mumina-crypto/src/lib.rs"
Cohesion: 0.07
Nodes (15): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip(), PasswordHash (+7 more)

### Community 6 - "session.rs"
Cohesion: 0.11
Nodes (16): chat_event(), map_event(), BridgePeer, PeerInfo, PublicKeyBytes, SessionId, ActiveSession, ChannelRemoval (+8 more)

### Community 7 - "env"
Cohesion: 0.06
Nodes (65): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+57 more)

### Community 8 - "AudioEngine"
Cohesion: 0.08
Nodes (11): AudioEngine, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket, RemoveSender, SetNormalizer (+3 more)

### Community 9 - "pipeline.rs"
Cohesion: 0.10
Nodes (22): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+14 more)

### Community 10 - "ServerStore"
Cohesion: 0.10
Nodes (17): ChatMessageDto, ServerError, Crypto, Io, Net, Protocol, Sqlite, Store (+9 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+13 more)

### Community 12 - "src/controller.rs"
Cohesion: 0.12
Nodes (9): audio_config_from_settings(), ClientController, StateChanged, VoiceTelemetry, ControllerState, live_params_from_settings(), ReconnectTarget, run_reconnect_loop() (+1 more)

### Community 13 - "server.rs"
Cohesion: 0.12
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+5 more)

### Community 14 - "model_install.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 15 - "MffDecoder"
Cohesion: 0.10
Nodes (25): av_err(), copy_err(), decoder_free(), mff_decoder_close(), mff_decoder_convert(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open() (+17 more)

### Community 16 - "store.rs"
Cohesion: 0.11
Nodes (10): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type() (+2 more)

### Community 18 - "src/session.rs"
Cohesion: 0.11
Nodes (6): DownloadedMedia, ConnectParams, PendingHistoryMap, VideoTrackSender, write_cbor_frame(), write_stream_kind()

### Community 19 - "engine.rs"
Cohesion: 0.08
Nodes (19): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), MIN_FORCED_IDR_SPACING (+11 more)

### Community 20 - "controller.rs"
Cohesion: 0.09
Nodes (29): requestVideoKeyframe(), setScreenShareVolume(), videoPullBaseUrl(), codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), setViewerFullscreen() (+21 more)

### Community 21 - "App.tsx"
Cohesion: 0.13
Nodes (16): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, Decoding, flush_pending_audio(), HARD_MAX_BYTES, HARD_MAX_FRAMES (+8 more)

### Community 22 - "settings.rs"
Cohesion: 0.07
Nodes (35): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+27 more)

### Community 23 - "ClientError"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.06
Nodes (19): check_media_compatibility(), connect_server(), download_media(), DownloadedMediaDto, export_diagnostic_bundle(), fetch_chat_history(), get_media_playback_support(), get_share_audio_options() (+11 more)

### Community 25 - "session.rs"
Cohesion: 0.07
Nodes (47): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), leaveWatchParty(), mediaPlayerControl(), mediaPlayerStatus() (+39 more)

### Community 26 - "compilerOptions"
Cohesion: 0.05
Nodes (36): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+28 more)

### Community 27 - "clipboard.rs"
Cohesion: 0.08
Nodes (30): opus_packet_channels(), make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json() (+22 more)

### Community 28 - "encoder.rs"
Cohesion: 0.06
Nodes (30): FrameSlot, SharePipelineParams, blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame (+22 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 30 - "framing.rs"
Cohesion: 0.12
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 31 - "ServerError"
Cohesion: 0.10
Nodes (32): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+24 more)

### Community 32 - "types.ts"
Cohesion: 0.09
Nodes (34): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo(), encode_wav_pcm16() (+26 more)

### Community 33 - "src/controller.rs"
Cohesion: 0.06
Nodes (27): ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest, ConnectResult (+19 more)

### Community 34 - "App.tsx"
Cohesion: 0.08
Nodes (22): mff_open_library(), emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err() (+14 more)

### Community 35 - "AudioError"
Cohesion: 0.21
Nodes (4): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChannelId

### Community 36 - "ChannelId"
Cohesion: 0.08
Nodes (29): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+21 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.12
Nodes (34): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+26 more)

### Community 38 - "mixer.rs"
Cohesion: 0.10
Nodes (26): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+18 more)

### Community 39 - "diagnostics.rs"
Cohesion: 0.12
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 40 - "NetError"
Cohesion: 0.09
Nodes (32): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+24 more)

### Community 41 - "NetError"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 42 - "ControlMessage"
Cohesion: 0.06
Nodes (34): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+26 more)

### Community 43 - "mixer.rs"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 44 - "VoiceDatagram"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 45 - "mumina-net/src/lib.rs"
Cohesion: 0.13
Nodes (16): is_watch_party_mime(), mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek (+8 more)

### Community 46 - "engine.rs"
Cohesion: 0.08
Nodes (21): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+13 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.11
Nodes (13): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+5 more)

### Community 48 - "screen_sharing.rs"
Cohesion: 0.12
Nodes (27): CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard(), copy_global_bytes() (+19 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.11
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 50 - "mumina-bot/src/config.rs"
Cohesion: 0.22
Nodes (4): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget

### Community 51 - "VideoError"
Cohesion: 0.07
Nodes (24): ActivateHandler, refs_, init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams (+16 more)

### Community 52 - "VideoError"
Cohesion: 0.10
Nodes (15): DecodedPicture, H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed (+7 more)

### Community 53 - "mumina-client-core"
Cohesion: 0.13
Nodes (6): format_progress_bar(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 54 - "voice_loopback.rs"
Cohesion: 0.13
Nodes (12): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, MediaPlayerInfo (+4 more)

### Community 55 - "screen_share_audio.rs"
Cohesion: 0.16
Nodes (5): next_event_matching(), temp_dir(), connect(), temp_dir(), wait_for()

### Community 56 - "share_audio/linux.rs"
Cohesion: 0.05
Nodes (51): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+43 more)

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 58 - "manifest.json"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 59 - "build_tofu_client_config_with_options"
Cohesion: 0.15
Nodes (13): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+5 more)

### Community 60 - "store.rs"
Cohesion: 0.17
Nodes (10): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all() (+2 more)

### Community 61 - "VideoSink"
Cohesion: 0.19
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 62 - "handle_connection"
Cohesion: 0.17
Nodes (6): measure_track_loudness_db(), CachedTrack, safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 63 - "on"
Cohesion: 0.10
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 64 - "ClientEngine"
Cohesion: 0.14
Nodes (12): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+4 more)

### Community 65 - "NetError"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 66 - "SessionEvent"
Cohesion: 0.10
Nodes (22): ChatHistoryPageRaw, SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted (+14 more)

### Community 67 - "voice.rs"
Cohesion: 0.05
Nodes (28): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+20 more)

### Community 68 - "ClientError"
Cohesion: 0.06
Nodes (21): ClientController, run_party_sync(), ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError (+13 more)

### Community 69 - "framing.rs"
Cohesion: 0.16
Nodes (12): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, after_model_installed(), ClientController, model_settings_changed() (+4 more)

### Community 70 - "CryptoError"
Cohesion: 0.16
Nodes (15): attachment_meta_aead_round_trip_and_aad_binding(), CryptoError, DecryptFailed, EncryptFailed, InvalidKey, InvalidSignature, Io, dek_wrapping_round_trip_and_aad_binding() (+7 more)

### Community 71 - "BypassDenoiser"
Cohesion: 0.27
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 72 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 73 - "SessionId"
Cohesion: 0.13
Nodes (12): check_for_update(), install_update(), read_clipboard_attachment(), check_for_update(), configured_pubkey(), install_update(), UpdateCheckResult, Available (+4 more)

### Community 74 - "vad_calibration.rs"
Cohesion: 0.12
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 75 - "deserialize"
Cohesion: 0.14
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 76 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (48): read_cbor_frame(), ALPN_PROTOCOL, channel_crud_control_messages_round_trip(), ChannelInfo, control_message_cbor_round_trip(), ChannelCreated, ChannelUpdated, decode_cbor_payload() (+40 more)

### Community 77 - "write_stream_kind"
Cohesion: 0.16
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 78 - "music/controller.rs"
Cohesion: 0.14
Nodes (15): Cli, main(), pick_channel(), run_session(), MUSIC_HELP_TEXT, MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig (+7 more)

### Community 79 - "bot.rs"
Cohesion: 0.05
Nodes (26): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+18 more)

### Community 80 - "MffEncoder"
Cohesion: 0.09
Nodes (26): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES (+18 more)

### Community 81 - ".encode"
Cohesion: 0.25
Nodes (5): DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 82 - "model_auto_install.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 83 - "v0.1.0-alpha.1.md"
Cohesion: 0.11
Nodes (13): DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED, PULL_KIND_EMPTY (+5 more)

### Community 84 - "package-server-linux"
Cohesion: 0.18
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 85 - "decode_loop"
Cohesion: 0.26
Nodes (12): ConnectDialog(), closeDialog(), runConnect(), selectBookmark(), stopConnecting(), submitOnEnter(), formatAddress(), resolveAddress() (+4 more)

### Community 86 - "resampler.rs"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 87 - "on"
Cohesion: 0.10
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 88 - "mumina_ffmpeg.cpp"
Cohesion: 0.10
Nodes (22): lib_file_name(), lib_sym(), LibHandle, load_one(), mff_encoder_open(), mff_library_symbol(), mff_load(), MffOutFormat (+14 more)

### Community 89 - "extract_portal_stream"
Cohesion: 0.27
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 90 - "protocol.rs"
Cohesion: 0.18
Nodes (8): BRIDGE_PROTOCOL_VERSION, BridgeAttachment, BridgeChannel, decode_pcm_s16le_b64(), encode_pcm_s16le_b64(), pcm_decode_rejects_bad_input(), pcm_encode_clips_out_of_range_samples(), pcm_roundtrip_is_exact_for_16_bit_values()

### Community 91 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (24): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DenoiserStatus, Bypassed (+16 more)

### Community 92 - "BridgeEvent"
Cohesion: 0.15
Nodes (13): BridgeEvent, Channels, Chat, ConnectFailed, Disconnected, Error, PeerJoined, PeerLeft (+5 more)

### Community 93 - "XErrorTrap"
Cohesion: 0.16
Nodes (13): suggestVadThresholds(), CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB, VadHelper(), cancelCalibration() (+5 more)

### Community 94 - "ClientBootstrapState"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 95 - "SettingsDialog"
Cohesion: 0.11
Nodes (9): formatMb(), levelDbToPercent(), SettingsDialog(), handleExportDiagnostics(), handleExportIdentity(), handleImportIdentity(), handleOpenLogFolder(), handleToggleAdvanced() (+1 more)

### Community 96 - "PlayerShared"
Cohesion: 0.16
Nodes (6): decode_loop(), decode_one(), PlaybackClock, PlayerShared, run(), spawn()

### Community 97 - "windows_dxgi.rs"
Cohesion: 0.22
Nodes (7): ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 98 - "BypassDenoiser"
Cohesion: 0.18
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 99 - "IdentityKeypair"
Cohesion: 0.29
Nodes (3): identity_export_import_and_save_round_trip(), IdentityKeypair, write_secret_file()

### Community 100 - "VideoPull"
Cohesion: 0.21
Nodes (9): DecodedFrame, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded (+1 more)

### Community 101 - "ControlMessage"
Cohesion: 0.06
Nodes (34): bot_and_watch_party_control_messages_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel (+26 more)

### Community 102 - "format_cert_fingerprint"
Cohesion: 0.23
Nodes (16): parse_invite_uri(), auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs() (+8 more)

### Community 103 - "dpdfnet_controller.rs"
Cohesion: 0.11
Nodes (17): open_linux_capturer(), list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, open_windows_capturer(), set_ffmpeg_search_dirs(), CaptureConfig (+9 more)

### Community 104 - "mumina_bot_bridge.rs"
Cohesion: 0.17
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 105 - "pathbuf"
Cohesion: 0.16
Nodes (11): compute_rms_db(), INTERNAL_SAMPLE_RATE_HZ, bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone() (+3 more)

### Community 106 - "VideoSinkHub"
Cohesion: 0.44
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 107 - "TeeGuard"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 108 - "TofuCertVerifier"
Cohesion: 0.12
Nodes (3): tofu_probe_policy_captures_observed_fingerprint(), TofuCertVerifier, TofuProbePolicy

### Community 109 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 110 - "linux_desktop.rs"
Cohesion: 0.11
Nodes (15): ClipboardCandidate, FileUri, Image, FILE_CHOOSER_TOKEN_SEQ, finish_oneshot(), IMAGE_MIME_CANDIDATES, MAX_CLIPBOARD_IMAGE_BYTES, next_portal_token() (+7 more)

### Community 112 - "MffEncoderConfig"
Cohesion: 0.22
Nodes (9): MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency, max_bitrate_kbps (+1 more)

### Community 113 - "VoiceFlags"
Cohesion: 0.25
Nodes (4): VoiceFlags, .DTX, .END_OF_STREAM, .NONE

### Community 114 - "tests.rs"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 115 - "tests/media_playback.rs"
Cohesion: 0.22
Nodes (12): base64ToBlob(), ChatVideo(), playInWebview(), start(), CollapseButton(), formatBytes(), isPlayableMedia(), Mode (+4 more)

### Community 116 - ".mix_frame_stereo"
Cohesion: 0.48
Nodes (3): SenderChannel, soft_limit_sample(), soft_limit_stereo()

### Community 117 - "package-desktop"
Cohesion: 0.14
Nodes (14): run, jobs, package-desktop, verify-windows, name, defaults, if, name (+6 more)

### Community 118 - "bridge_e2e.rs"
Cohesion: 0.14
Nodes (14): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, HAS_SIGNING_KEY, NO_STRIP (+6 more)

### Community 119 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 120 - "ContextMenu.tsx"
Cohesion: 0.27
Nodes (10): ContextMenu(), ContextMenuProps, ContextMenuState, ContextMenuTarget, clampPeerVolumePct(), MAX_PEER_VOLUME_PCT, PEER_VOLUME_SLIDER_MAX, peerVolumeToSlider() (+2 more)

### Community 121 - "steps"
Cohesion: 0.20
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 122 - "with"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 123 - "package-bot-linux"
Cohesion: 0.24
Nodes (10): package-bot-linux, if, name, needs, runs-on, strategy, strategy, strategy (+2 more)

### Community 124 - "duration"
Cohesion: 0.16
Nodes (5): ClientController, MediaPlayerOptions, DecodedPixelFormat, I420, Rgba

### Community 125 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 126 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 127 - "package-server-linux"
Cohesion: 0.17
Nodes (12): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET (+4 more)

### Community 128 - "with"
Cohesion: 0.14
Nodes (24): verify, steps, steps, steps, steps, if, name, run (+16 more)

### Community 129 - "dpdfnet_controller.rs"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 130 - "MediaPlayerCommand"
Cohesion: 0.40
Nodes (5): MediaPlayerCommand, Pause, Play, Seek, SetVolume

### Community 131 - "main.tsx"
Cohesion: 0.25
Nodes (5): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, react-dom

### Community 132 - "publish-release"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 133 - "DelayEstimator"
Cohesion: 0.40
Nodes (5): package-server-linux, if, name, needs, runs-on

### Community 134 - "arc"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 135 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 136 - "AttachmentMetaDto"
Cohesion: 0.29
Nodes (7): AttachmentMetaDto, MediaDownloadResponse, Err, Ok, MediaUploadResponse, Err, Ok

### Community 137 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 138 - "pathbuf"
Cohesion: 0.60
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 139 - "WriterEvent"
Cohesion: 0.50
Nodes (4): WriterEvent, Audio, Restart, Video

### Community 141 - "default.json"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 142 - "join_watch_party"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 143 - "upload_media"
Cohesion: 0.40
Nodes (5): join_watch_party(), open_media_player(), PictureFormatDto, I420, Rgba

### Community 144 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 145 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 146 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (5): pick_attachment_file(), PickFileResult, Cancelled, Selected, Unavailable

### Community 147 - ".drop_party_player_outside"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 149 - "upload_media"
Cohesion: 0.50
Nodes (3): upload_media(), upload_media_file(), UploadMediaRequest

### Community 150 - "manifest.json"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 151 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 152 - "StreamKind"
Cohesion: 0.29
Nodes (6): StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

## Knowledge Gaps
- **397 isolated node(s):** `Image`, `Selected`, `Cancelled`, `Unavailable`, `I420` (+392 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1269 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **6 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `AudioError` to `ipc.ts`, `ClientSession`, `session.rs`, `pipeline.rs`, `ServerStore`, `src/controller.rs`, `server.rs`, `store.rs`, `package.json`, `src/session.rs`, `engine.rs`, `src-tauri/build.rs`, `encoder.rs`, `src/controller.rs`, `mumina-net/src/lib.rs`, `ClientEngine`, `SessionEvent`, `ClientError`, `mumina-protocol/src/lib.rs`, `write_stream_kind`, `music/controller.rs`, `bot.rs`, `MffEncoder`, `.encode`, `protocol.rs`, `mumina-audio/src/lib.rs`, `BridgeEvent`, `BypassDenoiser`, `ControlMessage`, `ChatFrame`, `.active_session_and_pubkey`, `steps`?**
  _High betweenness centrality (0.049) - this node is a cross-community bridge._
- **What connects `Image`, `Selected`, `Cancelled` to the rest of the system?**
  _397 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.06289308176100629 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `session.rs` to `ipc.ts`, `ClientSession`, `AudioEngine`, `pipeline.rs`, `src/controller.rs`, `server.rs`, `src/session.rs`, `engine.rs`, `encoder.rs`, `src/controller.rs`, `diagnostics.rs`, `VoiceDatagram`, `mumina-net/src/lib.rs`, `engine.rs`, `Mumina Self-Hosting & Packaging Guide`, `share_audio/linux.rs`, `store.rs`, `on`, `ClientEngine`, `SessionEvent`, `voice.rs`, `ClientError`, `BypassDenoiser`, `mumina-protocol/src/lib.rs`, `write_stream_kind`, `bot.rs`, `v0.1.0-alpha.1.md`, `protocol.rs`, `BridgeEvent`, `VideoPull`, `ControlMessage`, `steps`?**
  _High betweenness centrality (0.046) - this node is a cross-community bridge._
- **Should `MediaAudioShared` be split into smaller, more focused modules?**
  _Cohesion score 0.0466916354556804 - nodes in this community are weakly interconnected._
- **Why does `ControlMessage` connect `ControlMessage` to `ClientSession`, `AudioError`, `ClientError`, `session.rs`, `mumina-protocol/src/lib.rs`, `mumina-net/src/lib.rs`, `server.rs`, `VoiceDatagram`, `src/session.rs`?**
  _High betweenness centrality (0.043) - this node is a cross-community bridge._
- **Should `ClientSession` be split into smaller, more focused modules?**
  _Cohesion score 0.06507936507936508 - nodes in this community are weakly interconnected._