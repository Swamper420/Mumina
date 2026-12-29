//! The OpenGL context Slint draws the window with, and the state it expects back.

use std::ffi::{CStr, c_void};

use glow::HasContext;

/// Looks up an OpenGL (or EGL) function.
pub type ProcLoader<'a> = &'a dyn Fn(&CStr) -> *const c_void;

/// A function that a library or driver handed out as a pointer.
///
/// # Safety
/// `F` is a function pointer type with the signature that belongs to `found`, which is not null.
#[cfg(any(target_os = "linux", windows))]
pub(super) unsafe fn function<F: Copy>(found: *const c_void) -> F {
    const { assert!(size_of::<F>() == size_of::<*const c_void>()) };
    // SAFETY: of the same size, and the caller names the right type.
    unsafe { std::mem::transmute_copy(&found) }
}

/// A current OpenGL ES 3.0 or OpenGL 3.2 context, or a newer one.
pub struct Gl {
    api: glow::Context,
    pub es: bool,
}

impl std::ops::Deref for Gl {
    type Target = glow::Context;

    fn deref(&self) -> &glow::Context {
        &self.api
    }
}

impl Gl {
    /// # Safety
    ///
    /// A context has to be current on this thread, now and in every later use, and `load` has to
    /// return its functions.
    pub unsafe fn load(load: ProcLoader<'_>) -> Result<Self, String> {
        // glow panics without `glGetString`.
        if load(c"glGetString").is_null() {
            return Err("there is no OpenGL".into());
        }
        // SAFETY: per the contract of this function.
        let api = unsafe { glow::Context::from_loader_function_cstr(|name| load(name)) };
        let version = api.version();
        let (es, number) = (version.is_embedded, (version.major, version.minor));
        if number < if es { (3, 0) } else { (3, 2) } {
            return Err(format!("OpenGL {version:?} is too old"));
        }
        Ok(Self { api, es })
    }

    /// The first OpenGL error since the last call, if any.
    pub fn check(&self, what: &str) -> Result<(), String> {
        // SAFETY: a query on the current context.
        let first = unsafe { self.get_error() };
        if first == glow::NO_ERROR {
            return Ok(());
        }
        // Bounded, because a lost context never runs out of errors.
        for _ in 0..16 {
            // SAFETY: as above.
            if unsafe { self.get_error() } == glow::NO_ERROR {
                break;
            }
        }
        Err(format!("{what}: OpenGL error {first:#x}"))
    }
}

/// Switches that would change or hide a plain draw over the whole target.
const CAPABILITIES: [u32; 6] = [
    glow::BLEND,
    glow::CULL_FACE,
    glow::DEPTH_TEST,
    glow::DITHER,
    glow::SCISSOR_TEST,
    glow::STENCIL_TEST,
];

/// Texture units the shaders may use.
const UNITS: usize = 2;

const UNPACK: [u32; 4] = [
    glow::UNPACK_ALIGNMENT,
    glow::UNPACK_ROW_LENGTH,
    glow::UNPACK_SKIP_PIXELS,
    glow::UNPACK_SKIP_ROWS,
];

/// All state this module changes. Skia (Android) caches what it has set and never looks again, so
/// everything has to be as before when Slint goes on.
#[derive(Debug, PartialEq)]
pub struct SavedState {
    capabilities: [bool; CAPABILITIES.len()],
    color_mask: [bool; 4],
    viewport: [i32; 4],
    draw_framebuffer: Option<glow::Framebuffer>,
    read_framebuffer: Option<glow::Framebuffer>,
    program: Option<glow::Program>,
    vertex_array: Option<glow::VertexArray>,
    array_buffer: Option<glow::Buffer>,
    unpack_buffer: Option<glow::Buffer>,
    unpack: [i32; UNPACK.len()],
    active_unit: u32,
    textures: [(Option<glow::Texture>, Option<glow::Sampler>); UNITS],
}

impl SavedState {
    /// Remember the state, then set the one of a plain draw.
    pub fn take(gl: &Gl) -> Self {
        // Not ours, and it would be mistaken for the result of the next draw.
        if let Err(why) = gl.check("before drawing video") {
            tracing::debug!("{why}");
        }
        // SAFETY: queries and settings known since OpenGL ES 3.0 and OpenGL 3.2 (samplers: 3.3 or
        // the extension every such driver has).
        unsafe {
            let mut viewport = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            let active_unit = gl.get_parameter_i32(glow::ACTIVE_TEXTURE).cast_unsigned();
            let mut textures = [(None, None); UNITS];
            for (unit, bound) in (0..).zip(&mut textures) {
                gl.active_texture(glow::TEXTURE0 + unit);
                *bound = (
                    gl.get_parameter_texture(glow::TEXTURE_BINDING_2D),
                    gl.get_parameter_sampler(glow::SAMPLER_BINDING),
                );
                gl.bind_sampler(unit, None);
            }
            let saved = Self {
                capabilities: CAPABILITIES.map(|cap| gl.is_enabled(cap)),
                color_mask: gl.get_parameter_bool_array(glow::COLOR_WRITEMASK),
                viewport,
                draw_framebuffer: gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING),
                read_framebuffer: gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING),
                program: gl.get_parameter_program(glow::CURRENT_PROGRAM),
                vertex_array: gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING),
                array_buffer: gl.get_parameter_buffer(glow::ARRAY_BUFFER_BINDING),
                unpack_buffer: gl.get_parameter_buffer(glow::PIXEL_UNPACK_BUFFER_BINDING),
                unpack: UNPACK.map(|p| gl.get_parameter_i32(p)),
                active_unit,
                textures,
            };
            for cap in CAPABILITIES {
                gl.disable(cap);
            }
            gl.color_mask(true, true, true, true);
            saved
        }
    }

    #[cfg(all(test, target_os = "linux"))]
    pub fn restored(self, gl: &Gl) -> Self {
        self.put_back(gl);
        self
    }

    pub fn restore(self, gl: &Gl) {
        self.put_back(gl);
    }

    fn put_back(&self, gl: &Gl) {
        // SAFETY: puts back values the context itself reported.
        unsafe {
            for (cap, on) in CAPABILITIES.into_iter().zip(self.capabilities) {
                if on {
                    gl.enable(cap);
                } else {
                    gl.disable(cap);
                }
            }
            let [r, g, b, a] = self.color_mask;
            gl.color_mask(r, g, b, a);
            let [x, y, w, h] = self.viewport;
            gl.viewport(x, y, w, h);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.draw_framebuffer);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.read_framebuffer);
            gl.use_program(self.program);
            gl.bind_vertex_array(self.vertex_array);
            gl.bind_buffer(glow::ARRAY_BUFFER, self.array_buffer);
            gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, self.unpack_buffer);
            for (parameter, value) in UNPACK.into_iter().zip(self.unpack) {
                gl.pixel_store_i32(parameter, value);
            }
            for (unit, (texture, sampler)) in (0..).zip(self.textures) {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, texture);
                gl.bind_sampler(unit, sampler);
            }
            gl.active_texture(self.active_unit);
        }
    }
}
