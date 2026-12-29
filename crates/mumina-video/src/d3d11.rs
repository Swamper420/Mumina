//! Direct3D 11 pictures (see `csrc/mumina_d3d11.cpp`). Windows only.
// Justification: FFI to the in-tree C++ shims. COM references are counted by `ComRef`; Direct3D 11
// devices and textures may be used and released on any thread, and the shims switch on the
// device's multithread protection for its immediate context.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_longlong, c_void};
use std::ptr::NonNull;
use std::sync::Arc;

use crate::slots::{Slot, Slots};
use crate::{GpuSurface, VideoError};

unsafe extern "C" {
    fn md3_addref(object: *mut c_void);
    fn md3_release(object: *mut c_void);
    fn md3_texture(
        device: *mut c_void,
        width: c_int,
        height: c_int,
        pixels: *const u8,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut c_void;
    fn md3_read_bgra(
        device: *mut c_void,
        texture: *mut c_void,
        width: c_int,
        height: c_int,
        out: *mut u8,
        out_cap: c_longlong,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    #[cfg(test)]
    fn md3_open_software(err: *mut c_char, errlen: c_int) -> *mut c_void;
    #[cfg(test)]
    fn md3_there_and_back(
        device: *mut c_void,
        source: *mut c_void,
        target: *mut c_void,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
}

const ERR_LEN: usize = 320;

/// Error text of a shim call.
pub(crate) struct ErrText([c_char; ERR_LEN]);

impl ErrText {
    pub(crate) const LEN: c_int = ERR_LEN as c_int;

    pub(crate) const fn new() -> Self {
        Self([0; ERR_LEN])
    }

    pub(crate) const fn ptr(&mut self) -> *mut c_char {
        self.0.as_mut_ptr()
    }

    pub(crate) fn text(&self) -> String {
        // SAFETY: starts out zeroed and the shims write it with snprintf, so it is terminated.
        unsafe { CStr::from_ptr(self.0.as_ptr()) }
            .to_string_lossy()
            .trim()
            .to_string()
    }
}

/// One counted reference to a COM object.
pub(crate) struct ComRef(NonNull<c_void>);

// SAFETY: only used for ID3D11Device and ID3D11Texture2D, which are free-threaded.
unsafe impl Send for ComRef {}
// SAFETY: see above.
unsafe impl Sync for ComRef {}

impl ComRef {
    /// Takes over the reference that a shim call handed out. `None` for null.
    ///
    /// # Safety
    /// `raw` is null or a live COM object, and the caller owns one reference to it.
    pub(crate) unsafe fn from_owned(raw: *mut c_void) -> Option<Self> {
        NonNull::new(raw).map(Self)
    }

    /// Adds a reference to a borrowed object. `None` for null.
    ///
    /// # Safety
    /// `raw` is null or a COM object that is alive during the call.
    pub(crate) unsafe fn from_borrowed(raw: *mut c_void) -> Option<Self> {
        let object = NonNull::new(raw)?;
        // SAFETY: alive according to the caller.
        unsafe { md3_addref(raw) };
        Some(Self(object))
    }

    pub(crate) const fn as_ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }
}

impl Clone for ComRef {
    fn clone(&self) -> Self {
        // SAFETY: alive, because `self` holds a reference.
        unsafe { md3_addref(self.as_ptr()) };
        Self(self.0)
    }
}

impl Drop for ComRef {
    fn drop(&mut self) {
        // SAFETY: gives back the one reference this value owns.
        unsafe { md3_release(self.as_ptr()) };
    }
}

/// A finished picture in a Direct3D 11 texture.
///
/// Always a plain 2D texture in `DXGI_FORMAT_B8G8R8A8_UNORM` (full-range BT.709 RGB, alpha without
/// meaning) of exactly `width` x `height`. Its content does not change while this value lives.
pub struct D3d11Texture {
    pub width: u32,
    pub height: u32,
    device: ComRef,
    texture: ComRef,
    /// Lets the producer draw into the texture again once dropped.
    _slot: Option<Slot>,
}

impl std::fmt::Debug for D3d11Texture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("D3d11Texture")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("texture", &self.texture.as_ptr())
            .finish_non_exhaustive()
    }
}

