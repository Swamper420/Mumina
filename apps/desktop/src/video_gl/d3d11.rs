//! Windows: draws `GpuSurface::D3d11` through `WGL_NV_DX_interop2`, without a copy.
//!
//! Drivers differ in how well they do this, so the first picture of every decoder is compared
//! with a copy of it in CPU memory before anyone relies on the result.

use std::ffi::{CStr, c_int, c_void};

use glow::HasContext;
use mumina_client_core::GpuSurface;

use super::{Draw, Gl, Importer, OutputTexture, ProcLoader, Sampled, compare, output};

type Handle = *mut c_void;

const ACCESS_READ_ONLY: u32 = 0;

/// Decoders have small pools. More textures than this are leftovers of an earlier size.
const TEXTURES_PER_DEVICE: usize = 8;

/// A decoder that drew nothing during this many pictures of others is gone.
const DEVICE_IDLE_DRAWS: u64 = 600;

/// A COM object, kept alive.
struct Com(*mut c_void);

impl Com {
    /// # Safety
    ///
    /// `object` has to be a live COM object.
    unsafe fn new(object: *mut c_void) -> Self {
        // SAFETY: per the contract. `AddRef` is the second method of every COM object.
        unsafe { Self::call(object, 1) };
        Self(object)
    }

    /// Call `AddRef` (1) or `Release` (2).
    unsafe fn call(object: *mut c_void, method: usize) {
        type Method = unsafe extern "system" fn(*mut c_void) -> u32;
        // SAFETY: a COM object starts with a pointer to its methods, `IUnknown` first.
        unsafe {
            let methods = *object.cast::<*const Method>();
            (*methods.add(method))(object);
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: pairs with `new`.
        unsafe { Self::call(self.0, 2) };
    }
}

#[derive(Clone, Copy)]
struct Interop {
    open_device: unsafe extern "system" fn(Handle) -> Handle,
    close_device: unsafe extern "system" fn(Handle) -> c_int,
    register: unsafe extern "system" fn(Handle, Handle, u32, u32, u32) -> Handle,
    unregister: unsafe extern "system" fn(Handle, Handle) -> c_int,
    lock: unsafe extern "system" fn(Handle, c_int, *mut Handle) -> c_int,
    unlock: unsafe extern "system" fn(Handle, c_int, *mut Handle) -> c_int,
}

struct Texture {
    d3d: Com,
    gl: glow::Texture,
    object: Handle,
    last_used: u64,
}

struct Device {
    d3d: Com,
    handle: Handle,
    textures: Vec<Texture>,
    last_used: u64,
    /// A picture of it was seen to arrive intact.
    proven: bool,
}

pub struct D3d11Importer {
    interop: Interop,
    devices: Vec<Device>,
    draws: u64,
}

impl D3d11Importer {
    pub fn new(load: ProcLoader<'_>) -> Result<Self, String> {
        let find = |name: &CStr| {
            let found = load(name);
            // Some drivers return small numbers or -1 instead of null.
            if matches!(found.addr() as isize, -1..=3) {
                Err(format!("OpenGL lacks {name:?}"))
            } else {
                Ok(found)
            }
        };
        // SAFETY: the signatures of the extension's specification.
        let interop = unsafe {
            Interop {
                open_device: std::mem::transmute::<*const c_void, _>(find(c"wglDXOpenDeviceNV")?),
                close_device: std::mem::transmute::<*const c_void, _>(find(c"wglDXCloseDeviceNV")?),
                register: std::mem::transmute::<*const c_void, _>(find(c"wglDXRegisterObjectNV")?),
                unregister: std::mem::transmute::<*const c_void, _>(find(
                    c"wglDXUnregisterObjectNV",
                )?),
                lock: std::mem::transmute::<*const c_void, _>(find(c"wglDXLockObjectsNV")?),
                unlock: std::mem::transmute::<*const c_void, _>(find(c"wglDXUnlockObjectsNV")?),
            }
        };
        Ok(Self {
            interop,
            devices: Vec::new(),
            draws: 0,
        })
    }

    /// Index of the open `device`.
    fn device(&mut self, device: *mut c_void) -> Result<usize, String> {
        if let Some(at) = self.devices.iter().position(|d| d.d3d.0 == device) {
            return Ok(at);
        }
        // SAFETY: the surface keeps its device alive.
        let handle = unsafe { (self.interop.open_device)(device) };
        if handle.is_null() {
            return Err("OpenGL cannot share with this Direct3D device".into());
        }
        self.devices.push(Device {
            // SAFETY: as above.
            d3d: unsafe { Com::new(device) },
            handle,
            textures: Vec::new(),
            last_used: self.draws,
            proven: false,
        });
        Ok(self.devices.len() - 1)
    }

