# Graph Report - Mumina  (2026-12-10)

## Corpus Check
- 176 files · ~236,464 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 4759 nodes · 11820 edges · 155 communities (145 shown, 10 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 326 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `3e5d2245`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- src/session.rs
- MediaAudioShared
- ClientError
- settings.rs
- normalizer.rs
- mumina-crypto/src/lib.rs
- session.rs
- env
- AudioEngine
- bridge/mod.rs
- store.rs
- mumina-client-core/src/lib.rs
- src/controller.rs
- server.rs
- model_install.rs
- mumina_ffmpeg.cpp
- words.rs
- package.json
- NetError
- engine.rs
- controller.rs
- media_player/session.rs
- settings.rs
- ClientError
- voice_loopback.rs
- session.rs
- capture/linux.rs
- clipboard.rs
- encoder.rs
- mumina-bot/src/main.rs
- framing.rs
- ServerError
- types.ts
- src/controller.rs
- App.tsx
- AudioError
- BotError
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
- clipboard.rs
- X11ScreenCapturer
- DrawingBoard.tsx
- VideoError
- VideoError
- mumina-client-core
- voice_loopback.rs
- duration
- share_audio/mod.rs
- ModelAutoInstallState
- manifest.json
- format_cert_fingerprint
- store.rs
- VideoSink
- tests/draw_game.rs
- on
- ClientEngine
- NetError
- chat.rs
- voice.rs
- DecodedPixelFormat
- model_install.rs
- sink.rs
- SessionId
- hotkeys/linux.rs
- SessionId
- vad_calibration.rs
- draw_game/mod.rs
- VideoFrame
- SessionEvent
- music/controller.rs
- bot.rs
- tests/media_playback.rs
- .encode
- model_auto_install.rs
- ChatFrame
- video_protocol.rs
- DrawToolbar.tsx
- .open_media_player_with_volume
- on
- MffEncoderConfig
- extract_portal_stream
- DrawingSurface
- pipeline.rs
- mumina-net/src/lib.rs
- XErrorTrap
- ClientBootstrapState
- mumina-client-core/src/draw_game.rs
- music_bot_e2e.rs
- mumina-video/build.rs
- BypassDenoiser
- .draw_game_request
- VideoSink
- ControlMessage
- screen_encoder.rs
- mumina_bot_bridge.rs
- pathbuf
- VideoSinkHub
- TeeGuard
- instant
- DrawOp
- ScreenSharePane.tsx
- mumina-protocol/src/draw_game.rs
- tests.rs
- engine_tests.rs
- models.rs
- package-desktop
- bridge_e2e.rs
- mumina-client-core/src/lib.rs
- ContextMenu.tsx
- DrawGameEvent
- with
- package-bot-linux
- MediaPlayerOptions
- DelayEstimator
- Mumina Self-Hosting & Packaging Guide
- package-server-linux
- with
- src-tauri/src/draw_game.rs
- ActivateHandler
- DrawGameApp.tsx
- publish-release
- DelayEstimator
- arc
- PlayerShared
- publish-release
- DrawGameRequest
- mumina-audio/src/lib.rs
- share_audio/linux.rs
- default.json
- join_watch_party
- upload_media
- v0.1.0-alpha.2.md
- include
- v0.1.0-alpha.1.md
- .drop_party_player_outside
- DrawGamePhase
- upload_media
- manifest.json
- manifest.json
- src-tauri/build.rs
- PlaybackClock
- dpdfnet_controller.rs
- check_for_update
- handleSplitterMouseDown
- CanvasReject

## God Nodes (most connected - your core abstractions)
1. `SessionId` - 167 edges
2. `ChannelId` - 153 edges
3. `ClientError` - 131 edges
4. `BotError` - 106 edges
5. `ClientSession` - 104 edges
6. `isTauriRuntime()` - 84 edges
7. `ClientController` - 83 edges
8. `Bot` - 82 edges
9. `ControlMessage` - 81 edges
10. `AudioError` - 73 edges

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

## Communities (155 total, 10 thin omitted)

### Community 0 - "src/session.rs"
Cohesion: 0.12
Nodes (6): PendingHistoryMap, VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 1 - "MediaAudioShared"
Cohesion: 0.04
Nodes (70): base64DecodedLength(), ChatPane(), handleAttachClick(), handleComposerKeyDown(), handleConfirmDelete(), handleSaveAttachment(), handleSaveEdit(), handleSend() (+62 more)

### Community 2 - "ClientError"
Cohesion: 0.04
Nodes (21): ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto, InvalidAddress (+13 more)

### Community 3 - "settings.rs"
Cohesion: 0.03
Nodes (101): runConnect(), submitOnEnter(), ConnectDialogProps, resolveAddress(), Target, browserPreviewSnapshot, connectServer(), exportDiagnosticBundle() (+93 more)

### Community 4 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 5 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 6 - "session.rs"
Cohesion: 0.06
Nodes (40): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+32 more)

