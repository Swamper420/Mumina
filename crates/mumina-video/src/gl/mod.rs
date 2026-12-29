//! Scaling, conversion to NV12 and drawing the pointer on the GPU, for pictures that never leave
//! it (Linux DMA-BUFs).
// Justification: OpenGL ES is a C API. `egl.rs` checks that every function exists; the calls here
// pass live objects of the one context they were created in and buffers of the size they claim.
#![allow(unsafe_code)]

mod egl;
mod shaders;

use std::ffi::{CString, c_void};
use std::ptr;
use std::sync::Arc;

#[expect(unused_imports, reason = "for the PipeWire capture")]
pub(crate) use egl::MODIFIER_INVALID;
use egl::{GlContext, unavailable};

use crate::VideoError;
use crate::capture::cursor::CursorImage;
use crate::gpu::DmaBuf;

const TEXTURE_2D: u32 = 0x0DE1;
const TEXTURE_EXTERNAL: u32 = 0x8D65;
const FRAMEBUFFER: u32 = 0x8D40;
const PIXEL_PACK_BUFFER: u32 = 0x88EB;
const BLEND: u32 = 0x0BE2;
const LINEAR: i32 = 0x2601;
const CLAMP_TO_EDGE: i32 = 0x812F;
const UNSIGNED_BYTE: u32 = 0x1401;
const RED: u32 = 0x1903;
const RG: u32 = 0x8227;
const RGBA: u32 = 0x1908;
const R8: u32 = 0x8229;
const RG8: u32 = 0x822B;
const RGBA8: u32 = 0x8058;
/// How long the GPU may take for one picture.
const GPU_TIMEOUT_NS: u64 = 1_000_000_000;

pub(crate) const FOURCC_NV12: u32 = u32::from_le_bytes(*b"NV12");
pub(crate) const FOURCC_XR24: u32 = u32::from_le_bytes(*b"XR24");
const FOURCC_R8: u32 = u32::from_le_bytes(*b"R8  ");
const FOURCC_GR88: u32 = u32::from_le_bytes(*b"GR88");

/// A texture that is drawn into.
#[derive(Clone, Copy)]
struct Target {
    texture: u32,
    framebuffer: u32,
    width: u32,
    height: u32,
}

struct Program {
    id: u32,
    dst: i32,
    src: i32,
    plane: i32,
    spread: i32,
    bounds: i32,
}

/// Targets the converter keeps to read pixels back from.
struct Readback {
    format: u32,
    target: Target,
}

/// Converts DMA-BUF pictures on the GPU.
pub(crate) struct Converter {
    context: GlContext,
    picture: Program,
    pointer: Program,
    /// The pointer image on the GPU.
    cursor: Option<(Arc<CursorImage>, u32)>,
    /// Encoder pictures seen so far, by the number the encoder gives them: luma and chroma.
    encoder_targets: Vec<(u64, [Target; 2])>,
    readback: Vec<Readback>,
    pixel_buffer: u32,
}

impl Converter {
    /// `render_node` picks the GPU, `None` takes the first.
    pub fn new(render_node: Option<&str>) -> Result<Self, VideoError> {
        let context = GlContext::new(render_node)?;
        let (picture, pointer, pixel_buffer) = context.run(|c| {
            let mut pixel_buffer = 0;
            // SAFETY: one name is written.
            unsafe { (c.gl.gen_buffers)(1, &mut pixel_buffer) };
            Ok((
                program(c, &shaders::picture())?,
                program(c, &shaders::pointer())?,
                pixel_buffer,
            ))
        })?;
        Ok(Self {
            context,
            picture,
            pointer,
            cursor: None,
            encoder_targets: Vec::new(),
            readback: Vec::new(),
            pixel_buffer,
        })
    }

    /// Layouts in which this GPU can read `fourcc` pictures.
    #[expect(dead_code, reason = "for the PipeWire capture")]
    pub fn modifiers(&self, fourcc: u32) -> Vec<u64> {
        self.context.modifiers(fourcc)
    }

    /// Whether this GPU can read `buffer`.
    #[expect(dead_code, reason = "for the PipeWire capture")]
    pub fn can_read(&self, buffer: &DmaBuf) -> bool {
        self.context.import(buffer).is_some()
    }

