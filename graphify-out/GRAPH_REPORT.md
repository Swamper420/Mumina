# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 59 files · ~55,226 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 7 file(s) not represented in the graph (top: (none) 4, .css 1, .service 1)

## Summary
- 1406 nodes · 3234 edges · 58 communities (51 shown, 7 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 113 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `39cbcf23`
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
- JitterBuffer
- mumina-net/src/lib.rs
- Mumina Architecture
- ClientSession
- mumina-audio/src/lib.rs
- session.rs
- NetError
- ServerError
- mumina-client-core
- server.rs
- ServerState
- mumina-net/src/lib.rs
- controller.rs
- controller.rs
- voice_loopback.rs
- build_tofu_client_config_with_options
- ClientSession
- AudioError
- session.rs
- Mutex
- controller_mvp.rs
- ControlMessage
- VoiceDatagram
- framing.rs
- AtomicI32
- build_capture_stream
- ProtocolError
- TofuPolicy
- PlaybackCommand
- CryptoError
- NetError
- Connection
- build_tofu_client_config
- dpdfnet.rs
- ChannelId
- ConnectResult
- StreamKind
- MuminaServer
- mumina-server/src/main.rs
- MuminaServer
- ConnectResult
- Command
- pipeline.rs
- AtomicBool
- AtomicU16
- HotkeyBackendStatus
- mumina-server/src/main.rs
- RecvStream
- chat_and_media.rs
- manifest.json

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

## Communities (58 total, 7 thin omitted)

### Community 0 - "ClientController"
Cohesion: 0.06
Nodes (85): react@^19.0.0, App(), levelDbToPercent(), matchesPttEvent(), ChatPane(), ChatPaneProps, formatBytes(), formatTimestamp() (+77 more)

### Community 1 - "engine.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), CryptoError (+25 more)

### Community 2 - "voice_loopback.rs"
Cohesion: 0.07
Nodes (35): AppState, delete_chat_message(), delete_model(), disconnect_server(), download_media(), download_model(), DownloadedMediaDto, edit_chat_message() (+27 more)

### Community 3 - "mumina-audio/src/lib.rs"
Cohesion: 0.05
Nodes (35): dpdfnet_real_model_denoises_and_resets_cleanly(), model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest (+27 more)

### Community 4 - "store.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 5 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (33): ALPN_PROTOCOL, AttachmentMetaDto, ChannelInfo, chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), decode_cbor_payload() (+25 more)

### Community 6 - "model_manifest.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 7 - "JitterBuffer"
Cohesion: 0.05
Nodes (44): env, CARGO_TERM_COLOR, artifact_glob, os, jobs, package-desktop, package-server-linux, verify (+36 more)

### Community 9 - "Mumina Architecture"
Cohesion: 0.08
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 10 - "ClientSession"
Cohesion: 0.08
Nodes (4): ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 11 - "mumina-audio/src/lib.rs"
Cohesion: 0.08
Nodes (12): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, OpusConfig, OpusDecoder, OpusEncoder (+4 more)

### Community 12 - "session.rs"
Cohesion: 0.12
Nodes (6): build_denoiser(), DenoiserEngineConfig, OnePoleHpf, run_capture_thread(), select_input_device(), SharedAudioState

### Community 13 - "NetError"
Cohesion: 0.13
Nodes (15): peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), recv_voice_datagram(), send_voice_datagram(), NetError, Connect, Connection (+7 more)

### Community 14 - "ServerError"
Cohesion: 0.12
Nodes (9): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), read_exact_chunk(), reject_auth() (+1 more)

### Community 15 - "mumina-client-core"
Cohesion: 0.12
Nodes (9): decode_attachment_meta(), generate_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type(), ServerStoreInner (+1 more)

### Community 16 - "server.rs"
Cohesion: 0.10
Nodes (5): AudioEngine, AudioEngineConfig, RemoveSender, run_playback_thread(), select_output_device()

### Community 17 - "ServerState"
Cohesion: 0.10
Nodes (25): dependencies, react-dom@^19.0.0, @tauri-apps/api@^2.2.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3, vite@^6.0.11 (+17 more)

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (26): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+18 more)

### Community 19 - "controller.rs"
Cohesion: 0.12
Nodes (12): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+4 more)

### Community 20 - "controller.rs"
Cohesion: 0.07
Nodes (24): audio_config_from_settings(), ClientController, ClientSnapshot, ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt (+16 more)

### Community 21 - "voice_loopback.rs"
Cohesion: 0.14
Nodes (13): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), list_audio_devices(), mixer_sums_multiple_senders_with_soft_limiter(), opus_sine_wave_round_trip_preserves_energy() (+5 more)

### Community 22 - "build_tofu_client_config_with_options"
Cohesion: 0.23
Nodes (10): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, default_transport_config() (+2 more)

### Community 23 - "ClientSession"
Cohesion: 0.08
Nodes (17): ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress, InvalidInput (+9 more)

### Community 24 - "AudioError"
Cohesion: 0.18
Nodes (5): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, main()

### Community 25 - "session.rs"
Cohesion: 0.16
Nodes (6): mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry, SenderChannel, soft_limit_sample(), VoiceMixer, SessionId

