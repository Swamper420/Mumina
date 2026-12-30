//! Android's codecs answer through binder threads, which an app has and a test program does not.
#![allow(unsafe_code)] // Calls two functions of a system library, found by name.

/// Codecs answer through binder threads. Every app has them, a plain executable doesn't.
pub fn start_binder() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: both functions are part of libbinder_ndk with these signatures.
        unsafe {
            let library = libc::dlopen(c"libbinder_ndk.so".as_ptr(), libc::RTLD_NOW);
            assert!(!library.is_null(), "no libbinder_ndk");
            let find = |name: &std::ffi::CStr| {
                let found = libc::dlsym(library, name.as_ptr());
                assert!(!found.is_null(), "no {name:?}");
                found
            };
            let limit: extern "C" fn(u32) -> bool =
                std::mem::transmute(find(c"ABinderProcess_setThreadPoolMaxThreadCount"));
            let start: extern "C" fn() =
                std::mem::transmute(find(c"ABinderProcess_startThreadPool"));
            limit(4);
            start();
        }
    });
}
