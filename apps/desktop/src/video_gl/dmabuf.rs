//! Linux: draws `GpuSurface::DmaBuf` through EGL, without a copy.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::fd::AsRawFd;
use std::sync::mpsc;
use std::thread::JoinHandle;

use glow::HasContext;
use mumina_client_core::GpuSurface;

use super::context::function;
use super::draw::TEXTURE_EXTERNAL_OES;
use super::{Draw, Gl, Importer, OutputTexture, Sampled, output};

type EglPtr = *mut c_void;

/// How long the GPU may take for one picture before its buffer is given back regardless.
const GPU_WAIT_NS: u64 = 1_000_000_000;

const fn fourcc(code: [u8; 4]) -> u32 {
    u32::from_le_bytes(code)
}

const NV12: u32 = fourcc(*b"NV12");
const R8: u32 = fourcc(*b"R8  ");
const GR88: u32 = fourcc(*b"GR88");
/// Eight bits per channel, any order: OpenGL sees red, green and blue in their place.
const RGB: [u32; 4] = [
    fourcc(*b"XR24"),
    fourcc(*b"AR24"),
    fourcc(*b"XB24"),
    fourcc(*b"AB24"),
];

const MODIFIER_LINEAR: u64 = 0;
/// The exporter does not know the layout.
const MODIFIER_INVALID: u64 = 0x00ff_ffff_ffff_ffff;

const EGL_EXTENSIONS: c_int = 0x3055;
const EGL_HEIGHT: c_int = 0x3056;
const EGL_WIDTH: c_int = 0x3057;
const EGL_NONE: c_int = 0x3038;
const EGL_SYNC_FENCE: u32 = 0x30F9;
const EGL_LINUX_DMA_BUF: u32 = 0x3270;
const EGL_LINUX_DRM_FOURCC: c_int = 0x3271;
/// File descriptor, offset, stride, and the halves of the modifier, for each plane.
const EGL_PLANES: [[c_int; 5]; 4] = [
    [0x3272, 0x3273, 0x3274, 0x3443, 0x3444],
    [0x3275, 0x3276, 0x3277, 0x3445, 0x3446],
    [0x3278, 0x3279, 0x327A, 0x3447, 0x3448],
    [0x3440, 0x3441, 0x3442, 0x3449, 0x344A],
];
/// Limited range BT.709, chroma on the left luma pixel.
const EGL_VIDEO_COLOURS: [c_int; 8] = [
    0x327B, 0x3280, // EGL_YUV_COLOR_SPACE_HINT: EGL_ITU_REC709
    0x327C, 0x3283, // EGL_SAMPLE_RANGE_HINT: EGL_YUV_NARROW_RANGE
    0x327D, 0x3284, // EGL_YUV_CHROMA_HORIZONTAL_SITING_HINT: EGL_YUV_CHROMA_SITING_0
    0x327E, 0x3285, // EGL_YUV_CHROMA_VERTICAL_SITING_HINT: EGL_YUV_CHROMA_SITING_0_5
];

/// EGL functions of the library that made Slint's context.
#[derive(Clone, Copy)]
struct Egl {
    display: EglPtr,
    create_image: unsafe extern "C" fn(EglPtr, EglPtr, u32, EglPtr, *const c_int) -> EglPtr,
    destroy_image: unsafe extern "C" fn(EglPtr, EglPtr) -> u32,
    create_sync: unsafe extern "C" fn(EglPtr, u32, *const c_int) -> EglPtr,
    destroy_sync: unsafe extern "C" fn(EglPtr, EglPtr) -> u32,
    client_wait_sync: unsafe extern "C" fn(EglPtr, EglPtr, c_int, u64) -> c_int,
    get_error: unsafe extern "C" fn() -> c_int,
    image_to_texture: unsafe extern "system" fn(u32, EglPtr),
    modifiers: bool,
}

// SAFETY: EGL displays and their functions may be used from any thread.
unsafe impl Send for Egl {}

