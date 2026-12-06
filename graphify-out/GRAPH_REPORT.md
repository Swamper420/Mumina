# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 72 files · ~69,020 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 8 file(s) not represented in the graph (top: (none) 4, .icns 1, .ico 1)

## Summary
- 1688 nodes · 3731 edges · 80 communities (67 shown, 13 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 127 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `16699d0d`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ipc.ts
- mumina-crypto/src/lib.rs
- src-tauri/src/main.rs
- settings.rs
- linux.rs
- mumina-protocol/src/lib.rs
- Mumina Architecture
- env
- mumina-net/src/lib.rs
- mumina-client-core/src/lib.rs
- ClientSession
- AudioError
- engine.rs
- models.rs
- server.rs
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
- MuminaServer
- ChatPane.tsx
- SettingsDialog
- App.tsx
- ClientEngine
- ChannelId
- build_tofu_client_config_with_options
- resampler.rs
- diagnostics.rs
- vad_calibration.rs
- NetError
- ControlMessage
- StreamKind
- VoiceDatagram
- ControllerState
- BypassDenoiser
- Mumina Self-Hosting & Packaging Guide
- model_install.rs
- pathbuf
- v0.1.0-alpha.2.md
- steps
- v0.1.0-alpha.1.md
- mumina-client-core
- default.json
- ClientController
- ChatFrame
- package-desktop
- manifest.json
- with
- include
- publish-release
- on
- VadHelper
- ProtocolError
- package-server-linux
- ConnectDialog.tsx
- TofuProbePolicy
- ServerError
- ModelAutoInstallState
- run_capture_thread
- SessionEvent
- SessionId
- ServerStore
- write_cbor_frame
- LinuxHotkeyMode
- ConnectParams
- ChatHistoryPageRaw
- .network_stats

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 85 edges
2. `ClientController` - 56 edges
3. `ClientSession` - 56 edges
4. `ChannelId` - 51 edges
5. `AudioError` - 45 edges
6. `ServerError` - 43 edges
7. `SessionId` - 42 edges
8. `ControlMessage` - 39 edges
9. `isTauriRuntime()` - 38 edges
10. `App()` - 36 edges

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
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/dpdfnet.rs`

## Communities (80 total, 13 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.13
Nodes (28): browserPreviewSnapshot, FALLBACK_SETTINGS, SettingsDialogProps, SettingsTab, AttachmentMetaDto, AudioDeviceInfo, AudioDeviceInventory, ChatHistoryPageView (+20 more)

### Community 1 - "mumina-crypto/src/lib.rs"
Cohesion: 0.05
Nodes (34): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+26 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.06
Nodes (40): AppState, connect_server(), create_channel(), delete_channel(), delete_chat_message(), delete_model(), disconnect_server(), download_media() (+32 more)

### Community 3 - "settings.rs"
Cohesion: 0.11
Nodes (19): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+11 more)

### Community 4 - "linux.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 5 - "mumina-protocol/src/lib.rs"
Cohesion: 0.09
Nodes (17): ALPN_PROTOCOL, AttachmentMetaDto, ChannelInfo, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES, MediaDownloadRequest (+9 more)

### Community 6 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 7 - "env"
Cohesion: 0.18
Nodes (10): env, CARGO_TERM_COLOR, ORT_NUPKG_SHA256, ORT_VERSION, TAURI_CLI_VERSION, jobs, verify, name (+2 more)

### Community 11 - "AudioError"
Cohesion: 0.07
Nodes (14): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, SenderChannel, soft_limit_sample(), OpusConfig (+6 more)

### Community 12 - "engine.rs"
Cohesion: 0.09
Nodes (10): apply_buffer_hint(), build_capture_stream(), build_playback_stream(), pick_f32_config(), pick_input_config(), pick_output_config(), run_playback_thread(), select_output_device() (+2 more)

### Community 13 - "models.rs"
Cohesion: 0.14
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 14 - "server.rs"
Cohesion: 0.11
Nodes (8): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), read_exact_chunk(), reject_auth()

### Community 15 - "store.rs"
Cohesion: 0.12
Nodes (10): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type() (+2 more)

### Community 16 - "AudioEngine"
Cohesion: 0.09
Nodes (10): AudioEngine, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain (+2 more)

### Community 17 - "package.json"
Cohesion: 0.09
Nodes (26): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+18 more)

### Community 18 - "bundle"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 19 - "JitterBuffer"
Cohesion: 0.12
Nodes (12): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+4 more)

### Community 20 - "controller.rs"
Cohesion: 0.08
Nodes (19): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectRequest, ConnectResult, Connected (+11 more)

### Community 21 - "mumina-audio/src/lib.rs"
Cohesion: 0.13
Nodes (15): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), INTERNAL_SAMPLE_RATE_HZ (+7 more)

### Community 22 - "ClientSnapshot"
Cohesion: 0.18
Nodes (4): audio_config_from_settings(), ClientSnapshot, StateChanged, live_params_from_settings()

### Community 23 - "ClientError"
Cohesion: 0.08
Nodes (18): ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress, InvalidInput (+10 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.08
Nodes (17): auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), temp_dir(), channel_crud_broadcasts_and_evicts_on_delete() (+9 more)

### Community 26 - "compilerOptions"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 27 - "Denoiser"
Cohesion: 0.12
Nodes (7): Denoiser, DPDFNET_HOP_SAMPLES, CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 28 - "SessionId"
Cohesion: 0.22
Nodes (4): PeerInfo, ActiveSession, ServerState, SessionRegistration

### Community 29 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (13): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+5 more)

### Community 32 - "ChatPane.tsx"
Cohesion: 0.09
Nodes (32): base64ToBlob(), canPlayVideoMime(), ChatPane(), handleComposerKeyDown(), handleConfirmDelete(), handleDrop(), handleLoadVideo(), handlePaste() (+24 more)

### Community 33 - "SettingsDialog"
Cohesion: 0.09
Nodes (14): exportDiagnosticBundle(), exportIdentityKey(), getLogDir(), importIdentityKey(), openLogFolder(), formatMb(), levelDbToPercent(), SettingsDialog() (+6 more)

### Community 34 - "App.tsx"
Cohesion: 0.06
Nodes (52): App(), handleCreateChannel(), handleDeleteChannel(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice() (+44 more)

### Community 35 - "ClientEngine"
Cohesion: 0.14
Nodes (6): ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 36 - "ChannelId"
Cohesion: 0.19
Nodes (8): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, guess_mime_from_filename(), sanitize_download_filename(), SavedMediaInfo, unique_destination_path()

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.13
Nodes (14): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, default_transport_config() (+6 more)

### Community 38 - "resampler.rs"
Cohesion: 0.22
Nodes (7): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy()

### Community 39 - "diagnostics.rs"
Cohesion: 0.22
Nodes (6): DiagnosticBundle, DiagnosticBundleInfo, read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 40 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 41 - "NetError"
Cohesion: 0.12
Nodes (16): peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect (+8 more)

### Community 42 - "ControlMessage"
Cohesion: 0.12
Nodes (17): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+9 more)

### Community 43 - "StreamKind"
Cohesion: 0.22
Nodes (7): UnknownStreamKind, StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 44 - "VoiceDatagram"
Cohesion: 0.17
Nodes (8): DatagramTooShort, UnsupportedVersion, voice_datagram_round_trip(), VoiceDatagram, VoiceFlags, .DTX, .END_OF_STREAM, .NONE

### Community 45 - "ControllerState"
Cohesion: 0.15
Nodes (10): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, VoiceTelemetry, ControllerState, ReconnectTarget (+2 more)

### Community 46 - "BypassDenoiser"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 48 - "model_install.rs"
Cohesion: 0.10
Nodes (16): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), controller_tracks_denoiser_status_and_loopback_safely() (+8 more)

### Community 49 - "pathbuf"
Cohesion: 0.15
Nodes (10): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+2 more)

### Community 50 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 51 - "steps"
Cohesion: 0.26
Nodes (12): GH_TOKEN, TAG, steps, steps, steps, env, if, name (+4 more)

### Community 52 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 53 - "mumina-client-core"
Cohesion: 0.57
Nodes (7): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server

### Community 54 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 56 - "ChatFrame"
Cohesion: 0.20
Nodes (11): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+3 more)

### Community 57 - "package-desktop"
Cohesion: 0.25
Nodes (8): run, package-desktop, defaults, if, name, needs, runs-on, shell

### Community 58 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 60 - "with"
Cohesion: 0.25
Nodes (8): with, cache, cache-dependency-path, components, if-no-files-found, name, node-version, path

### Community 61 - "include"
Cohesion: 0.29
Nodes (7): ort_native, ort_target, os, include, strategy, fail-fast, matrix

### Community 62 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 63 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 64 - "VadHelper"
Cohesion: 0.15
Nodes (14): suggestVadThresholds(), VoiceTelemetry, CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB, VadHelper() (+6 more)

### Community 65 - "ProtocolError"
Cohesion: 0.29
Nodes (10): channel_crud_control_messages_round_trip(), control_message_cbor_round_trip(), ChannelCreated, ChannelUpdated, decode_cbor_payload(), encode_cbor_frame(), ProtocolError, CborDecode (+2 more)

### Community 66 - "package-server-linux"
Cohesion: 0.40
Nodes (5): package-server-linux, if, name, needs, runs-on

### Community 67 - "ConnectDialog.tsx"
Cohesion: 0.31
Nodes (7): ConnectDialog(), handleParseUri(), runConnect(), ConnectDialogProps, connectServer(), parseInviteUri(), ServerBookmark

### Community 69 - "ServerError"
Cohesion: 0.14
Nodes (13): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+5 more)

### Community 70 - "ModelAutoInstallState"
Cohesion: 0.29
Nodes (7): ModelAutoInstallState, Failed, Idle, Installing, ModelInstallSource, Bundled, Download

### Community 71 - "run_capture_thread"
Cohesion: 0.18
Nodes (6): AudioEngineConfig, build_denoiser(), DenoiserEngineConfig, OnePoleHpf, run_capture_thread(), select_input_device()

### Community 72 - "SessionEvent"
Cohesion: 0.17
Nodes (13): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, ControlError (+5 more)

### Community 73 - "SessionId"
Cohesion: 0.23
Nodes (3): mixer_telemetry_reports_jitter_and_loss(), VoiceMixer, SessionId

### Community 74 - "ServerStore"
Cohesion: 0.36
Nodes (6): to_chat_message_view(), ChatMessageDto, PublicKeyBytes, message_crud_pagination_and_encryption_at_rest(), ServerStore, unix_now_ms()

### Community 76 - "LinuxHotkeyMode"
Cohesion: 0.40
Nodes (5): LinuxHotkeyMode, Auto, Evdev, WaylandPortal, X11

## Knowledge Gaps
- **128 isolated node(s):** `Bundled`, `Download`, `Idle`, `Installing`, `Failed` (+123 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 576 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **13 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ClientError` connect `ClientError` to `ClientEngine`, `ChannelId`, `settings.rs`, `diagnostics.rs`, `SessionEvent`, `mumina-client-core/src/lib.rs`, `ClientSession`, `write_cbor_frame`, `NetError`, `ConnectParams`, `models.rs`, `ChatHistoryPageRaw`, `model_install.rs`, `vad_calibration.rs`, `controller.rs`, `ClientSnapshot`, `ClientController`, `session.rs`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **What connects `Bundled`, `Download`, `Idle` to the rest of the system?**
  _128 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.12903225806451613 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `mumina-protocol/src/lib.rs`, `SessionEvent`, `ClientSession`, `AudioError`, `engine.rs`, `ControllerState`, `ControlMessage`, `VoiceDatagram`, `AudioEngine`, `server.rs`, `JitterBuffer`, `controller.rs`, `ClientSnapshot`, `session.rs`, `SessionId`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.054414414414414414 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ClientError` to `mumina-protocol/src/lib.rs`, `ClientSession`, `store.rs`, `controller.rs`, `ClientSnapshot`, `session.rs`, `SessionId`, `ChannelId`, `diagnostics.rs`, `NetError`, `ControlMessage`, `VoiceDatagram`, `ControllerState`, `ClientController`, `ChatFrame`, `ServerError`, `SessionEvent`, `ServerStore`, `write_cbor_frame`, `ChatHistoryPageRaw`?**
  _High betweenness centrality (0.031) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06018018018018018 - nodes in this community are weakly interconnected._