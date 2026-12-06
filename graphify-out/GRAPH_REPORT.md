# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 56 files · ~49,289 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 4 file(s) not represented in the graph (top: (none) 3, .css 1)

## Summary
- 1262 nodes · 2910 edges · 52 communities (47 shown, 5 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 102 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `909172d1`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientController
- engine.rs
- voice_loopback.rs
- mumina-audio/src/lib.rs
- store.rs
- SessionId
- deserialize
- JitterBuffer
- ServerError
- Mumina Architecture
- ClientSession
- mumina-audio/src/lib.rs
- session.rs
- NetError
- ServerError
- mumina-client-core
- server.rs
- PeerInfo
- mumina-net/src/lib.rs
- opus_codec.rs
- ClientSession
- voice_loopback.rs
- framing.rs
- session.rs
- AudioError
- model_manifest.rs
- Mutex
- controller_mvp.rs
- dpdfnet.rs
- controller.rs
- framing.rs
- AtomicI32
- TofuProbePolicy
- ModelManager
- DpdfNetDenoiser
- session.rs
- CryptoError
- NetError
- Connection
- mixer.rs
- dpdfnet.rs
- Endpoint
- PublicKeyBytes
- VoiceDatagram
- SessionId
- MuminaServer
- mumina-server/src/main.rs
- MuminaServer
- pathbuf
- Command
- pipeline.rs

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 67 edges
2. `ClientSession` - 51 edges
3. `AudioError` - 45 edges
4. `ClientController` - 44 edges
5. `SessionId` - 41 edges
6. `ChannelId` - 41 edges
7. `ServerError` - 38 edges
8. `NetError` - 31 edges
9. `isTauriRuntime()` - 29 edges
10. `AudioEngine` - 29 edges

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
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/dpdfnet.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/dpdfnet.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`

## Communities (52 total, 5 thin omitted)

### Community 0 - "ClientController"
Cohesion: 0.06
Nodes (78): App(), levelDbToPercent(), matchesPttEvent(), ChatPane(), ChatPaneProps, formatBytes(), formatTimestamp(), guessMimeType() (+70 more)

### Community 1 - "engine.rs"
Cohesion: 0.06
Nodes (32): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), CryptoError (+24 more)

### Community 2 - "voice_loopback.rs"
Cohesion: 0.10
Nodes (15): compute_rms_db(), INTERNAL_SAMPLE_RATE_HZ, encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), temp_dir(), controller_tofu_lifecycle_channel_roster_and_controls(), temp_dir(), sine_frame() (+7 more)

### Community 3 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 4 - "store.rs"
Cohesion: 0.11
Nodes (11): decode_attachment_meta(), generate_media_id(), is_valid_media_id(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_filename(), sanitize_mime_type() (+3 more)

### Community 5 - "SessionId"
Cohesion: 0.06
Nodes (32): ALPN_PROTOCOL, AttachmentMetaDto, chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), decode_cbor_payload(), encode_cbor_frame() (+24 more)

### Community 6 - "deserialize"
Cohesion: 0.11
Nodes (17): ClientSettings, DenoiserBackend, Bypass, DpdfNet, LinuxHotkeyMode, Auto, Evdev, WaylandPortal (+9 more)

### Community 7 - "JitterBuffer"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 8 - "ServerError"
Cohesion: 0.12
Nodes (26): AppState, connect_server(), delete_chat_message(), delete_model(), disconnect_server(), download_media(), download_model(), DownloadedMediaDto (+18 more)

### Community 9 - "Mumina Architecture"
Cohesion: 0.07
Nodes (10): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings(), controller_tracks_denoiser_status_and_loopback_safely() (+2 more)

### Community 10 - "ClientSession"
Cohesion: 0.06
Nodes (22): AudioEngine, AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), DenoiserEngineConfig, LiveAudioParams, OnePoleHpf (+14 more)

### Community 11 - "mumina-audio/src/lib.rs"
Cohesion: 0.17
Nodes (11): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), opus_sine_wave_round_trip_preserves_energy(), sine_frame() (+3 more)

### Community 12 - "session.rs"
Cohesion: 0.12
Nodes (12): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+4 more)

### Community 13 - "NetError"
Cohesion: 0.11
Nodes (6): OpusConfig, OpusEncoder, OpusFrameDuration, Ms10, Ms20, Ms40

### Community 14 - "ServerError"
Cohesion: 0.10
Nodes (14): init_data_dir(), load_cert_and_key(), ServerConfig, ServerError, Crypto, InvalidConfig, Io, Net (+6 more)

### Community 15 - "mumina-client-core"
Cohesion: 0.22
Nodes (5): list_audio_devices(), audio_config_from_settings(), ClientSnapshot, StateChanged, live_params_from_settings()

### Community 16 - "server.rs"
Cohesion: 0.12
Nodes (8): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), read_exact_chunk(), reject_auth()

### Community 17 - "PeerInfo"
Cohesion: 0.25
Nodes (3): PeerInfo, ActiveSession, SessionRegistration

### Community 18 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (7): DEFAULT_PORT, PinnedFingerprintPolicy, tls_crypto_provider(), tofu_probe_policy_captures_observed_fingerprint(), TofuCertVerifier, TofuPolicy, TofuProbePolicy

### Community 19 - "opus_codec.rs"
Cohesion: 0.10
Nodes (12): ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt, ControllerState, parse_invite_uri(), parse_invite_uri_variants() (+4 more)

### Community 20 - "ClientSession"
Cohesion: 0.08
Nodes (17): ClientError, Audio, AuthRejected, ChannelClosed, ChatError, Crypto, InvalidAddress, InvalidInput (+9 more)

### Community 21 - "voice_loopback.rs"
Cohesion: 0.09
Nodes (26): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@^2.2.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+18 more)

### Community 22 - "framing.rs"
Cohesion: 0.18
Nodes (9): ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia, sanitize_download_filename(), SavedMediaInfo, to_chat_message_view(), unique_destination_path() (+1 more)

### Community 23 - "session.rs"
Cohesion: 0.08
Nodes (10): guess_mime_from_filename(), ChatHistoryPageRaw, ClientSession, ConnectParams, PendingHistoryMap, ChatError, recv_voice_datagram(), send_voice_datagram() (+2 more)

### Community 24 - "AudioError"
Cohesion: 0.11
Nodes (16): peer_cert_fingerprint(), build_server_config(), build_tofu_client_config(), cert_gen_and_quic_configs_build(), default_transport_config(), NetError, Connect, Connection (+8 more)

### Community 25 - "model_manifest.rs"
Cohesion: 0.21
Nodes (4): MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry

### Community 26 - "Mutex"
Cohesion: 0.11
Nodes (17): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+9 more)

### Community 27 - "controller_mvp.rs"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 28 - "dpdfnet.rs"
Cohesion: 0.20
Nodes (7): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy()

### Community 30 - "framing.rs"
Cohesion: 0.11
Nodes (11): bind_client_endpoint_for(), bind_server_endpoint(), read_cbor_frame(), read_stream_kind(), quic_tofu_cbor_and_datagram_round_trip(), StreamKind, Chat, Control (+3 more)

### Community 31 - "AtomicI32"
Cohesion: 0.15
Nodes (13): ChannelInfo, ControlMessage, AuthErr, AuthOk, ClientAuth, JoinChannel, PeerJoined, PeerLeft (+5 more)

### Community 32 - "TofuProbePolicy"
Cohesion: 0.21
Nodes (7): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, VoiceTelemetry, VoiceTelemetry

### Community 33 - "ModelManager"
Cohesion: 0.27
Nodes (7): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), verify_model_sha256(), ModelInstallStatus, ModelManager

### Community 34 - "DpdfNetDenoiser"
Cohesion: 0.11
Nodes (3): catmull_rom(), DpdfNetDenoiser, Fixed3xRateAdapter

### Community 35 - "session.rs"
Cohesion: 0.14
Nodes (8): ensure_ort_initialized(), parse_csv_f32(), AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, Denoiser

### Community 36 - "CryptoError"
Cohesion: 0.21
Nodes (9): SessionEvent, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, Disconnected, PeerJoined, PeerLeft, PeerUpdated (+1 more)

### Community 37 - "NetError"
Cohesion: 0.14
Nodes (9): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage (+1 more)

### Community 38 - "Connection"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 39 - "mixer.rs"
Cohesion: 0.20
Nodes (3): SenderChannel, soft_limit_sample(), OpusDecoder

### Community 40 - "dpdfnet.rs"
Cohesion: 0.12
Nodes (6): DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, HOP_16K_SAMPLES, make_vorbis_window(), ORT_INIT, VorbisStftProcessor

### Community 41 - "Endpoint"
Cohesion: 0.29
Nodes (3): main(), DpdfNetConfig, DPDFNET_HOP_SAMPLES

### Community 42 - "PublicKeyBytes"
Cohesion: 0.40
Nodes (5): ChatMessageDto, PublicKeyBytes, message_crud_pagination_and_encryption_at_rest(), ServerStore, unix_now_ms()

### Community 46 - "mumina-server/src/main.rs"
Cohesion: 0.57
Nodes (7): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server

### Community 47 - "MuminaServer"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 48 - "pathbuf"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 50 - "Command"
Cohesion: 0.40
Nodes (5): Cli, Command, HashPassword, Init, Run

### Community 51 - "pipeline.rs"
Cohesion: 0.22
Nodes (5): CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

## Knowledge Gaps
- **111 isolated node(s):** `PushPacket`, `SetSenderGain`, `SetSenderMuted`, `Clear`, `Plc` (+106 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 425 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **5 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `SessionId` to `TofuProbePolicy`, `CryptoError`, `SessionId`, `NetError`, `mixer.rs`, `ClientSession`, `session.rs`, `mumina-client-core`, `server.rs`, `PeerInfo`, `opus_codec.rs`, `session.rs`, `AtomicI32`?**
  _High betweenness centrality (0.055) - this node is a cross-community bridge._
- **What connects `PushPacket`, `SetSenderGain`, `SetSenderMuted` to the rest of the system?**
  _111 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientController` be split into smaller, more focused modules?**
  _Cohesion score 0.06495589414595028 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientSession` to `ModelManager`, `CryptoError`, `deserialize`, `Mumina Architecture`, `VoiceDatagram`, `mumina-client-core`, `opus_codec.rs`, `framing.rs`, `session.rs`, `model_manifest.rs`, `controller.rs`?**
  _High betweenness centrality (0.043) - this node is a cross-community bridge._
- **Should `engine.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.056314699792960665 - nodes in this community are weakly interconnected._
- **Why does `ClientSession` connect `session.rs` to `TofuProbePolicy`, `CryptoError`, `NetError`, `Mumina Architecture`, `VoiceDatagram`, `SessionId`, `mumina-client-core`, `PeerInfo`, `opus_codec.rs`, `ClientSession`, `controller.rs`, `AtomicI32`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
- **Should `voice_loopback.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.1010752688172043 - nodes in this community are weakly interconnected._