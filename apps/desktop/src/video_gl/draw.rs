//! The shaders that turn a decoded picture into RGB at the size it is shown.

use glow::HasContext;

use super::{Gl, OutputTexture};

/// Textures of one decoded picture, filtered smoothly. They belong to whoever made them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sampled {
    /// 4:2:0 BT.709 limited range: Y in `r` of a full-size `TEXTURE_2D`, Cb and Cr in `rg` of one
    /// half as wide and high.
    Nv12 {
        luma: glow::Texture,
        chroma: glow::Texture,
        size: (u32, u32),
        /// Of `luma`.
        texture_size: (u32, u32),
    },
    /// A `TEXTURE_2D` that already holds RGB. Its alpha is ignored.
    #[cfg_attr(
        not(any(target_os = "linux", windows)),
        allow(dead_code) // Used by Linux DMA-BUF and Windows D3D11 importers.
    )]
    Rgb {
        texture: glow::Texture,
        /// The picture, in the first rows and columns of the texture.
        size: (u32, u32),
        /// The whole texture.
        texture_size: (u32, u32),
    },
    /// A `TEXTURE_EXTERNAL_OES` that the driver converts to RGB itself.
    #[cfg_attr(
        not(any(target_os = "linux", target_os = "android")),
        allow(dead_code) // Used by the Linux DMA-BUF and Android importers.
    )]
    External {
        texture: glow::Texture,
        size: (u32, u32),
        texture_size: (u32, u32),
    },
}

pub const TEXTURE_EXTERNAL_OES: u32 = 0x8D65;

struct Program {
    program: glow::Program,
    /// Size of an output pixel in texture coordinates.
    pixel: Option<glow::UniformLocation>,
    /// Samples per output pixel in each direction.
    taps: Option<glow::UniformLocation>,
    /// Part of the texture that the picture covers.
    extent: Option<glow::UniformLocation>,
    /// Centre of the last pixel in the picture.
    last: Option<glow::UniformLocation>,
    /// Centre of the last chroma texel in the picture (prevents NV12 padding rows/columns from
    /// bleeding into the edge under linear filtering).
    chroma_last: Option<glow::UniformLocation>,
    /// From the centre of a luma pixel to where its chroma is.
    siting: Option<glow::UniformLocation>,
}

pub struct Draw {
    nv12: Program,
    rgb: Program,
    /// Only OpenGL ES with `GL_OES_EGL_image_external_essl3` has it.
    external: Option<Program>,
    /// Has no attributes, because the shader makes its own triangle.
    vertices: glow::VertexArray,
}

const VERTEX: &str = "
out vec2 uv;
void main() {
    // One triangle that covers the target. Row 0 of the target is the top of the picture.
    uv = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}";

/// Averages `taps` x `taps` smooth samples per output pixel, so small tiles do not flicker.
const FRAGMENT: &str = "
in vec2 uv;
out vec4 color;
uniform vec2 pixel;
uniform vec2 extent;
uniform vec2 last;
uniform int taps;
void main() {
    vec3 sum = vec3(0.0);
    for (int y = 0; y < taps; y++) {
        for (int x = 0; x < taps; x++) {
            vec2 at = uv + pixel * ((vec2(float(x), float(y)) + 0.5) / float(taps) - 0.5);
            sum += picture(min(at, last) * extent);
        }
    }
    color = vec4(clamp(to_rgb(sum / float(taps * taps)), 0.0, 1.0), 1.0);
}";

/// H.264 puts chroma on the left luma pixel of each pair unless told otherwise.
const NV12: &str = "
uniform sampler2D first;
uniform sampler2D second;
uniform vec2 siting;
uniform vec2 chroma_last;
vec3 picture(vec2 at) {
    return vec3(texture(first, at).r, texture(second, min(at + siting, chroma_last)).rg);
}
vec3 to_rgb(vec3 yuv) {
    float y = (yuv.x * 255.0 - 16.0) / 219.0;
    vec2 c = (yuv.yz * 255.0 - 128.0) / 224.0;
    return vec3(y + 1.5748 * c.y, y - 0.187324 * c.x - 0.468124 * c.y, y + 1.8556 * c.x);
}";

const RGB: &str = "
uniform sampler2D first;
vec3 picture(vec2 at) { return texture(first, at).rgb; }
vec3 to_rgb(vec3 rgb) { return rgb; }";

const EXTERNAL: &str = "
uniform samplerExternalOES first;
vec3 picture(vec2 at) { return texture(first, at).rgb; }
vec3 to_rgb(vec3 rgb) { return rgb; }";

/// Smooth samples needed so that every picture pixel counts: each covers two of them.
pub(super) fn taps(from: u32, to: u32) -> i32 {
    from.div_ceil(to.max(1) * 2).clamp(1, 8).cast_signed()
}

impl Draw {
    pub(super) fn new(gl: &Gl) -> Result<Self, String> {
        let extension = "GL_OES_EGL_image_external_essl3";
        let external = (gl.es && gl.supported_extensions().contains(extension))
            .then(|| Program::new(gl, &format!("#extension {extension} : require\n"), EXTERNAL))
            .and_then(|program| {
                program
                    .inspect_err(|e| tracing::debug!("no shader for external pictures: {e}"))
                    .ok()
            });
        Ok(Self {
            nv12: Program::new(gl, "", NV12)?,
            rgb: Program::new(gl, "", RGB)?,
            external,
            // SAFETY: valid on the current context.
            vertices: unsafe { gl.create_vertex_array() }?,
        })
    }

