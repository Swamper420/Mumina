//! An OpenGL ES context without a window, and pictures in GPU memory as textures.
//!
//! EGL is loaded at runtime. Everything else comes from `eglGetProcAddress`, so there is nothing
//! to link and nothing to install to build this.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::ptr;

use tracing::debug;

use crate::VideoError;
use crate::gpu::{DmaBuf, DmaBufPlane};

type Display = *mut c_void;
type Context = *mut c_void;
type Image = *mut c_void;
type Device = *mut c_void;

const EGL_DEVICE_PLATFORM: u32 = 0x313F;
const EGL_SURFACELESS_PLATFORM: u32 = 0x31DD;
const EGL_NONE: i32 = 0x3038;
const EGL_WIDTH: i32 = 0x3057;
const EGL_HEIGHT: i32 = 0x3056;
const EGL_EXTENSIONS: i32 = 0x3055;
const EGL_OPENGL_ES_API: u32 = 0x30A0;
const EGL_CONTEXT_MAJOR: i32 = 0x3098;
const EGL_DRM_RENDER_NODE_FILE: i32 = 0x3377;
const EGL_LINUX_DMA_BUF: u32 = 0x3270;
const EGL_DRM_FOURCC: i32 = 0x3271;
/// `(fd, offset, pitch, modifier low, modifier high)` attributes of each plane.
const EGL_PLANES: [(i32, i32, i32, i32, i32); 4] = [
    (0x3272, 0x3273, 0x3274, 0x3443, 0x3444),
    (0x3275, 0x3276, 0x3277, 0x3445, 0x3446),
    (0x3278, 0x3279, 0x327A, 0x3447, 0x3448),
    (0x3440, 0x3441, 0x3442, 0x3449, 0x344A),
];
const EGL_YUV_COLOR_SPACE_HINT: i32 = 0x327B;
const EGL_ITU_REC709: i32 = 0x3280;
const EGL_SAMPLE_RANGE_HINT: i32 = 0x327C;
const EGL_YUV_NARROW_RANGE: i32 = 0x3283;

/// Layout nobody described: whatever the driver finds out by itself.
pub const MODIFIER_INVALID: u64 = 0x00FF_FFFF_FFFF_FFFF;

