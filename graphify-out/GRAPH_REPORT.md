# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 47 files · ~31,559 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 4 file(s) not represented in the graph (top: (none) 3, .css 1)

## Summary
- 952 nodes · 2009 edges · 31 communities (30 shown, 1 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 67 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `ecb08760`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- mumina-crypto/src/lib.rs
- mumina-protocol/src/lib.rs
- ServerError
- mumina-audio/src/lib.rs
- package.json
- mumina-client-core/src/lib.rs
- mumina-server/src/main.rs
- types.ts
- controller.rs
- Mumina Architecture
- StreamKind
- session.rs
- src-tauri/src/main.rs
- StreamKind
- mumina-client-core
- ServerError
- opus_codec.rs
- ClientSession
- voice_loopback.rs
- framing.rs
- AudioDeviceInventory
- AudioError
- CaptureProcessor
- Mutex
- T
- mumina-net/src/lib.rs
- build.rs
- mumina-client-core
- default.json
- manifest.json

## God Nodes (most connected - your core abstractions)
1. `ClientError` - 42 edges
2. `ClientSession` - 38 edges
3. `SessionId` - 37 edges
4. `AudioError` - 33 edges
5. `NetError` - 31 edges
6. `ControlMessage` - 29 edges
7. `ClientController` - 28 edges
8. `ServerError` - 24 edges
9. `AudioEngine` - 23 edges
10. `ClientSnapshot` - 21 edges

## Surprising Connections (you probably didn't know these)
- `mumina-desktop` --depends_on--> `mumina-client-core`  [EXTRACTED]
  apps/desktop/src-tauri/Cargo.toml → crates/mumina-client-core/Cargo.toml
- `AppState` --references--> `ClientController`  [EXTRACTED]
  apps/desktop/src-tauri/src/main.rs → crates/mumina-client-core/src/controller.rs
- `mumina-desktop` --depends_on--> `mumina-audio`  [EXTRACTED]
  apps/desktop/src-tauri/Cargo.toml → crates/mumina-audio/Cargo.toml
- `round_trip_44100_to_48000_to_44100_preserves_sine_energy()` --calls--> `compute_rms_db()`  [INFERRED]
  crates/mumina-audio/src/resampler.rs → crates/mumina-audio/src/lib.rs
- `two_client_quic_sfu_voice_loopback()` --calls--> `compute_rms_db()`  [INFERRED]
  crates/mumina-client-core/tests/voice_loopback.rs → crates/mumina-audio/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-net/src/framing.rs -> crates/mumina-net/src/lib.rs -> crates/mumina-net/src/framing.rs`
- 3-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 3-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 4-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`
- 4-file cycle: `crates/mumina-audio/src/engine.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine.rs`

## Communities (31 total, 1 thin omitted)

### Community 0 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (27): argon2_password_hash_and_verify(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip(), CryptoError, DecryptFailed, EncryptFailed (+19 more)

### Community 1 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 2 - "ServerError"
Cohesion: 0.06
Nodes (20): AudioEngine, AudioEngineConfig, build_capture_stream(), build_playback_stream(), LiveAudioParams, OnePoleHpf, pick_input_config(), pick_output_config() (+12 more)

### Community 3 - "mumina-audio/src/lib.rs"
Cohesion: 0.10
Nodes (43): App(), levelDbToPercent(), matchesPttEvent(), ConnectDialog(), ConnectDialogProps, browserPreviewSnapshot, connectServer(), disconnectServer() (+35 more)

### Community 4 - "package.json"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 5 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (50): PeerView, to_peer_view(), format_pubkey_fingerprint(), ALPN_PROTOCOL, AttachmentMetaDto, ChannelId, ChannelInfo, ChatFrame (+42 more)

### Community 6 - "mumina-server/src/main.rs"
Cohesion: 0.05
Nodes (25): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings() (+17 more)

### Community 7 - "types.ts"
Cohesion: 0.08
Nodes (15): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+7 more)

### Community 8 - "controller.rs"
Cohesion: 0.05
Nodes (33): audio_config_from_settings(), ClientController, ClientSnapshot, ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt (+25 more)

### Community 9 - "Mumina Architecture"
Cohesion: 0.09
Nodes (26): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@^2.2.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+18 more)

