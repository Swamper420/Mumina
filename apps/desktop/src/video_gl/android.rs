//! Android: draws `GpuSurface::HardwareBuffer` through EGL, without a copy.
//!
//! The driver converts the colours. It knows them from the decoder, which read them in the stream.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::fd::{FromRawFd, OwnedFd};

use glow::HasContext;
use mumina_client_core::GpuSurface;

use super::draw::TEXTURE_EXTERNAL_OES;
use super::{Draw, Gl, Importer, OutputTexture, Sampled, output};

type EglPtr = *mut c_void;

const EGL_EXTENSIONS: c_int = 0x3055;
const EGL_NONE: c_int = 0x3038;
const EGL_NATIVE_BUFFER_ANDROID: u32 = 0x3140;
const EGL_SYNC_NATIVE_FENCE_ANDROID: u32 = 0x3144;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetCurrentDisplay() -> EglPtr;
    fn eglQueryString(display: EglPtr, name: c_int) -> *const c_char;
    fn eglGetProcAddress(name: *const c_char) -> EglPtr;
    fn eglGetError() -> c_int;
}

type CreateSync = unsafe extern "C" fn(EglPtr, u32, *const c_int) -> EglPtr;
type DestroySync = unsafe extern "C" fn(EglPtr, EglPtr) -> u32;
type DupFence = unsafe extern "C" fn(EglPtr, EglPtr) -> c_int;

/// Fences that the decoder can wait for.
struct Fences {
    create: CreateSync,
    destroy: DestroySync,
    dup: DupFence,
}

pub struct HardwareBufferImporter {
    display: EglPtr,
    client_buffer: unsafe extern "C" fn(*const c_void) -> EglPtr,
    create_image: unsafe extern "C" fn(EglPtr, EglPtr, u32, EglPtr, *const c_int) -> EglPtr,
    destroy_image: unsafe extern "C" fn(EglPtr, EglPtr) -> u32,
    image_to_texture: unsafe extern "C" fn(u32, EglPtr),
    fences: Option<Fences>,
}

/// An extension function with the type the caller expects.
///
/// # Safety
///
/// `T` has to be the function's type.
unsafe fn extension<T: Copy>(name: &CStr) -> Result<T, String> {
    // SAFETY: function pointers have the size of a pointer. The type is the caller's promise.
    unsafe {
        let found = eglGetProcAddress(name.as_ptr());
        assert_eq!(size_of::<T>(), size_of::<EglPtr>());
        if found.is_null() {
            return Err(format!("EGL lacks {name:?}"));
        }
        Ok(std::mem::transmute_copy(&found))
    }
}

impl HardwareBufferImporter {
    pub fn new(gl: &Gl) -> Result<Self, String> {
        if !gl
            .supported_extensions()
            .contains("GL_OES_EGL_image_external_essl3")
        {
            return Err("OpenGL cannot read external pictures".into());
        }
        // SAFETY: the signatures are those of the EGL headers, and a context is current.
        unsafe {
            let display = eglGetCurrentDisplay();
            let extensions = eglQueryString(display, EGL_EXTENSIONS);
            if extensions.is_null() {
                return Err("EGL has no extensions".into());
            }
            let extensions = CStr::from_ptr(extensions).to_string_lossy();
            let has = |name: &str| extensions.split_ascii_whitespace().any(|e| e == name);
            for needed in [
                "EGL_ANDROID_image_native_buffer",
                "EGL_ANDROID_get_native_client_buffer",
            ] {
                if !has(needed) {
                    return Err(format!("EGL lacks {needed}"));
                }
            }
            let fences = if has("EGL_ANDROID_native_fence_sync") {
                Some(Fences {
                    create: extension(c"eglCreateSyncKHR")?,
                    destroy: extension(c"eglDestroySyncKHR")?,
                    dup: extension(c"eglDupNativeFenceFDANDROID")?,
                })
            } else {
                tracing::info!("no native fences, waiting for the GPU after every video picture");
                None
            };
            Ok(Self {
                display,
                client_buffer: extension(c"eglGetNativeClientBufferANDROID")?,
                create_image: extension(c"eglCreateImageKHR")?,
                destroy_image: extension(c"eglDestroyImageKHR")?,
                image_to_texture: extension(c"glEGLImageTargetTexture2DOES")?,
                fences,
            })
        }
    }

    /// Bring a buffer into a new texture.
    fn texture(&self, gl: &Gl, buffer: *const c_void) -> Result<glow::Texture, String> {
        let attributes = [EGL_NONE];
        // SAFETY: the caller keeps the buffer. The texture holds on to its memory after the image
        // is destroyed.
        unsafe {
            let client = (self.client_buffer)(buffer);
            let image = (self.create_image)(
                self.display,
                std::ptr::null_mut(),
                EGL_NATIVE_BUFFER_ANDROID,
                client,
                attributes.as_ptr(),
            );
            if image.is_null() {
                return Err(format!("EGL refuses the buffer: {:#x}", eglGetError()));
            }
            let texture = gl.create_texture().inspect(|&texture| {
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(TEXTURE_EXTERNAL_OES, Some(texture));
                output::smooth(gl, TEXTURE_EXTERNAL_OES);
                (self.image_to_texture)(TEXTURE_EXTERNAL_OES, image);
                gl.bind_texture(TEXTURE_EXTERNAL_OES, None);
            });
            (self.destroy_image)(self.display, image);
            let texture = texture?;
            gl.check("importing a buffer")
                .inspect_err(|_| gl.delete_texture(texture))?;
            Ok(texture)
        }
    }

    /// A fence for everything submitted so far. Without one, the GPU is done on return.
    fn fence(&self, gl: &Gl) -> Option<OwnedFd> {
        // SAFETY: a fence of the current context on its own display. The descriptor is new and
        // belongs to us.
        unsafe {
            let fence = self.fences.as_ref().and_then(|f| {
                let attributes = [EGL_NONE];
                let sync = (f.create)(
                    self.display,
                    EGL_SYNC_NATIVE_FENCE_ANDROID,
                    attributes.as_ptr(),
                );
                if sync.is_null() {
                    return None;
                }
                // The descriptor only exists once the fence has been sent to the GPU.
                gl.flush();
                let fd = (f.dup)(self.display, sync);
                (f.destroy)(self.display, sync);
                (fd >= 0).then(|| OwnedFd::from_raw_fd(fd))
            });
            if fence.is_none() {
                gl.finish();
            }
            fence
        }
    }
}

impl Importer for HardwareBufferImporter {
    fn draw(
        &mut self,
        gl: &Gl,
        shaders: &Draw,
        surface: GpuSurface,
        to: &OutputTexture,
    ) -> Result<(), String> {
        let GpuSurface::HardwareBuffer(frame) = &surface else {
            return Err("not a hardware buffer".into());
        };
        if frame.offset != (0, 0) {
            return Err(format!("the picture starts at {:?}", frame.offset));
        }
        let buffer = frame.buffer().ok_or("a picture without memory")?;
        let texture = self.texture(gl, buffer)?;
        let sampled = Sampled::External {
            texture,
            size: (frame.width, frame.height),
            texture_size: frame.buffer_size,
        };
        let drawn = shaders.draw(gl, sampled, to);
        // SAFETY: made above. OpenGL keeps the memory until the draw is done.
        unsafe { gl.delete_texture(texture) };
        // The decoder waits for the GPU before it writes into this buffer again.
        if let Some(fence) = self.fence(gl) {
            frame.set_release_fence(fence);
        }
        drawn
    }

    fn destroy(&mut self, _gl: &Gl) {}
}