### Community 7 - "env"
Cohesion: 0.05
Nodes (95): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+87 more)

### Community 8 - "AudioEngine"
Cohesion: 0.07
Nodes (14): AudioEngine, AudioEngineConfig, DenoiserEngineConfig, handle_playback_cmd(), PlaybackCommand, Clear, PushPacket, RemoveSender (+6 more)

### Community 9 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (44): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+36 more)

### Community 10 - "store.rs"
Cohesion: 0.09
Nodes (21): chat_event(), map_event(), ChatMessageDto, PublicKeyBytes, channel_crud_and_persistence(), decode_attachment_meta(), generate_media_id(), is_valid_media_id() (+13 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 12 - "src/controller.rs"
Cohesion: 0.07
Nodes (19): LiveAudioParams, audio_config_from_settings(), ClientController, ConnectRequest, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted (+11 more)

### Community 13 - "server.rs"
Cohesion: 0.13
Nodes (14): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+6 more)

### Community 14 - "model_install.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 15 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (39): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+31 more)

### Community 16 - "words.rs"
Cohesion: 0.16
Nodes (16): MAX_DRAW_WORD_CHARS, builtin_list_is_clean_and_unique(), BUILTIN_WORDS_TXT, clean_custom_word(), custom_words_are_tidied_and_validated(), edit_distance(), guesses_match_exactly_loosely_or_closely(), GuessMatch (+8 more)

### Community 18 - "NetError"
Cohesion: 0.07
Nodes (25): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+17 more)

### Community 19 - "engine.rs"
Cohesion: 0.08
Nodes (20): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+12 more)

### Community 20 - "controller.rs"
Cohesion: 0.11
Nodes (25): requestVideoKeyframe(), videoPullBaseUrl(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile (+17 more)

### Community 21 - "media_player/session.rs"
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
Nodes (21): check_media_compatibility(), connect_server(), download_media(), DownloadedMediaDto, export_diagnostic_bundle(), fetch_chat_history(), get_media_playback_support(), get_share_audio_options() (+13 more)

### Community 25 - "session.rs"
Cohesion: 0.10
Nodes (37): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), leaveWatchParty(), mediaPlayerControl(), mediaPlayerStatus() (+29 more)

### Community 26 - "capture/linux.rs"
Cohesion: 0.05
Nodes (36): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+28 more)

### Community 27 - "clipboard.rs"
Cohesion: 0.11
Nodes (18): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json() (+10 more)

### Community 28 - "encoder.rs"
Cohesion: 0.08
Nodes (24): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+16 more)

### Community 29 - "mumina-bot/src/main.rs"
Cohesion: 0.19
Nodes (9): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session(), is_watch_party_mime() (+1 more)

### Community 30 - "framing.rs"
Cohesion: 0.14
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 31 - "ServerError"
Cohesion: 0.09
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 32 - "types.ts"
Cohesion: 0.09
Nodes (34): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+26 more)