macro_rules! api {
    ($(#[$meta:meta])* $name:ident { $($field:ident = $symbol:literal: fn($($arg:ty),*) $(-> $ret:ty)?;)* }) => {
        $(#[$meta])*
        pub(super) struct $name { $(pub $field: unsafe extern "system" fn($($arg),*) $(-> $ret)?,)* }

        impl $name {
            fn load(lookup: &dyn Fn(&CStr) -> *mut c_void) -> Result<Self, VideoError> {
                Ok(Self { $($field: {
                    let address = lookup($symbol);
                    if address.is_null() {
                        return Err(unavailable(format!("no {}", $symbol.to_string_lossy())));
                    }
                    // SAFETY: the driver exports this symbol with the signature of the OpenGL ES
                    // and EGL specifications, which the declaration repeats.
                    unsafe { std::mem::transmute::<*mut c_void, unsafe extern "system" fn($($arg),*) $(-> $ret)?>(address) }
                },)* })
            }
        }
    };
}

api!(Egl {
    query_string = c"eglQueryString": fn(Display, i32) -> *const c_char;
    get_platform_display = c"eglGetPlatformDisplayEXT": fn(u32, *mut c_void, *const i32) -> Display;
    query_devices = c"eglQueryDevicesEXT": fn(i32, *mut Device, *mut i32) -> u32;
    query_device_string = c"eglQueryDeviceStringEXT": fn(Device, i32) -> *const c_char;
    initialize = c"eglInitialize": fn(Display, *mut i32, *mut i32) -> u32;
    bind_api = c"eglBindAPI": fn(u32) -> u32;
    create_context = c"eglCreateContext": fn(Display, *mut c_void, Context, *const i32) -> Context;
    destroy_context = c"eglDestroyContext": fn(Display, Context) -> u32;
    make_current = c"eglMakeCurrent": fn(Display, *mut c_void, *mut c_void, Context) -> u32;
    get_error = c"eglGetError": fn() -> i32;
    create_image = c"eglCreateImageKHR": fn(Display, Context, u32, *mut c_void, *const i32) -> Image;
    destroy_image = c"eglDestroyImageKHR": fn(Display, Image) -> u32;
    query_modifiers = c"eglQueryDmaBufModifiersEXT": fn(Display, i32, i32, *mut u64, *mut u32, *mut i32) -> u32;
});

api!(
    /// Turning textures into DMA-BUFs, which not every driver offers.
    Export {
        query = c"eglExportDMABUFImageQueryMESA": fn(Display, Image, *mut i32, *mut i32, *mut u64) -> u32;
        export = c"eglExportDMABUFImageMESA": fn(Display, Image, *mut i32, *mut i32, *mut i32) -> u32;
    }
);

api!(Gles {
    get_error = c"glGetError": fn() -> u32;
    get_string = c"glGetString": fn(u32) -> *const c_char;
    gen_textures = c"glGenTextures": fn(i32, *mut u32);
    delete_textures = c"glDeleteTextures": fn(i32, *const u32);
    bind_texture = c"glBindTexture": fn(u32, u32);
    active_texture = c"glActiveTexture": fn(u32);
    tex_parameter_i = c"glTexParameteri": fn(u32, u32, i32);
    tex_storage_2d = c"glTexStorage2D": fn(u32, i32, u32, i32, i32);
    tex_sub_image_2d = c"glTexSubImage2D": fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
    image_target_texture = c"glEGLImageTargetTexture2DOES": fn(u32, Image);
    gen_framebuffers = c"glGenFramebuffers": fn(i32, *mut u32);
    delete_framebuffers = c"glDeleteFramebuffers": fn(i32, *const u32);
    bind_framebuffer = c"glBindFramebuffer": fn(u32, u32);
    framebuffer_texture = c"glFramebufferTexture2D": fn(u32, u32, u32, u32, i32);
    check_framebuffer = c"glCheckFramebufferStatus": fn(u32) -> u32;
    create_shader = c"glCreateShader": fn(u32) -> u32;
    shader_source = c"glShaderSource": fn(u32, i32, *const *const c_char, *const i32);
    compile_shader = c"glCompileShader": fn(u32);
    get_shader_iv = c"glGetShaderiv": fn(u32, u32, *mut i32);
    get_shader_log = c"glGetShaderInfoLog": fn(u32, i32, *mut i32, *mut c_char);
    delete_shader = c"glDeleteShader": fn(u32);
    create_program = c"glCreateProgram": fn() -> u32;
    attach_shader = c"glAttachShader": fn(u32, u32);
    link_program = c"glLinkProgram": fn(u32);
    get_program_iv = c"glGetProgramiv": fn(u32, u32, *mut i32);
    delete_program = c"glDeleteProgram": fn(u32);
    use_program = c"glUseProgram": fn(u32);
    get_uniform = c"glGetUniformLocation": fn(u32, *const c_char) -> i32;
    uniform_4f = c"glUniform4f": fn(i32, f32, f32, f32, f32);
    uniform_2f = c"glUniform2f": fn(i32, f32, f32);
    uniform_1i = c"glUniform1i": fn(i32, i32);
    viewport = c"glViewport": fn(i32, i32, i32, i32);
    enable = c"glEnable": fn(u32);
    disable = c"glDisable": fn(u32);
    blend_func = c"glBlendFunc": fn(u32, u32);
    draw_arrays = c"glDrawArrays": fn(u32, i32, i32);
    gen_buffers = c"glGenBuffers": fn(i32, *mut u32);
    delete_buffers = c"glDeleteBuffers": fn(i32, *const u32);
    bind_buffer = c"glBindBuffer": fn(u32, u32);
    buffer_data = c"glBufferData": fn(u32, isize, *const c_void, u32);
    map_buffer = c"glMapBufferRange": fn(u32, isize, isize, u32) -> *mut c_void;
    unmap_buffer = c"glUnmapBuffer": fn(u32) -> u8;
    pixel_store_i = c"glPixelStorei": fn(u32, i32);
    read_pixels = c"glReadPixels": fn(i32, i32, i32, i32, u32, u32, *mut c_void);
    fence_sync = c"glFenceSync": fn(u32, u32) -> *mut c_void;
    client_wait_sync = c"glClientWaitSync": fn(*mut c_void, u32, u64) -> u32;
    delete_sync = c"glDeleteSync": fn(*mut c_void);
});

pub(super) fn unavailable(what: impl std::fmt::Display) -> VideoError {
    VideoError::CodecUnavailable(format!("GPU picture processing: {what}"))
}

/// A context of its own on the GPU that encodes. Usable from one thread at a time, not bound to
/// any between calls of [`Self::run`].
pub(super) struct GlContext {
    egl: Egl,
    pub gl: Gles,
    export: Option<Export>,
    display: Display,
    context: Context,
}

// SAFETY: exclusively owned; the EGL context is only current while a method runs, so it may move
// between threads in between.
unsafe impl Send for GlContext {}

impl GlContext {
    /// `render_node` is the GPU to use, e.g. `/dev/dri/renderD128`; `None` takes the first.
    pub fn new(render_node: Option<&str>) -> Result<Self, VideoError> {
        let lookup = egl_lookup()?;
        let egl = Egl::load(&lookup)?;
        // SAFETY: plain EGL calls on handles checked for null below.
        unsafe {
            let display = open_display(&egl, render_node)?;
            let extensions = string((egl.query_string)(display, EGL_EXTENSIONS));
            for needed in [
                "EGL_KHR_surfaceless_context",
                "EGL_KHR_no_config_context",
                "EGL_EXT_image_dma_buf_import_modifiers",
            ] {
                if !extensions.split(' ').any(|e| e == needed) {
                    return Err(unavailable(format!("driver lacks {needed}")));
                }
            }
            (egl.bind_api)(EGL_OPENGL_ES_API);
            let attributes = [EGL_CONTEXT_MAJOR, 3, EGL_NONE];
            let context = (egl.create_context)(
                display,
                ptr::null_mut(),
                ptr::null_mut(),
                attributes.as_ptr(),
            );
            if context.is_null() {
                return Err(unavailable("no OpenGL ES 3 context"));
            }
            let gl = match Gles::load(&lookup) {
                Ok(gl) => gl,
                Err(err) => {
                    (egl.destroy_context)(display, context);
                    return Err(err);
                }
            };
            let export = extensions
                .split(' ')
                .any(|e| e == "EGL_MESA_image_dma_buf_export")
                .then(|| Export::load(&lookup).ok())
                .flatten();
            let this = Self {
                egl,
                gl,
                export,
                display,
                context,
            };
            let renderer = this.run(|gl| Ok(string((gl.gl.get_string)(0x1F01))))?;
            if ["llvmpipe", "softpipe", "swrast"]
                .iter()
                .any(|s| renderer.contains(s))
            {
                return Err(unavailable(format!("{renderer} is no GPU")));
            }
            debug!(%renderer, "opened OpenGL ES context");
            Ok(this)
        }
    }

    /// Do something with the context current on this thread.
    pub fn run<T>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, VideoError>,
    ) -> Result<T, VideoError> {
        // SAFETY: display and context are live; no surfaces are involved.
        unsafe {
            (self.egl.bind_api)(EGL_OPENGL_ES_API);
            if (self.egl.make_current)(self.display, ptr::null_mut(), ptr::null_mut(), self.context)
                == 0
            {
                return Err(unavailable("could not use the OpenGL context"));
            }
            let result = work(self);
            (self.egl.make_current)(
                self.display,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            result
        }
    }

    /// Layouts in which this GPU can read `fourcc` pictures.
    pub fn modifiers(&self, fourcc: u32) -> Vec<u64> {
        let mut found = vec![0u64; 256];
        let mut count = 0;
        // SAFETY: `found` has room for the number of entries passed.
        let ok = unsafe {
            (self.egl.query_modifiers)(
                self.display,
                fourcc as i32,
                found.len() as i32,
                found.as_mut_ptr(),
                ptr::null_mut(),
                &mut count,
            )
        };
        found.truncate(if ok == 1 { count.max(0) as usize } else { 0 });
        found
    }

    /// `buffer` as an image. `None` if this GPU can't use it.
    pub fn import(&self, buffer: &DmaBuf) -> Option<EglImage<'_>> {
        let mut attributes = vec![
            EGL_WIDTH,
            buffer.width as i32,
            EGL_HEIGHT,
            buffer.height as i32,
            EGL_DRM_FOURCC,
            buffer.fourcc as i32,
        ];
        if buffer.fourcc == u32::from_le_bytes(*b"NV12") {
            attributes.extend([
                EGL_YUV_COLOR_SPACE_HINT,
                EGL_ITU_REC709,
                EGL_SAMPLE_RANGE_HINT,
                EGL_YUV_NARROW_RANGE,
            ]);
        }
        for (plane, (fd, offset, pitch, low, high)) in buffer.planes.iter().zip(EGL_PLANES) {
            attributes.extend([
                fd,
                buffer.fds.get(plane.fd)?.as_raw_fd(),
                offset,
                plane.offset as i32,
                pitch,
                plane.stride as i32,
            ]);
            if buffer.modifier != MODIFIER_INVALID {
                attributes.extend([
                    low,
                    buffer.modifier as u32 as i32,
                    high,
                    (buffer.modifier >> 32) as i32,
                ]);
            }
        }
        attributes.push(EGL_NONE);
        // SAFETY: a terminated attribute list with descriptors that stay open during the call; EGL
        // takes references of its own.
        let image = unsafe {
            (self.egl.create_image)(
                self.display,
                ptr::null_mut(),
                EGL_LINUX_DMA_BUF,
                ptr::null_mut(),
                attributes.as_ptr(),
            )
        };
        if image.is_null() {
            // SAFETY: only reads and clears the thread's last error.
            let code = unsafe { (self.egl.get_error)() };
            debug!(
                ?buffer,
                code = format!("{code:#x}"),
                "DMA-BUF import refused"
            );
            return None;
        }
        Some(EglImage {
            context: self,
            image,
        })
    }

    /// The memory of a two-dimensional RGBA8 texture, described as `fourcc`. Call this with the
    /// context current. The texture may be deleted afterwards.
    pub fn share_texture(
        &self,
        texture: u32,
        (width, height): (u32, u32),
        fourcc: u32,
    ) -> Result<DmaBuf, VideoError> {
        let export = self
            .export
            .as_ref()
            .ok_or_else(|| unavailable("driver lacks EGL_MESA_image_dma_buf_export"))?;
        let failed = || unavailable("sharing a texture failed");
        // SAFETY: a texture of the current context; the arrays have room for the four planes that
        // a DMA-BUF can have, and the count is checked before the second call.
        unsafe {
            let image = (self.egl.create_image)(
                self.display,
                self.context,
                0x30B1, // EGL_GL_TEXTURE_2D
                ptr::without_provenance_mut(texture as usize),
                [EGL_NONE].as_ptr(),
            );
            if image.is_null() {
                return Err(failed());
            }
            let image = EglImage {
                context: self,
                image,
            };
            let (mut native, mut count, mut modifier) = (0, 0, [MODIFIER_INVALID; 4]);
            let known = (export.query)(
                self.display,
                image.image,
                &mut native,
                &mut count,
                modifier.as_mut_ptr(),
            );
            if known != 1 || !(1..=4).contains(&count) {
                return Err(failed());
            }
            let (mut raw_fds, mut strides, mut offsets) = ([-1; 4], [0; 4], [0; 4]);
            let exported = (export.export)(
                self.display,
                image.image,
                raw_fds.as_mut_ptr(),
                strides.as_mut_ptr(),
                offsets.as_mut_ptr(),
            );
            if exported != 1 {
                return Err(failed());
            }
            // Planes in the same memory may come without a descriptor of their own.
            let mut fds = Vec::new();
            let mut planes = Vec::new();
            for i in 0..count as usize {
                if raw_fds[i] >= 0 {
                    fds.push(OwnedFd::from_raw_fd(raw_fds[i]));
                }
                planes.push(DmaBufPlane {
                    fd: fds.len().saturating_sub(1),
                    offset: offsets[i] as u32,
                    stride: strides[i] as u32,
                });
            }
            if fds.is_empty() {
                return Err(failed());
            }
            Ok(DmaBuf {
                width,
                height,
                fourcc,
                modifier: modifier[0],
                fds,
                planes,
                crop: None,
                pointer: None,
                release: None,
            })
        }
    }
}

impl Drop for GlContext {
    fn drop(&mut self) {
        // SAFETY: created by `new`, destroyed once. The display is shared by the whole process.
        unsafe {
            (self.egl.destroy_context)(self.display, self.context);
        }
    }
}

/// Goes away on its own; textures made from it keep the memory.
pub(super) struct EglImage<'a> {
    context: &'a GlContext,
    image: Image,
}

