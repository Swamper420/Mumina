//! JNI for the projection shared by screen and playback capture. A session
//! number prevents late Stop actions or worker teardown affecting a new grant.
use super::jvm;
use jni::objects::{JString, JValue};
use jni::{jni_sig, jni_str};
use mumina_client_core::{
    VideoError,
    android_audio::ShareAudioBridge,
    android_screen::{Grant, Projection, ScreenBridge},
};
use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicI32, Ordering},
    mpsc::{self, SyncSender},
};
use std::time::Duration;

pub(super) struct Bridge;
type Reply = Result<Grant, VideoError>;
static PICK: Mutex<Option<(i32, SyncSender<Reply>)>> = Mutex::new(None);
static NEXT: AtomicI32 = AtomicI32::new(1);
static ACTIVE: Projection = Projection::empty();

pub(super) fn result(id: i32, size: i32, hz: i32, error: String) {
    let mut pending = PICK.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((_, tx)) = pending.take_if(|(session, _)| *session == id) else {
        return;
    };
    let answer = if !error.is_empty() {
        Err(VideoError::CaptureFailed(error))
    } else if size <= 0 {
        Err(VideoError::Cancelled)
    } else {
        ACTIVE.authorize(id);
        Ok(Grant {
            id,
            width: size as u32 >> 16,
            height: size as u32 & 65535,
            hz: hz.try_into().unwrap_or_default(),
        })
    };
    let _ = tx.send(answer);
}

pub(super) fn stopped(id: i32) {
    if !ACTIVE.revoke(id) {
        return;
    }
    // An active capture exits on its next poll. In setup, also invalidate the
    // retained source if permission was revoked before Start.
    let _ = slint::invoke_from_event_loop(move || {
        if ACTIVE.current().is_none()
            && NEXT.load(Ordering::Acquire) == id.wrapping_add(1)
            && let Some(app) = super::APP.with(|a| a.borrow().upgrade())
        {
            crate::share::projection_stopped(&app);
        }
    });
}

impl ScreenBridge for Bridge {
    fn request(&self) -> Reply {
        let (tx, rx) = mpsc::sync_channel(1);
        let id = {
            let mut pending = PICK.lock().unwrap_or_else(PoisonError::into_inner);
            if pending.is_some() {
                return Err(VideoError::CaptureUnavailable(
                    "Screen picker already open".into(),
                ));
            }
            let id = NEXT.fetch_add(1, Ordering::AcqRel);
            *pending = Some((id, tx));
            id
        };
        let answer = jvm::call_void(
            jni_str!("requestScreenCapture"),
            jni_sig!("(I)V"),
            &[JValue::Int(id)],
        )
        .map_err(|e| VideoError::CaptureFailed(format!("Cannot request screen capture: {e}")))
        .and_then(|_| {
            rx.recv_timeout(Duration::from_secs(180))
                .map_err(|_| VideoError::Cancelled)?
        });
        if answer.is_err() {
            PICK.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take_if(|(session, _)| *session == id);
            ScreenBridge::stop(self, id);
        }
        answer
    }
    fn frame(
        &self,
        id: i32,
        dst: &mut [u8],
        timeout: Duration,
    ) -> Result<Option<(u32, u32)>, VideoError> {
        let size = jvm::with_activity(|env, activity| {
            // SAFETY: Java only writes synchronously inside screenFrame and
            // never retains this exclusive slice or the direct buffer.
            #[allow(unsafe_code)]
            let bytes = unsafe { env.new_direct_byte_buffer(dst.as_mut_ptr(), dst.len()) }?;
            env.call_method(
                activity,
                jni_str!("screenFrame"),
                jni_sig!("(ILjava/nio/ByteBuffer;I)I"),
                &[
                    JValue::Int(id),
                    JValue::Object(&bytes),
                    JValue::Int(timeout.as_millis().min(1000) as i32),
                ],
            )?
            .i()
        })
        .map_err(|e| VideoError::CaptureFailed(format!("Android screen capture failed: {e}")))?;
        match size {
            ..0 => Err(VideoError::CaptureFailed(
                "Android screen sharing stopped".into(),
            )),
            0 => Ok(None),
            n => Ok(Some((n as u32 >> 16, n as u32 & 65535))),
        }
    }
    fn stop(&self, id: i32) {
        ACTIVE.revoke(id);
        let _ = jvm::call_void(
            jni_str!("stopScreenCapture"),
            jni_sig!("(I)V"),
            &[JValue::Int(id)],
        );
    }
}

impl ShareAudioBridge for Bridge {
    fn api_level(&self) -> Result<i32, String> {
        jvm::with_activity(|env, activity| {
            env.call_method(activity, jni_str!("screenApi"), jni_sig!("()I"), &[])?
                .i()
        })
        .map_err(|e| e.to_string())
    }
    fn start(&self) -> Result<i32, String> {
        let id = ACTIVE.current().ok_or("Choose your phone screen first.")?;
        let error = jvm::with_activity(|env, activity| {
            let obj = env
                .call_method(
                    activity,
                    jni_str!("startScreenSound"),
                    jni_sig!("(I)Ljava/lang/String;"),
                    &[JValue::Int(id)],
                )?
                .l()?;
            env.cast_local::<JString>(obj)?.try_to_string(env)
        })
        .map_err(|e| e.to_string())?;
        if error.is_empty() { Ok(id) } else { Err(error) }
    }
    fn read(&self, id: i32, dst: &mut [f32]) -> Result<usize, String> {
        let n = jvm::with_activity(|env, activity| {
            // SAFETY: AudioRecord writes native float samples into this
            // exclusive slice synchronously. No Java reference escapes.
            #[allow(unsafe_code)]
            let bytes = unsafe {
                env.new_direct_byte_buffer(dst.as_mut_ptr().cast(), std::mem::size_of_val(dst))
            }?;
            env.call_method(
                activity,
                jni_str!("screenSound"),
                jni_sig!("(ILjava/nio/ByteBuffer;)I"),
                &[JValue::Int(id), JValue::Object(&bytes)],
            )?
            .i()
        })
        .map_err(|e| e.to_string())?;
        if n < 0 || n % 8 != 0 || n as usize > std::mem::size_of_val(dst) {
            return Err(format!("Android playback capture read failed ({n})"));
        }
        Ok(n as usize / 4)
    }
    fn stop(&self, id: i32) {
        let _ = jvm::call_void(
            jni_str!("stopScreenSound"),
            jni_sig!("(I)V"),
            &[JValue::Int(id)],
        );
    }
}
