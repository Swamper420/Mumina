//! The bit of WASI preview 1 that compilers' standard libraries expect. Games get clocks, random
//! numbers and a log. Everything else says that it isn't there, and no function can reach a file.

use std::time::{SystemTime, UNIX_EPOCH};

use wasmtime::{Caller, Linker};

use crate::sandbox::{State, memory_and_state, slice, write};

const OK: i32 = 0;
const BAD_FD: i32 = 8;
const INVALID: i32 = 28;
const NOT_SUPPORTED: i32 = 58;

/// Longest log line kept.
const MAX_LINE: usize = 2000;
/// Most bytes read per `fd_write` call.
const MAX_LOG_WRITE: usize = 64 * 1024;
/// Most random bytes at once.
const MAX_RANDOM: usize = 64 * 1024;

/// Write what is left of the log.
pub(crate) fn flush_log(state: &mut State) {
    let line = std::mem::take(&mut state.log);
    let line = String::from_utf8_lossy(&line);
    if !line.trim().is_empty() {
        state.log_line(line.trim_end());
    }
}

fn log(state: &mut State, text: &[u8]) {
    for &byte in text {
        if byte == b'\n' {
            flush_log(state);
        } else if state.log.len() < MAX_LINE {
            state.log.push(byte);
        }
    }
}

fn read_u32(memory: &[u8], ptr: u32) -> wasmtime::Result<u32> {
    let bytes = slice(memory, ptr, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn after(ptr: u32, offset: u32) -> wasmtime::Result<u32> {
    ptr.checked_add(offset)
        .ok_or_else(|| wasmtime::Error::msg("the game pointed outside its memory"))
}

pub(crate) fn link(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    const WASI: &str = "wasi_snapshot_preview1";
    linker.func_wrap(
        WASI,
        "clock_time_get",
        |mut caller: Caller<'_, State>, clock: u32, _precision: u64, out: u32| {
            let (memory, state) = memory_and_state(&mut caller)?;
            let nanos = match clock {
                0 => SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos(),
                1 => state.started.elapsed().as_nanos(),
                _ => return Ok(INVALID),
            };
            let nanos = u64::try_from(nanos).unwrap_or(u64::MAX);
            write(memory, out, &nanos.to_le_bytes())?;
            Ok(OK)
        },
    )?;
    linker.func_wrap(
        WASI,
        "clock_res_get",
        |mut caller: Caller<'_, State>, _clock: u32, out: u32| {
            let (memory, _) = memory_and_state(&mut caller)?;
            write(memory, out, &1_000_u64.to_le_bytes())?;
            Ok(OK)
        },
    )?;
    linker.func_wrap(
        WASI,
        "random_get",
        |mut caller: Caller<'_, State>, ptr: u32, len: u32| {
            if len as usize > MAX_RANDOM {
                return Ok(INVALID);
            }
            let mut bytes = vec![0; len as usize];
            getrandom::fill(&mut bytes).map_err(|e| wasmtime::Error::msg(e.to_string()))?;
            let (memory, _) = memory_and_state(&mut caller)?;
            write(memory, ptr, &bytes)?;
            Ok(OK)
        },
    )?;
    linker.func_wrap(
        WASI,
        "fd_write",
        |mut caller: Caller<'_, State>, fd: u32, parts: u32, count: u32, written: u32| {
            if !(fd == 1 || fd == 2) {
                return Ok(BAD_FD);
            }
            let (memory, state) = memory_and_state(&mut caller)?;
            let mut total = 0_u32;
            for i in 0..count.min(64) {
                let part = after(parts, i * 8)?;
                let ptr = read_u32(memory, part)?;
                let len = read_u32(memory, after(part, 4)?)?;
                let remaining = MAX_LOG_WRITE.saturating_sub(total as usize);
                let take = (len as usize).min(remaining);
                log(state, slice(memory, ptr, take)?);
                total = total.saturating_add(len);
                if len as usize >= remaining {
                    break;
                }
            }
            write(memory, written, &total.to_le_bytes())?;
            Ok(OK)
        },
    )?;
    // No arguments and no environment.
    for sizes in ["args_sizes_get", "environ_sizes_get"] {
        linker.func_wrap(
            WASI,
            sizes,
            |mut caller: Caller<'_, State>, count: u32, bytes: u32| {
                let (memory, _) = memory_and_state(&mut caller)?;
                write(memory, count, &0_u32.to_le_bytes())?;
                write(memory, bytes, &0_u32.to_le_bytes())?;
                Ok(OK)
            },
        )?;
    }
    for list in ["args_get", "environ_get"] {
        linker.func_wrap(WASI, list, |_: u32, _: u32| OK)?;
    }
    linker.func_wrap(WASI, "proc_exit", |code: i32| -> wasmtime::Result<()> {
        Err(wasmtime::Error::msg(format!(
            "it stopped itself (code {code})"
        )))
    })?;
    linker.func_wrap(WASI, "sched_yield", || OK)?;
    // Files don't exist.
    linker.func_wrap(WASI, "fd_close", |_: u32| BAD_FD)?;
    linker.func_wrap(WASI, "fd_prestat_get", |_: u32, _: u32| BAD_FD)?;
    linker.func_wrap(WASI, "fd_prestat_dir_name", |_: u32, _: u32, _: u32| BAD_FD)?;
    linker.func_wrap(WASI, "fd_fdstat_get", |_: u32, _: u32| BAD_FD)?;
    linker.func_wrap(WASI, "fd_fdstat_set_flags", |_: u32, _: u32| BAD_FD)?;
    linker.func_wrap(WASI, "fd_filestat_get", |_: u32, _: u32| BAD_FD)?;
    linker.func_wrap(WASI, "fd_read", |_: u32, _: u32, _: u32, _: u32| BAD_FD)?;
    linker.func_wrap(WASI, "fd_seek", |_: u32, _: i64, _: u32, _: u32| BAD_FD)?;
    linker.func_wrap(
        WASI,
        "fd_readdir",
        |_: u32, _: u32, _: u32, _: u64, _: u32| BAD_FD,
    )?;
    linker.func_wrap(
        WASI,
        "path_open",
        |_: u32, _: u32, _: u32, _: u32, _: u32, _: u64, _: u64, _: u32, _: u32| NOT_SUPPORTED,
    )?;
    linker.func_wrap(
        WASI,
        "path_readlink",
        |_: u32, _: u32, _: u32, _: u32, _: u32, _: u32| NOT_SUPPORTED,
    )?;
    linker.func_wrap(
        WASI,
        "path_filestat_get",
        |_: u32, _: u32, _: u32, _: u32, _: u32| NOT_SUPPORTED,
    )?;
    for path in [
        "path_create_directory",
        "path_remove_directory",
        "path_unlink_file",
    ] {
        linker.func_wrap(WASI, path, |_: u32, _: u32, _: u32| NOT_SUPPORTED)?;
    }
    linker.func_wrap(
        WASI,
        "path_rename",
        |_: u32, _: u32, _: u32, _: u32, _: u32, _: u32| NOT_SUPPORTED,
    )?;
    linker.func_wrap(WASI, "poll_oneoff", |_: u32, _: u32, _: u32, _: u32| {
        NOT_SUPPORTED
    })?;
    Ok(())
}
