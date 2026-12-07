# Graph Report - Mumina  (2026-12-07)

## Corpus Check
- 143 files · ~184,910 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 11 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 3922 nodes · 9775 edges · 189 communities (146 shown, 43 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 286 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `9a953bbb`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- mumina-crypto/src/lib.rs
- src-tauri/src/main.rs
- hotkeys/linux.rs
- store.rs
- server.rs
- ClientSession
- VoiceSpeaker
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
- mumina-client-core/src/lib.rs
- bot.rs
- controller.rs
- MffEncoder
- ClientController
- AudioError
- ChatPane.tsx
- Denoiser
- dpdfnet.rs
- deserialize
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
- VideoPull
- ServerError
- screen_share_audio.rs
- share_audio/mod.rs
- build.rs
- VideoFrame
- mumina-bot/src/main.rs
- src/session.rs
- SpeakerWorker
- AVPacket
- sink.rs
- X11ScreenCapturer
- VideoError
- sink.rs
- music/controller.rs
- VideoError
- WatchPartyWindow.tsx
- mumina-protocol/src/lib.rs
- ChatFrame
- h264.rs
- env
- run_capture_thread
- write_stream_kind
- controller/watch_party.rs
- ServerError
- model_install.rs
- vad_calibration.rs
- mumina_loopback.cpp
- format_cert_fingerprint
- VideoError
- share_audio_rx.rs
- OpusEncoder
- X11ScreenCapturer
- react
- MfmInfo
- ChatVideo.tsx
- ProtocolError
- share_audio.rs
- H264EncoderConfig
- mumina-protocol/src/watch_party.rs
- .spawn
- windows_dxgi.rs
- write_cbor_frame
- engine.rs
- path
- share_audio/linux.rs
- src/session.rs
- chat.rs
- ControllerEvent
- voice.rs
- ServerStore
- VideoFrame
- AtomicBool
- H264EncoderConfig
- video/mod.rs
- ConnectDialog.tsx
- mumina-bot/src/lib.rs
- BypassDenoiser
- AppCapture
- react
- AVFrame
- AVPacket
- music/mod.rs
- voice_loopback.rs
- BypassDenoiser
- VideoSink
- duration
- get_video_codec_status
- serialize
- connect_resolved_addrs
- controller/watch_party.rs
- H264Encoder
- media_player_control
- AttachmentMetaDto
- dpdfnet_controller.rs
- ChatVideo.tsx
- connect_server
- JoinHandle
- fetch_chat_history
- mumina_music_bot.rs
- get_video_codec_status
- ChannelInfo
- SwsContext
- .encode
- model_auto_install.rs
- screen_share_audio.rs
- KnownServers
- mumina-video/build.rs
- pathbuf
- PixelFormat
- get_share_audio_options
- watch_party_control
- media_player_control
- MffSrcFormat
- manifest.json
- update_settings
- MffDecoder
- start_screen_share
- watch_party_control
- bot.rs
- AsyncMusicCache
- src/controller.rs
- model_auto_install.rs
- BotAudioMode
- next_event_matching

## God Nodes (most connected - your core abstractions)
1. `ChannelId` - 137 edges
2. `ClientError` - 124 edges
3. `SessionId` - 115 edges
4. `BotError` - 100 edges
5. `ClientSession` - 98 edges
6. `ClientController` - 75 edges
7. `AudioError` - 73 edges
8. `Bot` - 71 edges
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

## Communities (189 total, 43 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.04
Nodes (20): ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto, InvalidAddress (+12 more)

### Community 1 - "mumina-crypto/src/lib.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.05
Nodes (34): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+26 more)

### Community 3 - "hotkeys/linux.rs"
Cohesion: 0.09
Nodes (23): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+15 more)

### Community 4 - "store.rs"
Cohesion: 0.05
Nodes (36): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+28 more)

### Community 6 - "ClientSession"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 7 - "VoiceSpeaker"
Cohesion: 0.10
Nodes (9): SpeakCmd, Pause, PcmMono, PcmStereo, PlayTrack, Resume, Seek, Stop (+1 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (56): ChannelDialogMode, ChannelDialogProps, ChatPane(), collapsedImageIds, formatBytes(), formatTimestamp(), guessMimeType(), isPreviewableImage() (+48 more)

### Community 9 - "mumina-audio/src/lib.rs"
Cohesion: 0.11
Nodes (22): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), model_manifest_has_verified_entries_and_sha256_check() (+14 more)

