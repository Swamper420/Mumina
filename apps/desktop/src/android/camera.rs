//! Activity binding for the video crate's Android capture backend.
use super::jvm;
use jni::objects::{JByteArray, JValue};
use mumina_client_core::phone_camera::CameraBridge;
use std::time::Duration;

pub(super) struct Bridge;
impl CameraBridge for Bridge {
    fn cameras(&self) -> Vec<(String, String)> {
        jvm::call_string("cameraNames", None)
            .ok()
            .flatten()
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(id, name)| (id.to_owned(), name.to_owned()))
            .collect()
    }
    fn start(&self, id: &str) -> Result<(u32, u32, u32), String> {
        let reply = jvm::call_string("startCamera", Some(id))
            .ok()
            .flatten()
            .ok_or("Could not start camera")?;
        let mut parts = reply.split_whitespace().map(str::parse::<u32>);
        match (parts.next(), parts.next(), parts.next()) {
            (Some(Ok(w)), Some(Ok(h)), Some(Ok(r))) => Ok((w, h, r)),
            _ => Err(reply),
        }
    }
    fn poll(&self, timeout: Duration) -> Option<Vec<u8>> {
        jvm::with_activity(|env, activity| {
            let frame = env
                .call_method(
                    activity,
                    "cameraFrame",
                    "(I)[B",
                    &[JValue::Int(timeout.as_millis().clamp(1, 1000) as i32)],
                )?
                .l()?;
            if frame.is_null() {
                return Ok(None);
            }
            let frame = env.auto_local(JByteArray::from(frame));
            env.convert_byte_array(&*frame).map(Some)
        })
        .ok()
        .flatten()
    }
    fn stop(&self) {
        let _ = jvm::call_void("stopCamera", "()V", &[]);
    }
}
