//! Built without FFmpeg headers: conversion reports itself unavailable.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use super::{Encoder, Plan};
use crate::VideoError;

fn unavailable() -> VideoError {
    VideoError::CodecUnavailable("this build has no FFmpeg support".into())
}

pub(super) fn try_encoder(_: Encoder, _: u32, _: u32) -> Result<(), VideoError> {
    Err(unavailable())
}

pub(super) fn run(
    _: &Path,
    output: &Path,
    _: &Plan,
    _: Option<Encoder>,
    _: bool,
    cancel: &AtomicBool,
    _: &mut dyn FnMut(f32),
) -> Result<u64, VideoError> {
    let _ = (super::cancelled(cancel), super::create(output));
    Err(unavailable())
}
