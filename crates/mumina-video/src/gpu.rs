//! Pictures that stay on the GPU between capture and encoder, or decoder and display.
//!
//! A surface keeps the underlying buffer alive. Whoever consumes it drops it as soon as the GPU is
//! done with it, because capture and decode pools only have a few buffers.

#[cfg(target_os = "linux")]
use std::os::fd::OwnedFd;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "android"))]
use std::sync::Arc;
#[cfg(target_os = "linux")]
use std::sync::Mutex;

use crate::VideoError;
#[cfg(target_os = "linux")]
use crate::capture::cursor::CursorImage;

#[cfg(target_os = "android")]
pub use crate::hw::mediacodec::HardwareFrame;

/// A picture in GPU memory. Cheap to clone.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum GpuSurface {
    #[cfg(target_os = "linux")]
    DmaBuf(Arc<DmaBuf>),
    /// A BGRA texture. Captured pictures and decoded ones look the same.
    #[cfg(target_os = "windows")]
    D3d11(Arc<crate::d3d11::D3d11Texture>),
    #[cfg(target_os = "android")]
    HardwareBuffer(Arc<HardwareFrame>),
}

impl GpuSurface {
    /// Copy the picture to CPU memory as tightly packed BGRA, with the pointer drawn in, for
    /// encoders that can't take it from the GPU.
    pub fn read_bgra(&self, out: &mut Vec<u8>) -> Result<(), VideoError> {
        match self {
            #[cfg(target_os = "linux")]
            Self::DmaBuf(buffer) => with_converter(|gpu| gpu.read_bgra(buffer, out)),
            #[cfg(target_os = "windows")]
            Self::D3d11(texture) => texture.read_bgra(out),
            #[cfg(not(any(target_os = "linux", target_os = "windows")))]
            _ => {
                let _ = out;
                Err(VideoError::CaptureFailed(
                    "this picture can't be copied out of the GPU".into(),
                ))
            }
        }
    }
}

/// Do something with the converter that the whole process shares for occasional work.
#[cfg(target_os = "linux")]
pub(crate) fn with_converter<T>(
    work: impl FnOnce(&mut crate::gl::Converter) -> Result<T, VideoError>,
) -> Result<T, VideoError> {
    static SHARED: Mutex<Option<crate::gl::Converter>> = Mutex::new(None);
    let mut shared = SHARED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let converter = match shared.take() {
        Some(converter) => converter,
        None => crate::gl::Converter::new(crate::hw::render_node().as_deref())?,
    };
    work(shared.insert(converter))
}

#[cfg(target_os = "linux")]
impl DmaBuf {
    /// A picture on the GPU made of tightly packed BGRA pixels, for tests and trials.
    pub fn from_bgra(width: u32, height: u32, pixels: &[u8]) -> Result<Self, VideoError> {
        with_converter(|gpu| gpu.upload(width, height, pixels))
    }
}

/// One plane of a [`DmaBuf`].
#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaBufPlane {
    /// Index into [`DmaBuf::fds`].
    pub fd: usize,
    pub offset: u32,
    pub stride: u32,
}

/// Linux DMA-BUF. Several planes may share one file descriptor.
#[cfg(target_os = "linux")]
pub struct DmaBuf {
    pub width: u32,
    pub height: u32,
    /// DRM fourcc of the whole picture (e.g. `XR24`, `NV12`).
    pub fourcc: u32,
    pub modifier: u64,
    pub fds: Vec<OwnedFd>,
    pub planes: Vec<DmaBufPlane>,
    /// The part that is the picture (left, top, width, height), if not all of it.
    pub crop: Option<(u32, u32, u32, u32)>,
    /// The pointer, where it is not in the picture yet. Whoever uses the picture draws it.
    pub pointer: Option<PointerOverlay>,
    /// Gives the buffer back to its pool when dropped.
    pub release: Option<Box<dyn Send + Sync>>,
}

/// The pointer on top of a picture: its image and where the top left corner goes, in pixels of the
/// whole buffer.
#[cfg(target_os = "linux")]
#[derive(Debug, Clone)]
pub struct PointerOverlay {
    pub image: Arc<CursorImage>,
    pub x: i32,
    pub y: i32,
}

#[cfg(target_os = "linux")]
impl DmaBuf {
    /// The part to show: left, top, width and height, always inside the buffer.
    #[must_use]
    pub fn visible(&self) -> (u32, u32, u32, u32) {
        let (x, y, w, h) = self.crop.unwrap_or((0, 0, self.width, self.height));
        let (x, y) = (
            x.min(self.width.saturating_sub(1)),
            y.min(self.height.saturating_sub(1)),
        );
        (
            x,
            y,
            w.clamp(1, self.width - x),
            h.clamp(1, self.height - y),
        )
    }

    /// One plane as a picture of its own.
    pub(crate) fn plane_as(
        &self,
        index: usize,
        fourcc: u32,
        width: u32,
        height: u32,
    ) -> Option<Self> {
        let plane = self.planes.get(index)?;
        Some(Self {
            width,
            height,
            fourcc,
            modifier: self.modifier,
            fds: vec![self.fds.get(plane.fd)?.try_clone().ok()?],
            planes: vec![DmaBufPlane { fd: 0, ..*plane }],
            crop: None,
            pointer: None,
            release: None,
        })
    }
}

#[cfg(target_os = "linux")]
impl std::fmt::Debug for DmaBuf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DmaBuf")
            .field("width", &self.width)
            .field("height", &self.height)
            .field(
                "fourcc",
                &self.fourcc.to_le_bytes().escape_ascii().to_string(),
            )
            .field("modifier", &self.modifier)
            .field("planes", &self.planes)
            .finish_non_exhaustive()
    }
}
