//! Android's thermal status, read through the NDK (Android 11 and newer).
// Justification: calls into libandroid through symbols looked up at run time, because they are
// newer than the oldest Android we run on.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::time::Instant;

use super::codec::symbol;
use super::health::Heat;

/// The status changes over many seconds, and each look is a call into another process.
const REFRESH_MS: u64 = 3_000;

struct Thermal {
    manager: *mut c_void,
    status: unsafe extern "C" fn(*mut c_void) -> i32,
}

// SAFETY: the manager is acquired once, never released, and its functions are thread-safe.
unsafe impl Send for Thermal {}
unsafe impl Sync for Thermal {}

fn thermal() -> Option<&'static Thermal> {
    static THERMAL: OnceLock<Option<Thermal>> = OnceLock::new();
    THERMAL
        .get_or_init(|| {
            let acquire = symbol(c"libandroid.so", c"AThermal_acquireManager")?;
            let status = symbol(c"libandroid.so", c"AThermal_getCurrentThermalStatus")?;
            // SAFETY: both symbols have these signatures since API 30.
            unsafe {
                let acquire = std::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn() -> *mut c_void,
                >(acquire);
                let status = std::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn(*mut c_void) -> i32,
                >(status);
                let manager = acquire();
                (!manager.is_null()).then_some(Thermal { manager, status })
            }
        })
        .as_ref()
}

/// How hot the phone is. `Normal` where Android can't tell.
pub fn heat() -> Heat {
    static STARTED: OnceLock<Instant> = OnceLock::new();
    static NEXT: AtomicU64 = AtomicU64::new(0);
    static LAST: AtomicI32 = AtomicI32::new(0);
    let now = STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64;
    let due = NEXT.load(Ordering::Relaxed);
    if now >= due
        && NEXT
            .compare_exchange(due, now + REFRESH_MS, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        && let Some(t) = thermal()
    {
        // SAFETY: a live manager from `AThermal_acquireManager`.
        LAST.store(unsafe { (t.status)(t.manager) }, Ordering::Relaxed);
    }
    Heat::from_status(LAST.load(Ordering::Relaxed))
}
