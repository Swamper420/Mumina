//! Playback capture shares Android's active projection. AudioRecord reads are
//! nonblocking so revoking the projection never waits for a silent application.
use super::*;
use std::sync::OnceLock;

pub trait ShareAudioBridge: Sync {
    fn api_level(&self) -> Result<i32, String>;
    fn start(&self) -> Result<i32, String>;
    fn read(&self, id: i32, dst: &mut [f32]) -> Result<usize, String>;
    fn stop(&self, id: i32);
}

static BRIDGE: OnceLock<&'static dyn ShareAudioBridge> = OnceLock::new();
pub fn install(bridge: &'static dyn ShareAudioBridge) {
    let _ = BRIDGE.set(bridge);
}

fn bridge() -> Result<&'static dyn ShareAudioBridge, String> {
    BRIDGE
        .get()
        .copied()
        .ok_or_else(|| "Android playback capture bridge unavailable".into())
}

fn capability(level: Result<i32, String>) -> ShareAudioSupport {
    let reason = match level {
        Ok(29..) => None,
        Ok(_) => Some("Sharing device sound requires Android 10 or newer.".into()),
        Err(reason) => Some(reason),
    };
    ShareAudioSupport {
        mode: ShareAudioMode::SystemExceptSelf,
        available: reason.is_none(),
        reason,
    }
}

pub fn support() -> ShareAudioSupport {
    capability(bridge().and_then(ShareAudioBridge::api_level))
}

pub fn open() -> Result<Box<dyn ShareAudioCapture>, AudioError> {
    if let Some(reason) = support().reason {
        return Err(AudioError::Capture(reason));
    }
    let bridge = bridge().map_err(AudioError::Capture)?;
    let id = bridge.start().map_err(AudioError::Capture)?;
    Ok(Box::new(Capture {
        bridge,
        id,
        buf: [0.; SHARE_AUDIO_FRAME_LEN],
    }))
}

struct Capture {
    bridge: &'static dyn ShareAudioBridge,
    id: i32,
    buf: [f32; SHARE_AUDIO_FRAME_LEN],
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.bridge.stop(self.id);
    }
}

impl ShareAudioCapture for Capture {
    fn read(&mut self, out: &mut Vec<f32>, timeout: Duration) -> Result<usize, AudioError> {
        let start = Instant::now();
        loop {
            let n = self
                .bridge
                .read(self.id, &mut self.buf)
                .map_err(AudioError::Capture)?;
            if n > self.buf.len() || !n.is_multiple_of(2) {
                return Err(AudioError::Capture("Invalid Android stereo buffer".into()));
            }
            if n > 0 || start.elapsed() >= timeout {
                out.extend_from_slice(&self.buf[..n]);
                return Ok(n);
            }
            std::thread::sleep(
                timeout
                    .saturating_sub(start.elapsed())
                    .min(Duration::from_millis(5)),
            );
        }
    }
    fn describe(&self) -> String {
        "Android playback except Mumina".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Device;
    impl ShareAudioBridge for Device {
        fn api_level(&self) -> Result<i32, String> {
            Ok(29)
        }
        fn start(&self) -> Result<i32, String> {
            Ok(3)
        }
        fn read(&self, id: i32, dst: &mut [f32]) -> Result<usize, String> {
            assert_eq!(id, 3);
            dst[..2].copy_from_slice(&[0.125, -0.5]);
            Ok(2)
        }
        fn stop(&self, id: i32) {
            assert_eq!(id, 3);
        }
    }
    #[test]
    fn playback_requires_android_10_and_reads_interleaved_stereo() {
        assert!(!capability(Ok(26)).available);
        assert!(capability(Ok(28)).reason.unwrap().contains("Android 10"));
        assert!(!capability(Err("no activity".into())).available);
        install(&Device);
        assert!(support().available);
        let mut pcm = vec![];
        assert_eq!(open().unwrap().read(&mut pcm, Duration::ZERO).unwrap(), 2);
        assert_eq!(pcm, [0.125, -0.5]);
    }
}