### Community 26 - "Mutex"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.19
Nodes (5): CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 28 - "ControlMessage"
Cohesion: 0.11
Nodes (16): ControlMessage, AuthErr, AuthOk, ClientAuth, JoinChannel, PeerJoined, PeerLeft, PeerUpdated (+8 more)

### Community 31 - "AtomicI32"
Cohesion: 0.12
Nodes (9): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+1 more)

### Community 32 - "build_capture_stream"
Cohesion: 0.30
Nodes (5): apply_buffer_hint(), build_capture_stream(), build_playback_stream(), pick_input_config(), pick_output_config()

### Community 33 - "ProtocolError"
Cohesion: 0.20
Nodes (7): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy()

### Community 34 - "TofuPolicy"
Cohesion: 0.22
Nodes (4): PinnedFingerprintPolicy, tls_crypto_provider(), TofuCertVerifier, TofuPolicy

### Community 35 - "PlaybackCommand"
Cohesion: 0.25
Nodes (7): LiveAudioParams, PlaybackCommand, Clear, PushPacket, SetSenderGain, SetSenderMuted, SetSoftLimiter

### Community 36 - "CryptoError"
Cohesion: 0.20
Nodes (10): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, guess_mime_from_filename(), sanitize_download_filename(), SavedMediaInfo, to_chat_message_view() (+2 more)

### Community 37 - "NetError"
Cohesion: 0.19
Nodes (9): SessionEvent, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, Disconnected, PeerJoined, PeerLeft, PeerUpdated (+1 more)

### Community 39 - "build_tofu_client_config"
Cohesion: 0.20
Nodes (14): parse_invite_uri(), parse_invite_uri_variants(), ParsedInviteUri, auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), controller_tofu_lifecycle_channel_roster_and_controls() (+6 more)

### Community 40 - "dpdfnet.rs"
Cohesion: 0.07
Nodes (9): catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetDenoiser, Fixed3xRateAdapter, HOP_16K_SAMPLES, make_vorbis_window(), ORT_INIT (+1 more)

### Community 41 - "ChannelId"
Cohesion: 0.29
Nodes (4): ChatHistoryPageRaw, ChatError, ChannelId, MediaUploadRequest

### Community 42 - "ConnectResult"
Cohesion: 0.20
Nodes (3): ensure_ort_initialized(), parse_csv_f32(), Denoiser

### Community 43 - "StreamKind"
Cohesion: 0.29
Nodes (6): StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 45 - "MuminaServer"
Cohesion: 0.31
Nodes (5): compute_rms_db(), INTERNAL_SAMPLE_RATE_HZ, sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback()

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 47 - "MuminaServer"
Cohesion: 0.29
Nodes (6): ChatMessageDto, PublicKeyBytes, is_valid_media_id(), message_crud_pagination_and_encryption_at_rest(), temp_dir(), unix_now_ms()

### Community 49 - "ConnectResult"
Cohesion: 0.25
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 50 - "Command"
Cohesion: 0.29
Nodes (3): main(), DpdfNetConfig, DPDFNET_HOP_SAMPLES

### Community 51 - "pipeline.rs"
Cohesion: 0.32
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 53 - "AtomicU16"
Cohesion: 0.57
Nodes (7): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server

### Community 54 - "HotkeyBackendStatus"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 55 - "mumina-server/src/main.rs"
Cohesion: 0.20
Nodes (5): Cli, Command, HashPassword, Init, Run

### Community 57 - "chat_and_media.rs"
Cohesion: 0.22
Nodes (3): encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), temp_dir()

### Community 58 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

## Knowledge Gaps
- **111 isolated node(s):** `PushPacket`, `SetSenderGain`, `SetSenderMuted`, `Clear`, `Plc` (+106 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 467 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `session.rs` to `PlaybackCommand`, `NetError`, `mumina-protocol/src/lib.rs`, `ClientSession`, `session.rs`, `ServerError`, `server.rs`, `controller.rs`, `controller.rs`, `ControlMessage`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._
- **What connects `PushPacket`, `SetSenderGain`, `SetSenderMuted` to the rest of the system?**
  _111 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientController` be split into smaller, more focused modules?**
  _Cohesion score 0.06177076183939602 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientSession` to `mumina-audio/src/lib.rs`, `CryptoError`, `NetError`, `Connection`, `build_tofu_client_config`, `Mumina Architecture`, `ClientSession`, `ChannelId`, `controller.rs`, `controller_mvp.rs`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Should `engine.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.055905220288781934 - nodes in this community are weakly interconnected._
- **Why does `AudioError` connect `mumina-audio/src/lib.rs` to `build_capture_stream`, `mumina-audio/src/lib.rs`, `dpdfnet.rs`, `ConnectResult`, `session.rs`, `mumina-server/src/main.rs`, `server.rs`, `voice_loopback.rs`, `session.rs`, `controller_mvp.rs`?**
  _High betweenness centrality (0.023) - this node is a cross-community bridge._
- **Should `voice_loopback.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07192460317460317 - nodes in this community are weakly interconnected._