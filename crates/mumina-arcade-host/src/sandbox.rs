//! One running copy of half a game.

use std::time::{Duration, Instant};

use mumina_arcade::abi::{MAX_PICTURE_SIDE, MODULE, Reply};
use wasmtime::{Caller, Engine, Extern, Linker, Memory, Store, Trap, TypedFunc, UpdateDeadline};

use crate::limits::{Limiter, Limits};
use crate::{EPOCH, Module, SandboxError, wasi};

/// Longest call from a game: a saved value and some room for its key.
const MAX_CALL_BYTES: usize = mumina_arcade::abi::MAX_VALUE_BYTES + 64 * 1024;
/// Most GPU command bytes in a single call.
const MAX_GPU_BYTES: usize = 4 * 1024 * 1024;
/// Most sound a game may queue at once: ten seconds.
const MAX_AUDIO_FRAMES: usize = 480_000;

/// A picture a game wants to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picture<'a> {
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes of RGBA.
    pub rgba: &'a [u8],
}

/// Answers a game's calls.
pub trait Host: Send + 'static {
    /// A `ServerCall` or `ClientCall` in CBOR. It may hold anything.
    fn call(&mut self, call: &[u8]) -> Reply;

    fn present(&mut self, picture: Picture<'_>) {
        let _ = picture;
    }

    /// Run graphics commands. A mistake in them ends the game.
    ///
    /// # Errors
    /// What is wrong with them.
    fn gpu(&mut self, commands: &[u8]) -> Result<(), String> {
        let _ = commands;
        Err("there is no graphics card".into())
    }

    /// Queue interleaved stereo sound. Returns how many frames wait to be heard.
    fn audio(&mut self, stereo: &[f32]) -> usize {
        let _ = stereo;
        0
    }

    /// A line of the game's log.
    fn log(&mut self, line: &str);
}

pub(crate) struct State {
    host: Box<dyn Host>,
    pub(crate) limiter: Limiter,
    reply: Vec<u8>,
    pub(crate) log: Vec<u8>,
    pub(crate) started: Instant,
    /// Reused for sound, which has to be copied out of the game's memory to be aligned.
    sound: Vec<f32>,
}

impl State {
    pub(crate) fn log_line(&mut self, line: &str) {
        self.host.log(line);
    }
}

pub struct Sandbox {
    store: Store<State>,
    memory: Memory,
    alloc: TypedFunc<u32, u32>,
    event: TypedFunc<(u32, u32), i32>,
    limits: Limits,
    /// The next event is its first.
    fresh: bool,
    /// It crashed. Its memory may be in any state, so it never runs again.
    dead: bool,
}

/// The game's memory, and what the host keeps for it.
pub(crate) fn memory_and_state<'a>(
    caller: &'a mut Caller<'_, State>,
) -> wasmtime::Result<(&'a mut [u8], &'a mut State)> {
    let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
        return Err(wasmtime::Error::msg("the game exports no memory"));
    };
    Ok(memory.data_and_store_mut(caller))
}

/// `len` bytes at `ptr` in the game's memory.
pub(crate) fn slice(memory: &[u8], ptr: u32, len: usize) -> wasmtime::Result<&[u8]> {
    let start = ptr as usize;
    start
        .checked_add(len)
        .and_then(|end| memory.get(start..end))
        .ok_or_else(|| wasmtime::Error::msg("the game pointed outside its memory"))
}

pub(crate) fn write(memory: &mut [u8], ptr: u32, bytes: &[u8]) -> wasmtime::Result<()> {
    let start = ptr as usize;
    start
        .checked_add(bytes.len())
        .and_then(|end| memory.get_mut(start..end))
        .ok_or_else(|| wasmtime::Error::msg("the game pointed outside its memory"))?
        .copy_from_slice(bytes);
    Ok(())
}

