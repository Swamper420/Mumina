# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 70 files · ~64,869 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 8 file(s) not represented in the graph (top: (none) 4, .icns 1, .ico 1)

## Summary
- 1605 nodes · 3592 edges · 66 communities (59 shown, 7 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 125 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `56fa2183`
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
- session.rs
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
- SessionId
- compilerOptions
- Denoiser
- ControlMessage
- dpdfnet.rs
- framing.rs
- ServerError
- ChatPane.tsx
- SettingsDialog
- App.tsx
- ClientEngine
- ChannelId
- SessionEvent
- write_cbor_frame
- diagnostics.rs
- vad_calibration.rs
- NetError
- AudioEngineConfig
- StreamKind
- ClientController
- ControllerEvent
- BypassDenoiser
- Mumina Self-Hosting & Packaging Guide
- model_install.rs
- connect_resolved_addrs
- v0.1.0-alpha.2.md
- steps
- v0.1.0-alpha.1.md
- mumina-client-core
- default.json
- react
- package-desktop
- manifest.json
- with
- include
- publish-release
- on
- VadHelper
- package-server-linux
- ModelAutoInstallState

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 79 edges
2. `ClientController` - 53 edges
3. `ClientSession` - 53 edges
4. `AudioError` - 45 edges
5. `ChannelId` - 44 edges
6. `SessionId` - 41 edges
7. `ServerError` - 38 edges
8. `isTauriRuntime()` - 35 edges
9. `AudioEngine` - 33 edges
10. `NetError` - 32 edges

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
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`
- 2-file cycle: `crates/mumina-server/src/lib.rs -> crates/mumina-server/src/store.rs -> crates/mumina-server/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`

## Communities (66 total, 7 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.11
Nodes (35): ConnectDialogProps, browserPreviewSnapshot, FALLBACK_SETTINGS, listModels(), SettingsDialogProps, SettingsTab, AttachmentMetaDto, AudioDeviceInfo (+27 more)

### Community 1 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 2 - "src-tauri/src/main.rs"
Cohesion: 0.07
Nodes (37): AppState, connect_server(), delete_chat_message(), delete_model(), disconnect_server(), download_media(), download_model(), DownloadedMediaDto (+29 more)

### Community 3 - "settings.rs"
Cohesion: 0.10
Nodes (24): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+16 more)

### Community 4 - "linux.rs"
Cohesion: 0.06
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 5 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (32): ALPN_PROTOCOL, AttachmentMetaDto, chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), decode_cbor_payload(), encode_cbor_frame() (+24 more)

### Community 6 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 7 - "env"
Cohesion: 0.18
Nodes (10): env, CARGO_TERM_COLOR, ORT_NUPKG_SHA256, ORT_VERSION, TAURI_CLI_VERSION, jobs, verify, name (+2 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (8): DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, tls_crypto_provider(), tofu_probe_policy_captures_observed_fingerprint(), TofuCertVerifier, TofuPolicy, TofuProbePolicy

### Community 10 - "session.rs"
Cohesion: 0.07
Nodes (5): guess_mime_from_filename(), ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 11 - "AudioError"
Cohesion: 0.07
Nodes (14): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, MixerTelemetry, SenderChannel, OpusConfig (+6 more)

### Community 12 - "engine.rs"
Cohesion: 0.08
Nodes (14): apply_buffer_hint(), build_capture_stream(), build_denoiser(), build_playback_stream(), OnePoleHpf, pick_f32_config(), pick_input_config(), pick_output_config() (+6 more)

### Community 13 - "models.rs"
Cohesion: 0.13
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 14 - "server.rs"
Cohesion: 0.11
Nodes (8): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), read_exact_chunk(), reject_auth()

### Community 15 - "store.rs"
Cohesion: 0.11
Nodes (16): ChatMessageDto, PublicKeyBytes, decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), message_crud_pagination_and_encryption_at_rest() (+8 more)

### Community 16 - "AudioEngine"
Cohesion: 0.09
Nodes (9): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain, SetSenderMuted (+1 more)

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
Cohesion: 0.10
Nodes (11): LiveAudioParams, audio_config_from_settings(), ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt, ControllerState (+3 more)

### Community 21 - "mumina-audio/src/lib.rs"
Cohesion: 0.10
Nodes (21): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter() (+13 more)

### Community 23 - "ClientError"
Cohesion: 0.09
Nodes (17): ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress, InvalidInput (+9 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.07
Nodes (30): parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence() (+22 more)

### Community 25 - "SessionId"
Cohesion: 0.18
Nodes (7): mixer_telemetry_reports_jitter_and_loss(), soft_limit_sample(), VoiceMixer, PeerView, to_peer_view(), format_pubkey_fingerprint(), SessionId

### Community 26 - "compilerOptions"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 27 - "Denoiser"
Cohesion: 0.12
Nodes (6): Denoiser, CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 28 - "ControlMessage"
Cohesion: 0.09
Nodes (24): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage (+16 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 30 - "framing.rs"
Cohesion: 0.16
Nodes (10): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), recv_voice_datagram(), send_voice_datagram(), Connection (+2 more)

### Community 31 - "ServerError"
Cohesion: 0.11
Nodes (10): ServerError, Crypto, InvalidConfig, Io, Net, Protocol, Sqlite, Store (+2 more)

### Community 32 - "ChatPane.tsx"
Cohesion: 0.09
Nodes (31): base64ToBlob(), canPlayVideoMime(), ChatPane(), handleComposerKeyDown(), handleConfirmDelete(), handleDrop(), handleLoadVideo(), handlePaste() (+23 more)

### Community 33 - "SettingsDialog"
Cohesion: 0.09
Nodes (14): exportDiagnosticBundle(), exportIdentityKey(), getLogDir(), importIdentityKey(), openLogFolder(), formatMb(), levelDbToPercent(), SettingsDialog() (+6 more)

### Community 34 - "App.tsx"
Cohesion: 0.09
Nodes (39): App(), handleDeleteModel(), handleDisconnect(), handleDownloadModel(), handleJoinChannel(), handleLeaveVoice(), handleRefreshDevices(), handleSaveSettings() (+31 more)

### Community 35 - "ClientEngine"
Cohesion: 0.16
Nodes (6): ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 36 - "ChannelId"
Cohesion: 0.18
Nodes (11): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, sanitize_download_filename(), SavedMediaInfo, to_chat_message_view(), unique_destination_path() (+3 more)

### Community 37 - "SessionEvent"
Cohesion: 0.21
Nodes (10): SessionEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, Disconnected, PeerJoined, PeerLeft (+2 more)

### Community 39 - "diagnostics.rs"
Cohesion: 0.22
Nodes (6): DiagnosticBundle, DiagnosticBundleInfo, read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 40 - "vad_calibration.rs"
Cohesion: 0.16
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 41 - "NetError"
Cohesion: 0.11
Nodes (18): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, default_transport_config() (+10 more)

### Community 43 - "StreamKind"
Cohesion: 0.29
Nodes (6): StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 45 - "ControllerEvent"
Cohesion: 0.21
Nodes (8): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, VoiceTelemetry, ReconnectTarget, run_reconnect_loop()

### Community 46 - "BypassDenoiser"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 48 - "model_install.rs"
Cohesion: 0.11
Nodes (16): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), controller_tracks_denoiser_status_and_loopback_safely() (+8 more)

### Community 49 - "connect_resolved_addrs"
Cohesion: 0.29
Nodes (7): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), interleave_addrs_alternates_families()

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

### Community 66 - "package-server-linux"
Cohesion: 0.40
Nodes (5): package-server-linux, if, name, needs, runs-on

### Community 70 - "ModelAutoInstallState"
Cohesion: 0.29
Nodes (7): ModelAutoInstallState, Failed, Idle, Installing, ModelInstallSource, Bundled, Download

## Knowledge Gaps
- **121 isolated node(s):** `PushPacket`, `SetSenderGain`, `SetSenderMuted`, `Clear`, `Plc` (+116 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 542 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `SessionId` to `SessionEvent`, `mumina-protocol/src/lib.rs`, `session.rs`, `AudioError`, `engine.rs`, `ClientController`, `server.rs`, `AudioEngine`, `JitterBuffer`, `controller.rs`, `ClientSnapshot`, `ControlMessage`, `framing.rs`?**
  _High betweenness centrality (0.047) - this node is a cross-community bridge._
- **What connects `PushPacket`, `SetSenderGain`, `SetSenderMuted` to the rest of the system?**
  _121 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.10931174089068826 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientError` to `ClientEngine`, `ChannelId`, `SessionEvent`, `write_cbor_frame`, `diagnostics.rs`, `settings.rs`, `mumina-client-core/src/lib.rs`, `session.rs`, `vad_calibration.rs`, `ClientController`, `models.rs`, `model_install.rs`, `connect_resolved_addrs`, `controller.rs`, `ClientSnapshot`, `voice_loopback.rs`, `Denoiser`?**
  _High betweenness centrality (0.046) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05516475379489078 - nodes in this community are weakly interconnected._
- **Why does `AudioEngine` connect `AudioEngine` to `AudioEngineConfig`, `AudioError`, `engine.rs`, `JitterBuffer`, `controller.rs`, `mumina-audio/src/lib.rs`?**
  _High betweenness centrality (0.034) - this node is a cross-community bridge._
- **Should `src-tauri/src/main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06521739130434782 - nodes in this community are weakly interconnected._