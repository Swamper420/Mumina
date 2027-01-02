//! How much a game may use.

use std::time::Duration;

use wasmtime::ResourceLimiter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub memory_bytes: usize,
    /// For its first event, which may set up a lot.
    pub start: Duration,
    /// For every other event.
    pub event: Duration,
}

impl Limits {
    pub const SERVER: Self = Self {
        memory_bytes: 256 * 1024 * 1024,
        start: Duration::from_secs(10),
        event: Duration::from_secs(1),
    };
    pub const CLIENT: Self = Self {
        memory_bytes: 1024 * 1024 * 1024,
        start: Duration::from_secs(20),
        event: Duration::from_secs(5),
    };
}

pub(crate) struct Limiter {
    pub(crate) memory_bytes: usize,
    pub(crate) refused: bool,
}

impl ResourceLimiter for Limiter {
    fn memory_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let fits = desired <= self.memory_bytes;
        self.refused |= !fits;
        Ok(fits)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let bytes_fit = desired
            .checked_mul(8)
            .is_some_and(|bytes| bytes <= self.memory_bytes);
        let fits = desired <= 100_000 && bytes_fit;
        self.refused |= !fits;
        Ok(fits)
    }

    fn memories(&self) -> usize {
        1
    }

    fn tables(&self) -> usize {
        16
    }
}
