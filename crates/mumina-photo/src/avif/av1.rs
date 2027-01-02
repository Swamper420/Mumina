//! One picture compressed with AV1, decoded by `rav1d`. Its interface is that of the C library
//! it was ported from, so all unsafe code for AVIF is in this file.
#![allow(unsafe_code)] // rav1d has no safe interface.

use std::ptr::NonNull;

use image::RgbaImage;
use rav1d::Dav1dResult;
use rav1d::include::dav1d::data::Dav1dData;
use rav1d::include::dav1d::dav1d::{Dav1dContext, Dav1dSettings};
use rav1d::include::dav1d::headers::{
    DAV1D_MC_BT470BG, DAV1D_MC_BT601, DAV1D_MC_BT709, DAV1D_MC_BT2020_CL, DAV1D_MC_BT2020_NCL,
    DAV1D_MC_FCC, DAV1D_MC_IDENTITY, DAV1D_MC_SMPTE_YCGCO, DAV1D_MC_SMPTE240, DAV1D_MC_UNKNOWN,
    DAV1D_PIXEL_LAYOUT_I400, DAV1D_PIXEL_LAYOUT_I420, DAV1D_PIXEL_LAYOUT_I422,
    DAV1D_PIXEL_LAYOUT_I444,
};
use rav1d::include::dav1d::picture::Dav1dPicture;
use rav1d::src::lib::{
    dav1d_close, dav1d_data_create, dav1d_data_unref, dav1d_default_settings, dav1d_get_picture,
    dav1d_open, dav1d_picture_unref, dav1d_send_data,
};

type Result<T> = std::result::Result<T, String>;

/// A decoded picture, still in the colours it was compressed in.
pub struct Frame {
    picture: Dav1dPicture,
    width: u32,
    height: u32,
    /// How far the two colour planes are shrunk, as shifts. `None` for gray pictures.
    chroma: Option<(u32, u32)>,
    full_range: bool,
    matrix: Matrix,
}

#[derive(Clone, Copy)]
enum Matrix {
    /// Planes are green, blue and red.
    Identity,
    YCgCo,
    /// The weights of red and blue in the brightness.
    Weights(f32, f32),
}

/// `EAGAIN`: the decoder wants its pictures taken first, or more data.
const TRY_AGAIN: i32 = -11;

struct Decoder(Option<Dav1dContext>);

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: the context came from `dav1d_open` and is closed once.
        unsafe { dav1d_close(Some(NonNull::from(&mut self.0))) }
    }
}

/// Input that `dav1d_send_data` has not taken yet.
struct Input(Dav1dData);

impl Drop for Input {
    fn drop(&mut self) {
        // SAFETY: made by `dav1d_data_create`, or empty, which is fine too.
        unsafe { dav1d_data_unref(Some(NonNull::from(&mut self.0))) }
    }
}

struct Output(Dav1dPicture);

impl Drop for Output {
    fn drop(&mut self) {
        // SAFETY: filled by `dav1d_get_picture`, or empty, which is fine too.
        unsafe { dav1d_picture_unref(Some(NonNull::from(&mut self.0))) }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        // SAFETY: filled by `dav1d_get_picture`; nothing borrows from it any more.
        unsafe { dav1d_picture_unref(Some(NonNull::from(&mut self.picture))) }
    }
}

fn check(result: Dav1dResult) -> Result<()> {
    match result.0 {
        0 => Ok(()),
        code => Err(format!("damaged picture data (AV1 error {code})")),
    }
}

