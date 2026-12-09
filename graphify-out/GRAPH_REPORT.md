# Graph Report - Mumina  (2026-12-09)

## Corpus Check
- 155 files · ~211,645 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 4298 nodes · 10672 edges · 165 communities (156 shown, 9 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 301 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `77f510e4`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- NetError
- MediaAudioShared
- ClientSession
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
- MffDecoder
- linux_desktop.rs
- package.json
- framing.rs
- engine.rs
- controller.rs
- App.tsx
- settings.rs
- ClientError
- voice_loopback.rs
- session.rs
- capture/linux.rs
- clipboard.rs
- encoder.rs
- dpdfnet.rs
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
- mumina-bot/src/config.rs
- VideoError
- VideoError
- mumina-client-core
- voice_loopback.rs
- screen_share_audio.rs
- share_audio/mod.rs
- ModelAutoInstallState
- manifest.json
- mumina-net/src/lib.rs
- store.rs
- VideoSink
- CryptoError
- on
- ClientEngine
- NetError
- chat.rs
- voice.rs
- share_audio.rs
- framing.rs
- sink.rs
- BypassDenoiser
- hotkeys/linux.rs
- SessionId
- vad_calibration.rs
- model_manifest.rs
- mumina-protocol/src/lib.rs
- write_stream_kind
- music/controller.rs
- bot.rs
- tests/media_playback.rs
- .encode
- model_auto_install.rs
- share_audio/linux.rs
- video_protocol.rs
- decode_loop
- resampler.rs
- on
- mumina_ffmpeg.cpp
- extract_portal_stream
- ordering
- pipeline.rs
- build_tofu_client_config_with_options
- XErrorTrap
- ClientBootstrapState
- SettingsDialog
- protocol.rs
- windows_dxgi.rs
- BypassDenoiser
- StorageKey
- VideoPull
- ControlMessage
- format_cert_fingerprint
- screen_encoder.rs
- mumina_bot_bridge.rs
- pathbuf
- VideoSinkHub
- TeeGuard
- TofuProbePolicy
- ChatFrame
- ClientSettings
- ClientError
- HotkeyBackend
- X11ScreenCapturer
- tests.rs
- tests/media_playback.rs
- find_model
- package-desktop
- bridge_e2e.rs
- mumina-client-core/src/lib.rs
- ContextMenu.tsx
- ShareAudioApp
- with
- package-bot-linux
- arc
- DelayEstimator
- Mumina Self-Hosting & Packaging Guide
- package-server-linux
- with
- ChatMessageDto
- models.rs
- main.tsx
- publish-release
- DelayEstimator
- arc
- model_auto_install.rs
- WaylandPortalCapturer
- publish-release
- BypassDenoiser
- AppCapture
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
- extract_portal_stream
- MffEncoderConfig
- screen_share_audio.rs
- ServerError
- BridgeCommand
- LinuxHotkeyMode
- PeerPreference
- VideoRenderMode
- .decrypt_media_chunk
- OpusFrameDurationMs

## God Nodes (most connected - your core abstractions)
1. `ChannelId` - 142 edges
2. `ClientError` - 128 edges
3. `SessionId` - 125 edges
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

## Communities (165 total, 9 thin omitted)

### Community 0 - "NetError"
Cohesion: 0.13
Nodes (14): peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect, Connection, Io (+6 more)

### Community 1 - "MediaAudioShared"
Cohesion: 0.05
Nodes (79): base64DecodedLength(), ChatPane(), handleComposerKeyDown(), handleConfirmDelete(), handleSaveAttachment(), handleSaveEdit(), handleSend(), collapsedImageIds (+71 more)

### Community 2 - "ClientSession"
Cohesion: 0.03
Nodes (31): guess_mime_from_filename(), ClientSession, ConnectParams, PendingHistoryMap, SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated (+23 more)

### Community 3 - "settings.rs"
Cohesion: 0.05
Nodes (82): ChatPaneProps, ConnectDialogProps, RefreshIcon(), browserPreviewSnapshot, exportDiagnosticBundle(), exportIdentityKey(), FALLBACK_SETTINGS, getLogDir() (+74 more)

### Community 4 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 5 - "mumina-crypto/src/lib.rs"
Cohesion: 0.07
Nodes (12): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, AUTH_DOMAIN_SEPARATOR, cert_fingerprint_parse_round_trip(), PasswordHash, DEK_AAD_PREFIX, MEDIA_AAD_PREFIX (+4 more)

### Community 6 - "session.rs"
Cohesion: 0.12
Nodes (12): PeerInfo, SessionId, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS, ScreenShareRequest, ServerState (+4 more)

### Community 7 - "env"
Cohesion: 0.06
Nodes (65): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+57 more)