### Community 10 - "store.rs"
Cohesion: 0.11
Nodes (10): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type() (+2 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (56): ChatPaneProps, ContextMenuProps, ContextMenuState, ContextMenuTarget, RefreshIcon(), exportDiagnosticBundle(), exportIdentityKey(), getLogDir() (+48 more)

### Community 12 - "media_player/session.rs"
Cohesion: 0.08
Nodes (22): SHARE_AUDIO_RATE_HZ, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot, MIN_FORCED_IDR_SPACING, recv_audio(), ShareControl (+14 more)

### Community 13 - "ClientSnapshot"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 14 - "ServerError"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 15 - "store.rs"
Cohesion: 0.10
Nodes (27): requestVideoKeyframe(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile, nalUnits() (+19 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.10
Nodes (5): ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus

### Community 17 - "encoder.rs"
Cohesion: 0.13
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.12
Nodes (7): LiveAudioParams, list_audio_devices(), audio_config_from_settings(), ClientController, StateChanged, live_params_from_settings(), now_unix_ms()

### Community 19 - "mumina-audio/src/lib.rs"
Cohesion: 0.09
Nodes (9): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain, SetSenderMuted (+1 more)

### Community 20 - "MuminaServer"
Cohesion: 0.10
Nodes (20): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage (+12 more)

### Community 21 - "diagnostics.rs"
Cohesion: 0.14
Nodes (43): App(), levelDbToPercent(), matchesPttEvent(), ChannelDialog(), ContextMenu(), ChannelVoiceIcon(), DisconnectIcon(), HeadphonesIcon() (+35 more)

### Community 22 - "mumina-audio/src/lib.rs"
Cohesion: 0.05
Nodes (42): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+34 more)

### Community 23 - "ControlMessage"
Cohesion: 0.07
Nodes (27): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+19 more)

### Community 24 - "MfmPlayer"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 25 - "run_capture_thread"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 26 - "Mutex"
Cohesion: 0.08
Nodes (31): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+23 more)

### Community 28 - "bot.rs"
Cohesion: 0.14
Nodes (12): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+4 more)

### Community 29 - "controller.rs"
Cohesion: 0.11
Nodes (19): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json() (+11 more)

### Community 30 - "MffEncoder"
Cohesion: 0.10
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 31 - "ClientController"
Cohesion: 0.08
Nodes (14): download_media(), DownloadedMediaDto, export_diagnostic_bundle(), get_media_playback_support(), get_share_audio_options(), list_devices(), list_models(), list_screen_sources() (+6 more)

### Community 32 - "AudioError"
Cohesion: 0.08
Nodes (21): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_load() (+13 more)

### Community 33 - "ChatPane.tsx"
Cohesion: 0.12
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+5 more)

### Community 34 - "Denoiser"
Cohesion: 0.08
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 35 - "dpdfnet.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 36 - "deserialize"
Cohesion: 0.18
Nodes (7): MANIFEST, MANIFEST_JSON, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), temp_dir(), verified_copy_installs_matching_file(), verified_copy_rejects_checksum_mismatch_without_leaving_files()

### Community 37 - "NetError"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 38 - "model_install.rs"
Cohesion: 0.20
Nodes (7): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 39 - "mumina-server/src/main.rs"
Cohesion: 0.13
Nodes (32): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+24 more)

### Community 40 - "NetError"
Cohesion: 0.08
Nodes (21): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+13 more)

### Community 41 - "sink.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 42 - "generate_self_signed_cert"
Cohesion: 0.13
Nodes (6): format_progress_bar(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 43 - "share_audio/mod.rs"
Cohesion: 0.11
Nodes (22): av_err(), copy_err(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_convert(), mff_decoder_receive() (+14 more)

### Community 44 - "bench_dpdfnet.rs"
Cohesion: 0.21
Nodes (4): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChannelId

### Community 45 - "bot.rs"
Cohesion: 0.07
Nodes (18): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_PORT (+10 more)

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.15
Nodes (12): encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, push_all(), SenderChannel (+4 more)

### Community 47 - "ServerConfig"
Cohesion: 0.13
Nodes (10): init_data_dir(), load_cert_and_key(), ServerConfig, Cli, Command, HashPassword, Init, Run (+2 more)

### Community 48 - "H264EncoderConfig"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 49 - "pipeline.rs"
Cohesion: 0.09
Nodes (32): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+24 more)

### Community 50 - "media_player/session.rs"
Cohesion: 0.09
Nodes (23): MediaPlayerOptions, ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding (+15 more)

### Community 51 - "NetError"
Cohesion: 0.07
Nodes (28): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+20 more)