impl Egl {
    fn load() -> Result<Self, String> {
        // SAFETY: the signatures are those of the EGL headers. The library is already loaded when
        // Slint uses it, and is never unloaded.
        unsafe {
            let library =
                libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_LAZY | libc::RTLD_NOLOAD);
            if library.is_null() {
                return Err("the window does not use EGL".into());
            }
            macro_rules! exported {
                ($name:literal) => {{
                    let found = libc::dlsym(library, $name.as_ptr());
                    if found.is_null() {
                        return Err(format!("EGL lacks {:?}", $name));
                    }
                    function(found)
                }};
            }
            let current_context: unsafe extern "C" fn() -> EglPtr =
                exported!(c"eglGetCurrentContext");
            let current_display: unsafe extern "C" fn() -> EglPtr =
                exported!(c"eglGetCurrentDisplay");
            let query_string: unsafe extern "C" fn(EglPtr, c_int) -> *const c_char =
                exported!(c"eglQueryString");
            let get_proc: unsafe extern "C" fn(*const c_char) -> EglPtr =
                exported!(c"eglGetProcAddress");
            if current_context().is_null() {
                return Err("the window does not use EGL".into());
            }
            let display = current_display();
            let extensions = query_string(display, EGL_EXTENSIONS);
            if extensions.is_null() {
                return Err("EGL has no extensions".into());
            }
            let extensions = CStr::from_ptr(extensions).to_string_lossy();
            let has = |name: &str| extensions.split_ascii_whitespace().any(|e| e == name);
            for needed in ["EGL_EXT_image_dma_buf_import", "EGL_KHR_fence_sync"] {
                if !has(needed) {
                    return Err(format!("EGL lacks {needed}"));
                }
            }
            macro_rules! extension {
                ($name:literal) => {{
                    let found = get_proc($name.as_ptr());
                    if found.is_null() {
                        return Err(format!("EGL lacks {:?}", $name));
                    }
                    function(found)
                }};
            }
            Ok(Self {
                display,
                create_image: extension!(c"eglCreateImageKHR"),
                destroy_image: extension!(c"eglDestroyImageKHR"),
                create_sync: extension!(c"eglCreateSyncKHR"),
                destroy_sync: extension!(c"eglDestroySyncKHR"),
                client_wait_sync: extension!(c"eglClientWaitSyncKHR"),
                get_error: exported!(c"eglGetError"),
                image_to_texture: extension!(c"glEGLImageTargetTexture2DOES"),
                modifiers: has("EGL_EXT_image_dma_buf_import_modifiers"),
            })
        }
    }
}

/// A plane of a DMA-BUF as EGL wants it.
#[derive(Clone, Copy)]
struct Plane {
    fd: c_int,
    offset: u32,
    stride: u32,
}

/// Part of a DMA-BUF that becomes one texture.
struct Layer<'a> {
    fourcc: u32,
    size: (u32, u32),
    planes: &'a [Plane],
    modifier: u64,
    hints: &'a [c_int],
}

impl Layer<'_> {
    fn attributes(&self, modifiers: bool) -> Result<Vec<c_int>, String> {
        let known = !matches!(self.modifier, MODIFIER_INVALID);
        if known && !modifiers && self.modifier != MODIFIER_LINEAR {
            return Err("EGL cannot import tiled buffers".into());
        }
        if self.planes.is_empty() || self.planes.len() > EGL_PLANES.len() {
            return Err(format!("a picture of {} planes", self.planes.len()));
        }
        let number = |v: u32| c_int::try_from(v).map_err(|_| "an impossible layout".to_string());
        let mut out = vec![
            EGL_WIDTH,
            number(self.size.0)?,
            EGL_HEIGHT,
            number(self.size.1)?,
            EGL_LINUX_DRM_FOURCC,
            self.fourcc.cast_signed(),
        ];
        for (plane, [fd, offset, stride, low, high]) in self.planes.iter().zip(EGL_PLANES) {
            out.extend([fd, plane.fd]);
            out.extend([offset, number(plane.offset)?]);
            out.extend([stride, number(plane.stride)?]);
            if known && modifiers {
                out.extend([low, (self.modifier as u32).cast_signed()]);
                out.extend([high, ((self.modifier >> 32) as u32).cast_signed()]);
            }
        }
        out.extend(self.hints);
        out.push(EGL_NONE);
        Ok(out)
    }
}

