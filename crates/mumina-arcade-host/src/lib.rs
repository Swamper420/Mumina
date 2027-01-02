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

use std::fs;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use sha2::{Digest, Sha256};
use thiserror::Error;
use wasmtime::{Config, Engine, EngineWeak};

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
    #[error(
        "the system doesn't allow Mumina to run games. On a server with systemd, set \
         MemoryDenyWriteExecute=no for mumina-server.service"
    )]
    Forbidden,
    #[error("the game took too long to answer")]
    TooSlow,
    #[error("the game needs too much memory")]
    OutOfMemory,
    #[error("the game crashed: {0}")]
    Crashed(String),
}

/// The engine every running game of this process shares, with its clock running. Once the last
/// [`Module`] and [`Sandbox`] are dropped, the engine and its clock thread go away too.
fn engine() -> Result<Engine, SandboxError> {
    static ENGINE: Mutex<Option<EngineWeak>> = Mutex::new(None);
    let mut current = ENGINE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(engine) = current.as_ref().and_then(EngineWeak::upgrade) {
        return Ok(engine);
    }
    let mut config = Config::new();
    config.epoch_interruption(true);
    // Android's own runtime handles the signals that would otherwise catch bad memory
    // accesses, so there the compiled code checks each one itself.
    if cfg!(target_os = "android") {
        config.signals_based_traps(false);
        config.memory_reservation(0);
        config.memory_guard_size(0);
    }
    let engine = Engine::new(&config).map_err(|e| SandboxError::Engine(format!("{e:#}")))?;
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
        .map_err(|e| SandboxError::Engine(e.to_string()))?;
    *current = Some(engine.weak());
    Ok(engine)
}

const CHECKSUM: usize = 32;

/// Says which game the code belongs to, and that the disk didn't damage it.
fn checksum(wasm: &[u8], code: &[u8]) -> [u8; CHECKSUM] {
    let game = Sha256::digest(wasm);
    Sha256::new()
        .chain_update(game)
        .chain_update(code)
        .finalize()
        .into()
}

fn load_kept(engine: &Engine, wasm: &[u8], kept: &Path) -> Option<wasmtime::Module> {
    let bytes = fs::read(kept).ok()?;
    let (sum, code) = bytes.split_first_chunk::<CHECKSUM>()?;
    if *sum != checksum(wasm, code) {
        return None;
    }
    // SAFETY: `compile_kept` wrote this file from a compiled module, and the checksum says that
    // it is whole. Wasmtime itself refuses code of another version or processor.
    #[allow(unsafe_code)]
    unsafe {
        wasmtime::Module::deserialize(engine, code).ok()
    }
}

/// Hardened systems refuse to run code that a program made itself, whichever game it is.
fn module_error(e: &wasmtime::Error) -> SandboxError {
    let e = format!("{e:#}");
    if e.contains("make memory executable") {
        SandboxError::Forbidden
    } else {
        SandboxError::Module(e)
    }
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
        let engine = engine()?;
        wasmtime::Module::from_binary(&engine, wasm)
            .map(Self)
            .map_err(|e| module_error(&e))
    }

    /// Like [`compile`](Self::compile), but quick from the second time on: the machine code stays
    /// in the file `kept`. Whoever can change that file can change what this program does, so it
    /// belongs next to the program's own data, where games can't write.
    ///
    /// # Errors
    /// See [`compile`](Self::compile).
    pub fn compile_kept(wasm: &[u8], kept: &Path) -> Result<Self, SandboxError> {
        let engine = engine()?;
        if let Some(module) = load_kept(&engine, wasm, kept) {
            return Ok(Self(module));
        }
        let module = Self::compile(wasm)?;
        // Without the file it only takes as long again.
        if let Ok(code) = module.0.serialize() {
            let staged = kept.with_extension("new");
            let bytes = [&checksum(wasm, &code)[..], &code].concat();
            let _ = fs::write(&staged, bytes).and_then(|()| fs::rename(&staged, kept));
        }
        Ok(module)
    }

    /// Whether it draws with the graphics card, if there is one.
    #[must_use]
    pub fn uses_gpu(&self) -> bool {
        let mut imports = self.0.imports();
        imports.any(|i| i.module() == mumina_arcade::abi::MODULE && i.name() == "gpu")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_code_is_only_used_when_it_is_whole_and_of_the_same_game() {
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("code");
        let game = wat::parse_str("(module (func (export \"a\")))").unwrap();
        let other = wat::parse_str("(module (func (export \"b\")))").unwrap();
        let load = |wasm| load_kept(&engine().unwrap(), wasm, &kept);
        assert!(load(&game).is_none());
        Module::compile_kept(&game, &kept).unwrap();
        assert!(load(&game).is_some());
        assert!(load(&other).is_none());
        let mut bytes = fs::read(&kept).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(&kept, bytes).unwrap();
        assert!(load(&game).is_none());
        // It is made again then.
        Module::compile_kept(&game, &kept).unwrap();
        assert!(load(&game).is_some());
    }

    #[test]
    fn engine_is_shared_while_used_and_recreated_after_drop() {
        let wasm = wat::parse_str("(module (func (export \"a\")))").unwrap();
        let first = Module::compile(&wasm).unwrap();
        let second = Module::compile(&wasm).unwrap();
        assert!(Engine::same(first.0.engine(), second.0.engine()));
        drop(first);
        drop(second);
        let fresh = Module::compile(&wasm).unwrap();
        assert!(!fresh.uses_gpu());
    }
}
