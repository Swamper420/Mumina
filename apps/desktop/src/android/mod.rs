//! Android platform glue: app directories, runtime permissions, the system file picker, opening
//! links and files, notifications, focus tracking and the voice foreground service.
//!
//! Everything goes through `MuminaActivity` (`apps/android/java/`), a small `NativeActivity`
//! subclass: Rust calls its instance methods over JNI (instance calls resolve through the
//! activity's own class loader, so they work from any thread), and it calls back into the
//! natives registered in [`init`].

mod camera;
mod codecs;
mod jvm;
mod motion;
mod screen;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::Mutex;

use jni::objects::JValue;
use jni::{jni_sig, jni_str};
use mumina_client_core::ClientSnapshot;
use slint::ComponentHandle;
use slint::android::AndroidApp;

use crate::app::MainPresenter;

/// What the voice foreground service currently shows (`None`: not running).
static VOICE: Mutex<Option<String>> = Mutex::new(None);

/// Waiting file-picker request (only one picker is ever open).
static PICK: Mutex<Option<tokio::sync::oneshot::Sender<Vec<PathBuf>>>> = Mutex::new(None);

thread_local! {
    /// The running app, for callbacks the activity delivers on the UI thread.
    static APP: RefCell<Weak<MainPresenter>> = const { RefCell::new(Weak::new()) };
}

/// Point HOME/XDG directories at the app's private storage (so `directories` finds the config,
/// data and cache dirs) and the public Download/Pictures folders, register the activity's
/// native callbacks, and ask for the runtime permissions voice needs.
///
/// Runs first thing in `android_main`, before any other thread exists.
pub fn init(app: &AndroidApp) {
    let internal = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp/mumina"));
    let external = app.external_data_path();
    let config = internal.join("config");
    let data = internal.join("data");
    let cache = internal.join("cache");
    for dir in [&config, &data, &cache] {
        let _ = std::fs::create_dir_all(dir);
    }
    // SAFETY: called at the top of `android_main`, before the Tokio runtime, the audio threads
    // or anything else that could read the environment concurrently has been started.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("HOME", &internal);
        std::env::set_var("XDG_CONFIG_HOME", &config);
        std::env::set_var("XDG_DATA_HOME", &data);
        std::env::set_var("XDG_CACHE_HOME", &cache);
        std::env::set_var("TMPDIR", &cache);
    }

    jvm::set_activity(app.vm_as_ptr(), app.activity_as_ptr());
    mumina_client_core::phone_camera::install(&camera::Bridge);
    mumina_client_core::mediacodec::install(&codecs::Bridge);
    mumina_client_core::android_screen::install(&screen::Bridge);
    mumina_client_core::android_audio::install(&screen::Bridge);
    if let Err(e) = jvm::register_natives() {
        eprintln!("mumina: cannot register the activity callbacks: {e}");
    }
    let downloads = jvm::public_dir("Download")
        .map(|d| d.join("Mumina"))
        .filter(|d| std::fs::create_dir_all(d).is_ok())
        .or_else(|| external.as_ref().map(|e| e.join("Download")));
    let pictures = jvm::public_dir("Pictures")
        .map(|d| d.join("Mumina"))
        .filter(|d| std::fs::create_dir_all(d).is_ok())
        .or_else(|| downloads.clone());
    write_user_dirs(&config, downloads.as_deref(), pictures.as_deref());

    if let Err(e) = jvm::call_void(jni_str!("requestStartupPermissions"), jni_sig!("()V"), &[]) {
        eprintln!("mumina: cannot request permissions: {e}");
    }
}

/// `directories::UserDirs` reads the Download/Pictures folders from `user-dirs.dirs`.
fn write_user_dirs(config: &Path, downloads: Option<&Path>, pictures: Option<&Path>) {
    let mut text = String::new();
    for (key, dir) in [("DOWNLOAD", downloads), ("PICTURES", pictures)] {
        if let Some(dir) = dir {
            let _ = std::fs::create_dir_all(dir);
            text.push_str(&format!("XDG_{key}_DIR=\"{}\"\n", dir.display()));
        }
    }
    let _ = std::fs::write(config.join("user-dirs.dirs"), text);
}

