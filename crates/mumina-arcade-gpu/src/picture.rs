//! Finished pictures on their way from the graphics card to the window.

use std::collections::VecDeque;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mumina_arcade::abi::MAX_PICTURE_SIDE;

use crate::{Gpu, GpuError};

/// Pictures the card may work on at once. More would only add delay.
const IN_FLIGHT: usize = 2;
/// Longest wait for the card to finish a picture. Drivers reset themselves well before.
const PATIENCE: Duration = Duration::from_secs(10);

/// A picture ready to be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub width: u32,
    pub height: u32,
    /// RGBA without gaps.
    pub rgba: Vec<u8>,
}

struct Copy {
    width: u32,
    height: u32,
    /// Bytes from one row to the next.
    stride: u32,
    bgra: bool,
    buffer: wgpu::Buffer,
    mapped: mpsc::Receiver<bool>,
}

#[derive(Default)]
pub(crate) struct Pictures {
    waiting: VecDeque<Copy>,
    /// Buffers to use again.
    spare: Vec<wgpu::Buffer>,
}

impl Pictures {
    pub(crate) fn clear(&mut self) {
        self.waiting.clear();
        self.spare.clear();
    }

    pub(crate) fn waiting_bytes(&self) -> u64 {
        self.waiting
            .iter()
            .fold(0_u64, |acc, copy| acc.saturating_add(copy.buffer.size()))
    }

    pub(crate) fn present(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        used_bytes: u64,
    ) -> Result<(), GpuError> {
        use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb};
        if self.waiting.len() >= IN_FLIGHT {
            return Ok(());
        }
        let bgra = match texture.format() {
            Rgba8Unorm | Rgba8UnormSrgb => false,
            Bgra8Unorm | Bgra8UnormSrgb => true,
            other => return Err(GpuError::new(format!("a {other:?} texture can't be shown"))),
        };
        let (width, height) = (texture.width(), texture.height());
        if width > MAX_PICTURE_SIDE || height > MAX_PICTURE_SIDE {
            return Err(GpuError::new("the game's picture is too large"));
        }
        let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let size = u64::from(stride) * u64::from(height);
        let waiting_bytes = self.waiting_bytes();
        if used_bytes
            .saturating_add(waiting_bytes)
            .saturating_add(size)
            > crate::MAX_BYTES
        {
            return Err(GpuError::new("the game needs too much graphics memory"));
        }
        let buffer = self
            .spare
            .iter()
            .position(|b| b.size() == size)
            .map(|i| self.spare.swap_remove(i));
        self.spare.clear();
        let buffer = buffer.unwrap_or_else(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("picture"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let (done, mapped) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = done.send(result.is_ok());
            });
        self.waiting.push_back(Copy {
            width,
            height,
            stride,
            bgra,
            buffer,
            mapped,
        });
        Ok(())
    }
}

impl Copy {
    fn read(&self) -> Option<Shown> {
        let bytes = self.buffer.slice(..).get_mapped_range().ok()?;
        let row = self.width as usize * 4;
        let mut rgba = Vec::with_capacity(row * self.height as usize);
        for line in bytes.chunks_exact(self.stride as usize) {
            rgba.extend_from_slice(&line[..row]);
        }
        for pixel in rgba.as_chunks_mut::<4>().0 {
            if self.bgra {
                pixel.swap(0, 2);
            }
            // A window has nothing behind it.
            pixel[3] = 255;
        }
        Some(Shown {
            width: self.width,
            height: self.height,
            rgba,
        })
    }
}

impl Gpu {
    /// The newest finished picture, if there is a new one. Waits when the game is ahead of the
    /// graphics card, or with `wait` for everything it has presented.
    ///
    /// # Errors
    /// The graphics card gave up.
    pub fn take_picture(&mut self, wait: bool) -> Result<Option<Shown>, GpuError> {
        let _ = self.device.poll(wgpu::PollType::Poll);
        let deadline = Instant::now() + PATIENCE;
        let mut newest = None;
        while let Some(copy) = self.pictures.waiting.front() {
            let done = match copy.mapped.try_recv() {
                Ok(done) => done,
                Err(mpsc::TryRecvError::Disconnected) => false,
                Err(mpsc::TryRecvError::Empty)
                    if wait || self.pictures.waiting.len() > IN_FLIGHT =>
                {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    let waited = self.device.poll(wgpu::PollType::Wait {
                        submission_index: None,
                        timeout: Some(left),
                    });
                    waited.map_err(|e| GpuError::new(e.to_string()))?;
                    let left = deadline.saturating_duration_since(Instant::now());
                    copy.mapped.recv_timeout(left).unwrap_or(false)
                }
                Err(mpsc::TryRecvError::Empty) => break,
            };
            let copy = self.pictures.waiting.pop_front().expect("just seen");
            if done {
                newest = copy.read().or(newest);
                copy.buffer.unmap();
                self.pictures.spare.push(copy.buffer);
            }
        }
        self.failed()?;
        Ok(newest)
    }
}