### Community 33 - "src/controller.rs"
Cohesion: 0.07
Nodes (24): ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectResult, Connected (+16 more)

### Community 34 - "App.tsx"
Cohesion: 0.08
Nodes (22): mff_open_library(), emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err() (+14 more)

### Community 35 - "AudioError"
Cohesion: 0.19
Nodes (5): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageRaw, ChannelId

### Community 36 - "BotError"
Cohesion: 0.06
Nodes (31): measure_track_loudness_db(), probe_file_duration_ms(), BotError, Audio, Client, Config, Crypto, FingerprintMismatch (+23 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.12
Nodes (34): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+26 more)

### Community 38 - "mixer.rs"
Cohesion: 0.12
Nodes (21): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+13 more)

### Community 39 - "diagnostics.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 40 - "NetError"
Cohesion: 0.08
Nodes (34): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+26 more)

### Community 41 - "NetError"
Cohesion: 0.10
Nodes (26): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+18 more)

### Community 42 - "ControlMessage"
Cohesion: 0.06
Nodes (34): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+26 more)

### Community 43 - "mixer.rs"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 44 - "VoiceDatagram"
Cohesion: 0.11
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 45 - "mumina-net/src/lib.rs"
Cohesion: 0.24
Nodes (7): ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock(), seek_clamps_and_play_after_end_restarts(), ServerState, WatchPartyChange

### Community 46 - "engine.rs"
Cohesion: 0.05
Nodes (28): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor() (+20 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.09
Nodes (16): JitterBuffer, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats, PlayoutState (+8 more)

### Community 48 - "clipboard.rs"
Cohesion: 0.06
Nodes (42): ClipboardCandidate, FileUri, Image, FILE_CHOOSER_TOKEN_SEQ, finish_oneshot(), IMAGE_MIME_CANDIDATES, MAX_CLIPBOARD_IMAGE_BYTES, next_portal_token() (+34 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.08
Nodes (20): init_data_dir(), load_cert_and_key(), ServerConfig, ServerError, Crypto, InvalidConfig, Io, Net (+12 more)

### Community 50 - "DrawingBoard.tsx"
Cohesion: 0.08
Nodes (32): constrain(), cssColor(), DrawingBoard(), addStrokePoint(), clampPoint(), diameterFor(), finish(), onPointerDown() (+24 more)

### Community 51 - "VideoError"
Cohesion: 0.09
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 52 - "VideoError"
Cohesion: 0.09
Nodes (15): H264EncoderConfig, H264Decoder, H264Encoder, REASON, CapturedFrame, VideoError, Cancelled, CaptureFailed (+7 more)

### Community 53 - "mumina-client-core"
Cohesion: 0.11
Nodes (12): PlaybackState, format_progress_bar(), PlaybackStatus, Loading, Paused, Playing, Stopped, Playlist (+4 more)

### Community 54 - "voice_loopback.rs"
Cohesion: 0.15
Nodes (12): MAX_MEDIA_PLAYERS, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerHub, MediaPlayerInfo (+4 more)

### Community 55 - "duration"
Cohesion: 0.12
Nodes (7): identity_export_import_persists_and_rejects_invalid(), temp_dir(), temp_dir(), connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 56 - "share_audio/mod.rs"
Cohesion: 0.05
Nodes (33): open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_CHANNELS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, share_audio_support() (+25 more)

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.11
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 58 - "manifest.json"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 59 - "format_cert_fingerprint"
Cohesion: 0.30
Nodes (15): parse_invite_uri(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs() (+7 more)

### Community 60 - "store.rs"
Cohesion: 0.12
Nodes (15): JitterBufferConfig, encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry (+7 more)

### Community 61 - "VideoSink"
Cohesion: 0.17
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 62 - "tests/draw_game.rs"
Cohesion: 0.26
Nodes (5): connect(), controller(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 63 - "on"
Cohesion: 0.09
Nodes (9): ActiveLocalShare, ClientController, open_linux_capturer(), list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, open_windows_capturer() (+1 more)

### Community 64 - "ClientEngine"
Cohesion: 0.10
Nodes (19): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+11 more)

### Community 65 - "NetError"
Cohesion: 0.12
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 66 - "chat.rs"
Cohesion: 0.13
Nodes (19): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, check_media_compatibility(), DownloadedMedia, guess_mime_from_filename(), inspect_local_file(), LocalFileInspection (+11 more)

### Community 67 - "voice.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 68 - "DecodedPixelFormat"
Cohesion: 0.18
Nodes (8): MediaFrame, MediaFramePull, Empty, Frame, Gone, DecodedPixelFormat, I420, Rgba

### Community 69 - "model_install.rs"
Cohesion: 0.17
Nodes (13): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), auto_install_is_inert_until_host_opts_in() (+5 more)

### Community 70 - "sink.rs"
Cohesion: 0.11
Nodes (13): DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED, PULL_KIND_EMPTY (+5 more)

### Community 71 - "SessionId"
Cohesion: 0.07
Nodes (25): SessionId, CHOOSE_TIME, CustomWord, DrawGame, Effects, GameEffect, Canvas, Chat (+17 more)

### Community 72 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 73 - "SessionId"
Cohesion: 0.20
Nodes (9): check_for_update(), configured_pubkey(), install_update(), UpdateCheckResult, Available, Unconfigured, UpToDate, UpdateDownloadProgress (+1 more)

### Community 74 - "vad_calibration.rs"
Cohesion: 0.11
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.19
Nodes (7): deliver(), event(), handle_draw_game_request(), Outbound, ServerState, spawn_draw_game_ticker(), TICK_INTERVAL

### Community 76 - "VideoFrame"
Cohesion: 0.14
Nodes (11): ReceivedVideoFrame, WriterEvent, Audio, Restart, Video, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives() (+3 more)

### Community 77 - "SessionEvent"
Cohesion: 0.09
Nodes (22): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+14 more)

### Community 78 - "music/controller.rs"
Cohesion: 0.16
Nodes (12): Cli, main(), pick_channel(), run_session(), MusicBotCore, MusicEngineConfig, decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES (+4 more)

### Community 79 - "bot.rs"
Cohesion: 0.04
Nodes (30): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+22 more)

