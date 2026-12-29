//! Where decoded pictures land: an `AImageReader` the decoder renders into, giving out either GPU
//! buffers or CPU pictures.
// Justification: `Send`/`Sync` for the NDK image types, whose functions are thread-safe, and the
// raw buffer pointer handed to the GL importer.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ndk::hardware_buffer::HardwareBufferUsage;
use ndk::media::image_reader::{AcquireResult, Image, ImageFormat, ImageReader};
use ndk::native_window::NativeWindow;

use super::sps::{ColorInfo, StreamFormat};
use super::yuv::{Plane, YuvPicture};
use crate::hw::{DecodeTarget, DecodedPicture, fit_dimensions};
use crate::{GpuSurface, VideoError};

/// Pictures the app may hold at once: shown, waiting to be shown, and one being drawn. The decoder
/// needs one more to render into, and one may be on its way.
const MAX_IMAGES: usize = 6;
const MAX_HELD: usize = MAX_IMAGES - 2;

struct Shared {
    reader: ImageReader,
    /// Frames given out and not dropped yet.
    held: AtomicUsize,
}

// SAFETY: AImageReader and AImage functions lock internally and may be called from any thread.
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

/// A decoded picture in an `AHardwareBuffer`. The buffer goes back to the decoder on drop.
pub struct HardwareFrame {
    /// Taken only on drop.
    image: Option<Image>,
    release_fence: Mutex<Option<OwnedFd>>,
    shared: Arc<Shared>,
    /// Visible size.
    pub width: u32,
    pub height: u32,
    /// Left, top, right and bottom of the visible part in texture coordinates.
    pub visible: [f32; 4],
    pub color: ColorInfo,
}

// SAFETY: see `Shared`. The image is only read until drop.
unsafe impl Send for HardwareFrame {}
unsafe impl Sync for HardwareFrame {}

impl HardwareFrame {
    /// The `AHardwareBuffer*`, valid as long as this frame.
    #[must_use]
    pub fn buffer(&self) -> Option<*mut c_void> {
        let buffer = self.image.as_ref()?.hardware_buffer().ok()?;
        Some(buffer.as_ptr().cast())
    }

    /// Tell the decoder when the GPU is done reading: a native fence that signals after the last
    /// draw. Without one, drop the frame only once the GPU has finished.
    pub fn set_release_fence(&self, fence: OwnedFd) {
        if let Ok(mut slot) = self.release_fence.lock() {
            *slot = Some(fence);
        }
    }
}

impl std::fmt::Debug for HardwareFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HardwareFrame")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("visible", &self.visible)
            .field("color", &self.color)
            .finish_non_exhaustive()
    }
}

impl Drop for HardwareFrame {
    fn drop(&mut self) {
        let fence = self.release_fence.lock().ok().and_then(|mut f| f.take());
        match (self.image.take(), fence) {
            (Some(image), Some(fence)) => image.delete_async(fence),
            (image, _) => drop(image),
        }
        self.shared.held.fetch_sub(1, Ordering::AcqRel);
    }
}

/// What the decoder renders into.
pub struct Output {
    shared: Arc<Shared>,
    pub gpu: bool,
}

impl Output {
    pub fn new(format: &StreamFormat, gpu: bool) -> Result<Self, VideoError> {
        let (image_format, usage) = if gpu {
            (
                ImageFormat::PRIVATE,
                HardwareBufferUsage::GPU_SAMPLED_IMAGE,
            )
        } else {
            (
                ImageFormat::YUV_420_888,
                HardwareBufferUsage::CPU_READ_OFTEN,
            )
        };
        let reader = ImageReader::new_with_usage(
            i32::from(format.width),
            i32::from(format.height),
            image_format,
            usage,
            MAX_IMAGES as i32,
        )
        .map_err(|e| VideoError::CodecUnavailable(format!("no buffers for decoded video: {e}")))?;
        Ok(Self {
            shared: Arc::new(Shared {
                reader,
                held: AtomicUsize::new(0),
            }),
            gpu,
        })
    }

    pub fn window(&self) -> Result<NativeWindow, VideoError> {
        self.shared
            .reader
            .window()
            .map_err(|e| VideoError::CodecUnavailable(format!("no surface for the decoder: {e}")))
    }

    /// Whether another picture may be rendered. When the app still holds too many, the decoder
    /// drops pictures instead of waiting for it.
    pub fn has_room(&self) -> bool {
        self.shared.held.load(Ordering::Acquire) < MAX_HELD
    }

    /// The newest rendered picture, if it has arrived.
    pub fn take(
        &self,
        format: &StreamFormat,
        target: &DecodeTarget,
    ) -> Result<Option<DecodedPicture>, VideoError> {
        let failed = |e| VideoError::DecodeFailed(format!("cannot read the decoded picture: {e}"));
        let image = match self.shared.reader.acquire_latest_image().map_err(failed)? {
            AcquireResult::Image(image) => image,
            AcquireResult::NoBufferAvailable | AcquireResult::MaxImagesAcquired => return Ok(None),
        };
        let timestamp_us = image
            .timestamp()
            .ok()
            .and_then(|ns| u64::try_from(ns / 1_000).ok());
        let mut picture = if self.gpu {
            self.surface(image, format)
        } else {
            cpu_picture(&image, format, target)
        }?;
        picture.timestamp_us = timestamp_us;
        Ok(Some(picture))
    }