### Community 52 - "advanced_settings_telemetry.rs"
Cohesion: 0.17
Nodes (24): PauseIcon(), closeMediaPlayer(), joinWatchParty(), leaveWatchParty(), mediaPlayerControl(), mediaPlayerStatus(), mediaPullBaseUrl(), openMediaPlayer() (+16 more)

### Community 53 - "write_cbor_frame"
Cohesion: 0.09
Nodes (26): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+18 more)

### Community 54 - "CryptoError"
Cohesion: 0.10
Nodes (22): ChatHistoryPageRaw, SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted (+14 more)

### Community 55 - "VideoPull"
Cohesion: 0.20
Nodes (10): DecodedFrame, SinkState, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode (+2 more)

### Community 56 - "ServerError"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 57 - "screen_share_audio.rs"
Cohesion: 0.16
Nodes (4): temp_dir(), connect(), temp_dir(), wait_for()

### Community 58 - "share_audio/mod.rs"
Cohesion: 0.10
Nodes (15): open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, ShareAudioCapture, ShareAudioDecoder, ShareAudioEncoder (+7 more)

### Community 59 - "build.rs"
Cohesion: 0.12
Nodes (14): MAX_MEDIA_PLAYERS, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerHub, MediaPlayerInfo (+6 more)

### Community 60 - "VideoFrame"
Cohesion: 0.14
Nodes (11): SharePipelineParams, CodecPreference, H264, Jpeg, EncoderInfo, H264ScreenEncoder, output_dims(), ScreenEncoder (+3 more)

### Community 61 - "mumina-bot/src/main.rs"
Cohesion: 0.22
Nodes (10): audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir(), TestServer (+2 more)

### Community 62 - "src/session.rs"
Cohesion: 0.12
Nodes (16): is_watch_party_mime(), mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek (+8 more)

### Community 64 - "AVPacket"
Cohesion: 0.20
Nodes (8): BOT_SAMPLE_RATE_HZ, Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 65 - "sink.rs"
Cohesion: 0.12
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 66 - "X11ScreenCapturer"
Cohesion: 0.14
Nodes (20): getVideoCodecStatus(), FPS_OPTIONS, RESOLUTION_PRESETS, ScreenShareDialog(), ScreenShareDialogProps, applyPreset(), FPS_CHOICES, matchPreset() (+12 more)

### Community 67 - "VideoError"
Cohesion: 0.11
Nodes (18): decoder_free(), mff_decoder_close(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open(), MffDecoder, ctx, frame (+10 more)

### Community 68 - "sink.rs"
Cohesion: 0.11
Nodes (18): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+10 more)

### Community 69 - "music/controller.rs"
Cohesion: 0.18
Nodes (11): MUSIC_HELP_TEXT, MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, PlaybackStatus, Loading (+3 more)

### Community 70 - "VideoError"
Cohesion: 0.11
Nodes (18): open_linux_capturer(), list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, open_windows_capturer(), CaptureConfig, CapturedFrame (+10 more)

### Community 71 - "WatchPartyWindow.tsx"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 72 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (38): ALPN_PROTOCOL, AttachmentMetaDto, bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), ChannelInfo, chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated (+30 more)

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
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 77 - "write_stream_kind"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 78 - "controller/watch_party.rs"
Cohesion: 0.18
Nodes (6): ClientController, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 79 - "ServerError"
Cohesion: 0.10
Nodes (14): ServerError, Crypto, InvalidConfig, Io, Net, Protocol, Sqlite, Store (+6 more)

### Community 80 - "model_install.rs"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 81 - "vad_calibration.rs"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 82 - "mumina_loopback.cpp"
Cohesion: 0.07
Nodes (24): ActivateHandler, refs_, init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams (+16 more)

