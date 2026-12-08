# Graph Report - Mumina  (2026-12-09)

## Corpus Check
- 153 files · ~207,861 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 4245 nodes · 10519 edges · 158 communities (149 shown, 9 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 305 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `b268cc14`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ipc.ts
- MediaAudioShared
- ClientSession
- settings.rs
- capture/linux.rs
- mumina-crypto/src/lib.rs
- session.rs
- env
- mumina-net/src/lib.rs
- pipeline.rs
- ServerStore
- mumina-client-core/src/lib.rs
- engine.rs
- server.rs
- model_install.rs
- MffDecoder
- capture/linux.rs
- package.json
- share_audio.rs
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
- engine.rs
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
- build_tofu_client_config_with_options
- store.rs
- VideoSink
- handle_connection
- on
- ClientEngine
- NetError
- updater.rs
- mumina-client-core/src/watch_party.rs
- ClientError
- framing.rs
- SettingsDialog
- BypassDenoiser
- hotkeys/linux.rs
- SessionId
- vad_calibration.rs
- env
- mumina-protocol/src/lib.rs
- write_stream_kind
- ChatHistoryPageRaw
- ConnectDialog.tsx
- MffEncoder
- .encode
- model_auto_install.rs
- v0.1.0-alpha.1.md
- package-server-linux
- decode_loop
- ScreenShareDialog.tsx
- on
- mumina_ffmpeg.cpp
- extract_portal_stream
- controller/media_playback.rs
- mumina-audio/src/lib.rs
- VadHelper
- XErrorTrap
- ClientBootstrapState
- CryptoError
- decode_loop
- windows_dxgi.rs
- BypassDenoiser
- .update_channel
- share_audio/mod.rs
- ControlMessage
- write_cbor_frame
- dpdfnet_controller.rs
- TofuProbePolicy
- pathbuf
- VideoSinkHub
- TeeGuard
- H264Encoder
- hw_codec.rs
- IdentityKeypair
- MffSrcFormat
- list_screen_sources
- ShareAudioCapture
- tests.rs
- tests/media_playback.rs
- jobs
- package-desktop
- bridge_e2e.rs
- mumina-client-core/src/lib.rs
- AppCapture
- steps
- with
- chat.rs
- MuminaServer
- MffEncoderConfig
- Mumina Self-Hosting & Packaging Guide
- package-server-linux
- mumina-client-core
- pathbuf
- StreamKind
- MediaAudioOutput
- publish-release
- DelayEstimator
- arc
- model_auto_install.rs
- ChatFrame
- publish-release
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
- upload_media
- manifest.json
- manifest.json
- StreamKind
- src-tauri/build.rs
- check_for_update
- .decrypt_media_chunk
- verify_auth_challenge

## God Nodes (most connected - your core abstractions)
1. `ChannelId` - 142 edges
2. `ClientError` - 128 edges
3. `SessionId` - 122 edges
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
- `AppState` --references--> `ClientController`  [EXTRACTED]
  apps/desktop/src-tauri/src/main.rs → crates/mumina-client-core/src/controller.rs
- `try_next_candidate()` --calls--> `parse_file_uri_list()`  [INFERRED]
  apps/desktop/src-tauri/src/linux_desktop.rs → crates/mumina-client-core/src/clipboard.rs

## Import Cycles
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/watch_party.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-bot/src/config.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/config.rs`
- 2-file cycle: `crates/mumina-client-core/src/video/sender.rs -> crates/mumina-client-core/src/video/share_audio_tx.rs -> crates/mumina-client-core/src/video/sender.rs`
- 2-file cycle: `crates/mumina-video/src/capture/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/capture/mod.rs`
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`
- 2-file cycle: `crates/mumina-server/src/state.rs -> crates/mumina-server/src/watch_party.rs -> crates/mumina-server/src/state.rs`

## Communities (158 total, 9 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.06
Nodes (32): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+24 more)

### Community 1 - "MediaAudioShared"
Cohesion: 0.05
Nodes (75): base64DecodedLength(), ChatPane(), handleAttachClick(), handleComposerKeyDown(), handleConfirmDelete(), handleSaveAttachment(), handleSaveEdit(), handleSend() (+67 more)