impl EglImage<'_> {
    /// Attach to the texture bound to `target`.
    pub fn bind(&self, target: u32) {
        // SAFETY: live image; the caller has the context current and a texture bound.
        unsafe { (self.context.gl.image_target_texture)(target, self.image) }
    }
}

impl Drop for EglImage<'_> {
    fn drop(&mut self) {
        // SAFETY: created by `import`, destroyed once.
        unsafe {
            (self.context.egl.destroy_image)(self.context.display, self.image);
        }
    }
}

type GetProcAddress = unsafe extern "system" fn(*const c_char) -> *mut c_void;

/// `eglGetProcAddress` with `dlsym` for what it does not cover.
fn egl_lookup() -> Result<impl Fn(&CStr) -> *mut c_void, VideoError> {
    // SAFETY: loads the system's EGL, which stays loaded for good.
    unsafe {
        let library = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
        if library.is_null() {
            return Err(unavailable("libEGL.so.1 is missing"));
        }
        let get = libc::dlsym(library, c"eglGetProcAddress".as_ptr());
        if get.is_null() {
            return Err(unavailable("no eglGetProcAddress"));
        }
        let get = std::mem::transmute::<*mut c_void, GetProcAddress>(get);
        Ok(move |name: &CStr| {
            let direct = libc::dlsym(library, name.as_ptr());
            if direct.is_null() {
                get(name.as_ptr())
            } else {
                direct
            }
        })
    }
}

