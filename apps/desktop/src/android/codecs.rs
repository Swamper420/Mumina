//! The phone's codec list for the video crate, which chooses H.264 decoders and encoders.
use super::jvm;
use jni::objects::{JString, JValue};
use jni::{jni_sig, jni_str};
use mumina_client_core::mediacodec::CodecBridge;

pub(super) struct Bridge;
impl CodecBridge for Bridge {
    fn codecs(&self, encoders: bool, width: u32, height: u32) -> Option<String> {
        jvm::with_activity(|env, activity| {
            let list = env
                .call_method(
                    activity,
                    jni_str!("avcCodecs"),
                    jni_sig!("(ZII)Ljava/lang/String;"),
                    &[
                        JValue::Bool(encoders),
                        JValue::Int(width.cast_signed()),
                        JValue::Int(height.cast_signed()),
                    ],
                )?
                .l()?;
            env.cast_local::<JString>(list)?.try_to_string(env)
        })
        .inspect_err(|e| tracing::warn!("cannot list the video codecs: {e}"))
        .ok()
    }
}