### Community 2 - "ClientSession"
Cohesion: 0.05
Nodes (4): ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 3 - "settings.rs"
Cohesion: 0.04
Nodes (70): ChatPaneProps, ContextMenuProps, ContextMenuState, ContextMenuTarget, browserPreviewSnapshot, exportDiagnosticBundle(), exportIdentityKey(), FALLBACK_SETTINGS (+62 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.07
Nodes (13): AudioEngine, AudioEngineConfig, DenoiserEngineConfig, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket (+5 more)

### Community 5 - "mumina-crypto/src/lib.rs"
Cohesion: 0.07
Nodes (12): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, AUTH_DOMAIN_SEPARATOR, cert_fingerprint_parse_round_trip(), PasswordHash, DEK_AAD_PREFIX, MEDIA_AAD_PREFIX (+4 more)

### Community 6 - "session.rs"
Cohesion: 0.12
Nodes (13): BridgePeer, PeerInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS, ScreenShareRequest (+5 more)

### Community 7 - "env"
Cohesion: 0.04
Nodes (73): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+65 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (12): bypass_denoiser_validates_frame_size(), compute_peak_db(), Denoiser, dpdfnet_real_model_denoises_and_resets_cleanly(), vad_gate_hysteresis_and_hold(), vad_gate_release_ramp_tapers_before_closing(), VadGate, CaptureFrameOutcome (+4 more)

### Community 9 - "pipeline.rs"
Cohesion: 0.06
Nodes (43): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+35 more)

### Community 10 - "ServerStore"
Cohesion: 0.07
Nodes (30): chat_event(), map_event(), ChatMessageDto, PublicKeyBytes, ServerError, Crypto, Io, Net (+22 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_STEREO_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+13 more)

### Community 12 - "engine.rs"
Cohesion: 0.09
Nodes (14): audio_config_from_settings(), ClientController, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, StateChanged (+6 more)

### Community 13 - "server.rs"
Cohesion: 0.16
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+5 more)

### Community 14 - "model_install.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 15 - "MffDecoder"
Cohesion: 0.10
Nodes (25): av_err(), copy_err(), decoder_free(), mff_decoder_close(), mff_decoder_convert(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open() (+17 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.11
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 18 - "share_audio.rs"
Cohesion: 0.14
Nodes (16): list_apps(), support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), share_audio_support(), ShareAudioApp, ShareAudioSource (+8 more)

### Community 19 - "engine.rs"
Cohesion: 0.07
Nodes (24): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+16 more)

### Community 20 - "controller.rs"
Cohesion: 0.07
Nodes (40): requestVideoKeyframe(), setScreenShareVolume(), videoPullBaseUrl(), codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), ScreenSharePaneProps (+32 more)

### Community 21 - "App.tsx"
Cohesion: 0.12
Nodes (12): MediaPlayerOptions, ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, OpenReply (+4 more)

### Community 22 - "ClientSnapshot"
Cohesion: 0.06
Nodes (38): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget, ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend (+30 more)

### Community 23 - "ClientError"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.06
Nodes (19): check_media_compatibility(), connect_server(), download_media(), DownloadedMediaDto, export_diagnostic_bundle(), fetch_chat_history(), get_media_playback_support(), get_share_audio_options() (+11 more)

### Community 25 - "session.rs"
Cohesion: 0.13
Nodes (32): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), mediaPlayerControl(), mediaPlayerStatus(), mediaPullBaseUrl() (+24 more)

### Community 26 - "compilerOptions"
Cohesion: 0.05
Nodes (38): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+30 more)

### Community 27 - "clipboard.rs"
Cohesion: 0.12
Nodes (18): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json() (+10 more)

### Community 28 - "VideoError"
Cohesion: 0.09
Nodes (23): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+15 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.11
Nodes (10): build_stream(), Filler, filler(), MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence(), RING_SECONDS (+2 more)

