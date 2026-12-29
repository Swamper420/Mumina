//! Lets the threads that feed the sound device go before the rest of the app, and keeps
//! Windows timers at 1 ms resolution while audio is live so `recv_timeout` wakes on time.
//!
//! On Linux thread priority raising does nothing: unprivileged processes cannot raise priority.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Urgency {
    /// The thread that the device calls back on.
    Callback,
    /// Decodes, encodes, transmits, or mixes real-time voice.
    Mixer,
}

/// Raise the calling OS thread for real-time voice TX/RX work (Windows and Android).
pub fn raise_voice_thread() {
    raise(Urgency::Mixer);
}

/// Keeps the OS timer resolution at 1 ms on Windows for the lifetime of an active audio engine,
/// allowing `mpsc::Receiver::recv_timeout` to wake immediately on incoming voice packets and
/// still hit 5 ms mix deadlines accurately. No-op on other platforms.
pub(crate) struct TimerResolutionGuard {
    #[cfg(windows)]
    active: bool,
}

impl TimerResolutionGuard {
    pub(crate) fn acquire() -> Self {
        #[cfg(windows)]
        {
            // Justification: FFI to winmm timeBeginPeriod, which has no safe wrapper in std.
            #[allow(unsafe_code)]
            #[link(name = "winmm")]
            unsafe extern "system" {
                fn timeBeginPeriod(uPeriod: u32) -> u32;
            }
            // Justification: plain constant 1 ms period; matched by `timeEndPeriod(1)` on drop.
            #[allow(unsafe_code)]
            let res = unsafe { timeBeginPeriod(1) };
            Self { active: res == 0 }
        }
        #[cfg(not(windows))]
        {
            Self {}
        }
    }
}

#[cfg(windows)]
impl Drop for TimerResolutionGuard {
    fn drop(&mut self) {
        if self.active {
            // Justification: FFI to winmm timeEndPeriod paired with timeBeginPeriod(1).
            #[allow(unsafe_code)]
            #[link(name = "winmm")]
            unsafe extern "system" {
                fn timeEndPeriod(uPeriod: u32) -> u32;
            }
            // Justification: matches the single `timeBeginPeriod(1)` call in `acquire`.
            #[allow(unsafe_code)]
            unsafe {
                timeEndPeriod(1);
            }
        }
    }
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

#[cfg(target_os = "linux")]
pub(crate) fn raise(urgency: Urgency) {
    // Justification: FFI to glibc `setpriority` (same pattern as Android above; zero extra deps).
    // Succeeds on systems with `RLIMIT_NICE` (PipeWire/audio group/systemd) and safely no-ops
    // when unprivileged.
    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn setpriority(which: i32, who: u32, priority: i32) -> i32;
    }
    const PRIO_PROCESS: i32 = 0;
    let nice = match urgency {
        Urgency::Callback => -15,
        Urgency::Mixer => -10,
    };
    // Justification: plain integers; `who = 0` targets only the calling Linux thread.
    #[allow(unsafe_code)]
    unsafe {
        setpriority(PRIO_PROCESS, 0, nice);
    }
}

#[cfg(not(any(windows, target_os = "android", target_os = "linux")))]
pub(crate) fn raise(_urgency: Urgency) {}
