# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 52 files · ~38,357 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 4 file(s) not represented in the graph (top: (none) 3, .css 1)

## Summary
- 1077 nodes · 2357 edges · 47 communities (41 shown, 6 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 82 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `fc857cbd`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- mumina-crypto/src/lib.rs
- AudioEngine
- ServerError
- mumina-audio/src/lib.rs
- package.json
- SessionId
- mumina-server/src/main.rs
- JitterBuffer
- controller.rs
- Mumina Architecture
- StreamKind
- mumina-protocol/src/lib.rs
- session.rs
- NetError
- StreamKind
- mumina-client-core
- SessionId
- build_tofu_client_config
- ServerError
- opus_codec.rs
- ClientSession
- voice_loopback.rs
- framing.rs
- AudioDeviceInventory
- AudioError
- CaptureProcessor
- Mutex
- controller_mvp.rs
- T
- mumina-server/src/main.rs
- mumina-net/src/lib.rs
- engine.rs
- TofuProbePolicy
- CertificateDer
- voice_loopback.rs
- build.rs
- CryptoError
- NetError
- Connection
- mumina-client-core
- default.json
- Endpoint
- VoiceDatagram
- VoiceMixer
- run_capture_thread
- build_capture_stream

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 48 edges
2. `AudioError` - 45 edges
3. `ClientSession` - 38 edges
4. `SessionId` - 37 edges
5. `ClientController` - 34 edges
6. `NetError` - 31 edges
7. `AudioEngine` - 29 edges
8. `ControlMessage` - 29 edges
9. `ClientSnapshot` - 25 edges
10. `ServerError` - 24 edges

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

## Communities (47 total, 6 thin omitted)

### Community 0 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (36): LiveAudioParams, list_audio_devices(), audio_config_from_settings(), ClientController, ClientSnapshot, ConnectRequest, ConnectResult, Connected (+28 more)

### Community 1 - "AudioEngine"
Cohesion: 0.12
Nodes (4): AudioEngine, AudioEngineConfig, RemoveSender, run_playback_thread()

### Community 2 - "ServerError"
Cohesion: 0.07
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 3 - "mumina-audio/src/lib.rs"
Cohesion: 0.06
Nodes (28): argon2_password_hash_and_verify(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip(), CryptoError, DecryptFailed, EncryptFailed (+20 more)

### Community 4 - "package.json"
Cohesion: 0.09
Nodes (50): App(), levelDbToPercent(), matchesPttEvent(), ConnectDialog(), ConnectDialogProps, browserPreviewSnapshot, connectServer(), deleteModel() (+42 more)

### Community 5 - "SessionId"
Cohesion: 0.07
Nodes (28): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+20 more)

### Community 6 - "mumina-server/src/main.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 7 - "JitterBuffer"
Cohesion: 0.13
Nodes (11): JitterBuffer, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats, PlayoutState (+3 more)

### Community 8 - "controller.rs"
Cohesion: 0.07
Nodes (18): init_data_dir(), load_cert_and_key(), ServerConfig, ServerError, Crypto, InvalidConfig, Io, Net (+10 more)

### Community 9 - "Mumina Architecture"
Cohesion: 0.08
Nodes (10): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings(), controller_tracks_denoiser_status_and_loopback_safely() (+2 more)

### Community 10 - "StreamKind"
Cohesion: 0.09
Nodes (8): ClientSession, ConnectParams, SessionEvent, Disconnected, PeerJoined, PeerLeft, PeerUpdated, Pong

### Community 11 - "mumina-protocol/src/lib.rs"
Cohesion: 0.17
Nodes (17): AppState, connect_server(), delete_model(), disconnect_server(), download_model(), get_settings(), get_state(), join_channel() (+9 more)

### Community 12 - "session.rs"
Cohesion: 0.09
Nodes (26): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@^2.2.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+18 more)

### Community 13 - "NetError"
Cohesion: 0.11
Nodes (6): cert_gen_and_quic_configs_build(), DEFAULT_PORT, generate_self_signed_cert(), GeneratedServerCert, CertGen, TofuCertVerifier

### Community 14 - "StreamKind"
Cohesion: 0.12
Nodes (6): read_cbor_frame(), read_stream_kind(), write_cbor_frame(), broadcast_control(), handle_connection(), reject_auth()

### Community 15 - "mumina-client-core"
Cohesion: 0.11
Nodes (6): OpusConfig, OpusEncoder, OpusFrameDuration, Ms10, Ms20, Ms40

### Community 16 - "SessionId"
Cohesion: 0.11
Nodes (19): VoiceTelemetry, ControlMessage, AuthErr, AuthOk, ClientAuth, JoinChannel, PeerJoined, PeerLeft (+11 more)

### Community 17 - "build_tofu_client_config"
Cohesion: 0.19
Nodes (12): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_rms_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), opus_sine_wave_round_trip_preserves_energy() (+4 more)