### Community 30 - "framing.rs"
Cohesion: 0.18
Nodes (21): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, H264Decoder, mff_decoder_close(), mff_decoder_convert(), mff_decoder_flush(), mff_decoder_hw_name() (+13 more)

### Community 31 - "ServerError"
Cohesion: 0.09
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 32 - "types.ts"
Cohesion: 0.10
Nodes (34): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo(), encode_wav_pcm16() (+26 more)

### Community 33 - "SettingsDialog"
Cohesion: 0.05
Nodes (27): ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest, ConnectResult (+19 more)

### Community 34 - "App.tsx"
Cohesion: 0.08
Nodes (22): mff_open_library(), emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err() (+14 more)

### Community 35 - "AudioError"
Cohesion: 0.22
Nodes (4): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChannelId

### Community 36 - "ChannelId"
Cohesion: 0.09
Nodes (18): probe_file_duration_ms(), cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns() (+10 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.12
Nodes (34): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+26 more)

### Community 38 - "mixer.rs"
Cohesion: 0.14
Nodes (19): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+11 more)

### Community 39 - "diagnostics.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 40 - "NetError"
Cohesion: 0.08
Nodes (32): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+24 more)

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
Cohesion: 0.11
Nodes (18): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor() (+10 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 48 - "screen_sharing.rs"
Cohesion: 0.05
Nodes (42): ClipboardCandidate, FileUri, Image, FILE_CHOOSER_TOKEN_SEQ, finish_oneshot(), IMAGE_MIME_CANDIDATES, MAX_CLIPBOARD_IMAGE_BYTES, next_portal_token() (+34 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.14
Nodes (10): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+2 more)

### Community 50 - "ServerError"
Cohesion: 0.14
Nodes (5): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, guess_mime_from_filename(), MAX_BACKLOG_SAMPLES

### Community 51 - "VideoError"
Cohesion: 0.07
Nodes (24): ActivateHandler, refs_, init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams (+16 more)

### Community 52 - "BypassDenoiser"
Cohesion: 0.08
Nodes (20): VideoError, Cancelled, CaptureFailed, CaptureUnavailable, CodecUnavailable, DecodeFailed, EncodeFailed, InvalidFrame (+12 more)

### Community 53 - "mumina-client-core"
Cohesion: 0.13
Nodes (6): format_progress_bar(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 54 - "voice_loopback.rs"
Cohesion: 0.11
Nodes (17): run_party_sync(), MAX_MEDIA_PLAYERS, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand, Pause (+9 more)

### Community 55 - "build_tofu_client_config_with_options"
Cohesion: 0.11
Nodes (25): auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), temp_dir(), channel_crud_broadcasts_and_evicts_on_delete() (+17 more)

### Community 56 - "ChatFrame"
Cohesion: 0.26
Nodes (18): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph(), Graph (+10 more)

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 58 - "manifest.json"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 59 - "build_tofu_client_config_with_options"
Cohesion: 0.09
Nodes (8): build_tofu_client_config_with_options(), client_transport_options_build_for_boundaries(), PinnedFingerprintPolicy, tls_crypto_provider(), tofu_probe_policy_captures_observed_fingerprint(), TofuCertVerifier, TofuPolicy, TofuProbePolicy

### Community 60 - "store.rs"
Cohesion: 0.14
Nodes (13): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all(), SenderChannel (+5 more)

### Community 61 - "VideoSink"
Cohesion: 0.14
Nodes (15): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+7 more)

### Community 62 - "handle_connection"
Cohesion: 0.12
Nodes (11): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+3 more)

### Community 63 - "on"
Cohesion: 0.08
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 64 - "ClientEngine"
Cohesion: 0.13
Nodes (13): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+5 more)

### Community 65 - "NetError"
Cohesion: 0.12
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 66 - "updater.rs"
Cohesion: 0.17
Nodes (4): H264EncoderConfig, H264Decoder, H264Encoder, REASON

### Community 67 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.10
Nodes (9): SpeakCmd, Pause, PcmMono, PcmStereo, PlayTrack, Resume, Seek, Stop (+1 more)