### Community 80 - "tests/media_playback.rs"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 81 - ".encode"
Cohesion: 0.16
Nodes (7): ClientController, DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 82 - "model_auto_install.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 83 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 84 - "video_protocol.rs"
Cohesion: 0.19
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 85 - "DrawToolbar.tsx"
Cohesion: 0.17
Nodes (23): DrawTool, ToolState, cssColor(), DrawToolbar(), DrawToolbarProps, PALETTE, SIZE_PRESETS, SMOOTHING_LABELS (+15 more)

### Community 87 - "on"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 88 - "MffEncoderConfig"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 89 - "extract_portal_stream"
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 91 - "pipeline.rs"
Cohesion: 0.11
Nodes (11): bypass_denoiser_validates_frame_size(), compute_peak_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), vad_gate_hysteresis_and_hold(), vad_gate_release_ramp_tapers_before_closing(), VadGate, CaptureFrameOutcome, CaptureProcessor (+3 more)

### Community 92 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 93 - "XErrorTrap"
Cohesion: 0.15
Nodes (14): suggestVadThresholds(), VoiceTelemetry, CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB, VadHelper() (+6 more)

### Community 94 - "ClientBootstrapState"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 95 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.18
Nodes (9): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, DrawGameEnvelope, DrawGameView, LocalDrawGame, state() (+1 more)

### Community 96 - "music_bot_e2e.rs"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 97 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 98 - "BypassDenoiser"
Cohesion: 0.20
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 100 - "VideoSink"
Cohesion: 0.14
Nodes (16): DecodedFrame, decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoPull, Decoded (+8 more)

