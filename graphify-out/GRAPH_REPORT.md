# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 78 files · ~89,582 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 8 file(s) not represented in the graph (top: (none) 4, .icns 1, .ico 1)

## Summary
- 2018 nodes · 4644 edges · 78 communities (75 shown, 3 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 153 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `f57bd108`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ipc.ts
- mumina-crypto/src/lib.rs
- src-tauri/src/main.rs
- settings.rs
- capture/linux.rs
- mumina-protocol/src/lib.rs
- Mumina Architecture
- env
- mumina-net/src/lib.rs
- mumina-client-core/src/lib.rs
- ClientSession
- AudioError
- engine.rs
- models.rs
- model_install.rs
- store.rs
- AudioEngine
- package.json
- bundle
- JitterBuffer
- controller.rs
- mumina-audio/src/lib.rs
- ClientSnapshot
- ClientError
- voice_loopback.rs
- session.rs
- compilerOptions
- Denoiser
- SessionId
- dpdfnet.rs
- framing.rs
- ServerError
- ChatPane.tsx
- SettingsDialog
- App.tsx
- AudioError
- ChannelId
- build_tofu_client_config_with_options
- mixer.rs
- diagnostics.rs
- SessionId
- NetError
- ControlMessage
- mumina-net/src/lib.rs
- VoiceDatagram
- ControllerState
- VideoError
- Mumina Self-Hosting & Packaging Guide
- model_install.rs
- X11ScreenCapturer
- ScreenCapturer
- steps
- BypassDenoiser
- mumina-client-core
- voice_loopback.rs
- dpdfnet.rs
- ChatFrame
- ModelAutoInstallState
- manifest.json
- PixelFormat
- with
- ConnectParams
- on
- package-server-linux
- TofuProbePolicy
- ServerError
- ModelAutoInstallState
- SessionId
- ServerStore
- LinuxHotkeyMode
- ConnectParams
- ChatHistoryPageRaw
- .network_stats
- v0.1.0-alpha.2.md
- v0.1.0-alpha.1.md
- package-server-linux
- manifest.json

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 99 edges
2. `ClientSession` - 66 edges
3. `ClientController` - 61 edges
4. `ChannelId` - 60 edges
5. `SessionId` - 59 edges
6. `ControlMessage` - 52 edges
7. `AudioError` - 45 edges
8. `isTauriRuntime()` - 44 edges
9. `ServerError` - 43 edges
10. `App()` - 42 edges

## Surprising Connections (you probably didn't know these)
- `4.6 UI Rules (Windows 7 Aero, Strictly Zero Animations)` --references--> `ClientSettings`  [INFERRED]
  AGENTS.md → apps/desktop/ui/src/types.ts
- `Settings Page: Basic vs. Exhaustive Advanced Mode` --references--> `ClientSettings`  [INFERRED]
  ARCHITECTURE.md → apps/desktop/ui/src/types.ts
- `4.3 Reliable Multiplexed Streams` --references--> `AttachmentMetaDto`  [INFERRED]
  ARCHITECTURE.md → apps/desktop/ui/src/types.ts
- `AppState` --references--> `ClientController`  [EXTRACTED]
  apps/desktop/src-tauri/src/main.rs → crates/mumina-client-core/src/controller.rs
- `mumina-desktop` --depends_on--> `mumina-client-core`  [EXTRACTED]
  apps/desktop/src-tauri/Cargo.toml → crates/mumina-client-core/Cargo.toml

## Import Cycles
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-video/src/capture/mod.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/capture/mod.rs`
- 2-file cycle: `crates/mumina-server/src/lib.rs -> crates/mumina-server/src/store.rs -> crates/mumina-server/src/lib.rs`
- 2-file cycle: `crates/mumina-video/src/encoder.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/encoder.rs`
- 2-file cycle: `crates/mumina-video/src/jpeg.rs -> crates/mumina-video/src/lib.rs -> crates/mumina-video/src/jpeg.rs`
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`

## Communities (78 total, 3 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.06
Nodes (45): AppState, connect_server(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server(), download_media() (+37 more)

### Community 1 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), CryptoError (+25 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.07
Nodes (52): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+44 more)

### Community 3 - "settings.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.10
Nodes (6): extract_portal_stream(), next_token(), portal_call_and_wait(), PORTAL_TOKEN_SEQ, PortalResponseData, WaylandPortalCapturer

### Community 5 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 6 - "Mumina Architecture"
Cohesion: 0.08
Nodes (15): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor() (+7 more)

### Community 7 - "env"
Cohesion: 0.14
Nodes (19): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter() (+11 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 9 - "mumina-client-core/src/lib.rs"
Cohesion: 0.04
Nodes (19): ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress, InvalidInput (+11 more)

### Community 10 - "ClientSession"
Cohesion: 0.09
Nodes (16): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+8 more)

### Community 11 - "AudioError"
Cohesion: 0.09
Nodes (9): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain, SetSenderMuted (+1 more)

### Community 12 - "engine.rs"
Cohesion: 0.07
Nodes (19): LiveAudioParams, audio_config_from_settings(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest (+11 more)

### Community 13 - "models.rs"
Cohesion: 0.16
Nodes (10): PeerInfo, ActiveScreenShare, ActiveSession, ChannelRemoval, JoinChannelUpdate, ServerState, SessionRegistration, SessionRemoval (+2 more)

### Community 14 - "model_install.rs"
Cohesion: 0.06
Nodes (39): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), parse_invite_uri() (+31 more)

### Community 15 - "store.rs"
Cohesion: 0.18
Nodes (4): list_audio_devices(), ClientController, ClientSnapshot, StateChanged

### Community 16 - "AudioEngine"
Cohesion: 0.11
Nodes (6): OpusConfig, OpusEncoder, OpusFrameDuration, Ms10, Ms20, Ms40

### Community 17 - "package.json"
Cohesion: 0.10
Nodes (19): ChatMessageDto, PublicKeyBytes, channel_crud_and_persistence(), decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota() (+11 more)

### Community 18 - "bundle"
Cohesion: 0.10
Nodes (33): handleParseUri(), runConnect(), ConnectDialogProps, browserPreviewSnapshot, connectServer(), FALLBACK_SETTINGS, listModels(), parseInviteUri() (+25 more)

### Community 19 - "JitterBuffer"
Cohesion: 0.10
Nodes (22): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+14 more)