### Community 68 - "ClientError"
Cohesion: 0.05
Nodes (20): ClientController, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto (+12 more)

### Community 69 - "framing.rs"
Cohesion: 0.22
Nodes (7): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 70 - "SettingsDialog"
Cohesion: 0.10
Nodes (22): ChatHistoryPageRaw, SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted (+14 more)

### Community 71 - "BypassDenoiser"
Cohesion: 0.27
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 72 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 73 - "SessionId"
Cohesion: 0.20
Nodes (9): check_for_update(), configured_pubkey(), install_update(), UpdateCheckResult, Available, Unconfigured, UpToDate, UpdateDownloadProgress (+1 more)

### Community 74 - "vad_calibration.rs"
Cohesion: 0.09
Nodes (25): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+17 more)

### Community 75 - "env"
Cohesion: 0.14
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 76 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (43): ALPN_PROTOCOL, bot_and_watch_party_control_messages_round_trip(), ChannelInfo, control_message_cbor_round_trip(), PeerJoined, ScreenShareStarted, ScreenShareUpdated, WatchPartyUpdated (+35 more)

### Community 77 - "write_stream_kind"
Cohesion: 0.18
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 78 - "ChatHistoryPageRaw"
Cohesion: 0.14
Nodes (17): MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, PlaybackStatus, Loading, Paused (+9 more)

### Community 79 - "ConnectDialog.tsx"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 80 - "MffEncoder"
Cohesion: 0.12
Nodes (19): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, check_media_compatibility(), DownloadedMedia, inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES (+11 more)

### Community 81 - ".encode"
Cohesion: 0.18
Nodes (5): ClientController, DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, SYNC_INTERVAL, WatchPartyPlayerView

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
Cohesion: 0.22
Nodes (14): ConnectDialog(), closeDialog(), runConnect(), selectBookmark(), stopConnecting(), submitOnEnter(), ConnectDialogProps, formatAddress() (+6 more)

### Community 86 - "ScreenShareDialog.tsx"
Cohesion: 0.12
Nodes (23): CloseIcon(), RefreshIcon(), getShareAudioOptions(), getVideoCodecStatus(), listScreenSources(), FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog() (+15 more)

### Community 87 - "on"
Cohesion: 0.10
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 88 - "mumina_ffmpeg.cpp"
Cohesion: 0.10
Nodes (22): lib_file_name(), lib_sym(), LibHandle, load_one(), mff_encoder_open(), mff_library_symbol(), mff_load(), MffOutFormat (+14 more)

### Community 89 - "extract_portal_stream"
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 90 - "controller/media_playback.rs"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 91 - "mumina-audio/src/lib.rs"
Cohesion: 0.08
Nodes (22): AudioDeviceInfo, AudioDeviceInventory, BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), DenoiserStatus, Bypassed, DpdfNetActive, LoadError (+14 more)

### Community 92 - "VadHelper"
Cohesion: 0.29
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 93 - "XErrorTrap"
Cohesion: 0.15
Nodes (14): suggestVadThresholds(), VoiceTelemetry, CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB, VadHelper() (+6 more)

### Community 94 - "ClientBootstrapState"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 95 - "CryptoError"
Cohesion: 0.19
Nodes (12): attachment_meta_aead_round_trip_and_aad_binding(), CryptoError, DecryptFailed, EncryptFailed, InvalidKey, InvalidSignature, Io, dek_wrapping_round_trip_and_aad_binding() (+4 more)

### Community 96 - "decode_loop"
Cohesion: 0.20
Nodes (10): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+2 more)

### Community 97 - "windows_dxgi.rs"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 98 - "BypassDenoiser"
Cohesion: 0.21
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 99 - ".update_channel"
Cohesion: 0.12
Nodes (14): MediaFrame, DecodedFrame, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode (+6 more)

### Community 100 - "share_audio/mod.rs"
Cohesion: 0.14
Nodes (11): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioDecoder, ShareAudioEncoder, ShareAudioMode (+3 more)

