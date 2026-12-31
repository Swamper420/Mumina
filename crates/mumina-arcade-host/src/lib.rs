//! The sandbox that arcade games run in.
//!
//! A [`Module`] is a compiled half of a game and a [`Sandbox`] one running copy of it. Nothing in
//! here knows about servers, windows or sound: whoever runs a game answers its calls through a
//! [`Host`].
//!
//! A game can't reach files, the network or other programs, because those functions don't exist
//! for it. It gets a limited amount of memory, and an event that takes too long ends it.

mod limits;
mod sandbox;
mod wasi;

use std::sync::OnceLock;
use std::time::Duration;

use thiserror::Error;
use wasmtime::{Config, Engine};

pub use limits::Limits;
pub use sandbox::{Host, Picture, Sandbox};

/// How often running games are checked for having taken too long.
const EPOCH: Duration = Duration::from_millis(50);

#[derive(Debug, Error)]
pub enum SandboxError {
    #[error("this game can't run on this device: {0}")]
    Engine(String),
    #[error("the game doesn't fit this Mumina: {0}")]
    Module(String),
    #[error("the game took too long to answer")]
    TooSlow,
    #[error("the game needs too much memory")]
    OutOfMemory,
    #[error("the game crashed: {0}")]
    Crashed(String),
}

/// The engine every game of this process shares, with its clock running.
fn engine() -> Result<&'static Engine, SandboxError> {
    static ENGINE: OnceLock<Result<Engine, String>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            let mut config = Config::new();
            config.epoch_interruption(true);
            // Android's own runtime handles the signals that would otherwise catch bad memory
            // accesses, so there the compiled code checks each one itself.
            if cfg!(target_os = "android") {
                config.signals_based_traps(false);
                config.memory_reservation(0);
                config.memory_guard_size(0);
            }
            let engine = Engine::new(&config).map_err(|e| format!("{e:#}"))?;
            let clock = engine.weak();
            std::thread::Builder::new()
                .name("arcade-clock".into())
                .spawn(move || {
                    while let Some(engine) = clock.upgrade() {
                        engine.increment_epoch();
                        drop(engine);
                        std::thread::sleep(EPOCH);
                    }
                })
                .map_err(|e| e.to_string())?;
            Ok(engine)
        })
        .as_ref()
        .map_err(|e| SandboxError::Engine(e.clone()))
}

/// A compiled half of a game. Clones are cheap.
#[derive(Clone)]
pub struct Module(wasmtime::Module);

impl Module {
    /// Compile `wasm`. Takes up to a few seconds and all processor cores, so do it once.
    ///
    /// # Errors
    /// It is not WebAssembly this Mumina can run.
    pub fn compile(wasm: &[u8]) -> Result<Self, SandboxError> {
        wasmtime::Module::from_binary(engine()?, wasm)
            .map(Self)
            .map_err(|e| SandboxError::Module(format!("{e:#}")))
    }

    /// Whether it draws with the graphics card, if there is one.
    #[must_use]
    pub fn uses_gpu(&self) -> bool {
        let mut imports = self.0.imports();
        imports.any(|i| i.module() == mumina_arcade::abi::MODULE && i.name() == "gpu")
    }
}