    fn surface(&self, image: Image, format: &StreamFormat) -> Result<DecodedPicture, VideoError> {
        let desc = image
            .hardware_buffer()
            .map_err(|e| VideoError::DecodeFailed(format!("no hardware buffer: {e}")))?
            .describe();
        let area = visible_area(&image, format, (desc.width as usize, desc.height as usize));
        self.shared.held.fetch_add(1, Ordering::AcqRel);
        let frame = HardwareFrame {
            image: Some(image),
            release_fence: Mutex::new(None),
            shared: Arc::clone(&self.shared),
            width: area.width as u32,
            height: area.height as u32,
            visible: area.texture_rect(desc.width as usize, desc.height as usize),
            color: format.color,
        };
        Ok(DecodedPicture {
            width: area.width as u16,
            height: area.height as u16,
            format: crate::DecodedPixelFormat::Nv12,
            data: Vec::new(),
            surface: Some(GpuSurface::HardwareBuffer(Arc::new(frame))),
            timestamp_us: None,
        })
    }
}

/// The part of a buffer that is picture. Decoders pad to whole macroblocks and more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl Area {
    /// Texture coordinates. At a padded edge half a chroma sample is left out, so filtering never
    /// pulls in the padding.
    fn texture_rect(&self, buffer_w: usize, buffer_h: usize) -> [f32; 4] {
        let axis = |start: usize, len: usize, whole: usize| {
            let (mut a, mut b) = (start as f32, (start + len) as f32);
            if start > 0 {
                a += 1.0;
            }
            if start + len < whole {
                b -= 1.0;
            }
            (a / whole as f32, b / whole as f32)
        };
        let (u0, u1) = axis(self.left, self.width, buffer_w.max(1));
        let (v0, v1) = axis(self.top, self.height, buffer_h.max(1));
        [u0, v0, u1, v1]
    }
}

fn visible_area(image: &Image, format: &StreamFormat, (bw, bh): (usize, usize)) -> Area {
    let (sw, sh) = (usize::from(format.width), usize::from(format.height));
    let crop = image.crop_rect().ok().and_then(|c| {
        let left = usize::try_from(c.left).ok()?;
        let top = usize::try_from(c.top).ok()?;
        let right = usize::try_from(c.right).ok()?;
        let bottom = usize::try_from(c.bottom).ok()?;
        (left < right && top < bottom && right <= bw && bottom <= bh).then_some(Area {
            left,
            top,
            width: right - left,
            height: bottom - top,
        })
    });
    // Without a usable crop, or with one covering the padding, the SPS knows the size.
    match crop {
        Some(area) if area.width <= sw && area.height <= sh => area,
        Some(Area { left, top, .. }) if left + sw <= bw && top + sh <= bh => Area {
            left,
            top,
            width: sw,
            height: sh,
        },
        _ => Area {
            left: 0,
            top: 0,
            width: sw.min(bw),
            height: sh.min(bh),
        },
    }
}

fn cpu_picture(
    image: &Image,
    format: &StreamFormat,
    target: &DecodeTarget,
) -> Result<DecodedPicture, VideoError> {
    let read = || -> ndk::media_error::Result<_> {
        let size = (image.width()? as usize, image.height()? as usize);
        let mut planes = [(&[][..], 0, 0); 3];
        for (i, plane) in planes.iter_mut().enumerate() {
            let i = i as i32;
            *plane = (
                image.plane_data(i)?,
                image.plane_row_stride(i)? as usize,
                image.plane_pixel_stride(i)? as usize,
            );
        }
        Ok((size, planes))
    };
    let (size, planes) = read()
        .map_err(|e| VideoError::DecodeFailed(format!("cannot read the decoded picture: {e}")))?;
    let area = visible_area(image, format, size);
    let plane = |i: usize, shift: usize| {
        let (data, stride, step) = planes[i];
        let start = (area.top >> shift) * stride + (area.left >> shift) * step;
        Plane {
            data: data.get(start..).unwrap_or(&[]),
            stride,
            step,
        }
    };
    let (width, height) = fit_dimensions(
        area.width as u16,
        area.height as u16,
        target.max_width,
        target.max_height,
    );
    let data = YuvPicture {
        width: area.width,
        height: area.height,
        y: plane(0, 0),
        u: plane(1, 1),
        v: plane(2, 1),
        color: format.color,
    }
    .convert(target.format, width, height)?;
    Ok(DecodedPicture {
        width,
        height,
        format: target.format,
        data,
        surface: None,
        timestamp_us: None,
    })
}