impl D3d11Texture {
    /// Width and height of the `ID3D11Texture2D` itself. The picture fills it.
    #[must_use]
    pub const fn texture_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The `ID3D11Texture2D`, borrowed: valid as long as this value.
    #[must_use]
    pub const fn raw_texture(&self) -> *mut c_void {
        self.texture.as_ptr()
    }

    /// The `ID3D11Device` the texture belongs to, borrowed. Usable from several threads.
    #[must_use]
    pub const fn raw_device(&self) -> *mut c_void {
        self.device.as_ptr()
    }

    #[cfg(mumina_ffmpeg)]
    pub(crate) const fn device(&self) -> &ComRef {
        &self.device
    }

    /// Copy the picture into `out` as tightly packed BGRA. Slow: waits for the GPU.
    pub fn read_bgra(&self, out: &mut Vec<u8>) -> Result<(), VideoError> {
        let len = self.width as usize * self.height as usize * 4;
        out.resize(len, 0);
        let mut err = ErrText::new();
        // SAFETY: live objects, and `out` holds `len` bytes, which the shim checks.
        let rc = unsafe {
            md3_read_bgra(
                self.raw_device(),
                self.raw_texture(),
                self.width as c_int,
                self.height as c_int,
                out.as_mut_ptr(),
                len as c_longlong,
                err.ptr(),
                ErrText::LEN,
            )
        };
        if rc == 1 {
            Ok(())
        } else {
            Err(VideoError::CaptureFailed(format!(
                "GPU picture readback: {}",
                err.text()
            )))
        }
    }
}

/// A few textures of one size that take turns.
pub(crate) struct TexturePool {
    device: ComRef,
    width: u32,
    height: u32,
    slots: Slots,
    textures: Vec<Option<ComRef>>,
}

/// A free texture of a [`TexturePool`], to be drawn into.
pub(crate) struct Blank(D3d11Texture);

impl TexturePool {
    pub(crate) fn new(device: ComRef, width: u32, height: u32, count: usize) -> Self {
        Self {
            device,
            width,
            height,
            slots: Slots::new(count),
            textures: vec![None; count],
        }
    }

    pub(crate) fn fits(&self, device: *mut c_void, width: u32, height: u32) -> bool {
        self.device.as_ptr() == device && (self.width, self.height) == (width, height)
    }

    /// `Ok(None)` if all textures are in use.
    pub(crate) fn take(&mut self) -> Result<Option<Blank>, VideoError> {
        let Some(slot) = self.slots.take() else {
            return Ok(None);
        };
        let texture = match &self.textures[slot.index()] {
            Some(texture) => texture.clone(),
            None => {
                let texture = new_texture(&self.device, self.width, self.height, None)?;
                self.textures[slot.index()] = Some(texture.clone());
                texture
            }
        };
        Ok(Some(Blank(D3d11Texture {
            width: self.width,
            height: self.height,
            device: self.device.clone(),
            texture,
            _slot: Some(slot),
        })))
    }
}

impl Blank {
    pub(crate) const fn raw_texture(&self) -> *mut c_void {
        self.0.raw_texture()
    }

    /// The picture is drawn: from now on it only gets read.
    pub(crate) fn finish(self) -> GpuSurface {
        GpuSurface::D3d11(Arc::new(self.0))
    }
}