### Community 8 - "AudioEngine"
Cohesion: 0.08
Nodes (11): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PushPacket, RemoveSender, SetNormalizer, SetSenderGain (+3 more)

### Community 9 - "bridge/mod.rs"
Cohesion: 0.09
Nodes (28): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+20 more)

### Community 10 - "store.rs"
Cohesion: 0.12
Nodes (10): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type() (+2 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 12 - "src/controller.rs"
Cohesion: 0.10
Nodes (14): audio_config_from_settings(), ClientController, ClientSnapshot, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+6 more)

### Community 13 - "server.rs"
Cohesion: 0.12
Nodes (14): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+6 more)

### Community 14 - "model_install.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 15 - "MffDecoder"
Cohesion: 0.10
Nodes (25): av_err(), copy_err(), decoder_free(), mff_decoder_close(), mff_decoder_convert(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open() (+17 more)

### Community 16 - "linux_desktop.rs"
Cohesion: 0.10
Nodes (15): ClipboardCandidate, FileUri, Image, FILE_CHOOSER_TOKEN_SEQ, finish_oneshot(), IMAGE_MIME_CANDIDATES, MAX_CLIPBOARD_IMAGE_BYTES, next_portal_token() (+7 more)

### Community 18 - "framing.rs"
Cohesion: 0.14
Nodes (5): bind_client_endpoint_for(), bind_server_endpoint(), read_stream_kind(), read_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 19 - "engine.rs"
Cohesion: 0.07
Nodes (25): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+17 more)

### Community 20 - "controller.rs"
Cohesion: 0.09
Nodes (29): requestVideoKeyframe(), setScreenShareVolume(), videoPullBaseUrl(), codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), setViewerFullscreen() (+21 more)

### Community 21 - "App.tsx"
Cohesion: 0.10
Nodes (20): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, decode_loop(), decode_one(), Decoding, flush_pending_audio(), HARD_MAX_BYTES (+12 more)

### Community 22 - "settings.rs"
Cohesion: 0.18
Nodes (13): current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated(), legacy_jpeg_era_screen_share_defaults_upgrade_to_1080p60(), legacy_keepalive_migrates_to_fast_dead_peer_detection(), MAX_OPUS_BITRATE_KBPS, MAX_PEER_VOLUME_PCT (+5 more)

### Community 23 - "ClientError"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.06
Nodes (19): check_media_compatibility(), connect_server(), download_media(), DownloadedMediaDto, export_diagnostic_bundle(), fetch_chat_history(), get_media_playback_support(), get_share_audio_options() (+11 more)

### Community 25 - "session.rs"
Cohesion: 0.07
Nodes (47): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), leaveWatchParty(), mediaPlayerControl(), mediaPlayerStatus() (+39 more)

### Community 26 - "capture/linux.rs"
Cohesion: 0.09
Nodes (18): GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), parse_ppm_p6(), portal_live_capture_produces_frames() (+10 more)

### Community 27 - "clipboard.rs"
Cohesion: 0.08
Nodes (30): opus_packet_channels(), make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json() (+22 more)

### Community 28 - "encoder.rs"
Cohesion: 0.08
Nodes (27): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+19 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.08
Nodes (13): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+5 more)

### Community 30 - "framing.rs"
Cohesion: 0.12
Nodes (26): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+18 more)

### Community 31 - "ServerError"
Cohesion: 0.09
Nodes (32): list_screen_sources(), BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC() (+24 more)

### Community 32 - "types.ts"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo(), encode_wav_pcm16() (+27 more)

### Community 33 - "src/controller.rs"
Cohesion: 0.06
Nodes (25): LiveAudioParams, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest, ConnectResult (+17 more)

### Community 34 - "App.tsx"
Cohesion: 0.08
Nodes (22): mff_open_library(), emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err() (+14 more)

### Community 35 - "AudioError"
Cohesion: 0.20
Nodes (5): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageRaw, ChannelId

### Community 36 - "BotError"
Cohesion: 0.06
Nodes (28): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+20 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.12
Nodes (34): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+26 more)

### Community 38 - "mixer.rs"
Cohesion: 0.10
Nodes (25): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+17 more)

### Community 39 - "diagnostics.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 40 - "NetError"
Cohesion: 0.07
Nodes (38): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+30 more)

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
Cohesion: 0.12
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 45 - "mumina-net/src/lib.rs"
Cohesion: 0.12
Nodes (16): is_watch_party_mime(), mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek (+8 more)

### Community 46 - "engine.rs"
Cohesion: 0.09
Nodes (21): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+13 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.08
Nodes (24): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+16 more)

