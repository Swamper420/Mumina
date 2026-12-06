# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 63 files · ~61,456 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 9 file(s) not represented in the graph (top: (none) 4, .icns 1, .ico 1)

## Summary
- 1530 nodes · 3478 edges · 80 communities (63 shown, 17 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 118 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `0343355c`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ipc.ts
- engine.rs
- voice_loopback.rs
- mumina-audio/src/lib.rs
- store.rs
- mumina-protocol/src/lib.rs
- model_manifest.rs
- env
- mumina-net/src/lib.rs
- Mumina Architecture
- ClientSession
- mumina-audio/src/lib.rs
- engine.rs
- model_manifest.rs
- ServerError
- mumina-client-core
- AudioEngine
- ServerState
- mumina-net/src/lib.rs
- controller.rs
- controller.rs
- voice_loopback.rs
- ClientSnapshot
- ClientSession
- advanced_settings_telemetry.rs
- SessionId
- Mutex
- controller_mvp.rs
- ControlMessage
- dpdfnet.rs
- framing.rs
- AtomicI32
- ChatPane.tsx
- ProtocolError
- App.tsx
- VoiceDatagram
- CryptoError
- NetError
- Connection
- mumina-server/src/main.rs
- vad_calibration.rs
- NetError
- session.rs
- StreamKind
- ClientController
- ControllerEvent
- mumina-server/src/main.rs
- MuminaServer
- model_install.rs
- ConnectResult
- .update_settings
- steps
- AtomicBool
- AtomicU16
- HotkeyBackendStatus
- ServerState
- ProtocolError
- package-desktop
- manifest.json
- with
- include
- publish-release
- on
- VadHelper.tsx
- TofuPolicy
- package-server-linux
- build_tofu_client_config_with_options
- env
- ConnectDialog.tsx
- ModelAutoInstallState

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 78 edges
2. `ClientController` - 53 edges
3. `ClientSession` - 52 edges
4. `AudioError` - 45 edges
5. `ChannelId` - 44 edges
6. `SessionId` - 41 edges
7. `ServerError` - 38 edges
8. `isTauriRuntime()` - 35 edges
9. `AudioEngine` - 33 edges
10. `NetError` - 32 edges

## Surprising Connections (you probably didn't know these)
- `AppState` --references--> `ClientController`  [EXTRACTED]
  apps/desktop/src-tauri/src/main.rs → crates/mumina-client-core/src/controller.rs
- `mumina-desktop` --depends_on--> `mumina-client-core`  [EXTRACTED]
  apps/desktop/src-tauri/Cargo.toml → crates/mumina-client-core/Cargo.toml
- `build_denoiser()` --calls--> `verify_model_sha256()`  [INFERRED]
  crates/mumina-audio/src/engine.rs → crates/mumina-audio/src/model_manifest.rs
- `to_chat_message_view()` --calls--> `format_pubkey_fingerprint()`  [INFERRED]
  crates/mumina-client-core/src/chat.rs → crates/mumina-crypto/src/lib.rs
- `parse_invite_uri()` --calls--> `parse_cert_fingerprint()`  [INFERRED]
  crates/mumina-client-core/src/controller.rs → crates/mumina-crypto/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`

## Communities (80 total, 17 thin omitted)

### Community 0 - "ipc.ts"
Cohesion: 0.11
Nodes (36): browserPreviewSnapshot, exportDiagnosticBundle(), exportIdentityKey(), FALLBACK_SETTINGS, getLogDir(), importIdentityKey(), listModels(), openLogFolder() (+28 more)

### Community 1 - "engine.rs"
Cohesion: 0.05
Nodes (34): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+26 more)

### Community 2 - "voice_loopback.rs"
Cohesion: 0.07
Nodes (36): AppState, delete_chat_message(), delete_model(), disconnect_server(), download_media(), download_model(), DownloadedMediaDto, edit_chat_message() (+28 more)

### Community 3 - "mumina-audio/src/lib.rs"
Cohesion: 0.09
Nodes (24): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+16 more)

### Community 4 - "store.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 5 - "mumina-protocol/src/lib.rs"
Cohesion: 0.11
Nodes (14): ALPN_PROTOCOL, AttachmentMetaDto, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES, MediaDownloadRequest, MediaDownloadResponse, Err, Ok (+6 more)

### Community 6 - "model_manifest.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 7 - "env"
Cohesion: 0.18
Nodes (10): env, CARGO_TERM_COLOR, ORT_NUPKG_SHA256, ORT_VERSION, TAURI_CLI_VERSION, jobs, verify, name (+2 more)

### Community 9 - "Mumina Architecture"
Cohesion: 0.06
Nodes (14): list_audio_devices(), DiagnosticBundle, DiagnosticBundleInfo, read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle(), ClientBootstrapState (+6 more)

### Community 11 - "mumina-audio/src/lib.rs"
Cohesion: 0.08
Nodes (12): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, OpusConfig, OpusDecoder, OpusEncoder (+4 more)

### Community 12 - "engine.rs"
Cohesion: 0.10
Nodes (10): apply_buffer_hint(), build_capture_stream(), build_denoiser(), build_playback_stream(), OnePoleHpf, pick_input_config(), pick_output_config(), run_capture_thread() (+2 more)

### Community 13 - "model_manifest.rs"
Cohesion: 0.12
Nodes (13): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy() (+5 more)

### Community 14 - "ServerError"
Cohesion: 0.10
Nodes (8): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), read_exact_chunk(), reject_auth()

### Community 15 - "mumina-client-core"
Cohesion: 0.15
Nodes (11): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type() (+3 more)

### Community 16 - "AudioEngine"
Cohesion: 0.08
Nodes (12): AudioEngine, AudioEngineConfig, DenoiserEngineConfig, PlaybackCommand, Clear, PushPacket, RemoveSender, SetSenderGain (+4 more)

### Community 17 - "ServerState"
Cohesion: 0.08
Nodes (27): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+19 more)

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 19 - "controller.rs"
Cohesion: 0.09
Nodes (16): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+8 more)

### Community 20 - "controller.rs"
Cohesion: 0.13
Nodes (9): LiveAudioParams, ControllerState, live_params_from_settings(), PeerAudioOverride, PeerView, ReconnectTarget, to_peer_view(), VoiceTelemetry (+1 more)

### Community 21 - "voice_loopback.rs"
Cohesion: 0.13
Nodes (16): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), model_manifest_has_verified_entries_and_sha256_check() (+8 more)

### Community 22 - "ClientSnapshot"
Cohesion: 0.14
Nodes (7): ClientSnapshot, ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt, StateChanged

### Community 23 - "ClientSession"
Cohesion: 0.09
Nodes (17): ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress, InvalidInput (+9 more)

### Community 24 - "advanced_settings_telemetry.rs"
Cohesion: 0.08
Nodes (25): connect_server(), parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir() (+17 more)

### Community 26 - "Mutex"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.12
Nodes (7): Denoiser, DPDFNET_HOP_SAMPLES, CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 28 - "ControlMessage"
Cohesion: 0.15
Nodes (13): ChannelInfo, ControlMessage, AuthErr, AuthOk, ClientAuth, JoinChannel, PeerJoined, PeerLeft (+5 more)

### Community 29 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (13): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+5 more)

### Community 30 - "framing.rs"
Cohesion: 0.15
Nodes (7): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), Connection, quic_tofu_cbor_and_datagram_round_trip()

### Community 31 - "AtomicI32"
Cohesion: 0.11
Nodes (10): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+2 more)

### Community 32 - "ChatPane.tsx"
Cohesion: 0.14
Nodes (24): base64ToBlob(), canPlayVideoMime(), ChatPane(), ChatPaneProps, formatBytes(), formatTimestamp(), guessMimeType(), INLINE_VIDEO_MIMES (+16 more)

### Community 33 - "ProtocolError"
Cohesion: 0.13
Nodes (12): compute_rms_db(), INTERNAL_SAMPLE_RATE_HZ, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved() (+4 more)

### Community 34 - "App.tsx"
Cohesion: 0.22
Nodes (23): App(), levelDbToPercent(), matchesPttEvent(), deleteModel(), disconnectServer(), downloadModel(), fetchChatHistory(), getState() (+15 more)

### Community 35 - "VoiceDatagram"
Cohesion: 0.21
Nodes (7): DatagramTooShort, voice_datagram_round_trip(), VoiceDatagram, VoiceFlags, .DTX, .END_OF_STREAM, .NONE

### Community 36 - "CryptoError"
Cohesion: 0.17
Nodes (9): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, sanitize_download_filename(), SavedMediaInfo, to_chat_message_view(), unique_destination_path() (+1 more)

### Community 37 - "NetError"
Cohesion: 0.16
Nodes (11): ChatHistoryPageRaw, SessionEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, Disconnected, PeerJoined (+3 more)

### Community 39 - "mumina-server/src/main.rs"
Cohesion: 0.13
Nodes (10): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+2 more)

### Community 40 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 41 - "NetError"
Cohesion: 0.12
Nodes (12): build_server_config(), NetError, CertGen, Connect, Io, MissingPeerCert, Protocol, QuicConfig (+4 more)

### Community 42 - "session.rs"
Cohesion: 0.12
Nodes (4): guess_mime_from_filename(), ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 43 - "StreamKind"
Cohesion: 0.18
Nodes (8): read_cbor_frame(), read_stream_kind(), StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 45 - "ControllerEvent"
Cohesion: 0.23
Nodes (7): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, VoiceTelemetry, run_reconnect_loop()

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 47 - "MuminaServer"
Cohesion: 0.35
Nodes (5): ChatMessageDto, PublicKeyBytes, message_crud_pagination_and_encryption_at_rest(), ServerStore, unix_now_ms()

### Community 48 - "model_install.rs"
Cohesion: 0.27
Nodes (7): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 49 - "ConnectResult"
Cohesion: 0.20
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 51 - "steps"
Cohesion: 0.39
Nodes (9): steps, steps, steps, if, name, run, uses, working-directory (+1 more)

### Community 53 - "AtomicU16"
Cohesion: 0.57
Nodes (7): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server

### Community 54 - "HotkeyBackendStatus"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 55 - "ServerState"
Cohesion: 0.24
Nodes (4): PeerInfo, ActiveSession, ServerState, SessionRegistration

### Community 56 - "ProtocolError"
Cohesion: 0.20
Nodes (12): chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), decode_cbor_payload(), encode_cbor_frame(), ProtocolError, CborDecode (+4 more)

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

### Community 64 - "VadHelper.tsx"
Cohesion: 0.27
Nodes (10): suggestVadThresholds(), VadCalibrationResult, VoiceTelemetry, CalibrationPhase, dbToPct(), pctToDb(), qualityMessage(), SCALE_TICKS_DB (+2 more)

### Community 65 - "TofuPolicy"
Cohesion: 0.22
Nodes (4): PinnedFingerprintPolicy, tls_crypto_provider(), TofuCertVerifier, TofuPolicy

### Community 66 - "package-server-linux"
Cohesion: 0.40
Nodes (5): package-server-linux, if, name, needs, runs-on

### Community 67 - "build_tofu_client_config_with_options"
Cohesion: 0.31
Nodes (7): build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, default_transport_config()

### Community 68 - "env"
Cohesion: 0.67
Nodes (3): GH_TOKEN, TAG, env

### Community 69 - "ConnectDialog.tsx"
Cohesion: 0.39
Nodes (7): ConnectDialog(), ConnectDialogProps, connectServer(), parseInviteUri(), ClientSnapshot, ConnectResult, ServerBookmark

### Community 70 - "ModelAutoInstallState"
Cohesion: 0.29
Nodes (7): ModelAutoInstallState, Failed, Idle, Installing, ModelInstallSource, Bundled, Download

## Knowledge Gaps
- **119 isolated node(s):** `PushPacket`, `SetSenderGain`, `SetSenderMuted`, `Clear`, `Ms10` (+114 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 513 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **17 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ClientError` connect `ClientSession` to `mumina-audio/src/lib.rs`, `CryptoError`, `NetError`, `Connection`, `vad_calibration.rs`, `Mumina Architecture`, `session.rs`, `ClientSession`, `ClientController`, `model_manifest.rs`, `model_install.rs`, `.update_settings`, `controller.rs`, `ClientSnapshot`, `advanced_settings_telemetry.rs`, `framing.rs`?**
  _High betweenness centrality (0.047) - this node is a cross-community bridge._
- **What connects `PushPacket`, `SetSenderGain`, `SetSenderMuted` to the rest of the system?**
  _119 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ipc.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.10526315789473684 - nodes in this community are weakly interconnected._
- **Why does `ClientController` connect `ClientController` to `voice_loopback.rs`, `CryptoError`, `Mumina Architecture`, `ControllerEvent`, `model_install.rs`, `.update_settings`, `controller.rs`, `ClientSnapshot`, `ClientSession`, `advanced_settings_telemetry.rs`?**
  _High betweenness centrality (0.035) - this node is a cross-community bridge._
- **Should `engine.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.054414414414414414 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `VoiceDatagram`, `NetError`, `mumina-protocol/src/lib.rs`, `session.rs`, `ClientSession`, `engine.rs`, `ServerError`, `AudioEngine`, `ConnectResult`, `controller.rs`, `controller.rs`, `ClientSnapshot`, `ServerState`, `ControlMessage`?**
  _High betweenness centrality (0.033) - this node is a cross-community bridge._
- **Should `voice_loopback.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06584723441615452 - nodes in this community are weakly interconnected._