fn new_texture(
    device: &ComRef,
    width: u32,
    height: u32,
    pixels: Option<&[u8]>,
) -> Result<ComRef, VideoError> {
    if let Some(p) = pixels {
        assert_eq!(p.len(), width as usize * height as usize * 4);
    }
    let mut err = ErrText::new();
    // SAFETY: live device; `pixels` is null or covers the whole texture. The result is null or a
    // reference that now belongs to us.
    let texture = unsafe {
        ComRef::from_owned(md3_texture(
            device.as_ptr(),
            width as c_int,
            height as c_int,
            pixels.map_or(std::ptr::null(), <[u8]>::as_ptr),
            err.ptr(),
            ErrText::LEN,
        ))
    };
    texture.ok_or_else(|| VideoError::CaptureFailed(err.text()))
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// A software device (WARP), so that tests need no graphics card.
    pub(crate) fn device() -> ComRef {
        let mut err = ErrText::new();
        // SAFETY: valid error buffer; the returned reference belongs to us.
        unsafe { ComRef::from_owned(md3_open_software(err.ptr(), ErrText::LEN)) }
            .unwrap_or_else(|| panic!("{}", err.text()))
    }

    pub(crate) fn picture(device: &ComRef, width: u32, height: u32, bgra: &[u8]) -> D3d11Texture {
        D3d11Texture {
            width,
            height,
            device: device.clone(),
            texture: new_texture(device, width, height, Some(bgra)).expect("texture"),
            _slot: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_read_back_as_they_were_written() {
        let device = testing::device();
        let pixels: Vec<u8> = (0..17 * 9 * 4).map(|i| (i * 7 % 251) as u8).collect();
        let picture = testing::picture(&device, 17, 9, &pixels);
        let mut out = vec![1; 3];
        picture.read_bgra(&mut out).expect("readback");
        assert_eq!(out, pixels);
    }

    /// Half the size, so scaling is covered too. Needs a driver with a video processor.
    #[test]
    fn the_video_processor_keeps_colours_and_places() {
        const COLOURS: [[u8; 3]; 4] = [[40, 60, 220], [70, 200, 40], [230, 80, 60], [128; 3]];
        let quarter = |x: u32, y: u32, w: u32, h: u32| {
            COLOURS[usize::from(x >= w / 2) + 2 * usize::from(y >= h / 2)]
        };
        let device = testing::device();
        let (w, h) = (256, 192);
        let pixels: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let [b, g, r] = quarter(i % w, i / w, w, h);
                [b, g, r, 255]
            })
            .collect();
        let source = testing::picture(&device, w, h, &pixels);
        let (w, h) = (w / 2, h / 2);
        let target = testing::picture(&device, w, h, &vec![0; (w * h * 4) as usize]);
        let mut err = ErrText::new();
        // SAFETY: live objects of one device.
        let rc = unsafe {
            md3_there_and_back(
                device.as_ptr(),
                source.raw_texture(),
                target.raw_texture(),
                err.ptr(),
                ErrText::LEN,
            )
        };
        if rc == 0 {
            eprintln!("skipped: {}", err.text());
            return;
        }
        assert_eq!(rc, 1, "{}", err.text());
        let mut out = Vec::new();
        target.read_bgra(&mut out).expect("readback");
        for (x, y) in [(20, 20), (w - 20, 20), (20, h - 20), (w - 20, h - 20)] {
            let at = ((y * w + x) * 4) as usize;
            for (got, want) in out[at..at + 3].iter().zip(quarter(x, y, w, h)) {
                assert!(got.abs_diff(want) <= 6, "({x}, {y}): {got} for {want}");
            }
        }
    }

    #[test]
    fn a_pool_hands_each_texture_to_one_user_at_a_time() {
        let mut pool = TexturePool::new(testing::device(), 16, 16, 2);
        let first = pool.take().expect("take").expect("free");
        let second = pool.take().expect("take").expect("free");
        assert_ne!(first.raw_texture(), second.raw_texture());
        assert!(pool.take().expect("take").is_none());
        let raw = first.raw_texture();
        let surface = first.finish();
        let copy = surface.clone();
        drop(surface);
        assert!(
            pool.take().expect("take").is_none(),
            "a clone still uses it"
        );
        drop(copy);
        let again = pool.take().expect("take").expect("free");
        assert_eq!(again.raw_texture(), raw);
    }
}