/// Resource directories bundled in the APK (DPDFNet weights), copied out of the APK assets.
pub fn resource_dirs() -> Vec<PathBuf> {
    jvm::resources_dir().into_iter().collect()
}

/// Remember the app for activity callbacks (focus changes) and start following the voice state.
pub(crate) fn attach(app: &Rc<MainPresenter>) {
    APP.with(|a| *a.borrow_mut() = Rc::downgrade(app));
    motion::keep_flinging(app.ui.window());
    app.store().set_focused(true);
    if let Err(e) = jvm::call_void(jni_str!("nativeReady"), jni_sig!("()V"), &[]) {
        tracing::warn!("cannot receive links and shared files: {e}");
    }
}

/// An invite link opens the Connect dialog; a shared file is always staged in the composer
/// (never auto-uploaded on the Files page); shared text goes into the composer.
fn on_intent(kind: &str, value: String) {
    let Some(app) = APP.with(|a| a.borrow().upgrade()) else {
        return;
    };
    match kind {
        "link" => crate::connect::open_with_address(&app, &value),
        "file" => crate::attach::attach_paths(&app, vec![PathBuf::from(value)]),
        "text" => {
            let store = app.store();
            let draft = store.get_composer();
            let text = if draft.is_empty() {
                value
            } else {
                format!("{draft} {value}")
            };
            store.set_composer(text.into());
        }
        _ => {}
    }
}

/// Called on the UI thread when the activity window gains or loses focus.
fn on_focus_changed(focused: bool) {
    let Some(app) = APP.with(|a| a.borrow().upgrade()) else {
        return;
    };
    app.store().set_focused(focused);
    if focused {
        crate::chat::refresh_days(&app.model.chat);
    } else {
        crate::window::release_ptt(&app);
    }
    #[cfg(feature = "arcade")]
    crate::arcade::focus(&app.model.arcade, focused);
}

/// Called on the UI thread for the system Back gesture/key, whatever has focus.
fn on_back() {
    match APP.with(|a| a.borrow().upgrade()) {
        Some(app) => app.ui.invoke_handle_back(),
        None => move_to_background(),
    }
}

/// Whether there is a camera to take pictures with.
pub fn has_camera() -> bool {
    jvm::call_bool(jni_str!("hasCamera")).unwrap_or(false)
}

/// Open the camera screen and wait for the photo or video. Empty when it was closed.
pub async fn take_picture() -> Vec<PathBuf> {
    ask_for_files(|| jvm::call_void(jni_str!("takePicture"), jni_sig!("()V"), &[])).await
}

/// Show the system document picker and wait for the chosen files (copied into the cache).
/// An empty list means it was cancelled.
pub async fn pick_files(multiple: bool) -> Vec<PathBuf> {
    ask_for_files(|| {
        jvm::call_void(
            jni_str!("pickFiles"),
            jni_sig!("(Z)V"),
            &[JValue::Bool(multiple)],
        )
    })
    .await
}

/// `open` shows a screen whose files arrive in [`on_files_picked`].
async fn ask_for_files(open: impl FnOnce() -> jni::errors::Result<()>) -> Vec<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    if let Ok(mut pending) = PICK.lock() {
        // A newer request replaces an abandoned one; its receiver gets an empty list.
        *pending = Some(tx);
    }
    if let Err(e) = open() {
        tracing::warn!("cannot ask for files: {e}");
        return Vec::new();
    }
    rx.await.unwrap_or_default()
}

fn on_files_picked(paths: Vec<PathBuf>) {
    if let Some(tx) = PICK.lock().ok().and_then(|mut p| p.take()) {
        let _ = tx.send(paths);
    }
}