    /// Scale and convert `source` into a picture of the encoder's pool, waiting until it is done.
    /// `id` tells the pool's pictures apart; `output` describes this one if it is new.
    pub fn draw_nv12(
        &mut self,
        source: &DmaBuf,
        id: u64,
        output: impl FnOnce() -> Option<DmaBuf>,
    ) -> Result<(), VideoError> {
        self.prepare_cursor(source)?;
        let known = self.encoder_targets.iter().find(|(known, _)| *known == id);
        let known = known.map(|(_, targets)| *targets);
        let targets = self.context.run(|c| {
            let targets = match known {
                Some(targets) => targets,
                None => encoder_targets(
                    c,
                    &output().ok_or_else(|| unavailable("the encoder keeps its pictures"))?,
                )?,
            };
            self.draw(c, source, &targets[0], shaders::PLANE_Y)?;
            self.draw(c, source, &targets[1], shaders::PLANE_UV)?;
            finish(c)?;
            Ok(targets)
        })?;
        if known.is_none() {
            self.encoder_targets.push((id, targets));
        }
        Ok(())
    }

    /// Scale and convert `source` to tightly packed NV12 in CPU memory.
    pub fn read_nv12(
        &mut self,
        source: &DmaBuf,
        width: u32,
        height: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), VideoError> {
        self.prepare_cursor(source)?;
        let luma = self.readback_target(R8, width, height)?;
        let chroma = self.readback_target(RG8, width / 2, height / 2)?;
        let split = (width * height) as usize;
        out.resize(split * 3 / 2, 0);
        self.context.run(|c| {
            self.draw(c, source, &luma, shaders::PLANE_Y)?;
            self.draw(c, source, &chroma, shaders::PLANE_UV)?;
            self.read_back(c, &[(luma, RED, 1), (chroma, RG, 2)], out)
        })
    }

    /// Copy `source` to tightly packed BGRA in CPU memory, with the pointer drawn in.
    pub fn read_bgra(&mut self, source: &DmaBuf, out: &mut Vec<u8>) -> Result<(), VideoError> {
        self.prepare_cursor(source)?;
        let (_, _, width, height) = source.visible();
        let target = self.readback_target(RGBA8, width, height)?;
        out.resize((width * height * 4) as usize, 0);
        self.context.run(|c| {
            self.draw(c, source, &target, shaders::PLANE_BGRA)?;
            self.read_back(c, &[(target, RGBA, 4)], out)
        })
    }

    /// A new picture on the GPU with these BGRA pixels.
    pub fn upload(&self, width: u32, height: u32, bgra: &[u8]) -> Result<DmaBuf, VideoError> {
        if bgra.len() != (width * height * 4) as usize || bgra.is_empty() {
            return Err(VideoError::InvalidFrame("wrong number of pixels".into()));
        }
        self.context.run(|c| {
            let texture = texture(c, TEXTURE_2D);
            // SAFETY: the length of `bgra` is checked above.
            unsafe {
                let (w, h) = (width as i32, height as i32);
                (c.gl.tex_storage_2d)(TEXTURE_2D, 1, RGBA8, w, h);
                (c.gl.tex_sub_image_2d)(
                    TEXTURE_2D,
                    0,
                    0,
                    0,
                    w,
                    h,
                    RGBA,
                    UNSIGNED_BYTE,
                    bgra.as_ptr().cast(),
                );
            }
            // The bytes went in as if they were RGBA, and come out as what they are.
            let shared = c.share_texture(texture, (width, height), FOURCC_XR24);
            let done = finish(c);
            // SAFETY: a texture of this context.
            unsafe { (c.gl.delete_textures)(1, &texture) };
            done.and(shared)
        })
    }

    fn readback_target(
        &mut self,
        format: u32,
        width: u32,
        height: u32,
    ) -> Result<Target, VideoError> {
        if let Some(at) = self.readback.iter().position(|r| r.format == format) {
            let old = self.readback[at].target;
            if (old.width, old.height) == (width, height) {
                return Ok(old);
            }
            self.readback.swap_remove(at);
            self.context.run(|c| {
                delete_target(c, &old);
                Ok(())
            })?;
        }
        let target = self.context.run(|c| {
            let texture = texture(c, TEXTURE_2D);
            // SAFETY: the new texture is bound.
            unsafe { (c.gl.tex_storage_2d)(TEXTURE_2D, 1, format, width as i32, height as i32) };
            target(c, texture, width, height)
        })?;
        self.readback.push(Readback { format, target });
        Ok(target)
    }

