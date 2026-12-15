//! JNI plumbing for [`super`]: calls into `MuminaActivity` and the natives it calls back.

use std::path::PathBuf;
use std::sync::OnceLock;

use jni::objects::{JObject, JObjectArray, JString, JValue};
use jni::sys::jboolean;
use jni::{JNIEnv, JavaVM, NativeMethod};

type JniResult<T> = jni::errors::Result<T>;

/// `JavaVM*` and the `MuminaActivity` instance (`ndk_context` only holds the `Application`).
static HANDLES: OnceLock<(usize, usize)> = OnceLock::new();

/// Remember the VM and activity of `android_main`'s `AndroidApp`.
pub fn set_activity(vm: *mut std::ffi::c_void, activity: *mut std::ffi::c_void) {
    let _ = HANDLES.set((vm as usize, activity as usize));
}

/// Run `f` with a JNI environment attached to this thread and the activity object.
pub(super) fn with_activity<R>(
    f: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> JniResult<R>,
) -> JniResult<R> {
    let Some(&(vm, activity)) = HANDLES.get() else {
        return Err(jni::errors::Error::NullPtr("activity not set"));
    };
    // SAFETY: both pointers come from `AndroidApp::{vm_as_ptr, activity_as_ptr}`: the process's
    // `JavaVM*` and the NativeActivity's global reference to its Java object, valid for as long
    // as the activity (and so this Rust code) runs. The `JObject` is only borrowed here.
    #[allow(unsafe_code)]
    let (vm, activity) = unsafe {
        (
            JavaVM::from_raw(vm as *mut jni::sys::JavaVM)?,
            JObject::from_raw(activity as jni::sys::jobject),
        )
    };
    let mut env = vm.attach_current_thread()?;
    let result = f(&mut env, &activity);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result
}

/// Call an activity method returning `void`.
pub fn call_void(name: &str, sig: &str, args: &[JValue<'_, '_>]) -> JniResult<()> {
    with_activity(|env, activity| env.call_method(activity, name, sig, args).map(|_| ()))
}

pub fn call_with_string(name: &str, value: &str) -> JniResult<()> {
    with_activity(|env, activity| {
        let s = env.new_string(value)?;
        env.call_method(
            activity,
            name,
            "(Ljava/lang/String;)V",
            &[JValue::Object(&s)],
        )?;
        Ok(())
    })
}

pub fn call_with_strings(name: &str, a: &str, b: &str) -> JniResult<()> {
    with_activity(|env, activity| {
        let a = env.new_string(a)?;
        let b = env.new_string(b)?;
        env.call_method(
            activity,
            name,
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&a), JValue::Object(&b)],
        )?;
        Ok(())
    })
}

pub fn call_with_bool_string(name: &str, flag: bool, value: &str) -> JniResult<()> {
    with_activity(|env, activity| {
        let s = env.new_string(value)?;
        env.call_method(
            activity,
            name,
            "(ZLjava/lang/String;)V",
            &[JValue::Bool(flag.into()), JValue::Object(&s)],
        )?;
        Ok(())
    })
}

pub(super) fn call_string(name: &str, arg: Option<&str>) -> JniResult<Option<String>> {
    with_activity(|env, activity| {
        let value = match arg {
            Some(arg) => {
                let s = env.new_string(arg)?;
                env.call_method(
                    activity,
                    name,
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(&s)],
                )?
            }
            None => env.call_method(activity, name, "()Ljava/lang/String;", &[])?,
        };
        let obj = value.l()?;
        if obj.is_null() {
            return Ok(None);
        }
        let s: String = env.get_string(&JString::from(obj))?.into();
        Ok(Some(s))
    })
}

/// A public shared-storage directory (`Environment.DIRECTORY_*` name), if it exists.
pub fn public_dir(kind: &str) -> Option<PathBuf> {
    call_string("publicDir", Some(kind))
        .ok()
        .flatten()
        .map(PathBuf::from)
}

/// The directory the activity copied the APK's bundled resources (`assets/`) into.
pub fn resources_dir() -> Option<PathBuf> {
    call_string("resourcesDir", None)
        .ok()
        .flatten()
        .map(PathBuf::from)
}

/// Register the natives `MuminaActivity` calls back into.
pub fn register_natives() -> JniResult<()> {
    with_activity(|env, activity| {
        let class = env.get_object_class(activity)?;
        let methods = [
            NativeMethod {
                name: "nativeFilesPicked".into(),
                sig: "([Ljava/lang/String;)V".into(),
                fn_ptr: native_files_picked as *mut std::ffi::c_void,
            },
            NativeMethod {
                name: "nativeIntent".into(),
                sig: "(Ljava/lang/String;Ljava/lang/String;)V".into(),
                fn_ptr: native_intent as *mut std::ffi::c_void,
            },
            NativeMethod {
                name: "nativeBack".into(),
                sig: "()V".into(),
                fn_ptr: native_back as *mut std::ffi::c_void,
            },
            NativeMethod {
                name: "nativeFocusChanged".into(),
                sig: "(Z)V".into(),
                fn_ptr: native_focus_changed as *mut std::ffi::c_void,
            },
        ];
        env.register_native_methods(&class, &methods)
    })
}

/// `MuminaActivity.nativeFilesPicked(String[])` (any thread): the picked documents' cache copies.
extern "system" fn native_files_picked(
    mut env: JNIEnv<'_>,
    _this: JObject<'_>,
    paths: JObjectArray<'_>,
) {
    let mut out = Vec::new();
    if !paths.is_null() {
        let len = env.get_array_length(&paths).unwrap_or(0);
        for i in 0..len {
            let Ok(item) = env.get_object_array_element(&paths, i) else {
                continue;
            };
            if item.is_null() {
                continue;
            }
            if let Ok(s) = env.get_string(&JString::from(item)) {
                out.push(PathBuf::from(String::from(s)));
            }
        }
    }
    super::on_files_picked(out);
}

/// `MuminaActivity.nativeFocusChanged(boolean)` (Java main thread).
extern "system" fn native_focus_changed(_env: JNIEnv<'_>, _this: JObject<'_>, focused: jboolean) {
    let focused = focused != 0;
    let _ = slint::invoke_from_event_loop(move || super::on_focus_changed(focused));
}

/// `MuminaActivity.nativeBack()` (Java main thread): Back gesture or key.
extern "system" fn native_back(_env: JNIEnv<'_>, _this: JObject<'_>) {
    let _ = slint::invoke_from_event_loop(super::on_back);
}

/// `MuminaActivity.nativeIntent(kind, value)` (any thread): an invite link, a shared file or
/// shared text received by the activity.
extern "system" fn native_intent(
    mut env: JNIEnv<'_>,
    _this: JObject<'_>,
    kind: JString<'_>,
    value: JString<'_>,
) {
    let (Ok(kind), Ok(value)) = (env.get_string(&kind), env.get_string(&value)) else {
        return;
    };
    let (kind, value) = (String::from(kind), String::from(value));
    let _ = slint::invoke_from_event_loop(move || super::on_intent(&kind, value));
}