    /// Whether [`Sampled::External`] can be drawn.
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code) // Checked by the Linux DMA-BUF importer before falling back to external.
    )]
    #[must_use]
    pub fn has_external(&self) -> bool {
        self.external.is_some()
    }

    /// Draw `from` over all of `to`.
    pub fn draw(&self, gl: &Gl, from: Sampled, to: &OutputTexture) -> Result<(), String> {
        let flat = glow::TEXTURE_2D;
        let (program, target, textures, size, whole) = match from {
            Sampled::Nv12 {
                luma,
                chroma,
                size,
                texture_size,
            } => {
                let textures = [Some(luma), Some(chroma)];
                (&self.nv12, flat, textures, size, texture_size)
            }
            Sampled::Rgb {
                texture,
                size,
                texture_size,
            } => (&self.rgb, flat, [Some(texture), None], size, texture_size),
            Sampled::External {
                texture,
                size,
                texture_size,
            } => {
                let program = self.external.as_ref();
                let program = program.ok_or("OpenGL cannot read external pictures")?;
                let textures = [Some(texture), None];
                (program, TEXTURE_EXTERNAL_OES, textures, size, texture_size)
            }
        };
        let (width, height) = (size.0.max(1), size.1.max(1));
        let per_pixel = |(w, h): (u32, u32)| (1.0 / w.max(1) as f32, 1.0 / h.max(1) as f32);
        let texel = per_pixel(whole);
        let (out_w, out_h) = to.size();
        to.bind(gl);
        // SAFETY: the textures and the target belong to this context. The caller restores the
        // state.
        unsafe {
            gl.use_program(Some(program.program));
            let pixel = per_pixel((out_w, out_h));
            gl.uniform_2_f32(program.pixel.as_ref(), pixel.0, pixel.1);
            let taps = taps(width, out_w).max(taps(height, out_h));
            gl.uniform_1_i32(program.taps.as_ref(), taps);
            let extent = (width as f32 * texel.0, height as f32 * texel.1);
            gl.uniform_2_f32(program.extent.as_ref(), extent.0, extent.1);
            let last = (1.0 - 0.5 / width as f32, 1.0 - 0.5 / height as f32);
            gl.uniform_2_f32(program.last.as_ref(), last.0, last.1);
            let chroma_last = (
                (width.div_ceil(2) as f32 - 0.5) / whole.0.div_ceil(2).max(1) as f32,
                (height.div_ceil(2) as f32 - 0.5) / whole.1.div_ceil(2).max(1) as f32,
            );
            gl.uniform_2_f32(program.chroma_last.as_ref(), chroma_last.0, chroma_last.1);
            gl.uniform_2_f32(program.siting.as_ref(), 0.5 * texel.0, 0.0);
            for (unit, texture) in (0..).zip(textures) {
                if texture.is_some() {
                    gl.active_texture(glow::TEXTURE0 + unit);
                    gl.bind_texture(target, texture);
                }
            }
            gl.bind_vertex_array(Some(self.vertices));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            if target != flat {
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(target, None);
            }
        }
        gl.check("drawing a picture")
    }

    pub(super) fn destroy(self, gl: &Gl) {
        // SAFETY: created here, deleted once.
        unsafe {
            for program in [Some(self.nv12), Some(self.rgb), self.external]
                .into_iter()
                .flatten()
            {
                gl.delete_program(program.program);
            }
            gl.delete_vertex_array(self.vertices);
        }
    }
}

impl Program {
    fn new(gl: &Gl, extensions: &str, source: &str) -> Result<Self, String> {
        let header = if gl.es {
            format!("#version 300 es\n{extensions}precision highp float;\nprecision highp int;\n")
        } else {
            format!("#version 150\n{extensions}")
        };
        // SAFETY: valid calls on the current context; everything made here is deleted on failure.
        unsafe {
            let program = gl.create_program()?;
            let stages = [
                (glow::VERTEX_SHADER, VERTEX.to_string()),
                (glow::FRAGMENT_SHADER, format!("{source}{FRAGMENT}")),
            ];
            for (stage, text) in stages {
                let attached = gl.create_shader(stage).and_then(|shader| {
                    gl.shader_source(shader, &format!("{header}{text}"));
                    gl.compile_shader(shader);
                    let compiled = if gl.get_shader_compile_status(shader) {
                        gl.attach_shader(program, shader);
                        Ok(())
                    } else {
                        Err(gl.get_shader_info_log(shader))
                    };
                    // An attached shader lives as long as its program.
                    gl.delete_shader(shader);
                    compiled
                });
                if let Err(why) = attached {
                    gl.delete_program(program);
                    return Err(format!("shader: {why}"));
                }
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                let why = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(format!("shader: {why}"));
            }
            gl.use_program(Some(program));
            for (unit, name) in (0..).zip(["first", "second"]) {
                if let Some(at) = gl.get_uniform_location(program, name) {
                    gl.uniform_1_i32(Some(&at), unit);
                }
            }
            Ok(Self {
                program,
                pixel: gl.get_uniform_location(program, "pixel"),
                taps: gl.get_uniform_location(program, "taps"),
                extent: gl.get_uniform_location(program, "extent"),
                last: gl.get_uniform_location(program, "last"),
                chroma_last: gl.get_uniform_location(program, "chroma_last"),
                siting: gl.get_uniform_location(program, "siting"),
            })
        }
    }
}