### Community 20 - "controller.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 21 - "mumina-audio/src/lib.rs"
Cohesion: 0.23
Nodes (9): find_model(), ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), ModelInstallStatus, ModelManager, temp_dir(), verified_copy_installs_matching_file() (+1 more)

### Community 22 - "ClientSnapshot"
Cohesion: 0.08
Nodes (24): ChatPaneProps, exportDiagnosticBundle(), exportIdentityKey(), getLogDir(), importIdentityKey(), openLogFolder(), formatMb(), levelDbToPercent() (+16 more)

### Community 23 - "ClientError"
Cohesion: 0.10
Nodes (29): base64ToBlob(), canPlayVideoMime(), ChatPane(), handleComposerKeyDown(), handleConfirmDelete(), handleDrop(), handleLoadVideo(), handlePaste() (+21 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.09
Nodes (6): ActiveLocalShare, ClientController, spawn_local_share_pipeline(), video_frame_to_view(), VideoFrameView, VideoTileView

### Community 25 - "session.rs"
Cohesion: 0.16
Nodes (10): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), read_exact_chunk() (+2 more)

### Community 26 - "compilerOptions"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 27 - "Denoiser"
Cohesion: 0.09
Nodes (26): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+18 more)

### Community 28 - "SessionId"
Cohesion: 0.06
Nodes (33): ALPN_PROTOCOL, AttachmentMetaDto, channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), ChannelCreated (+25 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.10
Nodes (8): main(), Denoiser, DPDFNET_HOP_SAMPLES, CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 30 - "framing.rs"
Cohesion: 0.09
Nodes (24): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+16 more)

### Community 31 - "ServerError"
Cohesion: 0.07
Nodes (20): init_data_dir(), load_cert_and_key(), ServerConfig, ServerError, Crypto, InvalidConfig, Io, Net (+12 more)

### Community 32 - "ChatPane.tsx"
Cohesion: 0.10
Nodes (6): PendingHistoryMap, SessionNetworkStats, VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 33 - "SettingsDialog"
Cohesion: 0.13
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 34 - "App.tsx"
Cohesion: 0.11
Nodes (19): ChatHistoryPageRaw, SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted (+11 more)

### Community 35 - "AudioError"
Cohesion: 0.12
Nodes (11): AudioEngineConfig, DenoiserEngineConfig, run_playback_thread(), select_output_device(), AudioError, Codec, Denoiser, DeviceError (+3 more)

### Community 36 - "ChannelId"
Cohesion: 0.09
Nodes (22): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+14 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.09
Nodes (25): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+17 more)

### Community 38 - "mixer.rs"
Cohesion: 0.11
Nodes (3): MixerTelemetry, MANIFEST, MANIFEST_JSON

### Community 39 - "diagnostics.rs"
Cohesion: 0.13
Nodes (13): ChannelDialogMode, ChannelDialogProps, ContextMenuProps, ContextMenuState, ContextMenuTarget, subscribeVideoFrame(), base64ToBlob(), ScreenSharePane() (+5 more)

### Community 40 - "SessionId"
Cohesion: 0.18
Nodes (4): mixer_telemetry_reports_jitter_and_loss(), soft_limit_sample(), VoiceMixer, SessionId

### Community 41 - "NetError"
Cohesion: 0.08
Nodes (19): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+11 more)

### Community 42 - "ControlMessage"
Cohesion: 0.19
Nodes (18): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_DB, NO_SPEECH_SEPARATION_DB, percentile() (+10 more)

### Community 43 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (17): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_PORT (+9 more)

### Community 44 - "VoiceDatagram"
Cohesion: 0.15
Nodes (14): suggestVadThresholds(), VoiceTelemetry, CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB, VadHelper() (+6 more)