### Community 101 - "ControlMessage"
Cohesion: 0.07
Nodes (31): channel_crud_control_messages_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted, ChannelUpdated, ClientAuth (+23 more)

### Community 102 - "write_cbor_frame"
Cohesion: 0.22
Nodes (4): VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 103 - "dpdfnet_controller.rs"
Cohesion: 0.18
Nodes (9): list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, open_windows_capturer(), PixelFormat, Bgra, Rgb24 (+1 more)

### Community 104 - "TofuProbePolicy"
Cohesion: 0.11
Nodes (12): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+4 more)

### Community 105 - "pathbuf"
Cohesion: 0.23
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 106 - "VideoSinkHub"
Cohesion: 0.40
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 107 - "TeeGuard"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 108 - "H264Encoder"
Cohesion: 0.26
Nodes (4): ErrBuf, H264Encoder, load(), EncodedPacket

### Community 109 - "hw_codec.rs"
Cohesion: 0.25
Nodes (7): cfg(), every_available_encoder_honours_forced_idr(), ffmpeg_available(), h264_auto_encoder_round_trip_with_hw_decode(), h264_software_encoder_round_trip(), pattern(), round_trip()

### Community 110 - "IdentityKeypair"
Cohesion: 0.29
Nodes (3): identity_export_import_and_save_round_trip(), IdentityKeypair, write_secret_file()

### Community 111 - "MffSrcFormat"
Cohesion: 0.14
Nodes (12): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, SEQ_RESTART_WINDOW, soft_limit_sample(), soft_limit_stereo() (+4 more)

### Community 112 - "list_screen_sources"
Cohesion: 0.20
Nodes (7): UnknownVideoCodec, ScreenShareInfo, VideoCodec, H264, Jpeg, JpegTiles, Opus

### Community 113 - "ShareAudioCapture"
Cohesion: 0.24
Nodes (4): ShareAudioCapture, synthetic_source_is_paced_in_real_time(), SyntheticShareAudio, SharePipelineParams

### Community 114 - "tests.rs"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 115 - "tests/media_playback.rs"
Cohesion: 0.22
Nodes (12): base64ToBlob(), ChatVideo(), playInWebview(), start(), CollapseButton(), formatBytes(), isPlayableMedia(), Mode (+4 more)

### Community 116 - "jobs"
Cohesion: 0.21
Nodes (7): BotAudioMode, MusicStereo, VoiceMono, run_listener(), SpeakerEncoder, Mono, Stereo

### Community 117 - "package-desktop"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, needs, runs-on (+4 more)

### Community 118 - "bridge_e2e.rs"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, HAS_SIGNING_KEY, NO_STRIP, REPO, TAG (+4 more)

### Community 121 - "steps"
Cohesion: 0.20
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 122 - "with"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 123 - "chat.rs"
Cohesion: 0.18
Nodes (10): jobs, package-bot-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 125 - "MffEncoderConfig"
Cohesion: 0.22
Nodes (9): MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency, max_bitrate_kbps (+1 more)

### Community 126 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 127 - "package-server-linux"
Cohesion: 0.20
Nodes (10): env, CARGO_TERM_COLOR, FFMPEG_LINUX_ASSET, FFMPEG_LINUX_SHA256, FFMPEG_RELEASE, FFMPEG_WIN_ASSET, FFMPEG_WIN_SHA256, ORT_NUPKG_SHA256 (+2 more)

### Community 128 - "mumina-client-core"
Cohesion: 0.40
Nodes (10): steps, steps, steps, if, name, run, uses, working-directory (+2 more)

### Community 129 - "pathbuf"
Cohesion: 0.20
Nodes (10): with, cache, cache-dependency-path, components, if-no-files-found, key, name, node-version (+2 more)

### Community 132 - "publish-release"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 133 - "DelayEstimator"
Cohesion: 0.25
Nodes (9): package-server-linux, strategy, if, name, needs, runs-on, strategy, fail-fast (+1 more)

### Community 134 - "arc"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 135 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 136 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 137 - "publish-release"
Cohesion: 0.25
Nodes (8): publish-release, contents, if, name, needs, permissions, runs-on, steps

