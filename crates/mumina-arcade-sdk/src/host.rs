//! The way out of the sandbox.

use mumina_arcade::abi::Reply;
use serde::Serialize;

#[cfg(target_family = "wasm")]
#[allow(unsafe_code)] // Imports from the host.
mod raw {
    #[link(wasm_import_module = "mumina_arcade")]
    unsafe extern "C" {
        pub fn call(ptr: *const u8, len: usize) -> usize;
        pub fn reply(ptr: *mut u8);
        pub fn present(ptr: *const u8, width: u32, height: u32);
        pub fn audio(ptr: *const f32, frames: usize) -> u32;
        #[cfg(feature = "gpu")]
        pub fn gpu(ptr: *const u8, len: usize);
    }
}

#[cfg(target_family = "wasm")]
#[allow(unsafe_code)] // The host only reads or writes the bytes it is pointed to.
mod imp {
    use super::raw;

    pub fn call(bytes: &[u8]) -> Vec<u8> {
        // SAFETY: both point to memory of the given size.
        unsafe {
            let mut reply = vec![0; raw::call(bytes.as_ptr(), bytes.len())];
            raw::reply(reply.as_mut_ptr());
            reply
        }
    }

    pub fn present(rgba: &[u8], width: u32, height: u32) {
        // SAFETY: the caller checked that the picture is this large.
        unsafe { raw::present(rgba.as_ptr(), width, height) }
    }

    pub fn audio(stereo: &[f32]) -> u32 {
        // SAFETY: two samples per frame.
        unsafe { raw::audio(stereo.as_ptr(), stereo.len() / 2) }
    }

    #[cfg(feature = "gpu")]
    pub fn gpu(commands: &[u8]) {
        // SAFETY: points to memory of the given size.
        unsafe { raw::gpu(commands.as_ptr(), commands.len()) }
    }
}

#[cfg(not(target_family = "wasm"))]
mod imp {
    pub(crate) use crate::testing::{audio, call, present};

    #[cfg(feature = "gpu")]
    pub fn gpu(_commands: &[u8]) {}
}

pub(crate) use imp::*;

pub(crate) fn ask<C: Serialize>(request: &C) -> Reply {
    let reply = call(&mumina_arcade::encode(request));
    mumina_arcade::decode(&reply)
        .unwrap_or_else(|| Reply::Error("this Mumina answered something unknown".into()))
}

/// Saved values, the same way for both halves.
pub(crate) fn value(reply: Reply) -> Option<Vec<u8>> {
    match reply {
        Reply::Value(value) => value.map(serde_bytes::ByteBuf::into_vec),
        _ => None,
    }
}

pub(crate) fn done(reply: Reply) -> Result<(), String> {
    match reply {
        Reply::Error(e) => Err(e),
        _ => Ok(()),
    }
}

/// All keys, however many calls that takes.
pub(crate) fn all_keys(mut ask: impl FnMut(Option<String>) -> Reply) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    while let Reply::Keys(mut keys) = ask(all.last().cloned()) {
        let more = keys.len() == mumina_arcade::abi::MAX_KEYS;
        all.append(&mut keys);
        if !more {
            break;
        }
    }
    all
}