### Community 83 - "format_cert_fingerprint"
Cohesion: 0.35
Nodes (14): auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs(), controller_tofu_lifecycle_channel_roster_and_controls() (+6 more)

### Community 84 - "VideoError"
Cohesion: 0.22
Nodes (6): DiagnosticBundle, DiagnosticBundleInfo, read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 85 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 86 - "OpusEncoder"
Cohesion: 0.16
Nodes (6): OpusEncoder, CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 87 - "X11ScreenCapturer"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 88 - "react"
Cohesion: 0.16
Nodes (10): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, findTooltipTarget(), TooltipLayer(), TooltipState, react (+2 more)

### Community 89 - "MfmInfo"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 90 - "ChatVideo.tsx"
Cohesion: 0.14
Nodes (6): ClientController, MediaFrame, MediaFramePull, Empty, Frame, Gone

### Community 91 - "ProtocolError"
Cohesion: 0.09
Nodes (25): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownVideoCodec, UnsupportedVersion (+17 more)

### Community 92 - "share_audio.rs"
Cohesion: 0.15
Nodes (14): list_apps(), support(), tool_on_path(), list_share_audio_apps(), share_audio_support(), ShareAudioApp, ShareAudioMode, Application (+6 more)

### Community 93 - "H264EncoderConfig"
Cohesion: 0.22
Nodes (15): SpeakerIcon(), setScreenShareVolume(), codecLabel(), encoderLabel(), fullscreenOperation, ScreenSharePane(), ScreenSharePaneProps, setViewerFullscreen() (+7 more)

### Community 94 - "mumina-protocol/src/watch_party.rs"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 95 - ".spawn"
Cohesion: 0.27
Nodes (5): ListenerMsg, Forget, Packet, run_listener(), VoiceListener

### Community 96 - "windows_dxgi.rs"
Cohesion: 0.24
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 97 - "write_cbor_frame"
Cohesion: 0.25
Nodes (3): VideoTrackSender, write_cbor_frame(), write_stream_kind()

### Community 98 - "engine.rs"
Cohesion: 0.07
Nodes (21): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+13 more)

### Community 100 - "share_audio/linux.rs"
Cohesion: 0.26
Nodes (16): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, garbage_dump_yields_empty_graph(), Graph, is_foreign_app_stream() (+8 more)

### Community 101 - "src/session.rs"
Cohesion: 0.12
Nodes (3): ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 102 - "chat.rs"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 103 - "ControllerEvent"
Cohesion: 0.23
Nodes (7): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, VoiceTelemetry, run_reconnect_loop()

### Community 104 - "voice.rs"
Cohesion: 0.20
Nodes (8): MAX_SPEAK_LAG, RAMP_FRAMES, SEQ_RESTART_WINDOW, soft_limit_sample(), soft_limit_stereo(), SPEAK_FRAME, SPEAK_FRAME_SAMPLES, STREAM_LOOKAHEAD_FRAMES

### Community 105 - "ServerStore"
Cohesion: 0.42
Nodes (6): to_chat_message_view(), ChatMessageDto, PublicKeyBytes, message_crud_pagination_and_encryption_at_rest(), ServerStore, unix_now_ms()

### Community 106 - "VideoFrame"
Cohesion: 0.14
Nodes (6): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub

### Community 107 - "AtomicBool"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 108 - "H264EncoderConfig"
Cohesion: 0.17
Nodes (4): H264EncoderConfig, H264Decoder, H264Encoder, REASON

### Community 109 - "video/mod.rs"
Cohesion: 0.22
Nodes (6): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, PULL_KIND_ENCODED, PULL_KIND_GONE

### Community 110 - "ConnectDialog.tsx"
Cohesion: 0.27
Nodes (11): ConnectDialog(), ConnectDialogProps, formatAddress(), resolveAddress(), Target, ConnectIcon(), cancelConnect(), connectServer() (+3 more)

### Community 112 - "BypassDenoiser"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 113 - "AppCapture"
Cohesion: 0.20
Nodes (4): AppCapture, dump_graph(), link_app(), real_pipewire_app_capture()

### Community 114 - "react"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 115 - "AVFrame"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 116 - "AVPacket"
Cohesion: 0.18
Nodes (10): jobs, package-server-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 117 - "music/mod.rs"
Cohesion: 0.25
Nodes (7): NewCachedTrack, decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY

