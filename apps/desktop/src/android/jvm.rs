//! JNI plumbing for [`super`]: calls into `MuminaActivity` and the natives it calls back.

use std::path::PathBuf;
use std::sync::OnceLock;

use jni::errors::LogErrorAndDefault;
use jni::objects::{JObject, JObjectArray, JString, JValue};
use jni::signature::MethodSignature;
use jni::strings::JNIStr;
use jni::{Env, JavaVM, NativeMethod, jni_sig, jni_str, native_method};
use mumina_client_core::mediacodec;

type JniResult<T> = jni::errors::Result<T>;

/// `JavaVM*` and the `MuminaActivity` instance (`ndk_context` only holds the `Application`).
static HANDLES: OnceLock<(usize, usize)> = OnceLock::new();

/// Remember the VM and activity of `android_main`'s `AndroidApp`.
pub fn set_activity(vm: *mut std::ffi::c_void, activity: *mut std::ffi::c_void) {
    let _ = HANDLES.set((vm as usize, activity as usize));
}

/// Run `f` with a JNI environment attached to this thread and the activity object. Local
/// references made by `f` are freed when it returns.
pub(super) fn with_activity<R>(
    f: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> JniResult<R>,
) -> JniResult<R> {
    let Some(&(vm, activity)) = HANDLES.get() else {
        return Err(jni::errors::Error::NullPtr("activity not set"));
    };
    // SAFETY: the pointer comes from `AndroidApp::vm_as_ptr`: the process's `JavaVM*`.
    #[allow(unsafe_code)]
    let vm = unsafe { JavaVM::from_raw(vm as *mut jni::sys::JavaVM) };
    vm.attach_current_thread_for_scope(|env| {
        let activity = activity as jni::sys::jobject;
        // SAFETY: the pointer comes from `AndroidApp::activity_as_ptr`: the NativeActivity's
        // global reference to its Java object, valid for as long as the activity (and so this
        // Rust code) runs. The cast only borrows it.
        #[allow(unsafe_code)]
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let result = f(env, &activity);
        if env.exception_check() {
            env.exception_describe();
            env.exception_clear();
        }
        result
    })
}

/// Call an activity method returning `void`.
pub fn call_void(
    name: &JNIStr,
    sig: MethodSignature<'_, '_>,
    args: &[JValue<'_>],
) -> JniResult<()> {
    with_activity(|env, activity| env.call_method(activity, name, sig, args).map(|_| ()))
}

pub fn call_with_string(name: &JNIStr, value: &str) -> JniResult<()> {
    with_activity(|env, activity| {
        let s = env.new_string(value)?;
        env.call_method(
            activity,
            name,
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&s)],
        )?;
        Ok(())
    })
}

pub fn call_with_strings(name: &JNIStr, a: &str, b: &str) -> JniResult<()> {
    with_activity(|env, activity| {
        let a = env.new_string(a)?;
        let b = env.new_string(b)?;
        env.call_method(
            activity,
            name,
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&a), JValue::Object(&b)],
        )?;
        Ok(())
    })
}

pub fn call_with_bool_string(name: &JNIStr, flag: bool, value: &str) -> JniResult<()> {
    with_activity(|env, activity| {
        let s = env.new_string(value)?;
        env.call_method(
            activity,
            name,
            jni_sig!("(ZLjava/lang/String;)V"),
            &[JValue::Bool(flag), JValue::Object(&s)],
        )?;
        Ok(())
    })
}

/// `MuminaActivity.savePicture(name, png)`.
#[cfg(feature = "arcade")]
pub(super) fn save_picture(name: &str, png: &[u8]) -> JniResult<bool> {
    with_activity(|env, activity| {
        let name = env.new_string(name)?;
        let png = env.byte_array_from_slice(png)?;
        env.call_method(
            activity,
            jni_str!("savePicture"),
            jni_sig!("(Ljava/lang/String;[B)Z"),
            &[JValue::Object(&name), JValue::Object(&png)],
        )?
        .z()
    })
}

pub(super) fn call_bool(name: &JNIStr) -> JniResult<bool> {
    with_activity(|env, activity| env.call_method(activity, name, jni_sig!("()Z"), &[])?.z())
}

pub(super) fn call_string(name: &JNIStr, arg: Option<&str>) -> JniResult<Option<String>> {
    with_activity(|env, activity| {
        let value = match arg {
            Some(arg) => {
                let s = env.new_string(arg)?;
                env.call_method(
                    activity,
                    name,
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                    &[JValue::Object(&s)],
                )?
            }
            None => env.call_method(activity, name, jni_sig!("()Ljava/lang/String;"), &[])?,
        };
        let obj = value.l()?;
        if obj.is_null() {
            return Ok(None);
        }
        env.cast_local::<JString>(obj)?.try_to_string(env).map(Some)
    })
}

/// A public shared-storage directory (`Environment.DIRECTORY_*` name), if it exists.
pub fn public_dir(kind: &str) -> Option<PathBuf> {
    call_string(jni_str!("publicDir"), Some(kind))
        .ok()
        .flatten()
        .map(PathBuf::from)
}

/// The directory the activity copied the APK's bundled resources (`assets/`) into.
pub fn resources_dir() -> Option<PathBuf> {
    call_string(jni_str!("resourcesDir"), None)
        .ok()
        .flatten()
        .map(PathBuf::from)
}