### Community 46 - "VideoError"
Cohesion: 0.18
Nodes (10): GrimCapturer, parse_ppm_p6(), CapturedFrame, VideoError, Cancelled, CaptureFailed, CaptureUnavailable, InvalidFrame (+2 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 48 - "model_install.rs"
Cohesion: 0.14
Nodes (10): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, VoiceTelemetry, ControllerState, ReconnectTarget (+2 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.18
Nodes (4): list_x11_monitors(), list_x11_regions(), X11Region, X11ScreenCapturer

### Community 50 - "ScreenCapturer"
Cohesion: 0.21
Nodes (11): has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), open_linux_capturer(), list_screen_sources(), open_screen_capturer(), ScreenCapturer (+3 more)

### Community 51 - "steps"
Cohesion: 0.22
Nodes (6): DiagnosticBundle, DiagnosticBundleInfo, read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 52 - "BypassDenoiser"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 53 - "mumina-client-core"
Cohesion: 0.24
Nodes (7): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy()

### Community 54 - "voice_loopback.rs"
Cohesion: 0.32
Nodes (4): INTERNAL_SAMPLE_RATE_HZ, sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback()

### Community 55 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (12): catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter, HOP_16K_SAMPLES (+4 more)

### Community 56 - "ChatFrame"
Cohesion: 0.20
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.29
Nodes (7): ModelAutoInstallState, Failed, Idle, Installing, ModelInstallSource, Bundled, Download

### Community 58 - "manifest.json"
Cohesion: 0.19
Nodes (12): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, guess_mime_from_filename(), sanitize_download_filename(), SavedMediaInfo, to_chat_message_view() (+4 more)

### Community 59 - "PixelFormat"
Cohesion: 0.40
Nodes (4): PixelFormat, Bgra, Rgb24, Rgba

### Community 60 - "with"
Cohesion: 0.26
Nodes (12): GH_TOKEN, TAG, steps, steps, steps, env, if, name (+4 more)

### Community 63 - "on"
Cohesion: 0.18
Nodes (10): env, CARGO_TERM_COLOR, ORT_NUPKG_SHA256, ORT_VERSION, TAURI_CLI_VERSION, jobs, verify, name (+2 more)

### Community 66 - "package-server-linux"
Cohesion: 0.29
Nodes (6): StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 68 - "TofuProbePolicy"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 69 - "ServerError"
Cohesion: 0.47
Nodes (8): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server, mumina-video

### Community 70 - "ModelAutoInstallState"
Cohesion: 0.29
Nodes (7): listScreenSources(), FPS_OPTIONS, RESOLUTION_PRESETS, ResolutionPreset, loadSources(), ScreenShareDialogProps, ClientSettings

### Community 73 - "SessionId"
Cohesion: 0.25
Nodes (8): run, package-desktop, defaults, if, name, needs, runs-on, shell

### Community 74 - "ServerStore"
Cohesion: 0.25
Nodes (8): with, cache, cache-dependency-path, components, if-no-files-found, name, node-version, path

### Community 76 - "LinuxHotkeyMode"
Cohesion: 0.29
Nodes (7): ort_native, ort_target, os, include, strategy, fail-fast, matrix

### Community 77 - "ConnectParams"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 78 - "ChatHistoryPageRaw"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 79 - ".network_stats"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 80 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 83 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 84 - "package-server-linux"
Cohesion: 0.40
Nodes (5): package-server-linux, if, name, needs, runs-on

### Community 85 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

## Knowledge Gaps
- **152 isolated node(s):** `PushPacket`, `SetSenderGain`, `SetSenderMuted`, `Clear`, `DecryptFailed` (+147 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 659 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ClientError` connect `mumina-client-core/src/lib.rs` to `ChatPane.tsx`, `SettingsDialog`, `App.tsx`, `NetError`, `ControlMessage`, `engine.rs`, `ControllerState`, `model_install.rs`, `store.rs`, `steps`, `mumina-audio/src/lib.rs`, `voice_loopback.rs`, `ConnectParams`, `framing.rs`?**
  _High betweenness centrality (0.042) - this node is a cross-community bridge._
- **What connects `PushPacket`, `SetSenderGain`, `SetSenderMuted` to the rest of the system?**
  _152 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.06160506160506161 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `ChatPane.tsx`, `App.tsx`, `ChannelId`, `build_tofu_client_config_with_options`, `mixer.rs`, `Mumina Architecture`, `mumina-client-core/src/lib.rs`, `AudioError`, `engine.rs`, `models.rs`, `store.rs`, `model_install.rs`, `voice_loopback.rs`, `session.rs`, `ChatFrame`, `SessionId`?**
  _High betweenness centrality (0.036) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05516475379489078 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `manifest.json` to `ChatPane.tsx`, `App.tsx`, `ChannelId`, `build_tofu_client_config_with_options`, `mumina-client-core/src/lib.rs`, `NetError`, `engine.rs`, `models.rs`, `store.rs`, `model_install.rs`, `package.json`, `steps`, `JitterBuffer`, `ChatFrame`, `SessionId`?**
  _High betweenness centrality (0.032) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0672316384180791 - nodes in this community are weakly interconnected._