    /// Upload the pointer image of `source` if it is not the one from last time.
    fn prepare_cursor(&mut self, source: &DmaBuf) -> Result<(), VideoError> {
        let Some(overlay) = &source.pointer else {
            return Ok(());
        };
        if self
            .cursor
            .as_ref()
            .is_some_and(|(image, _)| Arc::ptr_eq(image, &overlay.image))
        {
            return Ok(());
        }
        let old = self.cursor.take();
        let image = &overlay.image;
        let texture = self.context.run(|c| {
            if let Some((_, old)) = old {
                // SAFETY: a texture of this context.
                unsafe { (c.gl.delete_textures)(1, &old) };
            }
            let texture = texture(c, TEXTURE_2D);
            let (w, h) = (image.width as i32, image.height as i32);
            // SAFETY: `CursorImage` guarantees `w * h` pixels of four bytes.
            unsafe {
                (c.gl.tex_storage_2d)(TEXTURE_2D, 1, RGBA8, w, h);
                (c.gl.tex_sub_image_2d)(
                    TEXTURE_2D,
                    0,
                    0,
                    0,
                    w,
                    h,
                    RGBA,
                    UNSIGNED_BYTE,
                    image.bgra().as_ptr().cast(),
                );
            }
            Ok(texture)
        })?;
        self.cursor = Some((Arc::clone(image), texture));
        Ok(())
    }

    /// Fill one plane from `source`, then draw the pointer over it.
    fn draw(
        &self,
        c: &GlContext,
        source: &DmaBuf,
        target: &Target,
        plane: i32,
    ) -> Result<(), VideoError> {
        let image = c
            .import(source)
            .ok_or_else(|| unavailable("this picture can't be read"))?;
        let (crop_x, crop_y, crop_w, crop_h) = source.visible();
        let (crop_x, crop_y) = (crop_x as f32, crop_y as f32);
        let (crop_w, crop_h) = (crop_w as f32, crop_h as f32);
        let (full_w, full_h) = (source.width as f32, source.height as f32);
        let chroma = plane == shaders::PLANE_UV;
        // Source pixels per output pixel (of luma, for chroma).
        let subsampling = if chroma { 2.0 } else { 1.0 };
        let step_x = crop_w / (target.width as f32 * subsampling);
        let step_y = crop_h / (target.height as f32 * subsampling);
        // Four samples spread over an output pixel when that covers several source pixels.
        // Chroma sits on the left one of its two luma columns.
        let shrinks = |step: f32| if step > 1.01 { 1.0 } else { 0.0 };
        let (spread_x, spread_y, shift_x) = if chroma {
            (step_x * 0.5, step_y * 0.5 * shrinks(step_y), step_x * -0.5)
        } else {
            (
                step_x * 0.25 * shrinks(step_x),
                step_y * 0.25 * shrinks(step_y),
                0.0,
            )
        };

        // SAFETY: programs, textures and framebuffers of this context, which is current.
        unsafe {
            let gl = &c.gl;
            (gl.bind_framebuffer)(FRAMEBUFFER, target.framebuffer);
            (gl.viewport)(0, 0, target.width as i32, target.height as i32);
            (gl.disable)(BLEND);
            (gl.active_texture)(0x84C0);
            let input = texture(c, TEXTURE_EXTERNAL);
            image.bind(TEXTURE_EXTERNAL);
            let p = &self.picture;
            (gl.use_program)(p.id);
            (gl.uniform_1i)(p.plane, plane);
            (gl.uniform_4f)(p.dst, -1.0, -1.0, 1.0, 1.0);
            (gl.uniform_4f)(
                p.src,
                (crop_x + shift_x) / full_w,
                crop_y / full_h,
                (crop_x + crop_w + shift_x) / full_w,
                (crop_y + crop_h) / full_h,
            );
            (gl.uniform_4f)(
                p.bounds,
                (crop_x + 0.5) / full_w,
                (crop_y + 0.5) / full_h,
                (crop_x + crop_w - 0.5) / full_w,
                (crop_y + crop_h - 0.5) / full_h,
            );
            (gl.uniform_2f)(p.spread, spread_x / full_w, spread_y / full_h);
            (gl.draw_arrays)(5, 0, 4);

            if let (Some(overlay), Some((shape, texture))) = (&source.pointer, &self.cursor) {
                let p = &self.pointer;
                let (w, h) = (shape.width as f32, shape.height as f32);
                let clip = |pos: f32, size: f32| pos / size * 2.0 - 1.0;
                let left = overlay.x as f32 - crop_x - shift_x;
                let top = overlay.y as f32 - crop_y;
                (gl.enable)(BLEND);
                (gl.blend_func)(1, 0x0303); // premultiplied: ONE, ONE_MINUS_SRC_ALPHA
                (gl.bind_texture)(TEXTURE_2D, *texture);
                (gl.use_program)(p.id);
                (gl.uniform_1i)(p.plane, plane);
                (gl.uniform_4f)(
                    p.dst,
                    clip(left, crop_w),
                    clip(top, crop_h),
                    clip(left + w, crop_w),
                    clip(top + h, crop_h),
                );
                (gl.uniform_4f)(p.src, 0.0, 0.0, 1.0, 1.0);
                (gl.uniform_4f)(p.bounds, 0.0, 0.0, 1.0, 1.0);
                (gl.uniform_2f)(p.spread, spread_x / w, spread_y / h);
                (gl.draw_arrays)(5, 0, 4);
            }
            (gl.delete_textures)(1, &input);
            match (gl.get_error)() {
                0 => Ok(()),
                code => Err(unavailable(format!("OpenGL error {code:#x}"))),
            }
        }
    }