### Community 10 - "StreamKind"
Cohesion: 0.22
Nodes (7): write_stream_kind(), StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 12 - "session.rs"
Cohesion: 0.20
Nodes (13): AppState, connect_server(), disconnect_server(), get_settings(), get_state(), join_channel(), list_devices(), parse_invite_uri() (+5 more)

### Community 13 - "src-tauri/src/main.rs"
Cohesion: 0.10
Nodes (18): build_server_config(), build_tofu_client_config(), cert_gen_and_quic_configs_build(), default_transport_config(), generate_self_signed_cert(), GeneratedServerCert, NetError, CertGen (+10 more)

### Community 14 - "StreamKind"
Cohesion: 0.16
Nodes (7): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), Connection, quic_tofu_cbor_and_datagram_round_trip()

### Community 15 - "mumina-client-core"
Cohesion: 0.11
Nodes (6): OpusConfig, OpusEncoder, OpusFrameDuration, Ms10, Ms20, Ms40

### Community 18 - "ServerError"
Cohesion: 0.06
Nodes (20): controller_tofu_lifecycle_channel_roster_and_controls(), temp_dir(), init_data_dir(), load_cert_and_key(), ServerConfig, ServerError, Crypto, InvalidConfig (+12 more)

### Community 19 - "opus_codec.rs"
Cohesion: 0.11
Nodes (6): read_cbor_frame(), read_stream_kind(), write_cbor_frame(), broadcast_control(), handle_connection(), reject_auth()

### Community 20 - "ClientSession"
Cohesion: 0.08
Nodes (8): ClientSession, ConnectParams, SessionEvent, Disconnected, PeerJoined, PeerLeft, PeerUpdated, Pong

### Community 21 - "voice_loopback.rs"
Cohesion: 0.11
Nodes (17): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+9 more)

### Community 22 - "framing.rs"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 23 - "AudioDeviceInventory"
Cohesion: 0.21
Nodes (5): DPDFNET_HOP_SAMPLES, VadGate, CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame

### Community 24 - "AudioError"
Cohesion: 0.25
Nodes (9): AudioDeviceInfo, AudioDeviceInventory, bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), compute_rms_db(), mixer_sums_multiple_senders_with_soft_limiter(), opus_sine_wave_round_trip_preserves_energy(), sine_frame() (+1 more)

### Community 25 - "CaptureProcessor"
Cohesion: 0.14
Nodes (6): BypassDenoiser, Denoiser, DenoiserStatus, Bypassed, DpdfNetActive, ModelMissing

### Community 26 - "Mutex"
Cohesion: 0.22
Nodes (7): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy()

### Community 28 - "T"
Cohesion: 0.21
Nodes (6): AudioError, Codec, Denoiser, DeviceError, InvalidFrameLength, OpusDecoder

### Community 30 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (6): DEFAULT_PORT, PinnedFingerprintPolicy, tofu_probe_policy_captures_observed_fingerprint(), TofuCertVerifier, TofuPolicy, TofuProbePolicy

### Community 35 - "build.rs"
Cohesion: 0.28
Nodes (4): INTERNAL_SAMPLE_RATE_HZ, sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback()

### Community 39 - "mumina-client-core"
Cohesion: 0.57
Nodes (7): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server

### Community 40 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 43 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

## Knowledge Gaps
- **97 isolated node(s):** `PushPacket`, `SetSenderGain`, `SetSenderMuted`, `Clear`, `Plc` (+92 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 356 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `mumina-client-core/src/lib.rs` to `controller.rs`, `ServerError`, `ClientSession`, `types.ts`?**
  _High betweenness centrality (0.056) - this node is a cross-community bridge._
- **What connects `PushPacket`, `SetSenderGain`, `SetSenderMuted` to the rest of the system?**
  _97 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.058469945355191254 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `controller.rs` to `ClientSession`, `mumina-server/src/main.rs`, `StreamKind`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Should `mumina-protocol/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06451612903225806 - nodes in this community are weakly interconnected._
- **Why does `ClientSession` connect `ClientSession` to `controller.rs`, `mumina-client-core/src/lib.rs`, `mumina-server/src/main.rs`, `StreamKind`?**
  _High betweenness centrality (0.036) - this node is a cross-community bridge._
- **Should `ServerError` be split into smaller, more focused modules?**
  _Cohesion score 0.059907834101382486 - nodes in this community are weakly interconnected._