impl Frame {
    pub fn decode(data: &[u8], max_pixels: u32) -> Result<Self> {
        if data.is_empty() {
            return Err("no picture data".into());
        }
        let mut settings = std::mem::MaybeUninit::<Dav1dSettings>::uninit();
        // SAFETY: `dav1d_default_settings` writes the whole struct.
        let mut settings = unsafe {
            dav1d_default_settings(NonNull::from(&mut settings).cast());
            settings.assume_init()
        };
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        // One damaged picture would abort the whole process if the decoder had just one frame
        // to work on: rav1d 1.1 then cleans up after an error twice.
        settings.n_threads = threads.max(2) as _;
        settings.max_frame_delay = 2;
        settings.all_layers = 0;
        settings.frame_size_limit = max_pixels;
        let mut decoder = Decoder(None);
        // SAFETY: both point to live values of the right type.
        check(unsafe {
            dav1d_open(
                Some(NonNull::from(&mut decoder.0)),
                Some(NonNull::from(&mut settings)),
            )
        })?;

        let mut input = Input(Dav1dData::default());
        // SAFETY: `dav1d_data_create` gives a buffer of `data.len()` bytes, or null.
        unsafe {
            let buffer = dav1d_data_create(Some(NonNull::from(&mut input.0)), data.len());
            if buffer.is_null() {
                return Err("out of memory".into());
            }
            buffer.copy_from_nonoverlapping(data.as_ptr(), data.len());
        }

        // The last picture is the finished one: earlier ones are coarser versions of it. Only the
        // second time in a row that nothing comes out means that nothing is left.
        let mut last = None;
        let mut idle = 0;
        while idle < 2 {
            if input.0.sz > 0 {
                // SAFETY: the context is open, and `input` holds data it has not taken yet.
                let sent = unsafe { dav1d_send_data(decoder.0, Some(NonNull::from(&mut input.0))) };
                if sent.0 != TRY_AGAIN {
                    check(sent)?;
                }
            }
            let mut out = Output(Dav1dPicture::default());
            // SAFETY: the context is open, and `out` is an empty picture.
            let got = unsafe { dav1d_get_picture(decoder.0, Some(NonNull::from(&mut out.0))) };
            if got.0 == 0 {
                last = Some(out);
                idle = 0;
            } else if got.0 == TRY_AGAIN {
                idle += 1;
            } else {
                check(got)?;
            }
        }
        if input.0.sz > 0 {
            return Err("the decoder is stuck".into());
        }
        let mut last = last.ok_or("no picture")?;
        Self::new(std::mem::take(&mut last.0))
    }