### Community 101 - "ControlMessage"
Cohesion: 0.03
Nodes (63): ALPN_PROTOCOL, AttachmentMetaDto, bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), ChannelInfo, control_message_cbor_round_trip(), ChannelCreated, ChannelUpdated (+55 more)

### Community 103 - "screen_encoder.rs"
Cohesion: 0.12
Nodes (12): encoder_config_from_settings(), SharePipelineParams, CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims() (+4 more)

### Community 104 - "mumina_bot_bridge.rs"
Cohesion: 0.17
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 105 - "pathbuf"
Cohesion: 0.12
Nodes (12): compute_rms_db(), INTERNAL_SAMPLE_RATE_HZ, bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone() (+4 more)

### Community 106 - "VideoSinkHub"
Cohesion: 0.44
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 107 - "TeeGuard"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 109 - "instant"
Cohesion: 0.14
Nodes (11): PixelFormat, Bgra, Rgb24, Rgba, cfg(), every_available_encoder_honours_forced_idr(), ffmpeg_available(), h264_auto_encoder_round_trip_with_hw_decode() (+3 more)

### Community 110 - "DrawOp"
Cohesion: 0.18
Nodes (13): canvas_refuses_points_past_the_cap(), DrawCanvas, DrawOp, Clear, Extend, Fill, Redo, Stroke (+5 more)

### Community 111 - "ScreenSharePane.tsx"
Cohesion: 0.17
Nodes (15): setScreenShareVolume(), codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), ScreenSharePaneProps, setViewerFullscreen(), ShareVolume() (+7 more)

### Community 112 - "mumina-protocol/src/draw_game.rs"
Cohesion: 0.13
Nodes (16): DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_SUBPIXEL, DrawCustomWord, DrawGameSettings, DrawGameState, DrawPlayerInfo, MAX_BRUSH_DIAMETER_PX (+8 more)

### Community 114 - "tests.rs"
Cohesion: 0.22
Nodes (3): open_log_file(), TeeGuard, TeeLogWriter

### Community 115 - "engine_tests.rs"
Cohesion: 0.26
Nodes (16): ANN, BO, chats(), close_guesses_get_a_private_hint(), custom_words_go_to_other_players_only(), CY, game_with(), hints_never_reveal_more_than_half() (+8 more)

### Community 116 - "models.rs"
Cohesion: 0.15
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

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
Cohesion: 0.24
Nodes (11): ChatPaneProps, ContextMenu(), ContextMenuProps, ContextMenuState, ContextMenuTarget, clampPeerVolumePct(), MAX_PEER_VOLUME_PCT, PEER_VOLUME_SLIDER_MAX (+3 more)

### Community 121 - "DrawGameEvent"
Cohesion: 0.12
Nodes (17): DrawChatEntry, DrawChatKind, Chat, Close, Correct, Error, Guess, Insider (+9 more)

### Community 122 - "with"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 123 - "package-bot-linux"
Cohesion: 0.24
Nodes (10): package-bot-linux, if, name, needs, runs-on, strategy, strategy, strategy (+2 more)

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

### Community 129 - "src-tauri/src/draw_game.rs"
Cohesion: 0.17
Nodes (8): destroy_draw_game_window(), DRAW_GAME_EVENT, draw_game_request(), DRAW_GAME_RESYNC_EVENT, draw_game_view(), DRAW_GAME_WINDOW, open_draw_game_window(), main()

### Community 131 - "DrawGameApp.tsx"
Cohesion: 0.07
Nodes (49): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, DrawGameApp(), HintWord(), stripTag(), inviteMessageBody() (+41 more)

### Community 132 - "publish-release"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 133 - "DelayEstimator"
Cohesion: 0.40
Nodes (5): package-server-linux, if, name, needs, runs-on

