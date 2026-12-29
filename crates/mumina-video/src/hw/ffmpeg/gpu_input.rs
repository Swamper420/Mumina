//! Feeding an encoder with pictures that are on the GPU already.

use std::ffi::{c_char, c_int};

use tracing::{debug, info};

use super::encoder::RawEncoder;
use super::{ERR_LEN, ErrBuf, dmabuf};
use crate::VideoError;
use crate::gl::Converter;
use crate::gpu::DmaBuf;

unsafe extern "C" {
    fn mff_encoder_gpu_begin(
        e: *mut RawEncoder,
        id: *mut u64,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mff_encoder_gpu_describe(
        e: *mut RawEncoder,
        out: *mut dmabuf::MffDmaBuf,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
    fn mff_encoder_gpu_submit(
        e: *mut RawEncoder,
        force_idr: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> c_int;
}

#[derive(Default)]
enum State {
    #[default]
    Unused,
    /// Pictures go into the encoder's own memory (VA-API).
    Direct(Box<Converter>),
    /// The encoder has no memory to draw into, or doesn't share it.
    Copying(Box<Converter>),
    Failed,
}

/// The GPU side of one encoder session, set up with the first picture.
#[derive(Default)]
pub(super) struct GpuInput {
    state: State,
    nv12: Vec<u8>,
}

impl GpuInput {
    pub fn usable(&self) -> bool {
        !matches!(self.state, State::Failed)
    }

    fn converter(&mut self) -> Result<&mut Converter, VideoError> {
        if matches!(self.state, State::Unused) {
            self.state = State::Failed;
            let converter = Converter::new(crate::hw::render_node().as_deref())?;
            self.state = State::Direct(Box::new(converter));
        }
        match &mut self.state {
            State::Direct(converter) | State::Copying(converter) => Ok(converter),
            _ => Err(VideoError::EncodeFailed(
                "this encoder takes no pictures from the GPU".into(),
            )),
        }
    }

    /// Draw `picture` into the encoder's next input and encode that. `false` if there is no such
    /// input and [`Self::read_nv12`] is the way to go.
    pub fn draw_into(
        &mut self,
        encoder: *mut RawEncoder,
        picture: &DmaBuf,
        force_idr: bool,
    ) -> Result<bool, VideoError> {
        self.converter()?;
        let State::Direct(converter) = &mut self.state else {
            return Ok(false);
        };
        let mut err = ErrBuf::new();
        let mut id = 0;
        // SAFETY: live encoder handle, valid out-pointer and error buffer.
        let begun = unsafe { mff_encoder_gpu_begin(encoder, &mut id, err.ptr(), ERR_LEN as c_int) };
        if begun < 0 {
            return Err(VideoError::EncodeFailed(err.message()));
        }
        let drawn = begun == 1
            && converter
                .draw_nv12(picture, id, || {
                    dmabuf::describe(|out| {
                        // SAFETY: as above; `out` is a description to fill in.
                        unsafe {
                            mff_encoder_gpu_describe(encoder, out, err.ptr(), ERR_LEN as c_int)
                        }
                    })
                    .ok()
                    .flatten()
                })
                .inspect_err(|error| debug!(%error, "can't draw into the encoder's pictures"))
                .is_ok();
        if !drawn {
            info!("pictures from the GPU reach this encoder through CPU memory, already scaled");
            if let State::Direct(converter) = std::mem::take(&mut self.state) {
                self.state = State::Copying(converter);
            }
            return Ok(false);
        }
        // SAFETY: live encoder handle; its input was taken from the pool above and is drawn.
        let rc = unsafe {
            mff_encoder_gpu_submit(encoder, c_int::from(force_idr), err.ptr(), ERR_LEN as c_int)
        };
        if rc < 0 {
            return Err(VideoError::EncodeFailed(err.message()));
        }
        Ok(true)
    }

    /// `picture`, scaled and converted to tightly packed NV12. Give the buffer back with
    /// [`Self::recycle`].
    pub fn read_nv12(
        &mut self,
        picture: &DmaBuf,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, VideoError> {
        let mut nv12 = std::mem::take(&mut self.nv12);
        self.converter()?
            .read_nv12(picture, width, height, &mut nv12)?;
        Ok(nv12)
    }

    pub fn recycle(&mut self, nv12: &mut Vec<u8>) {
        self.nv12 = std::mem::take(nv12);
    }
}
