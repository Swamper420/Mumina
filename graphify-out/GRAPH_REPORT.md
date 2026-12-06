# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 468 nodes · 714 edges · 19 communities (18 shown, 1 thin omitted)
- Extraction: 98% EXTRACTED · 2% INFERRED · 0% AMBIGUOUS · INFERRED: 11 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `9a20f423`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- mumina-crypto/src/lib.rs
- mumina-protocol/src/lib.rs
- mumina-net/src/lib.rs
- mumina-audio/src/lib.rs
- package.json
- mumina-client-core/src/lib.rs
- mumina-server/src/main.rs
- types.ts
- settings.rs
- Mumina Architecture
- AGENTS.md — Mumina Engineering & Shipping Guide
- tauri.conf.json
- compilerOptions
- src-tauri/src/main.rs
- StreamKind
- mumina-client-core
- default.json
- manifest.json

## God Nodes (most connected - your core abstractions)
1. `CryptoError` - 17 edges
2. `ControlMessage` - 17 edges
3. `compilerOptions` - 16 edges
4. `ClientEngine` - 13 edges
5. `ClientError` - 13 edges
6. `ServerError` - 12 edges
7. `Mumina Architecture` - 12 edges
8. `IdentityKeypair` - 11 edges
9. `ProtocolError` - 10 edges
10. `ClientSettings` - 10 edges

## Surprising Connections (you probably didn't know these)
- `list_devices()` --calls--> `list_audio_devices()`  [INFERRED]
  apps/desktop/src-tauri/src/main.rs → crates/mumina-audio/src/lib.rs
- `AppState` --references--> `ClientEngine`  [EXTRACTED]
  apps/desktop/src-tauri/src/main.rs → crates/mumina-client-core/src/lib.rs
- `mumina-desktop` --depends_on--> `mumina-client-core`  [EXTRACTED]
  apps/desktop/src-tauri/Cargo.toml → crates/mumina-client-core/Cargo.toml
- `init_data_dir()` --calls--> `hash_password()`  [INFERRED]
  crates/mumina-server/src/main.rs → crates/mumina-crypto/src/lib.rs
- `main()` --calls--> `hash_password()`  [INFERRED]
  crates/mumina-server/src/main.rs → crates/mumina-crypto/src/lib.rs

## Import Cycles
- None detected.

## Communities (19 total, 1 thin omitted)

### Community 0 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (25): argon2_password_hash_and_verify(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), CryptoError, DecryptFailed, EncryptFailed, InvalidKey (+17 more)

### Community 1 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (43): ALPN_PROTOCOL, AttachmentMetaDto, ChannelId, ChannelInfo, ChatFrame, FetchHistory, HistoryPage, MessageBroadcast (+35 more)

### Community 2 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (17): cert_fingerprint_sha256(), format_cert_fingerprint(), build_server_config(), build_tofu_client_config(), cert_gen_and_quic_configs_build(), DEFAULT_PORT, default_transport_config(), generate_self_signed_cert() (+9 more)

### Community 3 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (19): AudioDeviceInfo, AudioDeviceInventory, AudioError, Denoiser, DeviceError, InvalidFrameLength, bypass_denoiser_validates_frame_size(), BypassDenoiser (+11 more)

### Community 4 - "package.json"
Cohesion: 0.08
Nodes (27): dependencies, react@^19.0.0, react-dom@^19.0.0, @tauri-apps/api@^2.2.0, devDependencies, @types/react@^19.0.0, @types/react-dom@^19.0.0, typescript@^5.7.3 (+19 more)

### Community 5 - "mumina-client-core/src/lib.rs"
Cohesion: 0.10
Nodes (13): ClientBootstrapState, ClientEngine, ClientError, Crypto, Io, MissingConfigDir, TomlDecode, TomlEncode (+5 more)

### Community 6 - "mumina-server/src/main.rs"
Cohesion: 0.10
Nodes (15): Cli, Command, HashPassword, Init, Run, init_data_dir(), main(), server_config_toml_round_trip() (+7 more)

### Community 7 - "types.ts"
Cohesion: 0.16
Nodes (22): App(), SAMPLE_CHANNELS, browserPreviewSettings, FALLBACK_SETTINGS, getBootstrapState(), isTauriRuntime(), listAudioDevices(), updateSettings() (+14 more)

### Community 8 - "settings.rs"
Cohesion: 0.10
Nodes (17): ClientSettings, DenoiserBackend, Bypass, DpdfNet, LinuxHotkeyMode, Auto, Evdev, WaylandPortal (+9 more)

### Community 9 - "Mumina Architecture"
Cohesion: 0.08
Nodes (24): 10. Codebase Intelligence: Graphify vs. Alternatives, 11. Vertical-Slice Shipping Roadmap, 1. Design Principles & Explicit Non-Goals, 2. Technology Stack, 3. Repository & Workspace Layout, 4.1 Single-Port QUIC Transport, 4.2 Voice Datagrams (Unreliable, Low-Latency), 4.3 Reliable Multiplexed Streams (+16 more)

### Community 10 - "AGENTS.md — Mumina Engineering & Shipping Guide"
Cohesion: 0.10
Nodes (19): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+11 more)

### Community 11 - "tauri.conf.json"
Cohesion: 0.11
Nodes (17): app, security, windows, build, beforeBuildCommand, beforeDevCommand, devUrl, frontendDist (+9 more)

### Community 12 - "compilerOptions"
Cohesion: 0.11
Nodes (17): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+9 more)

### Community 13 - "src-tauri/src/main.rs"
Cohesion: 0.29
Nodes (5): AppState, get_bootstrap_state(), get_settings(), list_devices(), update_settings()

### Community 14 - "StreamKind"
Cohesion: 0.22
Nodes (7): UnknownStreamKind, StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 15 - "mumina-client-core"
Cohesion: 0.52
Nodes (7): mumina-audio, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server

### Community 16 - "default.json"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 17 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

## Knowledge Gaps
- **58 isolated node(s):** `DecryptFailed`, `EncryptFailed`, `InvalidSignature`, `Io`, `FetchHistory` (+53 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 224 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `ClientEngine` connect `mumina-client-core/src/lib.rs` to `mumina-crypto/src/lib.rs`, `mumina-audio/src/lib.rs`, `src-tauri/src/main.rs`?**
  _High betweenness centrality (0.031) - this node is a cross-community bridge._
- **What connects `DecryptFailed`, `EncryptFailed`, `InvalidSignature` to the rest of the system?**
  _58 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05819209039548023 - nodes in this community are weakly interconnected._
- **Why does `IdentityKeypair` connect `mumina-crypto/src/lib.rs` to `mumina-client-core/src/lib.rs`?**
  _High betweenness centrality (0.030) - this node is a cross-community bridge._
- **Should `mumina-protocol/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05565638233514821 - nodes in this community are weakly interconnected._
- **Should `mumina-net/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08019323671497584 - nodes in this community are weakly interconnected._
- **Should `mumina-audio/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06906906906906907 - nodes in this community are weakly interconnected._