/// Open a web link in the default browser.
pub fn open_url(url: &str) -> std::io::Result<()> {
    jvm::call_with_string(jni_str!("openUrl"), url).map_err(std::io::Error::other)
}

/// Open a downloaded file (or folder) with whatever app handles its type.
pub fn open_path(path: &Path) -> std::io::Result<()> {
    jvm::call_with_string(jni_str!("openPath"), &path.to_string_lossy())
        .map_err(std::io::Error::other)
}

/// The installed APK, which updates are patched from.
pub fn installed_apk() -> Option<PathBuf> {
    jvm::call_string(jni_str!("getPackageCodePath"), None)
        .ok()
        .flatten()
        .map(PathBuf::from)
}

/// Open the system package installer for a verified update APK.
pub fn install_apk(path: &Path) -> std::io::Result<()> {
    jvm::call_with_string(jni_str!("installApk"), &path.to_string_lossy())
        .map_err(std::io::Error::other)
}

/// Post a chat notification.
pub fn notify(title: &str, body: &str) {
    if let Err(e) = jvm::call_with_strings(jni_str!("notifyMessage"), title, body) {
        tracing::warn!("cannot post a notification: {e}");
    }
}

/// A video fills the phone: hide the status and navigation bars, keep the screen on, and turn it
/// sideways for a wide picture, also while the rotation is locked. Off undoes all of it.
pub fn set_full_view(on: bool, landscape: bool) {
    if let Err(e) = jvm::call_void(
        jni_str!("setFullView"),
        jni_sig!("(ZZ)V"),
        &[JValue::Bool(on), JValue::Bool(landscape)],
    ) {
        tracing::warn!("cannot fill the screen with a video: {e}");
    }
}

/// Send all touches to the running game, or to the app again.
#[cfg(feature = "arcade")]
pub fn catch_touches(on: bool) {
    if let Err(e) = jvm::call_void(
        jni_str!("catchTouches"),
        jni_sig!("(Z)V"),
        &[JValue::Bool(on)],
    ) {
        tracing::warn!("cannot catch the touches for a game: {e}");
    }
}

/// Put a game's picture into the gallery. Not on the UI thread.
#[cfg(feature = "arcade")]
pub fn save_picture(name: &str, png: &[u8]) -> Result<(), String> {
    const FAILED: &str = "The picture could not be saved.";
    match jvm::save_picture(name, png) {
        Ok(true) => Ok(()),
        Ok(false) => Err(FAILED.into()),
        Err(e) => {
            tracing::warn!("cannot save a picture: {e}");
            Err(FAILED.into())
        }
    }
}

/// Send the app to the background (the title bar's minimize button).
pub fn move_to_background() {
    if let Err(e) = jvm::call_void(jni_str!("moveToBackground"), jni_sig!("()V"), &[]) {
        tracing::warn!("cannot move the app to the background: {e}");
    }
}

/// Keep the microphone and network alive while the app is in the background: runs a
/// foreground service (with its ongoing notification) while connected to a voice channel.
pub fn set_voice_active(active: bool, label: &str) {
    if let Err(e) = jvm::call_with_bool_string(jni_str!("setVoiceActive"), active, label) {
        tracing::warn!("cannot update the voice service: {e}");
    }
}

/// Run the foreground service while connected, labelled with the server and voice channel.
pub fn on_snapshot(snap: &ClientSnapshot) {
    let wanted = crate::view::is_connected(snap).then(|| {
        let server = snap
            .server_name
            .clone()
            .unwrap_or_else(|| "server".to_owned());
        match snap
            .current_channel_id
            .and_then(|id| snap.channels.iter().find(|c| c.id == id))
        {
            Some(channel) => format!("In #{} on {server}", channel.name),
            None => format!("Connected to {server}"),
        }
    });
    let Ok(mut current) = VOICE.lock() else {
        return;
    };
    if *current == wanted {
        return;
    }
    set_voice_active(wanted.is_some(), wanted.as_deref().unwrap_or_default());
    *current = wanted;
}