    /// Copy finished targets into `out`, one after the other, with rows of `width * bytes`.
    fn read_back(
        &self,
        c: &GlContext,
        targets: &[(Target, u32, u32)],
        out: &mut [u8],
    ) -> Result<(), VideoError> {
        // SAFETY: the pixel buffer is as large as all targets together, and so is `out`.
        unsafe {
            let gl = &c.gl;
            (gl.bind_buffer)(PIXEL_PACK_BUFFER, self.pixel_buffer);
            (gl.buffer_data)(PIXEL_PACK_BUFFER, out.len() as isize, ptr::null(), 0x88E1);
            (gl.pixel_store_i)(0x0D05, 1); // PACK_ALIGNMENT
            let mut offset = 0usize;
            for (target, format, bytes) in targets {
                (gl.bind_framebuffer)(FRAMEBUFFER, target.framebuffer);
                (gl.read_pixels)(
                    0,
                    0,
                    target.width as i32,
                    target.height as i32,
                    *format,
                    UNSIGNED_BYTE,
                    ptr::without_provenance_mut::<c_void>(offset),
                );
                offset += (target.width * target.height * bytes) as usize;
            }
            debug_assert!(offset <= out.len());
            let waited = finish(c);
            let mapped = (gl.map_buffer)(PIXEL_PACK_BUFFER, 0, out.len() as isize, 1);
            if !mapped.is_null() {
                ptr::copy_nonoverlapping(mapped.cast::<u8>(), out.as_mut_ptr(), out.len());
                (gl.unmap_buffer)(PIXEL_PACK_BUFFER);
            }
            (gl.bind_buffer)(PIXEL_PACK_BUFFER, 0);
            waited?;
            if mapped.is_null() || (gl.get_error)() != 0 {
                return Err(unavailable("reading the picture back failed"));
            }
            Ok(())
        }
    }
}

impl Drop for Converter {
    fn drop(&mut self) {
        let _ = self.context.run(|c| {
            for (_, targets) in &self.encoder_targets {
                targets.iter().for_each(|t| delete_target(c, t));
            }
            self.readback
                .iter()
                .for_each(|r| delete_target(c, &r.target));
            // SAFETY: objects of this context; zero names are ignored.
            unsafe {
                if let Some((_, texture)) = &self.cursor {
                    (c.gl.delete_textures)(1, texture);
                }
                (c.gl.delete_buffers)(1, &self.pixel_buffer);
                (c.gl.delete_program)(self.picture.id);
                (c.gl.delete_program)(self.pointer.id);
            }
            Ok(())
        });
    }
}

/// The planes of an encoder's NV12 picture as things to draw into.
fn encoder_targets(c: &GlContext, output: &DmaBuf) -> Result<[Target; 2], VideoError> {
    let plane = |index: usize, fourcc: u32, shrink: u32| {
        let (width, height) = (output.width / shrink, output.height / shrink);
        let image = output
            .plane_as(index, fourcc, width, height)
            .and_then(|plane| {
                let imported = c.import(&plane)?;
                let texture = texture(c, TEXTURE_2D);
                imported.bind(TEXTURE_2D);
                Some(texture)
            })
            .ok_or_else(|| unavailable("the encoder's pictures can't be drawn into"))?;
        target(c, image, width, height)
    };
    let luma = plane(0, FOURCC_R8, 1)?;
    plane(1, FOURCC_GR88, 2)
        .map(|chroma| [luma, chroma])
        .inspect_err(|_| delete_target(c, &luma))
}