### Community 48 - "clipboard.rs"
Cohesion: 0.12
Nodes (27): CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard(), copy_global_bytes() (+19 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.11
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 50 - "mumina-bot/src/config.rs"
Cohesion: 0.21
Nodes (5): known_servers_round_trip(), KnownServers, build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 51 - "VideoError"
Cohesion: 0.07
Nodes (24): ActivateHandler, refs_, init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams (+16 more)

### Community 52 - "VideoError"
Cohesion: 0.08
Nodes (20): open_linux_capturer(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, open_windows_capturer(), H264EncoderConfig, H264Decoder, H264Encoder (+12 more)

### Community 53 - "mumina-client-core"
Cohesion: 0.11
Nodes (11): format_progress_bar(), PlaybackStatus, Loading, Paused, Playing, Stopped, Playlist, playlist_navigation_and_repeat_modes() (+3 more)

### Community 54 - "voice_loopback.rs"
Cohesion: 0.11
Nodes (17): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand, Pause (+9 more)

### Community 55 - "screen_share_audio.rs"
Cohesion: 0.15
Nodes (4): identity_export_import_persists_and_rejects_invalid(), temp_dir(), next_event_matching(), temp_dir()

### Community 56 - "share_audio/mod.rs"
Cohesion: 0.11
Nodes (11): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_CHANNELS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioDecoder, ShareAudioEncoder (+3 more)

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 58 - "manifest.json"
Cohesion: 0.07
Nodes (35): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+27 more)

### Community 59 - "mumina-net/src/lib.rs"
Cohesion: 0.10
Nodes (7): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, TofuCertVerifier

### Community 60 - "store.rs"
Cohesion: 0.13
Nodes (11): encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all(), SenderChannel (+3 more)

### Community 61 - "VideoSink"
Cohesion: 0.14
Nodes (15): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+7 more)

### Community 62 - "CryptoError"
Cohesion: 0.16
Nodes (13): auth_challenge_binds_nonce_and_cert(), build_auth_signing_input(), CryptoError, DecryptFailed, EncryptFailed, InvalidKey, InvalidSignature, Io (+5 more)

### Community 63 - "on"
Cohesion: 0.09
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 64 - "ClientEngine"
Cohesion: 0.14
Nodes (12): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+4 more)

### Community 65 - "NetError"
Cohesion: 0.12
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 66 - "chat.rs"
Cohesion: 0.12
Nodes (17): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, check_media_compatibility(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av() (+9 more)

### Community 67 - "voice.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 68 - "share_audio.rs"
Cohesion: 0.14
Nodes (9): open_share_audio(), ShareAudioCapture, ShareAudioSource, Application, Synthetic, SystemExceptSelf, ClientController, OpenedShareAudio (+1 more)

### Community 69 - "framing.rs"
Cohesion: 0.15
Nodes (10): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), controller_tracks_denoiser_status_and_loopback_safely() (+2 more)

### Community 70 - "sink.rs"
Cohesion: 0.11
Nodes (15): DecodedFrame, DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED (+7 more)

### Community 71 - "BypassDenoiser"
Cohesion: 0.26
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 72 - "hotkeys/linux.rs"
Cohesion: 0.15
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 73 - "SessionId"
Cohesion: 0.12
Nodes (12): check_for_update(), install_update(), read_clipboard_attachment(), check_for_update(), configured_pubkey(), install_update(), UpdateCheckResult, Available (+4 more)

### Community 74 - "vad_calibration.rs"
Cohesion: 0.12
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 75 - "model_manifest.rs"
Cohesion: 0.31
Nodes (8): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, verify_model_sha256()

### Community 76 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (46): ALPN_PROTOCOL, AttachmentMetaDto, ChannelInfo, decode_jpeg_tiles(), encode_jpeg_tiles(), MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES (+38 more)

### Community 78 - "music/controller.rs"
Cohesion: 0.19
Nodes (9): Cli, main(), pick_channel(), run_session(), MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState (+1 more)

### Community 79 - "bot.rs"
Cohesion: 0.05
Nodes (27): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+19 more)

### Community 80 - "tests/media_playback.rs"
Cohesion: 0.19
Nodes (11): DecodedPixelFormat, I420, Rgba, playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate() (+3 more)

### Community 81 - ".encode"
Cohesion: 0.16
Nodes (7): ClientController, DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 82 - "model_auto_install.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 83 - "share_audio/linux.rs"
Cohesion: 0.28
Nodes (16): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, garbage_dump_yields_empty_graph(), Graph, is_foreign_app_stream() (+8 more)

