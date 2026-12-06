# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 59 files · ~55,866 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 9 file(s) not represented in the graph (top: (none) 4, .icns 1, .ico 1)

## Summary
- 1428 nodes · 3260 edges · 69 communities (58 shown, 11 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 113 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `4751880b`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientController
- engine.rs
- voice_loopback.rs
- mumina-audio/src/lib.rs
- store.rs
- mumina-protocol/src/lib.rs
- model_manifest.rs
- env
- mumina-net/src/lib.rs
- Mumina Architecture
- session.rs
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
- voice_loopback.rs
- session.rs
- Mutex
- controller_mvp.rs
- ControlMessage
- DpdfNetDenoiser
- framing.rs
- AtomicI32
- Denoiser
- ProtocolError
- build_capture_stream
- VoiceDatagram
- CryptoError
- NetError
- Connection
- run_playback_thread
- VorbisStftProcessor
- dpdfnet.rs
- AudioError
- StreamKind
- ClientController
- ControllerEvent
- mumina-server/src/main.rs
- MuminaServer
- .process_frame
- ConnectResult
- .update_settings
- steps
- AtomicBool
- AtomicU16
- HotkeyBackendStatus
- bench_dpdfnet.rs
- PlaybackCommand
- package-desktop
- manifest.json
- with
- include
- publish-release
- on
- build_denoiser
- run_capture_thread
- package-server-linux
- ConnectResult
- env

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 72 edges
2. `ClientSession` - 52 edges
3. `ClientController` - 49 edges
4. `AudioError` - 45 edges
5. `ChannelId` - 44 edges
6. `SessionId` - 41 edges
7. `ServerError` - 38 edges
8. `isTauriRuntime()` - 34 edges
9. `NetError` - 32 edges
10. `AudioEngine` - 31 edges

## Surprising Connections (you probably didn't know these)
- `mumina-desktop` --depends_on--> `mumina-client-core`  [EXTRACTED]
  apps/desktop/src-tauri/Cargo.toml → crates/mumina-client-core/Cargo.toml
- `AppState` --references--> `ClientController`  [EXTRACTED]
  apps/desktop/src-tauri/src/main.rs → crates/mumina-client-core/src/controller.rs
- `mumina-desktop` --depends_on--> `mumina-audio`  [EXTRACTED]
  apps/desktop/src-tauri/Cargo.toml → crates/mumina-audio/Cargo.toml
- `build_denoiser()` --calls--> `verify_model_sha256()`  [INFERRED]
  crates/mumina-audio/src/engine.rs → crates/mumina-audio/src/model_manifest.rs
- `round_trip_44100_to_48000_to_44100_preserves_sine_energy()` --calls--> `compute_rms_db()`  [INFERRED]
  crates/mumina-audio/src/resampler.rs → crates/mumina-audio/src/lib.rs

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
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`

## Communities (69 total, 11 thin omitted)

### Community 0 - "ClientController"
Cohesion: 0.06
Nodes (90): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@~2.12.0, App(), levelDbToPercent(), matchesPttEvent(), ChatPane() (+82 more)

### Community 1 - "engine.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 2 - "voice_loopback.rs"
Cohesion: 0.07
Nodes (35): AppState, delete_chat_message(), delete_model(), disconnect_server(), download_media(), download_model(), DownloadedMediaDto, edit_chat_message() (+27 more)

### Community 3 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (23): DiagnosticBundle, DiagnosticBundleInfo, read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle(), ClientSettings, DenoiserBackend (+15 more)

### Community 4 - "store.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 5 - "mumina-protocol/src/lib.rs"
Cohesion: 0.08
Nodes (23): ALPN_PROTOCOL, chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), decode_cbor_payload(), encode_cbor_frame(), MAX_CHAT_BODY_BYTES (+15 more)

### Community 6 - "model_manifest.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 7 - "env"
Cohesion: 0.18
Nodes (10): env, CARGO_TERM_COLOR, ORT_NUPKG_SHA256, ORT_VERSION, TAURI_CLI_VERSION, jobs, verify, name (+2 more)

### Community 8 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (12): build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_PORT, default_transport_config() (+4 more)

### Community 9 - "Mumina Architecture"
Cohesion: 0.06
Nodes (10): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings(), controller_tracks_denoiser_status_and_loopback_safely() (+2 more)

### Community 10 - "session.rs"
Cohesion: 0.07
Nodes (4): ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 11 - "mumina-audio/src/lib.rs"
Cohesion: 0.11
Nodes (6): OpusConfig, OpusEncoder, OpusFrameDuration, Ms10, Ms20, Ms40

### Community 13 - "model_manifest.rs"
Cohesion: 0.19
Nodes (11): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+3 more)

### Community 14 - "ServerError"
Cohesion: 0.11
Nodes (9): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), read_exact_chunk(), reject_auth() (+1 more)

### Community 15 - "mumina-client-core"
Cohesion: 0.12
Nodes (10): decode_attachment_meta(), generate_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type(), ServerStoreInner (+2 more)

### Community 17 - "ServerState"
Cohesion: 0.12
Nodes (20): devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11, @vitejs/plugin-react@^4.3.4, name, private (+12 more)

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (28): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+20 more)

### Community 19 - "controller.rs"
Cohesion: 0.12
Nodes (12): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+4 more)

### Community 20 - "controller.rs"
Cohesion: 0.10
Nodes (8): ControllerState, parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, PeerAudioOverride, ReconnectTarget, VoiceTelemetry, now_unix_ms()

### Community 21 - "voice_loopback.rs"
Cohesion: 0.15
Nodes (15): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), list_audio_devices() (+7 more)

### Community 23 - "ClientSession"
Cohesion: 0.08
Nodes (18): DownloadedMedia, ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress (+10 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.06
Nodes (30): connect_server(), INTERNAL_SAMPLE_RATE_HZ, auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching() (+22 more)

### Community 25 - "session.rs"
Cohesion: 0.14
Nodes (8): mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, soft_limit_sample(), VoiceMixer, PeerView, to_peer_view(), format_pubkey_fingerprint(), SessionId

### Community 26 - "Mutex"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.19
Nodes (5): CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 28 - "ControlMessage"
Cohesion: 0.12
Nodes (17): ChannelInfo, ControlMessage, AuthErr, AuthOk, ClientAuth, JoinChannel, PeerJoined, PeerLeft (+9 more)

### Community 30 - "framing.rs"
Cohesion: 0.08
Nodes (20): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), recv_voice_datagram(), send_voice_datagram(), build_server_config() (+12 more)

### Community 31 - "AtomicI32"
Cohesion: 0.12
Nodes (9): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+1 more)

### Community 32 - "Denoiser"
Cohesion: 0.20
Nodes (3): ensure_ort_initialized(), parse_csv_f32(), Denoiser

### Community 33 - "ProtocolError"
Cohesion: 0.20
Nodes (7): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy()

### Community 34 - "build_capture_stream"
Cohesion: 0.30
Nodes (5): apply_buffer_hint(), build_capture_stream(), build_playback_stream(), pick_input_config(), pick_output_config()

### Community 35 - "VoiceDatagram"
Cohesion: 0.19
Nodes (8): DatagramTooShort, UnsupportedVersion, voice_datagram_round_trip(), VoiceDatagram, VoiceFlags, .DTX, .END_OF_STREAM, .NONE

### Community 36 - "CryptoError"
Cohesion: 0.18
Nodes (13): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, guess_mime_from_filename(), sanitize_download_filename(), SavedMediaInfo, to_chat_message_view(), unique_destination_path() (+5 more)

### Community 37 - "NetError"
Cohesion: 0.19
Nodes (10): SessionEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, Disconnected, PeerJoined, PeerLeft (+2 more)

### Community 39 - "run_playback_thread"
Cohesion: 0.26
Nodes (3): AudioEngineConfig, run_playback_thread(), select_output_device()

### Community 41 - "dpdfnet.rs"
Cohesion: 0.20
Nodes (4): DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, HOP_16K_SAMPLES, ORT_INIT

### Community 42 - "AudioError"
Cohesion: 0.19
Nodes (7): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, SenderChannel, OpusDecoder

### Community 43 - "StreamKind"
Cohesion: 0.29
Nodes (6): StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 45 - "ControllerEvent"
Cohesion: 0.36
Nodes (7): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, VoiceTelemetry, run_reconnect_loop()

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 47 - "MuminaServer"
Cohesion: 0.43
Nodes (4): PublicKeyBytes, is_valid_media_id(), message_crud_pagination_and_encryption_at_rest(), unix_now_ms()

### Community 49 - "ConnectResult"
Cohesion: 0.25
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 50 - ".update_settings"
Cohesion: 0.42
Nodes (3): audio_config_from_settings(), ConnectRequest, live_params_from_settings()

### Community 51 - "steps"
Cohesion: 0.39
Nodes (9): steps, steps, steps, if, name, run, uses, working-directory (+1 more)

### Community 53 - "AtomicU16"
Cohesion: 0.57
Nodes (7): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server

### Community 54 - "HotkeyBackendStatus"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 55 - "bench_dpdfnet.rs"
Cohesion: 0.29
Nodes (3): main(), DpdfNetConfig, DPDFNET_HOP_SAMPLES

### Community 56 - "PlaybackCommand"
Cohesion: 0.25
Nodes (7): LiveAudioParams, PlaybackCommand, Clear, PushPacket, SetSenderGain, SetSenderMuted, SetSoftLimiter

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

### Community 65 - "run_capture_thread"
Cohesion: 0.53
Nodes (3): OnePoleHpf, run_capture_thread(), select_input_device()

### Community 66 - "package-server-linux"
Cohesion: 0.40
Nodes (5): package-server-linux, if, name, needs, runs-on

### Community 67 - "ConnectResult"
Cohesion: 0.50
Nodes (4): ConnectResult, Connected, TofuMismatch, TofuPrompt

### Community 68 - "env"
Cohesion: 0.67
Nodes (3): GH_TOKEN, TAG, env

## Knowledge Gaps
- **111 isolated node(s):** `PushPacket`, `SetSenderGain`, `SetSenderMuted`, `Clear`, `Plc` (+106 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 482 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ClientError` connect `ClientSession` to `mumina-audio/src/lib.rs`, `CryptoError`, `NetError`, `Connection`, `Mumina Architecture`, `session.rs`, `ClientController`, `model_manifest.rs`, `.update_settings`, `controller.rs`, `ClientSnapshot`, `controller_mvp.rs`?**
  _High betweenness centrality (0.050) - this node is a cross-community bridge._
- **What connects `PushPacket`, `SetSenderGain`, `SetSenderMuted` to the rest of the system?**
  _111 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientController` be split into smaller, more focused modules?**
  _Cohesion score 0.05710162853019996 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `session.rs` to `VoiceDatagram`, `NetError`, `mumina-protocol/src/lib.rs`, `run_playback_thread`, `session.rs`, `engine.rs`, `ServerError`, `AudioEngine`, `controller.rs`, `controller.rs`, `ClientSnapshot`, `PlaybackCommand`, `ControlMessage`?**
  _High betweenness centrality (0.036) - this node is a cross-community bridge._
- **Should `engine.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05516475379489078 - nodes in this community are weakly interconnected._
- **Why does `ServerError` connect `AtomicI32` to `CryptoError`, `ServerError`, `MuminaServer`, `mumina-client-core`, `voice_loopback.rs`?**
  _High betweenness centrality (0.027) - this node is a cross-community bridge._
- **Should `voice_loopback.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07192460317460317 - nodes in this community are weakly interconnected._