/// Wait until the GPU has done everything so far.
fn finish(c: &GlContext) -> Result<(), VideoError> {
    // SAFETY: the fence is created and deleted here.
    let done = unsafe {
        let fence = (c.gl.fence_sync)(0x9117, 0);
        let status = (c.gl.client_wait_sync)(fence, 1, GPU_TIMEOUT_NS);
        (c.gl.delete_sync)(fence);
        matches!(status, 0x911A | 0x911C)
    };
    if done {
        Ok(())
    } else {
        Err(unavailable("the GPU did not finish in time"))
    }
}

/// A new texture, bound to `kind`.
fn texture(c: &GlContext, kind: u32) -> u32 {
    let mut id = 0;
    // SAFETY: one name is written; the parameters exist for both kinds of texture.
    unsafe {
        (c.gl.gen_textures)(1, &mut id);
        (c.gl.bind_texture)(kind, id);
        for (name, value) in [
            (0x2801, LINEAR),
            (0x2800, LINEAR),
            (0x2802, CLAMP_TO_EDGE),
            (0x2803, CLAMP_TO_EDGE),
        ] {
            (c.gl.tex_parameter_i)(kind, name, value);
        }
    }
    id
}

/// Takes over `texture`.
fn target(c: &GlContext, texture: u32, width: u32, height: u32) -> Result<Target, VideoError> {
    let mut target = Target {
        texture,
        framebuffer: 0,
        width,
        height,
    };
    // SAFETY: a texture of this context, which is current.
    let status = unsafe {
        (c.gl.gen_framebuffers)(1, &mut target.framebuffer);
        (c.gl.bind_framebuffer)(FRAMEBUFFER, target.framebuffer);
        (c.gl.framebuffer_texture)(FRAMEBUFFER, 0x8CE0, TEXTURE_2D, texture, 0);
        (c.gl.check_framebuffer)(FRAMEBUFFER)
    };
    if status == 0x8CD5 {
        Ok(target)
    } else {
        delete_target(c, &target);
        Err(unavailable(format!(
            "can't draw into this kind of picture ({status:#x})"
        )))
    }
}

fn delete_target(c: &GlContext, target: &Target) {
    // SAFETY: names of this context, deleted once.
    unsafe {
        (c.gl.delete_framebuffers)(1, &target.framebuffer);
        (c.gl.delete_textures)(1, &target.texture);
    }
}

fn program(c: &GlContext, fragment: &str) -> Result<Program, VideoError> {
    let compile = |kind: u32, source: &str| {
        let source = CString::new(source).map_err(|_| unavailable("bad shader"))?;
        // SAFETY: NUL-terminated source; the log buffer has the length passed.
        unsafe {
            let shader = (c.gl.create_shader)(kind);
            (c.gl.shader_source)(shader, 1, &source.as_ptr(), ptr::null());
            (c.gl.compile_shader)(shader);
            let mut ok = 0;
            (c.gl.get_shader_iv)(shader, 0x8B81, &mut ok);
            if ok != 0 {
                return Ok(shader);
            }
            let mut log = [0u8; 512];
            let mut len = 0;
            (c.gl.get_shader_log)(shader, 511, &mut len, log.as_mut_ptr().cast());
            (c.gl.delete_shader)(shader);
            let log = String::from_utf8_lossy(&log[..len.max(0) as usize]).into_owned();
            Err(unavailable(format!("shader: {log}")))
        }
    };
    let vertex = compile(0x8B31, shaders::VERTEX)?;
    let fragment = compile(0x8B30, fragment)?;
    // SAFETY: two compiled shaders; uniform names are NUL-terminated.
    unsafe {
        let id = (c.gl.create_program)();
        for shader in [vertex, fragment] {
            (c.gl.attach_shader)(id, shader);
            (c.gl.delete_shader)(shader);
        }
        (c.gl.link_program)(id);
        let mut ok = 0;
        (c.gl.get_program_iv)(id, 0x8B82, &mut ok);
        if ok == 0 {
            (c.gl.delete_program)(id);
            return Err(unavailable("shaders don't link"));
        }
        let uniform = |name: &std::ffi::CStr| (c.gl.get_uniform)(id, name.as_ptr());
        Ok(Program {
            id,
            dst: uniform(c"dst"),
            src: uniform(c"src"),
            plane: uniform(c"plane"),
            spread: uniform(c"spread"),
            bounds: uniform(c"bounds"),
        })
    }
}