### Community 84 - "video_protocol.rs"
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
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 90 - "ordering"
Cohesion: 0.18
Nodes (9): create_hotkey_backend(), HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend, normalize_keybind() (+1 more)

### Community 91 - "pipeline.rs"
Cohesion: 0.08
Nodes (15): bypass_denoiser_validates_frame_size(), compute_peak_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), vad_gate_hysteresis_and_hold(), vad_gate_release_ramp_tapers_before_closing(), VadGate, CaptureFrameOutcome, CaptureProcessor (+7 more)

### Community 92 - "build_tofu_client_config_with_options"
Cohesion: 0.18
Nodes (12): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+4 more)

### Community 93 - "XErrorTrap"
Cohesion: 0.16
Nodes (13): suggestVadThresholds(), CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB, VadHelper(), cancelCalibration() (+5 more)

### Community 94 - "ClientBootstrapState"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 95 - "SettingsDialog"
Cohesion: 0.11
Nodes (9): formatMb(), levelDbToPercent(), SettingsDialog(), handleExportDiagnostics(), handleExportIdentity(), handleImportIdentity(), handleOpenLogFolder(), handleToggleAdvanced() (+1 more)

### Community 96 - "protocol.rs"
Cohesion: 0.18
Nodes (8): BRIDGE_PROTOCOL_VERSION, BridgeAttachment, BridgeChannel, decode_pcm_s16le_b64(), encode_pcm_s16le_b64(), pcm_decode_rejects_bad_input(), pcm_encode_clips_out_of_range_samples(), pcm_roundtrip_is_exact_for_16_bit_values()

### Community 97 - "windows_dxgi.rs"
Cohesion: 0.22
Nodes (7): ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 98 - "BypassDenoiser"
Cohesion: 0.21
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 99 - "StorageKey"
Cohesion: 0.24
Nodes (6): attachment_meta_aead_round_trip_and_aad_binding(), dek_wrapping_round_trip_and_aad_binding(), message_aad(), message_aead_round_trip_and_aad_binding(), prefixed_media_id_aad(), StorageKey

### Community 100 - "VideoPull"
Cohesion: 0.18
Nodes (14): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoPull, Decoded, Empty (+6 more)

### Community 101 - "ControlMessage"
Cohesion: 0.06
Nodes (43): read_cbor_frame(), bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelCreated (+35 more)

### Community 102 - "format_cert_fingerprint"
Cohesion: 0.28
Nodes (16): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete() (+8 more)

### Community 103 - "screen_encoder.rs"
Cohesion: 0.14
Nodes (10): CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims(), ScreenEncoder, H264 (+2 more)

### Community 104 - "mumina_bot_bridge.rs"
Cohesion: 0.17
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 105 - "pathbuf"
Cohesion: 0.23
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 106 - "VideoSinkHub"
Cohesion: 0.44
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 107 - "TeeGuard"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 109 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 110 - "ClientSettings"
Cohesion: 0.17
Nodes (8): ClientSettings, DenoiserBackend, Bypass, DpdfNet, ServerBookmark, VoiceActivationMode, PushToTalk, VoiceActivity

### Community 111 - "ClientError"
Cohesion: 0.06
Nodes (20): DownloadedMedia, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto (+12 more)

### Community 112 - "HotkeyBackend"
Cohesion: 0.22
Nodes (5): HotkeyBackend, create_windows_backend(), GetAsyncKeyState(), keybind_to_vk(), Win32HotkeyBackend

### Community 113 - "X11ScreenCapturer"
Cohesion: 0.17
Nodes (6): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap, XErrorTrap<'a>

### Community 114 - "tests.rs"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 115 - "tests/media_playback.rs"
Cohesion: 0.22
Nodes (12): base64ToBlob(), ChatVideo(), playInWebview(), start(), CollapseButton(), formatBytes(), isPlayableMedia(), Mode (+4 more)

### Community 116 - "find_model"
Cohesion: 0.42
Nodes (3): find_model(), ModelInstallStatus, ModelManager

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

### Community 121 - "ShareAudioApp"
Cohesion: 0.22
Nodes (12): dump_graph(), list_apps(), support(), tool_on_path(), list_share_audio_apps(), share_audio_support(), ShareAudioApp, ShareAudioMode (+4 more)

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

### Community 129 - "ChatMessageDto"
Cohesion: 0.38
Nodes (7): chat_event(), map_event(), ChatMessageDto, PublicKeyBytes, message_crud_pagination_and_encryption_at_rest(), ServerStore, unix_now_ms()

