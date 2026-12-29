//! Direct3D 11 textures into the encoder and out of the decoder (`csrc/mumina_d3d11_ffmpeg.cpp`).

use std::ffi::{c_char, c_int, c_void};
use std::ptr;

use super::decoder::RawDecoder;
use super::encoder::{MffEncoderConfig, RawEncoder};
use super::{ERR_LEN, ErrBuf};
use crate::d3d11::{ComRef, D3d11Texture, TexturePool};
use crate::{GpuSurface, VideoError};

/// Pictures a viewer can hold on to: one on display, one being drawn, the newest, and spares for
/// a slow moment.
const POOL_SIZE: usize = 6;

unsafe extern "C" {
    fn mff_encoder_open_d3d11(
        cfg: *const MffEncoderConfig,
        device: *mut c_void,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut RawEncoder;
    fn mff_encoder_send_d3d11(
        e: *mut RawEncoder,
        texture: *mut c_void,
        width: c_int,
        height: c_int,
        force_idr: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mff_decoder_d3d11_device(d: *mut RawDecoder) -> *mut c_void;
    fn mff_decoder_export_d3d11(
        d: *mut RawDecoder,
        converter: *mut *mut c_void,
        target: *mut c_void,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mff_d3d11_converter_free(converter: *mut c_void);
}

/// Open an encoder on the device of `texture`. Null on failure, with the reason in `err`.
///
/// # Safety
/// `cfg` and the string it points to are valid.
pub(super) unsafe fn open_encoder(
    cfg: &MffEncoderConfig,
    texture: &D3d11Texture,
    err: &mut ErrBuf,
) -> *mut RawEncoder {
    // SAFETY: the texture keeps its device alive during the call; the encoder takes a reference
    // of its own.
    unsafe { mff_encoder_open_d3d11(cfg, texture.raw_device(), err.ptr(), ERR_LEN as c_int) }
}

/// Encode a picture. The encoder has copied it when this returns.
///
/// # Safety
/// `raw` is a live encoder opened by [`open_encoder`] on the device of `texture`.
pub(super) unsafe fn send(
    raw: *mut RawEncoder,
    texture: &D3d11Texture,
    force_idr: bool,
) -> Result<(), VideoError> {
    let mut err = ErrBuf::new();
    // SAFETY: see above.
    let rc = unsafe {
        mff_encoder_send_d3d11(
            raw,
            texture.raw_texture(),
            texture.width as c_int,
            texture.height as c_int,
            c_int::from(force_idr),
            err.ptr(),
            ERR_LEN as c_int,
        )
    };
    if rc < 0 {
        return Err(VideoError::EncodeFailed(err.message()));
    }
    Ok(())
}

/// Turns decoded pictures into textures that a viewer can draw.
pub(super) struct Exporter {
    pool: Option<TexturePool>,
    converter: *mut c_void,
    /// It did not work once. A decoder does not get better, so the CPU path takes over for good.
    failed: bool,
}

impl Default for Exporter {
    fn default() -> Self {
        Self {
            pool: None,
            converter: ptr::null_mut(),
            failed: false,
        }
    }
}

impl Exporter {
    /// The picture that `raw` just decoded. `None` if this one has to go through CPU memory,
    /// e.g. because the viewer still holds all textures.
    ///
    /// # Safety
    /// `raw` is a live decoder, the same one in every call.
    pub(super) unsafe fn export(
        &mut self,
        raw: *mut RawDecoder,
        width: u16,
        height: u16,
    ) -> Option<GpuSurface> {
        if self.failed {
            return None;
        }
        // SAFETY: live decoder. The device it returns lives as long as the decoder.
        let device = unsafe { mff_decoder_d3d11_device(raw) };
        if device.is_null() {
            return None;
        }
        let (w, h) = (u32::from(width), u32::from(height));
        if self.pool.as_ref().is_none_or(|p| !p.fits(device, w, h)) {
            // SAFETY: see above.
            let device = unsafe { ComRef::from_borrowed(device) }?;
            self.pool = Some(TexturePool::new(device, w, h, POOL_SIZE));
        }
        let blank = match self.pool.as_mut()?.take() {
            Ok(blank) => blank?,
            Err(err) => return self.give_up(&err.to_string()),
        };
        let mut err = ErrBuf::new();
        // SAFETY: live decoder and texture on its device, in the size of the picture.
        let rc = unsafe {
            mff_decoder_export_d3d11(
                raw,
                &mut self.converter,
                blank.raw_texture(),
                err.ptr(),
                ERR_LEN as c_int,
            )
        };
        if rc != 1 {
            return self.give_up(&err.message());
        }
        Some(blank.finish())
    }

    fn give_up(&mut self, reason: &str) -> Option<GpuSurface> {
        tracing::warn!(%reason, "decoded pictures can't stay on the GPU; copying them");
        self.failed = true;
        self.pool = None;
        None
    }
}

impl Drop for Exporter {
    fn drop(&mut self) {
        // SAFETY: null or created by `mff_decoder_export_d3d11`, freed once. It holds references
        // to what it uses of the device, so it may outlive the decoder.
        unsafe { mff_d3d11_converter_free(self.converter) };
    }
}
