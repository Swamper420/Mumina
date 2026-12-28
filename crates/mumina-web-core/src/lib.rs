//! WebAssembly core for the self-hosted Mumina Web / iOS PWA client (ADR 0017).
//!
//! Reuses `mumina-protocol`, `mumina-crypto`, and the pure-Rust DSP primitives from
//! `mumina-audio` (`JitterBuffer`, `VoiceNormalizer`, `VadGate`, `BypassDenoiser`) with zero
//! C/native dependencies so it compiles cleanly to `wasm32-unknown-unknown` via `scripts/build-web.sh`.

pub mod codec;
pub mod identity;
pub mod voice;

pub use codec::*;
pub use identity::*;
pub use voice::*;