### Community 130 - "models.rs"
Cohesion: 0.27
Nodes (5): install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), temp_dir(), verified_copy_installs_matching_file(), verified_copy_rejects_checksum_mismatch_without_leaving_files()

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

### Community 136 - "WaylandPortalCapturer"
Cohesion: 0.20
Nodes (4): next_token(), spawn_stderr_collector(), StderrTail, WaylandPortalCapturer

### Community 137 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 139 - "BypassDenoiser"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 140 - "AppCapture"
Cohesion: 0.22
Nodes (3): AppCapture, link_app(), real_pipewire_app_capture()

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
Cohesion: 0.22
Nodes (7): UnknownStreamKind, StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 155 - "extract_portal_stream"
Cohesion: 0.29
Nodes (8): extract_portal_stream(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel(), portal_stream_parses_node_id_and_size(), portal_stream_without_size_still_yields_node(), PortalResponseData, PortalStream, start_response_roundtrip()

### Community 156 - "MffEncoderConfig"
Cohesion: 0.22
Nodes (9): MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency, max_bitrate_kbps (+1 more)

### Community 157 - "screen_share_audio.rs"
Cohesion: 0.43
Nodes (4): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 158 - "ServerError"
Cohesion: 0.10
Nodes (13): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+5 more)

### Community 159 - "BridgeCommand"
Cohesion: 0.25
Nodes (8): BridgeCommand, JoinChannel, Quit, SendFile, SendMessage, SetVoiceState, Speak, StopSpeaking

### Community 160 - "LinuxHotkeyMode"
Cohesion: 0.40
Nodes (5): LinuxHotkeyMode, Auto, Evdev, WaylandPortal, X11

### Community 162 - "VideoRenderMode"
Cohesion: 0.50
Nodes (4): VideoRenderMode, Auto, Browser, Native

### Community 163 - ".decrypt_media_chunk"
Cohesion: 0.60
Nodes (3): media_chunk_aad(), media_chunk_aead_detects_reordering_and_truncation(), media_chunk_nonce()

### Community 164 - "OpusFrameDurationMs"
Cohesion: 0.50
Nodes (4): OpusFrameDurationMs, Ms10, Ms20, Ms40

## Knowledge Gaps
- **398 isolated node(s):** `Image`, `Selected`, `Cancelled`, `Unavailable`, `I420` (+393 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1272 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **9 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `AudioError` to `ChatMessageDto`, `ClientSession`, `session.rs`, `bridge/mod.rs`, `store.rs`, `src/controller.rs`, `server.rs`, `package.json`, `engine.rs`, `src-tauri/build.rs`, `encoder.rs`, `ServerError`, `BridgeCommand`, `src/controller.rs`, `mumina-net/src/lib.rs`, `manifest.json`, `ClientEngine`, `chat.rs`, `mumina-protocol/src/lib.rs`, `music/controller.rs`, `bot.rs`, `.encode`, `pipeline.rs`, `protocol.rs`, `BypassDenoiser`, `VideoPull`, `ControlMessage`, `screen_encoder.rs`, `ChatFrame`, `ClientError`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._
- **What connects `Image`, `Selected`, `Cancelled` to the rest of the system?**
  _398 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `NetError` be split into smaller, more focused modules?**
  _Cohesion score 0.13450292397660818 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `session.rs` to `ChatMessageDto`, `ClientSession`, `AudioEngine`, `bridge/mod.rs`, `src/controller.rs`, `server.rs`, `engine.rs`, `src/controller.rs`, `diagnostics.rs`, `VoiceDatagram`, `mumina-net/src/lib.rs`, `engine.rs`, `Mumina Self-Hosting & Packaging Guide`, `manifest.json`, `store.rs`, `on`, `ClientEngine`, `voice.rs`, `share_audio.rs`, `sink.rs`, `BypassDenoiser`, `mumina-protocol/src/lib.rs`, `write_stream_kind`, `bot.rs`, `protocol.rs`, `VideoPull`, `ControlMessage`?**
  _High betweenness centrality (0.049) - this node is a cross-community bridge._
- **Should `MediaAudioShared` be split into smaller, more focused modules?**
  _Cohesion score 0.0466916354556804 - nodes in this community are weakly interconnected._
- **Why does `ControlMessage` connect `ControlMessage` to `ChatMessageDto`, `ClientSession`, `AudioError`, `session.rs`, `mumina-protocol/src/lib.rs`, `mumina-net/src/lib.rs`, `server.rs`, `VoiceDatagram`?**
  _High betweenness centrality (0.034) - this node is a cross-community bridge._
- **Should `ClientSession` be split into smaller, more focused modules?**
  _Cohesion score 0.03287128712871287 - nodes in this community are weakly interconnected._