### Community 18 - "ServerError"
Cohesion: 0.11
Nodes (13): ALPN_PROTOCOL, AttachmentMetaDto, ChannelId, ChannelInfo, ChatFrame, FetchHistory, HistoryPage, MessageBroadcast (+5 more)

### Community 19 - "opus_codec.rs"
Cohesion: 0.25
Nodes (9): control_message_cbor_round_trip(), decode_cbor_payload(), encode_cbor_frame(), ProtocolError, CborDecode, CborEncode, FrameTooLarge, UnknownStreamKind (+1 more)

### Community 20 - "ClientSession"
Cohesion: 0.11
Nodes (17): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+9 more)

### Community 21 - "voice_loopback.rs"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 22 - "framing.rs"
Cohesion: 0.14
Nodes (13): peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), NetError, Connect, Connection, Io, MissingPeerCert (+5 more)

### Community 23 - "AudioDeviceInventory"
Cohesion: 0.22
Nodes (5): CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, run_dsp_loopback_self_test(), SelfTestReport

### Community 24 - "AudioError"
Cohesion: 0.22
Nodes (7): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy()

### Community 26 - "Mutex"
Cohesion: 0.18
Nodes (8): build_server_config(), build_tofu_client_config(), default_transport_config(), QuicConfig, TlsConfig, PinnedFingerprintPolicy, tls_crypto_provider(), TofuPolicy

### Community 27 - "controller_mvp.rs"
Cohesion: 0.21
Nodes (6): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, OpusDecoder

### Community 30 - "mumina-net/src/lib.rs"
Cohesion: 0.20
Nodes (3): ensure_ort_initialized(), parse_csv_f32(), Denoiser

### Community 31 - "engine.rs"
Cohesion: 0.12
Nodes (3): build_denoiser(), DenoiserEngineConfig, SharedAudioState

### Community 32 - "TofuProbePolicy"
Cohesion: 0.18
Nodes (6): BypassDenoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing

### Community 33 - "CertificateDer"
Cohesion: 0.22
Nodes (4): DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, HOP_16K_SAMPLES, ORT_INIT

### Community 34 - "voice_loopback.rs"
Cohesion: 0.17
Nodes (6): INTERNAL_SAMPLE_RATE_HZ, controller_tofu_lifecycle_channel_roster_and_controls(), temp_dir(), sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback()

### Community 36 - "CryptoError"
Cohesion: 0.22
Nodes (7): write_stream_kind(), StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 37 - "NetError"
Cohesion: 0.25
Nodes (3): main(), DpdfNetConfig, DPDFNET_HOP_SAMPLES

### Community 38 - "Connection"
Cohesion: 0.57
Nodes (7): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server

### Community 40 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 41 - "Endpoint"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 43 - "VoiceDatagram"
Cohesion: 0.21
Nodes (7): DatagramTooShort, voice_datagram_round_trip(), VoiceDatagram, VoiceFlags, .DTX, .END_OF_STREAM, .NONE

### Community 44 - "VoiceMixer"
Cohesion: 0.21
Nodes (4): JitterBufferConfig, SenderChannel, soft_limit_sample(), VoiceMixer

### Community 45 - "run_capture_thread"
Cohesion: 0.21
Nodes (8): OnePoleHpf, PlaybackCommand, Clear, PushPacket, SetSenderGain, SetSenderMuted, SetSoftLimiter, run_capture_thread()

### Community 46 - "build_capture_stream"
Cohesion: 0.27
Nodes (6): build_capture_stream(), build_playback_stream(), pick_input_config(), pick_output_config(), select_input_device(), select_output_device()

## Knowledge Gaps
- **98 isolated node(s):** `PushPacket`, `SetSenderGain`, `SetSenderMuted`, `Clear`, `Plc` (+93 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 386 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **6 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ClientError` connect `mumina-crypto/src/lib.rs` to `Mumina Architecture`, `StreamKind`, `ServerError`, `SessionId`?**
  _High betweenness centrality (0.093) - this node is a cross-community bridge._
- **What connects `PushPacket`, `SetSenderGain`, `SetSenderMuted` to the rest of the system?**
  _98 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05747126436781609 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `mumina-crypto/src/lib.rs`, `AudioEngine`, `JitterBuffer`, `StreamKind`, `VoiceDatagram`, `VoiceMixer`, `run_capture_thread`, `ServerError`, `engine.rs`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **Should `AudioEngine` be split into smaller, more focused modules?**
  _Cohesion score 0.12307692307692308 - nodes in this community are weakly interconnected._
- **Why does `ClientSession` connect `StreamKind` to `mumina-crypto/src/lib.rs`, `Mumina Architecture`, `VoiceDatagram`, `SessionId`, `ServerError`?**
  _High betweenness centrality (0.033) - this node is a cross-community bridge._
- **Should `ServerError` be split into smaller, more focused modules?**
  _Cohesion score 0.0672316384180791 - nodes in this community are weakly interconnected._