/// The natives `MuminaActivity` calls back into. The macro checks each signature against the
/// function below that implements it, and logs an error or panic instead of passing it to Java.
const NATIVES: [NativeMethod<'static>; 9] = [
    native_method! {
        fn native_screen_result(id:jint, size:jint, hz:jint, error:JString),
        error_policy = LogErrorAndDefault,
    },
    native_method! {
        fn native_screen_stopped(id:jint),
        error_policy = LogErrorAndDefault,
    },
    native_method! {
        fn native_screen_size(w:jint,h:jint) -> jint,
        error_policy = LogErrorAndDefault,
    },
    native_method! {
        fn native_files_picked(paths: JString[]),
        error_policy = LogErrorAndDefault,
    },
    native_method! {
        fn native_intent(kind: JString, value: JString),
        error_policy = LogErrorAndDefault,
    },
    native_method! {
        fn native_back(),
        error_policy = LogErrorAndDefault,
    },
    native_method! {
        fn native_game_touch(finger: jint, kind: jint, x: jfloat, y: jfloat),
        error_policy = LogErrorAndDefault,
    },
    native_method! {
        fn native_focus_changed(focused: jboolean),
        error_policy = LogErrorAndDefault,
    },
    native_method! {
        fn native_visible(visible: jboolean),
        error_policy = LogErrorAndDefault,
    },
];

/// Register [`NATIVES`] with the activity's class.
pub fn register_natives() -> JniResult<()> {
    with_activity(|env, activity| {
        let class = env.get_object_class(activity)?;
        // SAFETY: `native_method!` type-checked the function pointers, and all are
        // instance methods in `MuminaActivity.java`, matching their `JObject` receiver.
        #[allow(unsafe_code)]
        unsafe {
            env.register_native_methods(&class, &NATIVES)
        }
    })
}

/// `MuminaActivity.nativeFilesPicked(String[])` (any thread): the picked documents' cache copies.
fn native_files_picked<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    paths: JObjectArray<'local, JString<'local>>,
) -> JniResult<()> {
    let mut out = Vec::new();
    if !paths.is_null() {
        for i in 0..paths.len(env).unwrap_or(0) {
            let Ok(item) = paths.get_element(env, i) else {
                continue;
            };
            // Fails for a null element, which is skipped too.
            if let Ok(s) = item.try_to_string(env) {
                out.push(PathBuf::from(s));
            }
        }
    }
    super::on_files_picked(out);
    Ok(())
}

/// `MuminaActivity.nativeFocusChanged(boolean)` (Java main thread).
fn native_focus_changed<'local>(
    _env: &mut Env<'local>,
    _this: JObject<'local>,
    focused: bool,
) -> JniResult<()> {
    let _ = slint::invoke_from_event_loop(move || super::on_focus_changed(focused));
    Ok(())
}

/// `MuminaActivity.nativeVisible(boolean)` (Java main thread): the app came to the front or left.
/// Decoders are a shared resource, so they are given back while nobody can see the picture.
fn native_visible<'local>(
    _env: &mut Env<'local>,
    _this: JObject<'local>,
    visible: bool,
) -> JniResult<()> {
    mediacodec::set_suspended(!visible);
    Ok(())
}

/// `MuminaActivity.nativeBack()` (Java main thread): Back gesture or key.
fn native_back<'local>(_env: &mut Env<'local>, _this: JObject<'local>) -> JniResult<()> {
    let _ = slint::invoke_from_event_loop(super::on_back);
    Ok(())
}

/// `MuminaActivity.nativeGameTouch(finger, kind, x, y)` (Java main thread), see `GameTouch.java`.
fn native_game_touch<'local>(
    _env: &mut Env<'local>,
    _this: JObject<'local>,
    finger: i32,
    kind: i32,
    x: f32,
    y: f32,
) -> JniResult<()> {
    #[cfg(feature = "arcade")]
    let _ = slint::invoke_from_event_loop(move || {
        crate::arcade::touch::on_touch(finger, kind, x, y);
    });
    #[cfg(not(feature = "arcade"))]
    let _ = (finger, kind, x, y);
    Ok(())
}

/// `MuminaActivity.nativeIntent(kind, value)` (any thread): an invite link, a shared file or
/// shared text received by the activity.
fn native_intent<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    kind: JString<'local>,
    value: JString<'local>,
) -> JniResult<()> {
    let (kind, value) = (kind.try_to_string(env)?, value.try_to_string(env)?);
    let _ = slint::invoke_from_event_loop(move || super::on_intent(&kind, value));
    Ok(())
}

fn native_screen_result<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    id: i32,
    size: i32,
    hz: i32,
    error: JString<'local>,
) -> JniResult<()> {
    super::screen::result(id, size, hz, error.try_to_string(env)?);
    Ok(())
}

fn native_screen_stopped<'local>(
    _env: &mut Env<'local>,
    _this: JObject<'local>,
    id: i32,
) -> JniResult<()> {
    super::screen::stopped(id);
    Ok(())
}

fn native_screen_size<'local>(
    _env: &mut Env<'local>,
    _this: JObject<'local>,
    w: i32,
    h: i32,
) -> JniResult<i32> {
    let (w, h) = mumina_client_core::android_screen::size(w.max(1) as u32, h.max(1) as u32);
    Ok(((w << 16) | h) as i32)
}