fn linker(engine: &Engine) -> wasmtime::Result<Linker<State>> {
    let mut linker = Linker::new(engine);
    linker.func_wrap(
        MODULE,
        "call",
        |mut caller: Caller<'_, State>, ptr: u32, len: u32| -> wasmtime::Result<u32> {
            if len as usize > MAX_CALL_BYTES {
                return Err(wasmtime::Error::msg(
                    "the game made a call that is too long",
                ));
            }
            let (memory, state) = memory_and_state(&mut caller)?;
            let call = slice(memory, ptr, len as usize)?;
            state.reply = mumina_arcade::encode(&state.host.call(call));
            u32::try_from(state.reply.len()).map_err(wasmtime::Error::from)
        },
    )?;
    linker.func_wrap(
        MODULE,
        "reply",
        |mut caller: Caller<'_, State>, ptr: u32| -> wasmtime::Result<()> {
            let (memory, state) = memory_and_state(&mut caller)?;
            write(memory, ptr, &std::mem::take(&mut state.reply))
        },
    )?;
    linker.func_wrap(
        MODULE,
        "present",
        |mut caller: Caller<'_, State>, ptr: u32, width: u32, height: u32| {
            if !(1..=MAX_PICTURE_SIDE).contains(&width) || !(1..=MAX_PICTURE_SIDE).contains(&height)
            {
                return Err(wasmtime::Error::msg("the game's picture has an odd size"));
            }
            let (memory, state) = memory_and_state(&mut caller)?;
            let rgba = slice(memory, ptr, width as usize * height as usize * 4)?;
            state.host.present(Picture {
                width,
                height,
                rgba,
            });
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        "gpu",
        |mut caller: Caller<'_, State>, ptr: u32, len: u32| -> wasmtime::Result<()> {
            if len as usize > MAX_GPU_BYTES {
                return Err(wasmtime::Error::msg(
                    "the game sent too many graphics commands at once",
                ));
            }
            let (memory, state) = memory_and_state(&mut caller)?;
            let commands = slice(memory, ptr, len as usize)?;
            state.host.gpu(commands).map_err(wasmtime::Error::msg)
        },
    )?;
    linker.func_wrap(
        MODULE,
        "audio",
        |mut caller: Caller<'_, State>, ptr: u32, frames: u32| -> wasmtime::Result<u32> {
            let frames = (frames as usize).min(MAX_AUDIO_FRAMES);
            let (memory, state) = memory_and_state(&mut caller)?;
            let bytes = slice(memory, ptr, frames * 8)?;
            state.sound.clear();
            // Whatever a game sends, nothing louder than full scale reaches the speakers.
            state.sound.extend(bytes.as_chunks::<4>().0.iter().map(|s| {
                let sample = f32::from_le_bytes(*s);
                if sample.is_finite() {
                    sample.clamp(-1., 1.)
                } else {
                    0.
                }
            }));
            let queued = state.host.audio(&state.sound);
            Ok(u32::try_from(queued).unwrap_or(u32::MAX))
        },
    )?;
    wasi::link(&mut linker)?;
    Ok(linker)
}

fn epochs(time: Duration) -> u64 {
    // One more, because the current one is already partly over.
    u64::try_from(time.as_millis() / EPOCH.as_millis()).unwrap_or(u64::MAX / 2) + 1
}

impl Sandbox {
    /// Start a copy of `module`. It hasn't seen any event yet.
    ///
    /// # Errors
    /// The module asks for something a game can't have, or fails at once.
    pub fn new(module: &Module, limits: Limits, host: impl Host) -> Result<Self, SandboxError> {
        let engine = module.0.engine();
        let state = State {
            host: Box::new(host),
            limiter: Limiter {
                memory_bytes: limits.memory_bytes,
                refused: false,
            },
            reply: Vec::new(),
            log: Vec::new(),
            started: Instant::now(),
            sound: Vec::new(),
        };
        let mut store = Store::new(engine, state);
        store.limiter(|state| &mut state.limiter);
        store.epoch_deadline_callback(|_| Ok(UpdateDeadline::Interrupt));
        store.set_epoch_deadline(epochs(limits.start));
        let unfit = |e: wasmtime::Error| SandboxError::Module(format!("{e:#}"));
        let linker = linker(engine).map_err(unfit)?;
        let instance = linker.instantiate(&mut store, &module.0).map_err(unfit)?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| SandboxError::Module("it exports no memory".into()))?;
        let alloc = instance
            .get_typed_func(&mut store, "arcade_alloc")
            .map_err(unfit)?;
        let event = instance
            .get_typed_func(&mut store, "arcade_event")
            .map_err(unfit)?;
        let mut sandbox = Self {
            store,
            memory,
            alloc,
            event,
            limits,
            fresh: true,
            dead: false,
        };
        // What a WASI library runs before anything else.
        if let Ok(init) = instance.get_typed_func::<(), ()>(&mut sandbox.store, "_initialize") {
            let done = init.call(&mut sandbox.store, ());
            sandbox.outcome(done)?;
        }
        Ok(sandbox)
    }

    /// Hand over an event in CBOR. Returns what `arcade_event` did.
    ///
    /// # Errors
    /// The game crashed, took too long or needs too much memory. It is over then.
    pub fn event(&mut self, event: &[u8]) -> Result<i32, SandboxError> {
        if self.dead {
            return Err(SandboxError::Crashed("it already stopped".into()));
        }
        let time = if std::mem::take(&mut self.fresh) {
            self.limits.start
        } else {
            self.limits.event
        };
        self.store.set_epoch_deadline(epochs(time));
        let handled = self.deliver(event);
        self.outcome(handled)
    }

    fn deliver(&mut self, event: &[u8]) -> wasmtime::Result<i32> {
        let len = u32::try_from(event.len())?;
        let ptr = self.alloc.call(&mut self.store, len)?;
        write(self.memory.data_mut(&mut self.store), ptr, event)?;
        self.event.call(&mut self.store, (ptr, len))
    }

    fn outcome<T>(&mut self, result: wasmtime::Result<T>) -> Result<T, SandboxError> {
        result.map_err(|error| {
            self.dead = true;
            wasi::flush_log(self.store.data_mut());
            if matches!(error.downcast_ref::<Trap>(), Some(Trap::Interrupt)) {
                SandboxError::TooSlow
            } else if self.store.data().limiter.refused {
                SandboxError::OutOfMemory
            } else {
                // The trap itself, not the backtrace around it.
                SandboxError::Crashed(error.root_cause().to_string())
            }
        })
    }
}
