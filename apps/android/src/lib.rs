//! Android entry point: `android-activity` calls [`android_main`] on the native thread of
//! `MuminaActivity`. The whole client is `mumina_desktop`; on other targets this crate is empty.

#![cfg(target_os = "android")]

/// Run the Mumina client for the lifetime of the activity.
// Justification: `android-activity` resolves the entry point by its unmangled symbol name.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    mumina_desktop::run_android(app);
}