/// The display of `render_node`, or of the first GPU that initialises.
unsafe fn open_display(egl: &Egl, render_node: Option<&str>) -> Result<Display, VideoError> {
    // SAFETY: as for the caller; `devices` has room for the count passed.
    unsafe {
        let mut devices = [ptr::null_mut(); 16];
        let mut count: c_int = 0;
        (egl.query_devices)(devices.len() as i32, devices.as_mut_ptr(), &mut count);
        for &device in devices.iter().take(count.max(0) as usize) {
            let node = string((egl.query_device_string)(device, EGL_DRM_RENDER_NODE_FILE));
            (egl.get_error)(); // devices without a node report an error
            if node.is_empty() || render_node.is_some_and(|wanted| wanted != node) {
                continue;
            }
            let display = (egl.get_platform_display)(EGL_DEVICE_PLATFORM, device, ptr::null());
            if !display.is_null()
                && (egl.initialize)(display, ptr::null_mut(), ptr::null_mut()) == 1
            {
                return Ok(display);
            }
        }
        if render_node.is_none() {
            let display =
                (egl.get_platform_display)(EGL_SURFACELESS_PLATFORM, ptr::null_mut(), ptr::null());
            if !display.is_null()
                && (egl.initialize)(display, ptr::null_mut(), ptr::null_mut()) == 1
            {
                return Ok(display);
            }
        }
    }
    Err(unavailable("no usable EGL display"))
}

unsafe fn string(text: *const c_char) -> String {
    if text.is_null() {
        String::new()
    } else {
        // SAFETY: EGL and GL strings are NUL-terminated and static.
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    }
}
