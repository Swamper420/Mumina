//! A real OpenGL ES context without a window, and DMA-BUFs made with it. Test support.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::fd::{FromRawFd, OwnedFd};
use std::sync::Arc;

use glow::HasContext;
use mumina_client_core::GpuSurface;
use mumina_video::gpu::{DmaBuf, DmaBufPlane};

use super::context::Gl;

type Ptr = *mut c_void;

/// Creates and frees with the display it was made on. One per test, on the test's own thread.
pub struct Offscreen {
    display: Ptr,
    surface: Ptr,
    context: Ptr,
}

/// An EGL function by name, with the type the caller expects.
fn egl<T: Copy>(name: &CStr) -> Option<T> {
    // SAFETY: function pointers and `Option<fn>` have the size of a pointer, and every caller
    // gives the signature of the EGL headers.
    unsafe {
        let library = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_LAZY);
        if library.is_null() {
            return None;
        }
        let mut found = libc::dlsym(library, name.as_ptr());
        if found.is_null() {
            let get = libc::dlsym(library, c"eglGetProcAddress".as_ptr());
            let get: unsafe extern "C" fn(*const c_char) -> Ptr = std::mem::transmute(get);
            found = get(name.as_ptr());
        }
        assert_eq!(size_of::<T>(), size_of::<Ptr>());
        (!found.is_null()).then(|| std::mem::transmute_copy(&found))
    }
}

/// Finds OpenGL and EGL functions.
pub fn load(name: &CStr) -> *const c_void {
    egl::<Ptr>(name).unwrap_or(std::ptr::null_mut())
}