    /// Index of the registered `texture`.
    fn texture(&mut self, gl: &Gl, device: usize, texture: *mut c_void) -> Result<usize, String> {
        let interop = self.interop;
        let device = &mut self.devices[device];
        if let Some(at) = device.textures.iter().position(|t| t.d3d.0 == texture) {
            return Ok(at);
        }
        if device.textures.len() >= TEXTURES_PER_DEVICE
            && let Some(oldest) =
                (0..device.textures.len()).min_by_key(|&i| device.textures[i].last_used)
        {
            interop.forget(gl, device.handle, device.textures.swap_remove(oldest));
        }
        // SAFETY: valid calls on the current context, with a texture the surface keeps alive.
        unsafe {
            let name = gl.create_texture()?;
            let object = (interop.register)(
                device.handle,
                texture,
                name.0.get(),
                glow::TEXTURE_2D,
                ACCESS_READ_ONLY,
            );
            if object.is_null() {
                gl.delete_texture(name);
                return Err("OpenGL cannot read this Direct3D texture".into());
            }
            device.textures.push(Texture {
                d3d: Com::new(texture),
                gl: name,
                object,
                last_used: 0,
            });
        }
        Ok(device.textures.len() - 1)
    }

    fn forget_unused(&mut self, gl: &Gl) {
        let (interop, draws) = (self.interop, self.draws);
        self.devices.retain_mut(|device| {
            let keep = draws - device.last_used < DEVICE_IDLE_DRAWS;
            if !keep {
                interop.close(gl, device);
            }
            keep
        });
    }

    fn forget_all(&mut self, gl: &Gl) {
        for mut device in self.devices.drain(..) {
            self.interop.close(gl, &mut device);
        }
    }
}

impl Interop {
    fn forget(&self, gl: &Gl, device: Handle, texture: Texture) {
        // SAFETY: registered on this device, not locked, and freed once.
        unsafe {
            (self.unregister)(device, texture.object);
            gl.delete_texture(texture.gl);
        }
    }

    fn close(&self, gl: &Gl, device: &mut Device) {
        for texture in device.textures.drain(..) {
            self.forget(gl, device.handle, texture);
        }
        // SAFETY: opened once, and all its textures are unregistered.
        unsafe { (self.close_device)(device.handle) };
    }
}

impl Importer for D3d11Importer {
    fn draw(
        &mut self,
        gl: &Gl,
        shaders: &Draw,
        surface: GpuSurface,
        to: &OutputTexture,
    ) -> Result<(), String> {
        let GpuSurface::D3d11(picture) = &surface else {
            return Err("not a Direct3D 11 texture".into());
        };
        self.draws += 1;
        self.forget_unused(gl);
        let device = self.device(picture.raw_device())?;
        let texture = self.texture(gl, device, picture.raw_texture())?;
        let draws = self.draws;
        let device = &mut self.devices[device];
        device.last_used = draws;
        let texture = &mut device.textures[texture];
        texture.last_used = draws;
        let mut object = texture.object;
        let size = (picture.width, picture.height);
        // SAFETY: a registered texture. It is only drawn from between lock and unlock, and
        // unlocking makes Direct3D wait for the draw.
        let drawn = unsafe {
            if (self.interop.lock)(device.handle, 1, &raw mut object) == 0 {
                return Err("OpenGL cannot lock the Direct3D texture".into());
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture.gl));
            output::smooth(gl, glow::TEXTURE_2D);
            let sampled = Sampled::Rgb {
                texture: texture.gl,
                size,
                texture_size: picture.texture_size(),
            };
            let drawn = shaders.draw(gl, sampled, to);
            gl.bind_texture(glow::TEXTURE_2D, None);
            (self.interop.unlock)(device.handle, 1, &raw mut object);
            drawn
        };
        drawn?;
        if !device.proven {
            let mut bgra = Vec::new();
            picture
                .read_bgra(&mut bgra)
                .map_err(|e| format!("cannot check the first picture: {e}"))?;
            compare::same_picture(gl, to, &bgra, size)?;
            device.proven = true;
        }
        Ok(())
    }

    fn viewer_gone(&mut self, gl: &Gl) {
        self.forget_all(gl);
    }

    fn destroy(&mut self, gl: &Gl) {
        self.forget_all(gl);
    }
}
