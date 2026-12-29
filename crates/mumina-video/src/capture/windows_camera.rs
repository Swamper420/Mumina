//! Media Foundation webcam adapter. A single worker owns COM from startup through shutdown.
// FFI to the in-tree camera shim. Both callbacks run synchronously on the calling thread.
#![allow(unsafe_code)]
use super::ScreenCapturer;
use crate::{CapturedFrame, PixelFormat, ScreenSource, ScreenSourceKind, VideoError};
use std::ffi::c_void;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::time::Duration;

unsafe extern "C" {
    fn mum_camera_list(
        ctx: *mut c_void,
        add: extern "C" fn(*mut c_void, *const u16, u32, *const u16, u32),
    );
    fn mum_camera_run(
        id: *const u16,
        ctx: *mut c_void,
        send: extern "C" fn(*mut c_void, *const u8, u32, u32) -> bool,
    );
}

pub(super) fn list() -> Vec<ScreenSource> {
    extern "C" fn add(ctx: *mut c_void, id: *const u16, len: u32, name: *const u16, n: u32) {
        // SAFETY: borrowed UTF-16 strings remain alive until this callback returns.
        let (sources, id, name) = unsafe {
            (
                &mut *ctx.cast::<Vec<ScreenSource>>(),
                std::slice::from_raw_parts(id, len as usize),
                std::slice::from_raw_parts(name, n as usize),
            )
        };
        sources.push(ScreenSource {
            id: format!("camera:{}", String::from_utf16_lossy(id)),
            name: String::from_utf16_lossy(name),
            kind: ScreenSourceKind::Camera,
            is_primary: false,
            width: 0,
            height: 0,
            refresh_hz: None,
        });
    }
    let mut sources = Vec::<ScreenSource>::new();
    // SAFETY: sources is exclusively borrowed for the synchronous enumeration.
    unsafe {
        mum_camera_list(std::ptr::from_mut(&mut sources).cast(), add);
    }
    sources
}

struct Camera {
    source: ScreenSource,
    first: Option<CapturedFrame>,
    frames: Receiver<CapturedFrame>,
    _stop: mpsc::Sender<()>,
}
struct Worker {
    frames: SyncSender<CapturedFrame>,
    stop: Receiver<()>,
}
extern "C" fn deliver(ctx: *mut c_void, data: *const u8, width: u32, height: u32) -> bool {
    // SAFETY: the worker lives for the full mum_camera_run call.
    let worker = unsafe { &*ctx.cast::<Worker>() };
    if worker.stop.try_recv() != Err(TryRecvError::Empty) {
        return false;
    }
    if data.is_null() {
        return true;
    }
    let stride = width as usize * 4;
    // SAFETY: the shim copies a packed BGRA frame of these dimensions before calling.
    let data = unsafe { std::slice::from_raw_parts(data, stride * height as usize) }.to_vec();
    worker
        .frames
        .send(CapturedFrame::cpu(
            width,
            height,
            stride,
            PixelFormat::Bgra,
            data,
        ))
        .is_ok()
}

pub(super) fn open(id: &str) -> Result<Box<dyn ScreenCapturer>, VideoError> {
    let mut source = list()
        .into_iter()
        .find(|s| s.id == format!("camera:{id}"))
        .ok_or_else(|| VideoError::SourceNotFound(id.into()))?;
    let id: Vec<u16> = id.encode_utf16().chain([0]).collect();
    let (tx, frames) = mpsc::sync_channel(1);
    let (stop_tx, stop) = mpsc::channel();
    std::thread::Builder::new()
        .name("mumina-camera-mf".into())
        .spawn(move || {
            let mut worker = Worker { frames: tx, stop };
            // SAFETY: the nul-terminated symbolic link and worker outlive all callbacks.
            unsafe {
                mum_camera_run(id.as_ptr(), std::ptr::from_mut(&mut worker).cast(), deliver);
            }
        })
        .map_err(|e| VideoError::CaptureFailed(e.to_string()))?;
    let first=frames.recv_timeout(Duration::from_secs(8)).map_err(|_|VideoError::CaptureUnavailable("Camera did not start. Check Windows camera privacy settings and close other camera apps.".into()))?;
    source.width = first.width;
    source.height = first.height;
    Ok(Box::new(Camera {
        first: Some(first),
        source,
        frames,
        _stop: stop_tx,
    }))
}
impl ScreenCapturer for Camera {
    fn source_info(&self) -> ScreenSource {
        self.source.clone()
    }
    fn next_frame(&mut self, timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        if self.first.is_some() {
            return Ok(self.first.take());
        }
        match self.frames.recv_timeout(timeout) {
            Ok(frame) => Ok(Some(frame)),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(_) => Err(VideoError::CaptureFailed("Camera disconnected".into())),
        }
    }
}