### Community 134 - "arc"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 136 - "PlayerShared"
Cohesion: 0.31
Nodes (4): decode_loop(), decode_one(), PlayerShared, run()

### Community 137 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 138 - "DrawGameRequest"
Cohesion: 0.15
Nodes (13): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+5 more)

### Community 139 - "mumina-audio/src/lib.rs"
Cohesion: 0.08
Nodes (23): AudioDeviceInfo, AudioDeviceInventory, BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), DenoiserStatus, Bypassed, DpdfNetActive, LoadError (+15 more)

### Community 140 - "share_audio/linux.rs"
Cohesion: 0.13
Nodes (25): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+17 more)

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

### Community 148 - "DrawGamePhase"
Cohesion: 0.17
Nodes (12): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+4 more)

### Community 149 - "upload_media"
Cohesion: 0.50
Nodes (3): upload_media(), upload_media_file(), UploadMediaRequest

### Community 150 - "manifest.json"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 151 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 157 - "dpdfnet_controller.rs"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 158 - "check_for_update"
Cohesion: 0.33
Nodes (3): check_for_update(), install_update(), read_clipboard_attachment()

### Community 161 - "CanvasReject"
Cohesion: 0.67
Nodes (3): CanvasReject, Full, NoEffect

## Knowledge Gaps
- **454 isolated node(s):** `Image`, `Selected`, `Cancelled`, `Unavailable`, `I420` (+449 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1391 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **10 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `SessionId` to `src/session.rs`, `ClientError`, `session.rs`, `AudioEngine`, `bridge/mod.rs`, `store.rs`, `src/controller.rs`, `server.rs`, `NetError`, `engine.rs`, `DrawGamePhase`, `mumina-bot/src/main.rs`, `src/controller.rs`, `diagnostics.rs`, `VoiceDatagram`, `mumina-net/src/lib.rs`, `engine.rs`, `Mumina Self-Hosting & Packaging Guide`, `share_audio/mod.rs`, `store.rs`, `on`, `ClientEngine`, `voice.rs`, `sink.rs`, `draw_game/mod.rs`, `VideoFrame`, `SessionEvent`, `bot.rs`, `VideoSink`, `ControlMessage`, `screen_encoder.rs`, `mumina-protocol/src/draw_game.rs`, `DrawGameEvent`?**
  _High betweenness centrality (0.085) - this node is a cross-community bridge._
- **What connects `Image`, `Selected`, `Cancelled` to the rest of the system?**
  _454 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `src/session.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.1164021164021164 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `AudioError` to `src/session.rs`, `ClientError`, `session.rs`, `bridge/mod.rs`, `DrawGameRequest`, `store.rs`, `src/controller.rs`, `server.rs`, `package.json`, `NetError`, `engine.rs`, `src-tauri/build.rs`, `encoder.rs`, `mumina-bot/src/main.rs`, `src/controller.rs`, `NetError`, `mumina-net/src/lib.rs`, `VideoError`, `mumina-client-core`, `ClientEngine`, `chat.rs`, `draw_game/mod.rs`, `VideoFrame`, `SessionEvent`, `music/controller.rs`, `bot.rs`, `.encode`, `ChatFrame`, `pipeline.rs`, `mumina-client-core/src/draw_game.rs`, `BypassDenoiser`, `ControlMessage`, `screen_encoder.rs`, `mumina-protocol/src/draw_game.rs`, `DrawGameEvent`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **Should `MediaAudioShared` be split into smaller, more focused modules?**
  _Cohesion score 0.043491037320011756 - nodes in this community are weakly interconnected._
- **Why does `BotError` connect `BotError` to `types.ts`, `AudioError`, `voice.rs`, `mumina_bot_bridge.rs`, `bridge/mod.rs`, `music/controller.rs`, `bot.rs`, `package.json`, `mumina-bot/src/main.rs`?**
  _High betweenness centrality (0.033) - this node is a cross-community bridge._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.035443037974683546 - nodes in this community are weakly interconnected._