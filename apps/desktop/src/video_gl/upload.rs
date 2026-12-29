//! Brings NV12 pictures from CPU memory to the GPU without a copy on the UI thread: the viewer's
//! thread writes into mapped pixel buffers, and the driver takes them from there.

use std::ptr::NonNull;

use glow::HasContext;

use super::feed::{Feed, Mapped, Shown};
use super::{Gl, Sampled, output};

/// One is written, one waits for the next draw, one is just drawn.
const BUFFERS: usize = 3;

#[derive(Clone, Copy)]
struct Planes {
    luma: glow::Texture,
    chroma: glow::Texture,
    size: (u32, u32),
}

/// The OpenGL side of one viewer's uploads.
#[derive(Default)]
pub struct Upload {
    planes: Option<Planes>,
}

impl Upload {
    /// Make the buffers that the viewer's thread waits for.
    pub fn serve(&mut self, gl: &Gl, feed: &Feed) {
        let Some(len) = feed.wanted() else { return };
        delete_buffers(gl, feed);
        for _ in 0..BUFFERS {
            match new_buffer(gl, len) {
                Ok(buffer) => feed.give(buffer),
                Err(why) => {
                    tracing::warn!("no memory for video uploads: {why}");
                    feed.limit(super::Route::Rgba);
                    return;
                }
            }
        }
    }

    /// Fill the textures from `staged` and give it back for the next picture.
    pub fn upload(
        &mut self,
        gl: &Gl,
        feed: &Feed,
        staged: Mapped,
        shown: Shown,
    ) -> Result<Sampled, String> {
        let size = (u32::from(shown.width), u32::from(shown.height));
        // SAFETY: the buffer is mapped, belongs to this context, and nobody else has it.
        let intact = unsafe {
            gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, Some(staged.buffer));
            gl.unmap_buffer(glow::PIXEL_UNPACK_BUFFER);
            gl.get_error() == glow::NO_ERROR
        };
        let planes = if intact {
            self.planes(gl, size)
        } else {
            Err("the driver lost the picture".into())
        };
        if let Ok(planes) = &planes {
            // SAFETY: the buffer holds a whole NV12 picture of this size (`Feed::put_bytes`).
            unsafe {
                gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, Some(staged.buffer));
                fill(gl, planes.luma, glow::RED, size, 0);
                let chroma = (size.0 / 2, size.1 / 2);
                fill(gl, planes.chroma, glow::RG, chroma, size.0 * size.1);
            }
        }
        // Mapping anew hands out fresh memory while the GPU still reads the old one.
        match map(gl, staged.buffer, staged.len) {
            Ok(buffer) => feed.give(buffer),
            // SAFETY: nobody else knows the buffer any more.
            Err(_) => unsafe { gl.delete_buffer(staged.buffer) },
        }
        let planes = planes?;
        gl.check("uploading a picture")?;
        Ok(Sampled::Nv12 {
            luma: planes.luma,
            chroma: planes.chroma,
            size,
            texture_size: size,
        })
    }

    fn planes(&mut self, gl: &Gl, size: (u32, u32)) -> Result<Planes, String> {
        if let Some(planes) = self.planes.filter(|p| p.size == size) {
            return Ok(planes);
        }
        self.delete_planes(gl);
        let luma = plane(gl, glow::R8, glow::RED, size)?;
        let chroma = plane(gl, glow::RG8, glow::RG, (size.0 / 2, size.1 / 2))
            // SAFETY: made just now.
            .inspect_err(|_| unsafe { gl.delete_texture(luma) })?;
        Ok(*self.planes.insert(Planes { luma, chroma, size }))
    }

    fn delete_planes(&mut self, gl: &Gl) {
        if let Some(planes) = self.planes.take() {
            // SAFETY: created by `plane`, deleted once.
            unsafe {
                gl.delete_texture(planes.luma);
                gl.delete_texture(planes.chroma);
            }
        }
    }

    pub fn free(&mut self, gl: &Gl, feed: &Feed) {
        self.delete_planes(gl);
        delete_buffers(gl, feed);
    }
}

fn delete_buffers(gl: &Gl, feed: &Feed) {
    for buffer in feed.take_buffers() {
        // SAFETY: nobody writes to it any more. Deleting unmaps it.
        unsafe { gl.delete_buffer(buffer.buffer) };
    }
}

fn new_buffer(gl: &Gl, len: usize) -> Result<Mapped, String> {
    let size = i32::try_from(len).map_err(|_| "too large".to_string())?;
    // SAFETY: valid calls on the current context.
    let buffer = unsafe {
        let buffer = gl.create_buffer()?;
        gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, Some(buffer));
        gl.buffer_data_size(glow::PIXEL_UNPACK_BUFFER, size, glow::STREAM_DRAW);
        buffer
    };
    // SAFETY: nobody else knows the buffer.
    map(gl, buffer, len).inspect_err(|_| unsafe { gl.delete_buffer(buffer) })
}

fn map(gl: &Gl, buffer: glow::Buffer, len: usize) -> Result<Mapped, String> {
    let size = i32::try_from(len).map_err(|_| "too large".to_string())?;
    // SAFETY: the buffer is `len` long and not mapped.
    let memory = unsafe {
        gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, Some(buffer));
        let access = glow::MAP_WRITE_BIT | glow::MAP_INVALIDATE_BUFFER_BIT;
        let memory = gl.map_buffer_range(glow::PIXEL_UNPACK_BUFFER, 0, size, access);
        gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
        memory
    };
    let memory = NonNull::new(memory).ok_or("the driver maps no buffer")?;
    Ok(Mapped {
        buffer,
        memory,
        len,
    })
}

fn plane(
    gl: &Gl,
    internal: u32,
    format: u32,
    (width, height): (u32, u32),
) -> Result<glow::Texture, String> {
    // SAFETY: allocates without reading any memory. The caller restores the bindings.
    unsafe {
        let texture = gl.create_texture()?;
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            internal.cast_signed(),
            width.cast_signed(),
            height.cast_signed(),
            0,
            format,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        output::smooth(gl, glow::TEXTURE_2D);
        Ok(texture)
    }
}

/// Copy a tightly packed plane from the bound pixel buffer.
///
/// # Safety
///
/// The buffer has to hold the whole plane at `offset`.
unsafe fn fill(
    gl: &Gl,
    texture: glow::Texture,
    format: u32,
    (width, height): (u32, u32),
    offset: u32,
) {
    // SAFETY: per the contract.
    unsafe {
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        for (parameter, value) in [
            (glow::UNPACK_ALIGNMENT, 1),
            (glow::UNPACK_ROW_LENGTH, 0),
            (glow::UNPACK_SKIP_PIXELS, 0),
            (glow::UNPACK_SKIP_ROWS, 0),
        ] {
            gl.pixel_store_i32(parameter, value);
        }
        gl.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            0,
            0,
            width.cast_signed(),
            height.cast_signed(),
            format,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::BufferOffset(offset),
        );
    }
}
