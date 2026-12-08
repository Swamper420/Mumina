# Graph Report - Mumina  (2026-12-09)

## Corpus Check
- 153 files · ~207,645 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 10 file(s) not represented in the graph (top: (none) 4, .service 3, .icns 1)

## Summary
- 4229 nodes · 10518 edges · 155 communities (143 shown, 12 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 301 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `174f3fca`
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
- package.json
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
- X11ScreenCapturer
- tests.rs
- tests/media_playback.rs
- jobs
- package-desktop
- bridge_e2e.rs
- MfmInfo
- env
- steps
- with
- chat.rs
- BotConfig
- ServerError
- Mumina Self-Hosting & Packaging Guide
- package-server-linux
- mumina-client-core
- pathbuf
- StreamKind
- VideoFlags
- publish-release
- DelayEstimator
- arc
- screen_share_audio.rs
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
- src-tauri/build.rs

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
- `try_next_candidate()` --calls--> `parse_file_uri_list()`  [INFERRED]
  apps/desktop/src-tauri/src/linux_desktop.rs → crates/mumina-client-core/src/clipboard.rs
- `pick_attachment_file_portal()` --calls--> `parse_file_uri_list()`  [INFERRED]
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
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/video/sender.rs -> crates/mumina-client-core/src/video/share_audio_tx.rs -> crates/mumina-client-core/src/video/sender.rs`
- 2-file cycle: `crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/lib.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`

## Communities (155 total, 12 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.04
Nodes (41): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+33 more)

### Community 1 - "MediaAudioShared"
Cohesion: 0.05
Nodes (77): base64DecodedLength(), ChatPane(), handleAttachClick(), handleComposerKeyDown(), handleConfirmDelete(), handleSaveAttachment(), handleSaveEdit(), handleSend() (+69 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.03
Nodes (24): ClientController, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto (+16 more)

### Community 3 - "settings.rs"
Cohesion: 0.05
Nodes (79): ChatPaneProps, ConnectDialogProps, browserPreviewSnapshot, exportDiagnosticBundle(), exportIdentityKey(), FALLBACK_SETTINGS, getLogDir(), getShareAudioOptions() (+71 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.05
Nodes (31): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngine, AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size() (+23 more)

### Community 5 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 6 - "session.rs"
Cohesion: 0.06
Nodes (41): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+33 more)

### Community 7 - "env"
Cohesion: 0.06
Nodes (66): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+58 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (25): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), Denoiser, DenoiserStatus (+17 more)

### Community 9 - "pipeline.rs"
Cohesion: 0.06
Nodes (44): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+36 more)

### Community 10 - "ServerStore"
Cohesion: 0.08
Nodes (31): chat_event(), map_event(), to_chat_message_view(), ChatMessageDto, PublicKeyBytes, ServerError, Crypto, Io (+23 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+13 more)

### Community 12 - "engine.rs"
Cohesion: 0.09
Nodes (15): audio_config_from_settings(), ConnectRequest, ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, StateChanged (+7 more)

### Community 13 - "models.rs"
Cohesion: 0.07
Nodes (23): DownloadedMedia, guess_mime_from_filename(), write_cbor_frame(), write_stream_kind(), StreamKind, Chat, Control, MediaDownload (+15 more)

### Community 14 - "model_install.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 15 - "ClientError"
Cohesion: 0.06
Nodes (39): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+31 more)

### Community 16 - "capture/linux.rs"
Cohesion: 0.05
Nodes (9): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings() (+1 more)

### Community 18 - "bundle"
Cohesion: 0.07
Nodes (28): support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN (+20 more)

### Community 19 - "engine.rs"
Cohesion: 0.08
Nodes (24): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+16 more)

### Community 20 - "controller.rs"
Cohesion: 0.11
Nodes (25): requestVideoKeyframe(), videoPullBaseUrl(), VideoCodec, VideoRenderMode, avcCodecString(), codecFromByte(), DecodedPictureView, JpegTile (+17 more)

### Community 21 - "App.tsx"
Cohesion: 0.10
Nodes (22): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+14 more)

### Community 22 - "ClientSnapshot"
Cohesion: 0.07
Nodes (34): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+26 more)

### Community 23 - "ClientError"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.06
Nodes (19): check_media_compatibility(), connect_server(), download_media(), DownloadedMediaDto, export_diagnostic_bundle(), fetch_chat_history(), get_media_playback_support(), get_share_audio_options() (+11 more)

### Community 25 - "session.rs"
Cohesion: 0.10
Nodes (37): PauseIcon(), PlayIcon(), SpeakerIcon(), closeMediaPlayer(), joinWatchParty(), leaveWatchParty(), mediaPlayerControl(), mediaPlayerStatus() (+29 more)

### Community 26 - "compilerOptions"
Cohesion: 0.08
Nodes (22): extract_portal_stream(), next_token(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel(), portal_stream_parses_node_id_and_size(), portal_stream_without_size_still_yields_node(), PORTAL_TOKEN_SEQ, PortalResponseData (+14 more)

### Community 27 - "clipboard.rs"
Cohesion: 0.11
Nodes (19): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json() (+11 more)

### Community 28 - "VideoError"
Cohesion: 0.07
Nodes (27): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+19 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 30 - "framing.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 31 - "ServerError"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 32 - "types.ts"
Cohesion: 0.10
Nodes (34): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo(), encode_wav_pcm16() (+26 more)

### Community 33 - "SettingsDialog"
Cohesion: 0.07
Nodes (23): ClientSnapshot, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectResult, Connected (+15 more)

### Community 34 - "App.tsx"
Cohesion: 0.08
Nodes (22): mff_open_library(), emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err() (+14 more)

### Community 35 - "AudioError"
Cohesion: 0.18
Nodes (6): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageRaw, ChatError, ChannelId

### Community 36 - "ChannelId"
Cohesion: 0.11
Nodes (14): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns(), move_file() (+6 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.12
Nodes (34): AppState, cancel_connect(), close_media_player(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server() (+26 more)

### Community 38 - "mixer.rs"
Cohesion: 0.10
Nodes (26): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+18 more)

### Community 39 - "diagnostics.rs"
Cohesion: 0.10
Nodes (12): SHARE_AUDIO_RATE_HZ, CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE (+4 more)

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
Cohesion: 0.12
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 45 - "mumina-net/src/lib.rs"
Cohesion: 0.13
Nodes (16): is_watch_party_mime(), mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek (+8 more)

### Community 46 - "VideoError"
Cohesion: 0.09
Nodes (26): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, ContextMenuProps, ContextMenuState, ContextMenuTarget, setScreenShareVolume() (+18 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 48 - "screen_sharing.rs"
Cohesion: 0.12
Nodes (29): CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard(), copy_global_bytes() (+21 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.10
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 50 - "ServerError"
Cohesion: 0.10
Nodes (9): CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, BOT_SAMPLE_RATE_HZ, Cli, main(), MAX_ECHO_SECONDS, pick_channel(), run_session() (+1 more)

### Community 51 - "VideoError"
Cohesion: 0.09
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 52 - "BypassDenoiser"
Cohesion: 0.10
Nodes (14): encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, SharePipelineParams, CodecPreference, H264, Jpeg, EncoderInfo (+6 more)

### Community 53 - "mumina-client-core"
Cohesion: 0.14
Nodes (6): format_progress_bar(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), TrackEntry

### Community 54 - "voice_loopback.rs"
Cohesion: 0.10
Nodes (18): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand, Pause (+10 more)

### Community 55 - "build_tofu_client_config_with_options"
Cohesion: 0.15
Nodes (21): parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), channel_crud_broadcasts_and_evicts_on_delete() (+13 more)

### Community 56 - "ChatFrame"
Cohesion: 0.16
Nodes (21): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+13 more)

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.11
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 58 - "manifest.json"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 59 - "PixelFormat"
Cohesion: 0.11
Nodes (13): ClipboardCandidate, FileUri, Image, FILE_CHOOSER_TOKEN_SEQ, finish_oneshot(), IMAGE_MIME_CANDIDATES, MAX_CLIPBOARD_IMAGE_BYTES, next_portal_token() (+5 more)

### Community 60 - "store.rs"
Cohesion: 0.15
Nodes (12): encode_packets(), mixer_decodes_senders_with_different_frame_durations(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all(), SenderChannel, soft_limit_sample() (+4 more)

### Community 61 - "VideoSink"
Cohesion: 0.13
Nodes (16): compute_rms_db(), INTERNAL_SAMPLE_RATE_HZ, bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD (+8 more)

### Community 62 - "handle_connection"
Cohesion: 0.14
Nodes (11): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+3 more)

### Community 64 - "ClientEngine"
Cohesion: 0.14
Nodes (12): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+4 more)

### Community 65 - "NetError"
Cohesion: 0.12
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 66 - "updater.rs"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 67 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.09
Nodes (9): SpeakCmd, Pause, PcmMono, PcmStereo, PlayTrack, Resume, Seek, Stop (+1 more)

### Community 69 - "framing.rs"
Cohesion: 0.17
Nodes (13): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), auto_install_is_inert_until_host_opts_in() (+5 more)

### Community 70 - "SettingsDialog"
Cohesion: 0.11
Nodes (20): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, ControlError (+12 more)

### Community 71 - "BypassDenoiser"
Cohesion: 0.22
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 72 - "mumina-protocol/src/lib.rs"
Cohesion: 0.15
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 73 - "SessionId"
Cohesion: 0.13
Nodes (12): check_for_update(), install_update(), read_clipboard_attachment(), check_for_update(), configured_pubkey(), install_update(), UpdateCheckResult, Available (+4 more)

### Community 74 - "vad_calibration.rs"
Cohesion: 0.12
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 75 - "env"
Cohesion: 0.16
Nodes (13): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, verify_model_sha256() (+5 more)

### Community 76 - "DecodedPixelFormat"
Cohesion: 0.09
Nodes (14): ALPN_PROTOCOL, ChannelInfo, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES, MAX_SCREEN_SOURCE_NAME_CHARS, MAX_VIDEO_FRAME_BYTES (+6 more)

### Community 77 - "write_stream_kind"
Cohesion: 0.19
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 78 - "ChatHistoryPageRaw"
Cohesion: 0.15
Nodes (14): Cli, main(), pick_channel(), run_session(), MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState (+6 more)

### Community 79 - "ConnectDialog.tsx"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 80 - "MffEncoder"
Cohesion: 0.13
Nodes (16): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, check_media_compatibility(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av() (+8 more)

### Community 81 - ".encode"
Cohesion: 0.16
Nodes (7): ClientController, DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 82 - "model_auto_install.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 83 - "v0.1.0-alpha.1.md"
Cohesion: 0.13
Nodes (13): DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED, PULL_KIND_EMPTY (+5 more)

### Community 84 - "package-server-linux"
Cohesion: 0.18
Nodes (10): handle(), MAX_PULL_TIMEOUT_MS, MediaQuery, parse_media_query(), parse_query(), parses_encoded_and_decoded_queries(), parses_media_queries(), PullQuery (+2 more)

### Community 85 - "decode_loop"
Cohesion: 0.16
Nodes (16): ChannelDialog(), ChannelDialogMode, ChannelDialogProps, ConnectDialog(), closeDialog(), runConnect(), selectBookmark(), stopConnecting() (+8 more)

### Community 86 - "video_protocol.rs"
Cohesion: 0.11
Nodes (9): formatMb(), levelDbToPercent(), SettingsDialog(), handleExportDiagnostics(), handleExportIdentity(), handleImportIdentity(), handleOpenLogFolder(), handleToggleAdvanced() (+1 more)

### Community 87 - "on"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 88 - "store.rs"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 89 - "extract_portal_stream"
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 90 - "controller/media_playback.rs"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 91 - "duration"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 92 - "VadHelper"
Cohesion: 0.17
Nodes (14): decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY, playback_available(), plays_raw_video_frames_in_order_with_timestamps() (+6 more)

### Community 93 - "XErrorTrap"
Cohesion: 0.16
Nodes (13): suggestVadThresholds(), CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB, VadHelper(), cancelCalibration() (+5 more)

### Community 94 - "ClientBootstrapState"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 95 - "v0.1.0-alpha.1.md"
Cohesion: 0.19
Nodes (9): create_hotkey_backend(), HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend, normalize_keybind() (+1 more)

### Community 96 - "MffSrcFormat"
Cohesion: 0.21
Nodes (12): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnsupportedVersion (+4 more)

### Community 97 - "windows_dxgi.rs"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 98 - "BypassDenoiser"
Cohesion: 0.21
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 99 - ".update_channel"
Cohesion: 0.13
Nodes (13): DecodedFrame, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded (+5 more)

### Community 100 - "VadCalibrationQuality"
Cohesion: 0.20
Nodes (5): HotkeyBackend, create_windows_backend(), GetAsyncKeyState(), keybind_to_vk(), Win32HotkeyBackend

### Community 101 - "ClientEngine"
Cohesion: 0.15
Nodes (17): bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), ChannelCreated, ChannelUpdated (+9 more)

### Community 103 - "dpdfnet_controller.rs"
Cohesion: 0.22
Nodes (6): list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, open_windows_capturer(), CaptureConfig

### Community 104 - "TofuProbePolicy"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 105 - "pathbuf"
Cohesion: 0.25
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 106 - "VideoSinkHub"
Cohesion: 0.25
Nodes (9): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout(), build_dxgi_capture(), find_ffmpeg_includes() (+1 more)

### Community 107 - "TeeGuard"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 108 - "voice_loopback.rs"
Cohesion: 0.22
Nodes (10): GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), open_linux_capturer(), parse_ppm_p6() (+2 more)

### Community 109 - "ChatFrame"
Cohesion: 0.22
Nodes (4): probe_file_duration_ms(), NewCachedTrack, DownloadOutcome, TrackDownloader

### Community 110 - "video/mod.rs"
Cohesion: 0.22
Nodes (4): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget

### Community 111 - "MffSrcFormat"
Cohesion: 0.17
Nodes (8): MAX_SPEAK_LAG, RAMP_FRAMES, SEQ_RESTART_WINDOW, soft_limit_sample(), soft_limit_stereo(), SPEAK_FRAME, SPEAK_FRAME_SAMPLES, STREAM_LOOKAHEAD_FRAMES

### Community 112 - "list_screen_sources"
Cohesion: 0.17
Nodes (8): UnknownVideoCodec, ScreenShareInfo, VideoCodec, H264, Jpeg, JpegTiles, Opus, VideoFrameHeader

### Community 113 - "X11ScreenCapturer"
Cohesion: 0.23
Nodes (5): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 114 - "tests.rs"
Cohesion: 0.20
Nodes (4): main(), open_log_file(), TeeGuard, TeeLogWriter

### Community 115 - "tests/media_playback.rs"
Cohesion: 0.26
Nodes (10): base64ToBlob(), ChatVideo(), playInWebview(), start(), CollapseButton(), formatBytes(), Mode, PLAYABLE_MIMES (+2 more)

### Community 116 - "jobs"
Cohesion: 0.23
Nodes (6): BotAudioMode, MusicStereo, VoiceMono, SpeakerEncoder, Mono, Stereo

### Community 117 - "package-desktop"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, needs, runs-on (+4 more)

### Community 118 - "bridge_e2e.rs"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, GH_TOKEN, HAS_SIGNING_KEY, NO_STRIP, REPO, TAG (+4 more)

### Community 120 - "env"
Cohesion: 0.42
Nodes (3): find_model(), ModelInstallStatus, ModelManager

### Community 122 - "with"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 123 - "chat.rs"
Cohesion: 0.18
Nodes (10): jobs, package-bot-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 125 - "ServerError"
Cohesion: 0.27
Nodes (5): ListenerMsg, Forget, Packet, run_listener(), VoiceListener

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

### Community 131 - "VideoFlags"
Cohesion: 0.22
Nodes (5): VideoFlags, .END_OF_TRACK, .KEYFRAME, .NONE, voice_datagram_round_trip()

### Community 132 - "publish-release"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 133 - "DelayEstimator"
Cohesion: 0.25
Nodes (9): package-server-linux, strategy, if, name, needs, runs-on, strategy, fail-fast (+1 more)

### Community 134 - "arc"
Cohesion: 0.56
Nodes (9): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+1 more)

### Community 135 - "screen_share_audio.rs"
Cohesion: 0.32
Nodes (3): encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), temp_dir()

### Community 136 - "ChatFrame"
Cohesion: 0.25
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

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

## Knowledge Gaps
- **397 isolated node(s):** `Image`, `Selected`, `Cancelled`, `Unavailable`, `I420` (+392 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1244 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **12 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ChannelId` connect `AudioError` to `src-tauri/src/main.rs`, `session.rs`, `mumina-net/src/lib.rs`, `pipeline.rs`, `ChatFrame`, `ServerStore`, `engine.rs`, `models.rs`, `package.json`, `engine.rs`, `src-tauri/build.rs`, `VideoError`, `SettingsDialog`, `mumina-net/src/lib.rs`, `ServerError`, `BypassDenoiser`, `ClientEngine`, `TofuProbePolicy`, `SettingsDialog`, `DecodedPixelFormat`, `write_stream_kind`, `ChatHistoryPageRaw`, `ConnectDialog.tsx`, `MffEncoder`, `.encode`, `BypassDenoiser`, `list_screen_sources`, `MfmInfo`, `steps`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **What connects `Image`, `Selected`, `Cancelled` to the rest of the system?**
  _397 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.04276158623984711 - nodes in this community are weakly interconnected._
- **Why does `DecodedPixelFormat` connect `.update_channel` to `types.ts`, `updater.rs`, `mixer.rs`, `BypassDenoiser`, `TeeGuard`, `engine.rs`, `VideoError`, `MffEncoder`, `.encode`, `ServerError`, `capture/linux.rs`, `package-server-linux`, `App.tsx`, `voice_loopback.rs`, `v0.1.0-alpha.1.md`, `voice_loopback.rs`, `VadHelper`, `framing.rs`?**
  _High betweenness centrality (0.039) - this node is a cross-community bridge._
- **Should `MediaAudioShared` be split into smaller, more focused modules?**
  _Cohesion score 0.046760710553814006 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `session.rs` to `src-tauri/src/main.rs`, `capture/linux.rs`, `pipeline.rs`, `ServerStore`, `engine.rs`, `models.rs`, `bundle`, `engine.rs`, `SettingsDialog`, `diagnostics.rs`, `VoiceDatagram`, `mumina-net/src/lib.rs`, `Mumina Self-Hosting & Packaging Guide`, `ServerError`, `BypassDenoiser`, `store.rs`, `on`, `ClientEngine`, `SettingsDialog`, `BypassDenoiser`, `DecodedPixelFormat`, `write_stream_kind`, `ConnectDialog.tsx`, `v0.1.0-alpha.1.md`, `.update_channel`, `MffSrcFormat`, `list_screen_sources`, `MfmInfo`, `steps`, `ServerError`?**
  _High betweenness centrality (0.037) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.03074044373162256 - nodes in this community are weakly interconnected._