impl Offscreen {
    /// `None` where the machine has no EGL.
    pub fn new(width: i32, height: i32) -> Option<Self> {
        let get_display: unsafe extern "C" fn(u32, Ptr, *const isize) -> Ptr =
            egl(c"eglGetPlatformDisplay")?;
        let initialize: unsafe extern "C" fn(Ptr, *mut c_int, *mut c_int) -> u32 =
            egl(c"eglInitialize")?;
        let bind_api: unsafe extern "C" fn(u32) -> u32 = egl(c"eglBindAPI")?;
        let choose: unsafe extern "C" fn(Ptr, *const c_int, *mut Ptr, c_int, *mut c_int) -> u32 =
            egl(c"eglChooseConfig")?;
        let create_surface: unsafe extern "C" fn(Ptr, Ptr, *const c_int) -> Ptr =
            egl(c"eglCreatePbufferSurface")?;
        let create_context: unsafe extern "C" fn(Ptr, Ptr, Ptr, *const c_int) -> Ptr =
            egl(c"eglCreateContext")?;
        const NONE: c_int = 0x3038;
        // SAFETY: the calls and attribute lists of the EGL manual, in its order.
        unsafe {
            // EGL_PLATFORM_SURFACELESS_MESA: no connection to the desktop.
            let display = get_display(0x31DD, std::ptr::null_mut(), std::ptr::null());
            if display.is_null()
                || initialize(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0
            {
                return None;
            }
            bind_api(0x30A0); // EGL_OPENGL_ES_API
            // Pbuffer, OpenGL ES 3, RGBA8 and a stencil for FemtoVG.
            let wanted = [
                0x3033, 1, 0x3040, 0x40, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3026, 8,
                NONE,
            ];
            let (mut config, mut found) = (std::ptr::null_mut(), 0);
            choose(display, wanted.as_ptr(), &raw mut config, 1, &raw mut found);
            if found == 0 {
                return None;
            }
            let size = [0x3057, width, 0x3056, height, NONE];
            let surface = create_surface(display, config, size.as_ptr());
            let version = [0x3098, 2, NONE]; // What Slint asks for.
            let none = std::ptr::null_mut();
            let context = create_context(display, config, none, version.as_ptr());
            if surface.is_null() || context.is_null() {
                return None;
            }
            let this = Self {
                display,
                surface,
                context,
            };
            this.make_current(true);
            Some(this)
        }
    }

    pub fn make_current(&self, on: bool) {
        let make: unsafe extern "C" fn(Ptr, Ptr, Ptr, Ptr) -> u32 = egl(c"eglMakeCurrent").unwrap();
        let none = std::ptr::null_mut();
        let (surface, context) = if on {
            (self.surface, self.context)
        } else {
            (none, none)
        };
        // SAFETY: both belong to the display.
        assert_ne!(unsafe { make(self.display, surface, surface, context) }, 0);
    }

    /// Another context without anything in it, instead of the current one.
    pub fn renew(&mut self, width: i32, height: i32) {
        *self = Self::new(width, height).unwrap();
    }

    /// NV12 `pixels` in GPU memory, as a decoder hands them out. `None` if the driver cannot
    /// export memory.
    pub fn dma_buf(&self, gl: &Gl, pixels: &[u8], (w, h): (u32, u32)) -> Option<GpuSurface> {
        let (y, uv) = pixels.split_at((w * h) as usize);
        let y = self.export(gl, glow::R8, glow::RED, y, (w, h))?;
        let uv = self.export(gl, glow::RG8, glow::RG, uv, (w / 2, h / 2))?;
        assert_eq!(y.modifier, uv.modifier, "one buffer has one modifier");
        let plane = |fd, from: &Exported| DmaBufPlane {
            fd,
            offset: from.offset,
            stride: from.stride,
        };
        Some(GpuSurface::DmaBuf(Arc::new(DmaBuf {
            width: w,
            height: h,
            fourcc: u32::from_le_bytes(*b"NV12"),
            modifier: y.modifier,
            planes: vec![plane(0, &y), plane(1, &uv)],
            fds: vec![y.fd, uv.fd],
            crop: None,
            pointer: None,
            release: None,
        })))
    }

    fn export(
        &self,
        gl: &Gl,
        internal: u32,
        format: u32,
        pixels: &[u8],
        (w, h): (u32, u32),
    ) -> Option<Exported> {
        let create: unsafe extern "C" fn(Ptr, Ptr, u32, Ptr, *const c_int) -> Ptr =
            egl(c"eglCreateImageKHR")?;
        let destroy: unsafe extern "C" fn(Ptr, Ptr) -> u32 = egl(c"eglDestroyImageKHR")?;
        type Query = unsafe extern "C" fn(Ptr, Ptr, *mut c_int, *mut c_int, *mut u64) -> u32;
        let query: Query = egl(c"eglExportDMABUFImageQueryMESA")?;
        type Export = unsafe extern "C" fn(Ptr, Ptr, *mut c_int, *mut c_int, *mut c_int) -> u32;
        let export: Export = egl(c"eglExportDMABUFImageMESA")?;
        // SAFETY: valid calls on the current context. One plane is all these formats have, and
        // the arrays have room for four.
        unsafe {
            let texture = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, internal, w as i32, h as i32);
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                w as i32,
                h as i32,
                format,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(pixels)),
            );
            let name = texture.0.get() as usize as Ptr;
            let image = create(self.display, self.context, 0x30B1, name, std::ptr::null());
            let (mut fourcc, mut planes, mut modifiers) = (0, 0, [0; 4]);
            let (mut fds, mut strides, mut offsets) = ([-1; 4], [0; 4], [0; 4]);
            let done = !image.is_null()
                && query(
                    self.display,
                    image,
                    &raw mut fourcc,
                    &raw mut planes,
                    modifiers.as_mut_ptr(),
                ) != 0
                && planes == 1
                && export(
                    self.display,
                    image,
                    fds.as_mut_ptr(),
                    strides.as_mut_ptr(),
                    offsets.as_mut_ptr(),
                ) != 0;
            gl.finish();
            if !image.is_null() {
                destroy(self.display, image);
            }
            gl.delete_texture(texture);
            done.then(|| Exported {
                fd: OwnedFd::from_raw_fd(fds[0]),
                offset: offsets[0] as u32,
                stride: strides[0] as u32,
                modifier: modifiers[0],
            })
        }
    }
}

struct Exported {
    fd: OwnedFd,
    offset: u32,
    stride: u32,
    modifier: u64,
}

impl Drop for Offscreen {
    fn drop(&mut self) {
        let Some(destroy_context) =
            egl::<unsafe extern "C" fn(Ptr, Ptr) -> u32>(c"eglDestroyContext")
        else {
            return;
        };
        let destroy_surface: unsafe extern "C" fn(Ptr, Ptr) -> u32 =
            egl(c"eglDestroySurface").unwrap();
        // The display is shared by all tests of the process, so it stays.
        // SAFETY: made by `new`, freed once.
        unsafe {
            destroy_context(self.display, self.context);
            destroy_surface(self.display, self.surface);
        }
    }
}
