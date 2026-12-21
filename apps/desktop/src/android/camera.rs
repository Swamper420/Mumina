//! Activity binding for the video crate's Android capture backend.
use super::jvm;
use jni::objects::{JByteArray, JValue};
use jni::{jni_sig, jni_str};
use mumina_client_core::phone_camera::{CameraBridge, Lens};
use std::time::Duration;

pub(super) struct Bridge;
impl CameraBridge for Bridge {
    fn cameras(&self) -> Vec<(String, String)> {
        jvm::call_string(jni_str!("cameraNames"), None)
            .ok()
            .flatten()
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(id, name)| (id.to_owned(), name.to_owned()))
            .collect()
    }
    fn start(&self, id: &str) -> Result<Vec<Lens>, String> {
        let reply = jvm::call_string(jni_str!("startCamera"), Some(id))
            .ok()
            .flatten()
            .ok_or("Could not start camera")?;
        parse_lenses(&reply).ok_or(reply)
    }
    fn poll(&self, slot: usize, timeout: Duration) -> Option<Vec<u8>> {
        jvm::with_activity(|env, activity| {
            let frame = env
                .call_method(
                    activity,
                    jni_str!("cameraFrame"),
                    jni_sig!("(II)[B"),
                    &[
                        JValue::Int(i32::try_from(slot).unwrap_or(i32::MAX)),
                        JValue::Int(timeout.as_millis().min(1000) as i32),
                    ],
                )?
                .l()?;
            if frame.is_null() {
                return Ok(None);
            }
            let frame = env.cast_local::<JByteArray>(frame)?;
            env.convert_byte_array(&frame).map(Some)
        })
        .ok()
        .flatten()
    }
    fn display_rotation(&self) -> u32 {
        jvm::with_activity(|env, activity| {
            env.call_method(activity, jni_str!("cameraRotation"), jni_sig!("()I"), &[])?
                .i()
        })
        .ok()
        .and_then(|d| u32::try_from(d).ok())
        .unwrap_or(0)
    }
    fn stop(&self) {
        let _ = jvm::call_void(jni_str!("stopCamera"), jni_sig!("()V"), &[]);
    }
}

/// "width height sensorDegrees front" for each feed, or None for an error message.
fn parse_lenses(reply: &str) -> Option<Vec<Lens>> {
    let numbers = reply
        .split_whitespace()
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if numbers.is_empty() || !numbers.len().is_multiple_of(4) {
        return None;
    }
    Some(
        numbers
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[width, height, sensor_degrees, front]| Lens {
                width,
                height,
                sensor_degrees,
                front: front != 0,
            })
            .collect(),
    )
}
