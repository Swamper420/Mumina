//! Pictures that stay on the GPU between capture and encoder, or decoder and display.
//!
//! A surface keeps the underlying buffer alive. Whoever consumes it drops it as soon as the GPU is
//! done with it, because capture and decode pools only have a few buffers.

#[cfg(target_os = "linux")]
use std::os::fd::OwnedFd;
#[cfg(any(target_os = "linux", target_os = "windows"))]
use std::sync::Arc;

/// A picture in GPU memory. Cheap to clone.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum GpuSurface {
    #[cfg(target_os = "linux")]
    DmaBuf(Arc<DmaBuf>),
    /// A BGRA texture. Captured pictures and decoded ones look the same.
    #[cfg(target_os = "windows")]
    D3d11(Arc<crate::d3d11::D3d11Texture>),
}

impl GpuSurface {
    /// Copy the picture to CPU memory as tightly packed BGRA, for encoders that can't take it.
    pub fn read_bgra(&self, out: &mut Vec<u8>) -> Result<(), crate::VideoError> {
        match self {
            #[cfg(target_os = "windows")]
            Self::D3d11(texture) => texture.read_bgra(out),
            #[allow(unreachable_patterns)] // no other variant on some systems
            _ => {
                let _ = out;
                Err(crate::VideoError::CaptureFailed(
                    "this picture can't be copied out of the GPU".into(),
                ))
            }
        }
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
    /// Gives the buffer back to its pool when dropped.
    pub release: Option<Box<dyn Send + Sync>>,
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