/// A fence of the GPU, and the picture it still reads.
struct InUse {
    fence: EglPtr,
    surface: GpuSurface,
}

// SAFETY: EGL fences may be waited for and destroyed on any thread.
unsafe impl Send for InUse {}

pub struct DmaBufImporter {
    egl: Egl,
    /// Import NV12 as one external texture, because its planes cannot be imported one by one.
    whole: bool,
    in_use: Option<mpsc::Sender<InUse>>,
    keeper: Option<JoinHandle<()>>,
}

impl DmaBufImporter {
    pub fn new(gl: &Gl) -> Result<Self, String> {
        let oes = gl.supported_extensions();
        if !["GL_OES_EGL_image", "GL_EXT_EGL_image_storage"]
            .iter()
            .any(|e| oes.contains(*e))
        {
            return Err("OpenGL cannot use EGL images".into());
        }
        let egl = Egl::load()?;
        let (in_use, waiting) = mpsc::channel();
        let keeper = std::thread::Builder::new()
            .name("mumina-video-gpu".into())
            .spawn(move || keep(&egl, &waiting))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            egl,
            whole: false,
            in_use: Some(in_use),
            keeper: Some(keeper),
        })
    }

    #[cfg(test)]
    pub fn import_whole(&mut self) {
        self.whole = true;
    }

    /// Bring a layer into a new texture.
    fn texture(&self, gl: &Gl, target: u32, layer: &Layer<'_>) -> Result<glow::Texture, String> {
        let attributes = layer.attributes(self.egl.modifiers)?;
        let none = std::ptr::null_mut();
        // SAFETY: the attribute list is complete, and the file descriptors are open while the
        // caller has the surface. The texture keeps the memory after the image is destroyed.
        unsafe {
            let image = (self.egl.create_image)(
                self.egl.display,
                none,
                EGL_LINUX_DMA_BUF,
                none,
                attributes.as_ptr(),
            );
            if image.is_null() {
                let code = (self.egl.get_error)();
                return Err(format!("EGL refuses the buffer: {code:#x}"));
            }
            let texture = gl.create_texture().inspect(|&texture| {
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(target, Some(texture));
                output::smooth(gl, target);
                (self.egl.image_to_texture)(target, image);
                if target != glow::TEXTURE_2D {
                    gl.bind_texture(target, None);
                }
            });
            (self.egl.destroy_image)(self.egl.display, image);
            let texture = texture?;
            gl.check("importing a buffer")
                .inspect_err(|_| gl.delete_texture(texture))?;
            Ok(texture)
        }
    }

    fn nv12(
        &mut self,
        gl: &Gl,
        shaders: &Draw,
        layer: &Layer<'_>,
        size: (u32, u32),
    ) -> Result<(Sampled, [Option<glow::Texture>; 2]), String> {
        let texture_size = layer.size;
        if !self.whole {
            match self.planes(gl, layer) {
                Ok((luma, chroma)) => {
                    let sampled = Sampled::Nv12 {
                        luma,
                        chroma,
                        size,
                        texture_size,
                    };
                    return Ok((sampled, [Some(luma), Some(chroma)]));
                }
                Err(why) if !shaders.has_external() => return Err(why),
                Err(why) => tracing::debug!("cannot import NV12 planes one by one: {why}"),
            }
        }
        let texture = self.texture(gl, TEXTURE_EXTERNAL_OES, layer)?;
        self.whole = true;
        Ok((
            Sampled::External {
                texture,
                size,
                texture_size,
            },
            [Some(texture), None],
        ))
    }

    fn planes(&self, gl: &Gl, whole: &Layer<'_>) -> Result<(glow::Texture, glow::Texture), String> {
        let [luma, chroma] = whole.planes else {
            return Err(format!("{} planes", whole.planes.len()));
        };
        let layer = |fourcc, size, plane| Layer {
            fourcc,
            size,
            planes: std::slice::from_ref(plane),
            modifier: whole.modifier,
            hints: &[],
        };
        let (w, h) = whole.size;
        let luma = self.texture(gl, glow::TEXTURE_2D, &layer(R8, (w, h), luma))?;
        let half = (w.div_ceil(2), h.div_ceil(2));
        let chroma = self
            .texture(gl, glow::TEXTURE_2D, &layer(GR88, half, chroma))
            // SAFETY: made just now.
            .inspect_err(|_| unsafe { gl.delete_texture(luma) })?;
        Ok((luma, chroma))
    }

    /// Give `surface` back once the GPU has done everything submitted so far.
    fn keep_until_drawn(&self, gl: &Gl, surface: GpuSurface) {
        // SAFETY: a fence of the current context, on its own display.
        let fence = unsafe {
            let fence = (self.egl.create_sync)(self.egl.display, EGL_SYNC_FENCE, std::ptr::null());
            if fence.is_null() {
                gl.finish();
            } else {
                // The other thread cannot flush this context.
                gl.flush();
            }
            fence
        };
        if let Some(in_use) = &self.in_use {
            let _ = in_use.send(InUse { fence, surface });
        }
    }
}