    fn new(picture: Dav1dPicture) -> Result<Self> {
        let p = &picture.p;
        let (w, h, bpc) = (p.w, p.h, p.bpc);
        let chroma = match p.layout {
            DAV1D_PIXEL_LAYOUT_I400 => Some(None),
            DAV1D_PIXEL_LAYOUT_I420 => Some(Some((1, 1))),
            DAV1D_PIXEL_LAYOUT_I422 => Some(Some((1, 0))),
            DAV1D_PIXEL_LAYOUT_I444 => Some(Some((0, 0))),
            _ => None,
        };
        // SAFETY: the picture keeps its header alive.
        let header = picture.seq_hdr.map(|h| unsafe { h.as_ref() });
        let (range, matrix) = header.map_or((0, DAV1D_MC_UNKNOWN), |h| (h.color_range, h.mtrx));
        // From here on, dropping the frame frees the picture.
        let mut frame = Self {
            picture,
            width: w.max(0) as u32,
            height: h.max(0) as u32,
            chroma: None,
            full_range: range != 0,
            matrix: Matrix::Identity,
        };
        if w < 1 || h < 1 {
            return Err("an empty picture".into());
        }
        if !(8..=16).contains(&bpc) {
            return Err("unsupported bit depth".into());
        }
        frame.chroma = chroma.ok_or("unknown kind of picture")?;
        frame.matrix = match matrix {
            DAV1D_MC_IDENTITY => Matrix::Identity,
            DAV1D_MC_SMPTE_YCGCO => Matrix::YCgCo,
            DAV1D_MC_BT709 => Matrix::Weights(0.2126, 0.0722),
            DAV1D_MC_FCC => Matrix::Weights(0.30, 0.11),
            DAV1D_MC_SMPTE240 => Matrix::Weights(0.212, 0.087),
            DAV1D_MC_BT2020_NCL | DAV1D_MC_BT2020_CL => Matrix::Weights(0.2627, 0.0593),
            DAV1D_MC_BT601 | DAV1D_MC_BT470BG | DAV1D_MC_UNKNOWN => Matrix::Weights(0.299, 0.114),
            _ if frame.chroma.is_none() => Matrix::Weights(0.299, 0.114),
            _ => return Err("unknown colours".into()),
        };
        Ok(frame)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Copies one row of a plane (0 is brightness) into `out`.
    fn row(&self, plane: usize, y: u32, out: &mut Vec<u16>) -> Result<()> {
        let (sx, sy) = match plane {
            0 => (0, 0),
            _ => self.chroma.ok_or("no colours")?,
        };
        let width = self.width.div_ceil(1 << sx) as usize;
        assert!(y < self.height.div_ceil(1 << sy));
        let data = self.picture.data[plane].ok_or("a plane is missing")?;
        let stride = self.picture.stride[plane.min(1)];
        let bytes = if self.picture.p.bpc == 8 { 1 } else { 2 };
        if stride < (width * bytes) as isize {
            return Err("a plane is too narrow".into());
        }
        out.clear();
        // SAFETY: each plane has `height` rows (shrunk for colours, checked above) that lie
        // `stride` bytes apart, and `width` samples fit in a row. Pictures with more than 8 bits
        // have 16-bit samples. The picture is only written before `dav1d_get_picture` returns it.
        unsafe {
            let row = data.cast::<u8>().as_ptr().offset(y as isize * stride);
            let row = std::slice::from_raw_parts(row, width * bytes);
            if bytes == 1 {
                out.extend(row.iter().map(|&v| u16::from(v)));
            } else {
                let (pairs, _) = row.as_chunks::<2>();
                out.extend(pairs.iter().map(|&v| u16::from_ne_bytes(v)));
            }
        }
        Ok(())
    }

    /// Black and the distance to white, for brightness, and the same distance for colours.
    fn scale(&self) -> (f32, f32, f32) {
        let bits = self.picture.p.bpc.clamp(8, 16) as u32;
        let unit = (1u32 << (bits - 8)) as f32;
        if self.full_range {
            let max = ((1u32 << bits) - 1) as f32;
            (0.0, max, max)
        } else {
            (16.0 * unit, 219.0 * unit, 224.0 * unit)
        }
    }

    pub fn to_rgba(&self) -> Result<RgbaImage> {
        let (black, span, color_span) = self.scale();
        let middle = (1u32 << (self.picture.p.bpc as u32 - 1)) as f32;
        let light = |v: u16| (f32::from(v) - black) / span;
        let color = |v: u16| (f32::from(v) - middle) / color_span;
        let byte = |v: f32| (v * 255.0 + 0.5) as u8; // `as` keeps it within 0 to 255

        let mut out = RgbaImage::new(self.width, self.height);
        let (mut ys, mut us, mut vs) = (Vec::new(), Vec::new(), Vec::new());
        let row_len = self.width as usize * 4;
        for (y, row) in out.chunks_exact_mut(row_len).enumerate() {
            let y = y as u32;
            self.row(0, y, &mut ys)?;
            let (pixels, _) = row.as_chunks_mut::<4>();
            let Some((sx, sy)) = self.chroma else {
                for (pixel, &v) in pixels.iter_mut().zip(&ys) {
                    let v = byte(light(v));
                    *pixel = [v, v, v, 255];
                }
                continue;
            };
            self.row(1, y >> sy, &mut us)?;
            self.row(2, y >> sy, &mut vs)?;
            for (x, (pixel, &l)) in pixels.iter_mut().zip(&ys).enumerate() {
                let (u, v) = (us[x >> sx], vs[x >> sx]);
                let l = light(l);
                let (r, g, b) = match self.matrix {
                    Matrix::Identity => (light(v), l, light(u)),
                    Matrix::YCgCo => {
                        let (cg, co) = (color(u), color(v));
                        (l - cg + co, l + cg, l - cg - co)
                    }
                    Matrix::Weights(kr, kb) => {
                        let r = l + 2.0 * (1.0 - kr) * color(v);
                        let b = l + 2.0 * (1.0 - kb) * color(u);
                        (r, (l - kr * r - kb * b) / (1.0 - kr - kb), b)
                    }
                };
                *pixel = [byte(r), byte(g), byte(b), 255];
            }
        }
        Ok(out)
    }

    /// This picture's brightness becomes the transparency of `pixels`, which has the same size.
    pub fn write_alpha(&self, pixels: &mut RgbaImage) -> Result<()> {
        let (black, span, _) = self.scale();
        let mut ys = Vec::new();
        let row_len = self.width as usize * 4;
        for (y, row) in pixels.chunks_exact_mut(row_len).enumerate() {
            self.row(0, y as u32, &mut ys)?;
            for (pixel, &v) in row.as_chunks_mut::<4>().0.iter_mut().zip(&ys) {
                pixel[3] = ((f32::from(v) - black) / span * 255.0 + 0.5) as u8;
            }
        }
        Ok(())
    }
}