### Community 138 - "verify-windows"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 139 - "env"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 140 - "on"
Cohesion: 0.29
Nodes (7): AttachmentMetaDto, MediaDownloadResponse, Err, Ok, MediaUploadResponse, Err, Ok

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
Cohesion: 0.33
Nodes (6): arch, ort_native, ort_target, os, target, include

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

### Community 155 - "check_for_update"
Cohesion: 0.33
Nodes (3): check_for_update(), install_update(), read_clipboard_attachment()

### Community 156 - ".decrypt_media_chunk"
Cohesion: 0.60
Nodes (3): media_chunk_aad(), media_chunk_aead_detects_reordering_and_truncation(), media_chunk_nonce()

### Community 157 - "verify_auth_challenge"
Cohesion: 0.67
Nodes (3): auth_challenge_binds_nonce_and_cert(), build_auth_signing_input(), verify_auth_challenge()

## Knowledge Gaps
- **397 isolated node(s):** `Selected`, `Cancelled`, `Unavailable`, `I420`, `Rgba` (+392 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1259 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **9 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `session.rs` to `ipc.ts`, `ClientSession`, `capture/linux.rs`, `pipeline.rs`, `ServerStore`, `engine.rs`, `server.rs`, `share_audio.rs`, `engine.rs`, `SettingsDialog`, `diagnostics.rs`, `VoiceDatagram`, `mumina-net/src/lib.rs`, `engine.rs`, `Mumina Self-Hosting & Packaging Guide`, `ServerError`, `store.rs`, `on`, `ClientEngine`, `ClientError`, `SettingsDialog`, `BypassDenoiser`, `mumina-protocol/src/lib.rs`, `write_stream_kind`, `ConnectDialog.tsx`, `v0.1.0-alpha.1.md`, `.update_channel`, `ControlMessage`, `MffSrcFormat`, `list_screen_sources`, `ShareAudioCapture`, `mumina-client-core/src/lib.rs`, `steps`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **What connects `Selected`, `Cancelled`, `Unavailable` to the rest of the system?**
  _397 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.06120218579234973 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `AudioError` to `ipc.ts`, `ClientSession`, `session.rs`, `mumina-net/src/lib.rs`, `pipeline.rs`, `ChatFrame`, `ServerStore`, `engine.rs`, `server.rs`, `package.json`, `engine.rs`, `src-tauri/build.rs`, `VideoError`, `SettingsDialog`, `mumina-net/src/lib.rs`, `ServerError`, `BypassDenoiser`, `voice_loopback.rs`, `ClientEngine`, `ClientError`, `SettingsDialog`, `mumina-protocol/src/lib.rs`, `write_stream_kind`, `ChatHistoryPageRaw`, `ConnectDialog.tsx`, `MffEncoder`, `.encode`, `BypassDenoiser`, `ControlMessage`, `write_cbor_frame`, `TofuProbePolicy`, `list_screen_sources`, `ShareAudioCapture`, `mumina-client-core/src/lib.rs`, `steps`?**
  _High betweenness centrality (0.058) - this node is a cross-community bridge._
- **Should `MediaAudioShared` be split into smaller, more focused modules?**
  _Cohesion score 0.047879616963064295 - nodes in this community are weakly interconnected._
- **Why does `DecodedPixelFormat` connect `.update_channel` to `App.tsx`, `VideoError`, `framing.rs`, `types.ts`, `mixer.rs`, `voice_loopback.rs`, `updater.rs`, `ClientError`, `BypassDenoiser`, `ChatHistoryPageRaw`, `MffEncoder`, `.encode`, `v0.1.0-alpha.1.md`, `package-server-linux`, `VadHelper`, `TeeGuard`, `H264Encoder`, `hw_codec.rs`, `mumina-client-core/src/lib.rs`?**
  _High betweenness centrality (0.030) - this node is a cross-community bridge._
- **Should `ClientSession` be split into smaller, more focused modules?**
  _Cohesion score 0.047519217330538085 - nodes in this community are weakly interconnected._