impl Importer for DmaBufImporter {
    fn draw(
        &mut self,
        gl: &Gl,
        shaders: &Draw,
        surface: GpuSurface,
        to: &OutputTexture,
    ) -> Result<(), String> {
        let GpuSurface::DmaBuf(buffer) = &surface else {
            return Err("not a DMA-BUF".into());
        };
        let planes = buffer
            .planes
            .iter()
            .map(|p| {
                let fd = buffer.fds.get(p.fd).ok_or("a plane without memory")?;
                Ok(Plane {
                    fd: fd.as_raw_fd(),
                    offset: p.offset,
                    stride: p.stride,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        // Decoders cut off the rows and columns that only fill up blocks.
        let (left, top, width, height) = buffer.visible();
        if (left, top) != (0, 0) || buffer.pointer.is_some() {
            return Err("not a plain decoded picture".into());
        }
        let size = (width, height);
        let texture_size = (buffer.width, buffer.height);
        let layer = Layer {
            fourcc: buffer.fourcc,
            size: texture_size,
            planes: &planes,
            modifier: buffer.modifier,
            hints: if buffer.fourcc == NV12 {
                &EGL_VIDEO_COLOURS
            } else {
                &[]
            },
        };
        let (sampled, textures) = if buffer.fourcc == NV12 {
            self.nv12(gl, shaders, &layer, size)?
        } else if RGB.contains(&buffer.fourcc) {
            let texture = self.texture(gl, glow::TEXTURE_2D, &layer)?;
            (
                Sampled::Rgb {
                    texture,
                    size,
                    texture_size,
                },
                [Some(texture), None],
            )
        } else {
            return Err(format!("an unknown pixel format: {buffer:?}"));
        };
        let drawn = shaders.draw(gl, sampled, to);
        for texture in textures.into_iter().flatten() {
            // SAFETY: made above. OpenGL keeps the memory until the draw is done.
            unsafe { gl.delete_texture(texture) };
        }
        self.keep_until_drawn(gl, surface);
        drawn
    }

    fn destroy(&mut self, _gl: &Gl) {
        self.stop();
    }
}

impl DmaBufImporter {
    fn stop(&mut self) {
        self.in_use = None;
        if let Some(keeper) = self.keeper.take() {
            let _ = keeper.join();
        }
    }
}

/// The window may go without saying so. The keeper needs the display, which goes with it.
impl Drop for DmaBufImporter {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Holds pictures until the GPU has read them, and frees them away from the UI thread.
fn keep(egl: &Egl, in_use: &mpsc::Receiver<InUse>) {
    for InUse { fence, surface } in in_use {
        if !fence.is_null() {
            // SAFETY: a fence of this display that only this thread knows.
            unsafe {
                (egl.client_wait_sync)(egl.display, fence, 0, GPU_WAIT_NS);
                (egl.destroy_sync)(egl.display, fence);
            }
        }
        drop(surface);
    }
}
