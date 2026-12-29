//! Lets the threads that feed the sound device go before the rest of the app.
//!
//! On Linux this does nothing: programs may not raise their own priority there.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Urgency {
    /// The thread that the device calls back on.
    Callback,
    /// Decodes and mixes what the callbacks play.
    Mixer,
}

/// Raise the current thread. If the system refuses, sound still works, just with less headroom.
#[cfg(windows)]
pub(crate) fn raise(urgency: Urgency) {
    use std::ffi::c_void;

    // Justification: FFI to kernel32, which has no safe wrapper in std.
    #[allow(unsafe_code)]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
    }
    const THREAD_PRIORITY_HIGHEST: i32 = 2;
    const THREAD_PRIORITY_TIME_CRITICAL: i32 = 15;

    let priority = match urgency {
        Urgency::Callback => THREAD_PRIORITY_TIME_CRITICAL,
        Urgency::Mixer => THREAD_PRIORITY_HIGHEST,
    };
    // Justification: the handle is a constant that always means the calling thread.
    #[allow(unsafe_code)]
    unsafe {
        SetThreadPriority(GetCurrentThread(), priority);
    }
}

#[cfg(target_os = "android")]
pub(crate) fn raise(urgency: Urgency) {
    // Justification: FFI to bionic, which has no safe wrapper in std.
    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn setpriority(which: i32, who: u32, priority: i32) -> i32;
    }
    const PRIO_PROCESS: i32 = 0;
    /// `Process.THREAD_PRIORITY_AUDIO`.
    const THREAD_PRIORITY_AUDIO: i32 = -16;

    // Android already runs the callbacks at audio priority.
    if urgency == Urgency::Mixer {
        // Justification: plain integers. 0 means the calling thread.
        #[allow(unsafe_code)]
        unsafe {
            setpriority(PRIO_PROCESS, 0, THREAD_PRIORITY_AUDIO);
        }
    }
}

#[cfg(not(any(windows, target_os = "android")))]
pub(crate) fn raise(_urgency: Urgency) {}
