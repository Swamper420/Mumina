//! Android owns the projection. A grant is held by the setup dialog and moved
//! into the capture worker at Start. Dropping either releases the same grant.
use super::*;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, Ordering};

/// Projection callbacks and capture workers may outlive their UI. Only the
/// current grant can be revoked, and each revocation is reported once.
pub struct Projection(AtomicI32);
impl Projection {
    pub const fn empty() -> Self {
        Self(AtomicI32::new(0))
    }
    pub fn authorize(&self, id: i32) {
        self.0.store(id, Ordering::Release);
    }
    pub fn current(&self) -> Option<i32> {
        let id = self.0.load(Ordering::Acquire);
        (id != 0).then_some(id)
    }
    pub fn revoke(&self, id: i32) -> bool {
        id != 0
            && self
                .0
                .compare_exchange(id, 0, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
    }
}

pub const ID: &str = "android:screen";
const MAX_BYTES: usize = 1920 * 1080 * 4;

pub struct Grant {
    pub id: i32,
    pub width: u32,
    pub height: u32,
    pub hz: u16,
}

pub trait ScreenBridge: Sync {
    fn request(&self) -> Result<Grant, VideoError>;
    fn frame(
        &self,
        id: i32,
        dst: &mut [u8],
        timeout: Duration,
    ) -> Result<Option<(u32, u32)>, VideoError>;
    fn stop(&self, id: i32);
}

static BRIDGE: OnceLock<&'static dyn ScreenBridge> = OnceLock::new();

pub fn install(bridge: &'static dyn ScreenBridge) {
    let _ = BRIDGE.set(bridge);
}

pub fn sources(cameras: Vec<ScreenSource>) -> Vec<ScreenSource> {
    std::iter::once(source()).chain(cameras).collect()
}

fn source() -> ScreenSource {
    ScreenSource {
        id: ID.into(),
        name: "Phone Screen".into(),
        width: 0,
        height: 0,
        is_primary: true,
        kind: ScreenSourceKind::Portal,
        refresh_hz: None,
    }
}

/// Preserve aspect ratio, including tall phones, within one 1080p readback.
pub fn size(w: u32, h: u32) -> (u32, u32) {
    let (mw, mh) = if w >= h { (1920, 1080) } else { (1080, 1920) };
    let scale = (mw as f64 / w.max(1) as f64)
        .min(mh as f64 / h.max(1) as f64)
        .min(1.0);
    let even = |n: u32| ((n as f64 * scale).round() as u32).max(2) & !1;
    (even(w), even(h))
}

pub fn open() -> Result<Box<dyn ScreenCapturer>, VideoError> {
    let bridge = *BRIDGE.get().ok_or_else(|| {
        VideoError::CaptureUnavailable("Android screen bridge unavailable".into())
    })?;
    let grant = bridge.request()?;
    Ok(Box::new(AndroidScreenCapturer { bridge, grant }))
}

struct AndroidScreenCapturer {
    bridge: &'static dyn ScreenBridge,
    grant: Grant,
}

impl Drop for AndroidScreenCapturer {
    fn drop(&mut self) {
        self.bridge.stop(self.grant.id);
    }
}

impl ScreenCapturer for AndroidScreenCapturer {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            width: self.grant.width,
            height: self.grant.height,
            refresh_hz: (self.grant.hz > 0).then_some(self.grant.hz),
            ..source()
        }
    }

    fn max_fps(&self) -> Option<u8> {
        Some(60)
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        self.next_frame_reusing(timeout, &mut Vec::new())
    }

    fn next_frame_reusing(
        &mut self,
        timeout: Duration,
        storage: &mut Vec<u8>,
    ) -> Result<Option<CapturedFrame>, VideoError> {
        storage.resize(MAX_BYTES, 0);
        let Some((w, h)) = self.bridge.frame(self.grant.id, storage, timeout)? else {
            return Ok(None);
        };
        if (w, h) != size(w, h) {
            return Err(VideoError::CaptureFailed(
                "Invalid Android display size".into(),
            ));
        }
        self.grant.width = w;
        self.grant.height = h;
        storage.truncate((w * h * 4) as usize);
        Ok(Some(CapturedFrame::cpu(
            w,
            h,
            w as usize * 4,
            PixelFormat::Rgba,
            std::mem::take(storage),
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    static STOPPED: AtomicBool = AtomicBool::new(false);
    struct Device(AtomicBool);
    impl ScreenBridge for Device {
        fn request(&self) -> Result<Grant, VideoError> {
            if !self.0.swap(true, Ordering::SeqCst) {
                return Err(VideoError::Cancelled);
            }
            Ok(Grant {
                id: 7,
                width: 1080,
                height: 1920,
                hz: 120,
            })
        }
        fn frame(
            &self,
            _: i32,
            _: &mut [u8],
            _: Duration,
        ) -> Result<Option<(u32, u32)>, VideoError> {
            if STOPPED.load(Ordering::SeqCst) {
                return Err(VideoError::CaptureFailed("Projection stopped".into()));
            }
            Ok(Some((1920, 1080)))
        }
        fn stop(&self, id: i32) {
            assert_eq!(id, 7);
            STOPPED.store(true, Ordering::SeqCst);
        }
    }
    #[test]
    fn phone_screen_precedes_cameras() {
        let camera = ScreenSource {
            kind: ScreenSourceKind::Camera,
            id: "camera:0".into(),
            is_primary: false,
            ..source()
        };
        let listed = sources(vec![camera]);
        assert_eq!(listed[0].id, ID);
        assert!(listed[0].is_primary);
        assert_eq!(listed[0].kind, ScreenSourceKind::Portal);
        assert_eq!(listed[1].kind, ScreenSourceKind::Camera);
    }
    #[test]
    fn only_the_first_stop_for_the_active_grant_notifies_the_dialog() {
        let projection = Projection::empty();
        assert_eq!(projection.current(), None);
        projection.authorize(7);
        projection.authorize(8);
        assert!(!projection.revoke(7));
        assert_eq!(projection.current(), Some(8));
        assert!(projection.revoke(8));
        assert!(!projection.revoke(8));
        assert_eq!(projection.current(), None);
    }
    #[test]
    fn consent_rotation_and_revocation() {
        assert_eq!(size(1080, 2400), (864, 1920));
        assert_eq!(size(2400, 1080), (1920, 864));
        assert_eq!(size(721, 1279), (720, 1278));
        static DEVICE: Device = Device(AtomicBool::new(false));
        install(&DEVICE);
        assert!(matches!(open(), Err(VideoError::Cancelled)));
        let mut capture = open().unwrap();
        assert_eq!(capture.source_info().refresh_hz, Some(120));
        assert_eq!(
            capture.next_frame(Duration::ZERO).unwrap().unwrap().width,
            1920
        );
        DEVICE.stop(7);
        assert!(capture.next_frame(Duration::ZERO).is_err());
        STOPPED.store(false, Ordering::SeqCst);
        drop(capture);
        assert!(STOPPED.load(Ordering::SeqCst));
    }
}