### Community 118 - "voice_loopback.rs"
Cohesion: 0.31
Nodes (4): compute_rms_db(), sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback()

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
Cohesion: 0.31
Nodes (5): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, SavedMediaInfo

### Community 124 - "connect_resolved_addrs"
Cohesion: 0.29
Nodes (7): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), interleave_addrs_alternates_families()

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

### Community 129 - "dpdfnet_controller.rs"
Cohesion: 0.38
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 130 - "ChatVideo.tsx"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 132 - "JoinHandle"
Cohesion: 0.25
Nodes (8): publish-release, contents, if, name, needs, permissions, runs-on, steps

### Community 134 - "mumina_music_bot.rs"
Cohesion: 0.19
Nodes (5): Cli, main(), pick_channel(), run_session(), BotConfig

### Community 137 - "ChannelInfo"
Cohesion: 0.22
Nodes (7): UnknownStreamKind, StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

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

### Community 143 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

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

### Community 159 - "bot.rs"
Cohesion: 0.27
Nodes (5): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, parses_plain_hosts_and_invites(), ServerTarget

### Community 166 - "AsyncMusicCache"
Cohesion: 0.15
Nodes (5): measure_track_loudness_db(), CachedTrack, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 173 - "src/controller.rs"
Cohesion: 0.07
Nodes (24): ClientSnapshot, ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt, ControllerState, LAST_ADDR_CONNECT_TIMEOUT (+16 more)

### Community 174 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 175 - "BotAudioMode"
Cohesion: 0.25
Nodes (6): BotAudioMode, MusicStereo, VoiceMono, SpeakerEncoder, Mono, Stereo

## Knowledge Gaps
- **363 isolated node(s):** `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK`, `MLB_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE`, `TargetProcessId` (+358 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1167 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **43 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `bench_dpdfnet.rs` to `ClientError`, `server.rs`, `mumina_music_bot.rs`, `store.rs`, `media_player/session.rs`, `mumina-net/src/lib.rs`, `MuminaServer`, `ControlMessage`, `MffDecoder`, `bot.rs`, `bot.rs`, `ChatPane.tsx`, `NetError`, `src/controller.rs`, `NetError`, `CryptoError`, `VideoFrame`, `src/session.rs`, `AVPacket`, `music/controller.rs`, `VideoError`, `mumina-protocol/src/lib.rs`, `ChatFrame`, `controller/watch_party.rs`, `ServerError`, `VideoError`, `ProtocolError`, `write_cbor_frame`, `src/session.rs`, `ServerStore`, `mumina-bot/src/lib.rs`, `serialize`?**
  _High betweenness centrality (0.061) - this node is a cross-community bridge._
- **What connects `I420`, `Rgba`, `MLB_ACTIVATION_TYPE_PROCESS_LOOPBACK` to the rest of the system?**
  _363 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.03754385964912281 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `MuminaServer` to `ClientError`, `media_player/session.rs`, `capture/linux.rs`, `mumina-net/src/lib.rs`, `mumina-audio/src/lib.rs`, `bot.rs`, `MffEncoder`, `bot.rs`, `ChatPane.tsx`, `sink.rs`, `src/controller.rs`, `mumina-server/src/main.rs`, `NetError`, `CryptoError`, `VideoPull`, `VideoFrame`, `src/session.rs`, `AVPacket`, `sink.rs`, `mumina-protocol/src/lib.rs`, `ChatFrame`, `share_audio_rx.rs`, `ProtocolError`, `share_audio.rs`, `.spawn`, `engine.rs`, `src/session.rs`, `voice.rs`, `VideoFrame`, `mumina-bot/src/lib.rs`?**
  _High betweenness centrality (0.052) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.09487179487179487 - nodes in this community are weakly interconnected._
- **Why does `DecodedPixelFormat` connect `sink.rs` to `ClientError`, `Denoiser`, `chat.rs`, `build.rs`, `env`, `H264EncoderConfig`, `controller/watch_party.rs`, `media_player/session.rs`, `AVFrame`, `ControlMessage`, `music/mod.rs`, `write_cbor_frame`, `VideoPull`, `MfmPlayer`, `ChatVideo.tsx`, `mumina-client-core/src/lib.rs`, `ClientController`?**
  _High betweenness centrality (0.039) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.054414414414414414 - nodes in this community are weakly interconnected._