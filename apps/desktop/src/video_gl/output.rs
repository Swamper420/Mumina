//! The RGBA texture a viewer's pictures are drawn into, and Slint draws from.

use glow::HasContext;

use super::Gl;

/// Belongs to the OpenGL context. Slint only borrows the texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputTexture {
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
    width: u32,
    height: u32,
}

impl OutputTexture {
    pub(super) fn new(gl: &Gl, (width, height): (u32, u32)) -> Result<Self, String> {
        // SAFETY: valid calls on the current context. The caller restores the bindings.
        unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            let (w, h) = (width.cast_signed(), height.cast_signed());
            let (format, kind) = (glow::RGBA, glow::UNSIGNED_BYTE);
            let none = glow::PixelUnpackData::Slice(None);
            gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8.cast_signed(),
                w,
                h,
                0,
                format,
                kind,
                none,
            );
            smooth(gl, glow::TEXTURE_2D);
            let framebuffer = match gl.create_framebuffer() {
                Ok(framebuffer) => framebuffer,
                Err(why) => {
                    gl.delete_texture(texture);
                    return Err(why);
                }
            };
            let new = Self {
                texture,
                framebuffer,
                width,
                height,
            };
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                new.delete(gl);
                return Err(format!("no {width}x{height} target: {status:#x}"));
            }
            Ok(new)
        }
    }

    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Draw into it from now on.
    pub fn bind(&self, gl: &Gl) {
        // SAFETY: the framebuffer belongs to the current context.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            gl.viewport(0, 0, self.width.cast_signed(), self.height.cast_signed());
        }
    }

    /// What Slint shows. Only for the window of this context, until the viewer reports another
    /// texture or is removed.
    #[must_use]
    pub fn image(&self) -> slint::Image {
        // SAFETY: a texture of the window's own context, deleted only after Slint got another one.
        unsafe {
            slint::BorrowedOpenGLTextureBuilder::new_gl_2d_rgba_texture(
                self.texture.0,
                [self.width, self.height].into(),
            )
        }
        .build()
    }

    pub(super) fn delete(self, gl: &Gl) {
        // SAFETY: both were created here and are deleted once.
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_texture(self.texture);
        }
    }
}

/// Filter the bound texture smoothly and stop at its edge.
pub fn smooth(gl: &Gl, target: u32) {
    for (parameter, value) in [
        (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
        (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
        (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
        (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
    ] {
        // SAFETY: a valid setting of the bound texture.
        unsafe { gl.tex_parameter_i32(target, parameter, value.cast_signed()) };
    }
}

/// The size at which a picture fits into `tile`. Never larger than the picture, because Slint
/// enlarges just as well. A tile of no size is not laid out yet.
#[must_use]
pub fn fit((width, height): (u16, u16), (max_w, max_h): (u32, u32)) -> (u32, u32) {
    let (w, h) = (u64::from(width.max(1)), u64::from(height.max(1)));
    let (max_w, max_h) = (u64::from(max_w), u64::from(max_h));
    let (out_w, out_h) = if max_w == 0 || max_h == 0 || (w <= max_w && h <= max_h) {
        (w, h)
    } else if max_w * h <= max_h * w {
        (max_w, (h * max_w + w / 2) / w)
    } else {
        ((w * max_h + h / 2) / h, max_h)
    };
    let side = |v: u64| u32::try_from(v.max(1)).unwrap_or(u32::MAX);
    (side(out_w), side(out_h))
}
