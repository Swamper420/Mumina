//! The native registry and audio stream live on a PipeWire thread loop.
//! The capture worker alone drains the bounded stereo ring.
#![allow(unsafe_code)] // Private ABI to csrc/mumina_pw_audio.c.
use super::{ShareAudioApp, ShareAudioCapture, ShareAudioMode, ShareAudioSupport};
use crate::AudioError;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr::NonNull;
use std::time::Duration;

unsafe extern "C" {
    fn mpwa_available() -> c_int;
    fn mpwa_list_apps(
        data: *mut c_void,
        add: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char),
    ) -> c_int;
    fn mpwa_open(app: *const c_char) -> *mut c_void;
    fn mpwa_read(s: *mut c_void, dst: *mut f32, len: u32, timeout_ms: c_int) -> c_int;
    fn mpwa_close(s: *mut c_void);
}

unsafe extern "C" fn add(data: *mut c_void, id: *const c_char, name: *const c_char) {
    // SAFETY: called synchronously on the caller's thread, with two valid
    // NUL-terminated strings. Neither pointer escapes the callback.
    unsafe {
        let apps = &mut *data.cast::<Vec<ShareAudioApp>>();
        apps.push(ShareAudioApp {
            id: CStr::from_ptr(id).to_string_lossy().into_owned(),
            name: CStr::from_ptr(name).to_string_lossy().into_owned(),
        });
    }
}

pub(super) fn options() -> (ShareAudioSupport, Vec<ShareAudioApp>) {
    let mut apps = Vec::<ShareAudioApp>::new();
    // SAFETY: the shim borrows this list only until the registry sync returns.
    let reason = unsafe {
        if mpwa_available() == 0 {
            Some("Sharing sound requires libpipewire-0.3.".into())
        } else if mpwa_list_apps(std::ptr::from_mut(&mut apps).cast(), add) < 0 {
            Some("Could not connect to the PipeWire audio server.".into())
        } else {
            None
        }
    };
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    (
        ShareAudioSupport {
            mode: ShareAudioMode::SystemOrApplication,
            available: reason.is_none(),
            reason,
        },
        apps,
    )
}

pub(super) struct Capture {
    session: NonNull<c_void>,
    app: Option<CString>,
}
// SAFETY: only the owning worker reads or closes the session. PipeWire owns
// its callbacks, and mpwa_close stops them before releasing the session.
unsafe impl Send for Capture {}
impl Capture {
    pub(super) fn open(id: Option<&str>) -> Result<Box<dyn ShareAudioCapture>, AudioError> {
        let app = id
            .map(CString::new)
            .transpose()
            .map_err(|_| AudioError::Capture("invalid PipeWire application".into()))?;
        // SAFETY: null selects all foreign applications. The shim copies non-null strings.
        let session = NonNull::new(unsafe {
            mpwa_open(app.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()))
        })
        .ok_or_else(|| AudioError::Capture("Could not open the PipeWire audio stream".into()))?;
        Ok(Box::new(Self { session, app }))
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        // SAFETY: unique live handle, closed once.
        unsafe { mpwa_close(self.session.as_ptr()) }
    }
}
impl ShareAudioCapture for Capture {
    fn read(&mut self, out: &mut Vec<f32>, timeout: Duration) -> Result<usize, AudioError> {
        let base = out.len();
        out.resize(base + 8192, 0.);
        let ms = i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX);
        // SAFETY: the appended space fits exactly the advertised sample count.
        let n = unsafe { mpwa_read(self.session.as_ptr(), out[base..].as_mut_ptr(), 8192, ms) };
        let count = usize::try_from(n);
        out.truncate(base + count.unwrap_or_default());
        count.map_err(|_| AudioError::Capture("PipeWire share audio disconnected".into()))
    }
    fn describe(&self) -> String {
        self.app.as_ref().map_or_else(
            || "PipeWire (all sound except Mumina)".into(),
            |a| format!("PipeWire ({})", a.to_string_lossy()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    unsafe extern "C" {
        fn mpwa_ring_test() -> c_int;
        fn mpwa_channels(channel: *const c_char) -> c_int;
        fn mpwa_foreign(pid: u32, name: *const c_char) -> c_int;
        fn mpwa_capture_count() -> c_int;
    }
    #[test]
    fn ring_wraps_and_drops_overruns() {
        // SAFETY: in-shim test uses an isolated ring.
        assert_eq!(unsafe { mpwa_ring_test() }, 1);
    }
    #[test]
    fn output_ports_pair_to_stereo() {
        for (channel, mask) in [
            (c"FL", 1),
            (c"FR", 2),
            (c"AUX0", 1),
            (c"AUX1", 2),
            (c"MONO", 3),
            (c"LFE", 0),
        ] {
            // SAFETY: static, NUL-terminated names.
            assert_eq!(unsafe { mpwa_channels(channel.as_ptr()) }, mask);
        }
    }
    #[test]
    fn own_streams_and_children_are_excluded() {
        // SAFETY: static, NUL-terminated names.
        unsafe {
            for name in [c"voice", c"music"] {
                assert_eq!(mpwa_foreign(std::process::id(), name.as_ptr()), 0);
            }
            assert_eq!(mpwa_foreign(1, c"mumina-playback".as_ptr()), 0);
            assert_eq!(mpwa_foreign(1, c"player".as_ptr()), 1);
            let mut child = std::process::Command::new("sleep")
                .arg("1")
                .spawn()
                .unwrap();
            let excluded = mpwa_foreign(child.id(), c"helper".as_ptr());
            let _ = child.kill();
            child.wait().unwrap();
            assert_eq!(excluded, 0);
        }
    }

    #[test]
    #[ignore = "needs a running PipeWire desktop"]
    fn native_capture_lifetime() {
        let (support, apps) = options();
        assert!(support.available, "{support:?}");
        assert!(
            !apps
                .iter()
                .any(|a| a.id.to_lowercase().starts_with("mumina"))
        );
        // SAFETY: independent synchronous graph snapshots.
        let count = || unsafe { mpwa_capture_count() };
        let before = count();
        let mut capture = Capture::open(None).unwrap();
        assert_eq!(count(), before + 1);
        let mut samples = Vec::new();
        capture
            .read(&mut samples, Duration::from_millis(300))
            .unwrap();
        assert!(samples.iter().all(|v| v.is_finite()));
        eprintln!("{} applications, {} samples", apps.len(), samples.len());
        drop(capture);
        // No link can survive the destruction of its input ports.
        assert_eq!(count(), before);
    }
}
