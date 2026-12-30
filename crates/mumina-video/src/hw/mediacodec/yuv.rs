//! CPU pictures in the layouts Android codecs use: read decoder planes (scaled to what the viewer
//! shows) and fill encoder input buffers. Row strides, slice heights and chroma interleaving
//! differ per device and are taken from the codec, never assumed.

use crate::hw::DecodedPixelFormat;
use crate::{CapturedFrame, VideoError};

/// One 8-bit plane, possibly interleaved with another one (`step` 2).
#[derive(Debug, Clone, Copy)]
pub struct Plane<'a> {
    pub data: &'a [u8],
    pub stride: usize,
    pub step: usize,
}

impl Plane<'_> {
    /// Whether every sample of a `w` × `h` picture lies inside `data`.
    fn covers(&self, w: usize, h: usize) -> bool {
        w > 0
            && h > 0
            && self.step > 0
            && (h - 1)
                .checked_mul(self.stride)
                .and_then(|o| o.checked_add((w - 1) * self.step + 1))
                .is_some_and(|end| end <= self.data.len())
    }
}

/// Box-scale `src` (`w` × `h`) down to `out_w` × `out_h`, writing every `out_step`-th byte.
fn scale_plane(
    src: Plane<'_>,
    (w, h): (usize, usize),
    (out_w, out_h): (usize, usize),
    out: &mut [u8],
    out_step: usize,
) {
    if (w, h) == (out_w, out_h) {
        for (row, line) in out.chunks_mut(out_w * out_step).take(h).enumerate() {
            let src_line = &src.data[row * src.stride..];
            if src.step == 1 && out_step == 1 {
                line.copy_from_slice(&src_line[..w]);
            } else {
                for (d, s) in line
                    .iter_mut()
                    .step_by(out_step)
                    .zip(src_line.iter().step_by(src.step))
                {
                    *d = *s;
                }
            }
        }
        return;
    }
    // Source range of every output sample, at least one sample wide.
    let ranges = |src: usize, out: usize| -> Vec<(usize, usize)> {
        (0..out)
            .map(|i| {
                let start = (i * src / out).min(src - 1);
                (start, ((i + 1) * src / out).max(start + 1))
            })
            .collect()
    };
    let columns = ranges(w, out_w);
    let mut sums = vec![0u32; out_w];
    for (line, (y0, y1)) in out.chunks_mut(out_w * out_step).zip(ranges(h, out_h)) {
        sums.fill(0);
        for y in y0..y1 {
            let row = &src.data[y * src.stride..];
            for (sum, &(x0, x1)) in sums.iter_mut().zip(&columns) {
                for x in x0..x1 {
                    *sum += u32::from(row[x * src.step]);
                }
            }
        }
        for ((d, sum), &(x0, x1)) in line.iter_mut().step_by(out_step).zip(&sums).zip(&columns) {
            let n = ((x1 - x0) * (y1 - y0)) as u32;
            *d = ((sum + n / 2) / n) as u8;
        }
    }
}

/// A decoded 4:2:0 picture. The planes start at the first visible sample.
#[derive(Debug, Clone, Copy)]
pub struct YuvPicture<'a> {
    pub width: usize,
    pub height: usize,
    pub y: Plane<'a>,
    pub u: Plane<'a>,
    pub v: Plane<'a>,
}

impl YuvPicture<'_> {
    /// Tightly packed `format` picture of `out_w` × `out_h` (both even, no larger than this one).
    pub fn convert(
        &self,
        format: DecodedPixelFormat,
        out_w: u16,
        out_h: u16,
    ) -> Result<Vec<u8>, VideoError> {
        let (w, h) = (self.width, self.height);
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        if !self.y.covers(w, h) || !self.u.covers(cw, ch) || !self.v.covers(cw, ch) {
            return Err(VideoError::DecodeFailed(
                "the decoder returned planes smaller than the picture".into(),
            ));
        }
        let (ow, oh) = (usize::from(out_w), usize::from(out_h));
        let (ocw, och) = (ow / 2, oh / 2);
        let luma = ow * oh;
        let chroma = ocw * och;
        let mut yuv = vec![0u8; luma + 2 * chroma];
        let (y_out, uv_out) = yuv.split_at_mut(luma);
        scale_plane(self.y, (w, h), (ow, oh), y_out, 1);
        if format == DecodedPixelFormat::Nv12 {
            scale_plane(self.u, (cw, ch), (ocw, och), uv_out, 2);
            scale_plane(self.v, (cw, ch), (ocw, och), &mut uv_out[1..], 2);
        } else {
            let (u_out, v_out) = uv_out.split_at_mut(chroma);
            scale_plane(self.u, (cw, ch), (ocw, och), u_out, 1);
            scale_plane(self.v, (cw, ch), (ocw, och), v_out, 1);
        }
        if format != DecodedPixelFormat::Rgba {
            return Ok(yuv);
        }
        let (y_in, uv_in) = yuv.split_at(luma);
        let (u_in, v_in) = uv_in.split_at(chroma);
        Ok(i420_to_rgba(y_in, u_in, v_in, ow))
    }
}

/// BT.709 in limited range, as in every stream Mumina sends.
fn i420_to_rgba(y: &[u8], u: &[u8], v: &[u8], width: usize) -> Vec<u8> {
    let mut out = vec![255u8; y.len() * 4];
    let clamp = |n: i32| (n >> 8).clamp(0, 255) as u8;
    for (row, (line, ys)) in out
        .chunks_exact_mut(width * 4)
        .zip(y.chunks_exact(width))
        .enumerate()
    {
        let c = row / 2 * (width / 2);
        let (pixels, _) = line.as_chunks_mut::<8>();
        let (luma, _) = ys.as_chunks::<2>();
        for (((pixels, ys), &u), &v) in pixels.iter_mut().zip(luma).zip(&u[c..]).zip(&v[c..]) {
            let (u, v) = (i32::from(u) - 128, i32::from(v) - 128);
            let (r, g, b) = (459 * v + 128, 128 - 55 * u - 136 * v, 541 * u + 128);
            for (px, &y) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(ys) {
                let l = 298 * (i32::from(y) - 16);
                px[0] = clamp(l + r);
                px[1] = clamp(l + g);
                px[2] = clamp(l + b);
            }
        }
    }
    out
}

/// How an encoder wants its input buffer filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputLayout {
    /// U and V interleaved (NV12) instead of in planes of their own (I420).
    pub semi_planar: bool,
    /// Bytes per luma row. Planar chroma rows take half of that.
    pub stride: usize,
    /// Luma rows before the chroma starts.
    pub slice_height: usize,
}

impl InputLayout {
    /// Bytes of a picture `height` rows high, with every row padded to the full stride.
    #[must_use]
    pub const fn size(&self, height: usize) -> usize {
        let chroma_rows = height / 2;
        if self.semi_planar {
            self.stride * (self.slice_height + chroma_rows)
        } else {
            self.stride * self.slice_height
                + self.stride / 2 * (self.slice_height / 2 + chroma_rows)
        }
    }

    /// Bytes up to the last sample of a `width` × `height` picture. Buffers may end right there,
    /// without the padding of the last row (as on a Pixel 9a).
    #[must_use]
    pub const fn min_size(&self, width: usize, height: usize) -> usize {
        let (stride, row) = if self.semi_planar {
            (self.stride, width)
        } else {
            (self.stride / 2, width / 2)
        };
        self.size(height).saturating_sub(stride.saturating_sub(row))
    }
}

/// Converts captured RGB pictures to BT.709 limited range YUV. Keeps its scratch memory.
#[derive(Debug, Default)]
pub struct RgbToYuv {
    scaled: Vec<u8>,
}

impl RgbToYuv {
    /// Fill `out` with `frame`, scaled down to `width` × `height` (both even).
    pub fn fill(
        &mut self,
        frame: &CapturedFrame,
        (width, height): (usize, usize),
        layout: InputLayout,
        out: &mut [u8],
    ) -> Result<(), VideoError> {
        let bpp = frame.format.bytes_per_pixel();
        let (sw, sh) = (frame.width as usize, frame.height as usize);
        if sw == 0
            || sh == 0
            || frame.stride < sw * bpp
            || frame.data.len() < frame.stride.saturating_mul(sh)
        {
            return Err(VideoError::InvalidFrame(
                "captured frame buffer does not match its dimensions".into(),
            ));
        }
        if layout.stride < width
            || layout.slice_height < height
            || out.len() < layout.min_size(width, height)
        {
            return Err(VideoError::EncodeFailed(format!(
                "the encoder's input buffer ({} bytes, stride {}, {} rows) is too small for \
                 {width} × {height}",
                out.len(),
                layout.stride,
                layout.slice_height
            )));
        }
        let (r, b) = match frame.format {
            crate::PixelFormat::Bgra => (2, 0),
            crate::PixelFormat::Rgb24 | crate::PixelFormat::Rgba => (0, 2),
        };
        let (pixels, stride, step, r, b) = if (sw, sh) == (width, height) {
            (frame.data.as_slice(), frame.stride, bpp, r, b)
        } else {
            self.scaled.resize(width * height * 3, 0);
            for (at, channel) in [(0, r), (1, 1), (2, b)] {
                let plane = Plane {
                    data: &frame.data[channel..],
                    stride: frame.stride,
                    step: bpp,
                };
                let out = &mut self.scaled[at..];
                scale_plane(plane, (sw, sh), (width, height), out, 3);
            }
            (self.scaled.as_slice(), width * 3, 3, 0, 2)
        };
        let (y_out, uv_out) = out.split_at_mut(layout.stride * layout.slice_height);
        for (line, src) in y_out
            .chunks_exact_mut(layout.stride)
            .zip(pixels.chunks(stride))
            .take(height)
        {
            for (y, px) in line[..width].iter_mut().zip(src.chunks_exact(step)) {
                let luma = 47 * u32::from(px[r]) + 157 * u32::from(px[1]) + 16 * u32::from(px[b]);
                *y = (((luma + 128) >> 8) + 16) as u8;
            }
        }
        let (chroma_stride, chroma_step, v_start) = if layout.semi_planar {
            (layout.stride, 2, 1)
        } else {
            let stride = layout.stride / 2;
            (stride, 1, stride * (layout.slice_height / 2))
        };
        for row in 0..height / 2 {
            let top = &pixels[2 * row * stride..];
            let bottom = &pixels[(2 * row + 1) * stride..];
            for col in 0..width / 2 {
                let sum = |c: usize| {
                    let x = 2 * col * step + c;
                    i32::from(top[x])
                        + i32::from(top[x + step])
                        + i32::from(bottom[x])
                        + i32::from(bottom[x + step])
                };
                let (rr, gg, bb) = (sum(r), sum(1), sum(b));
                let at = row * chroma_stride + col * chroma_step;
                uv_out[at] = (((-26 * rr - 86 * gg + 112 * bb + 512) >> 10) + 128) as u8;
                uv_out[v_start + at] = (((112 * rr - 102 * gg - 10 * bb + 512) >> 10) + 128) as u8;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PixelFormat;

    /// Four coloured quarters, so rotation, mirroring and mixed up planes show.
    fn quarters(w: usize, h: usize, format: PixelFormat, pad: usize) -> CapturedFrame {
        let bpp = format.bytes_per_pixel();
        let stride = w * bpp + pad;
        let mut data = vec![7u8; stride * h];
        for y in 0..h {
            for x in 0..w {
                let mut c = colour(x * 2 / w, y * 2 / h);
                if format == PixelFormat::Bgra {
                    c.swap(0, 2);
                }
                data[y * stride + x * bpp..][..3].copy_from_slice(&c);
            }
        }
        CapturedFrame::cpu(w as u32, h as u32, stride, format, data)
    }

    fn colour(right: usize, bottom: usize) -> [u8; 3] {
        [[220, 30, 40], [30, 200, 60], [40, 60, 210], [240, 240, 240]][bottom * 2 + right]
    }

    fn roundtrip(frame: &CapturedFrame, (w, h): (usize, usize), layout: InputLayout) {
        // The least a codec hands out.
        let mut buf = vec![0u8; layout.min_size(w, h)];
        RgbToYuv::default()
            .fill(frame, (w, h), layout, &mut buf)
            .unwrap();
        let chroma = layout.stride * layout.slice_height;
        let (stride, step, v) = if layout.semi_planar {
            (layout.stride, 2, 1)
        } else {
            let s = layout.stride / 2;
            (s, 1, s * (layout.slice_height / 2))
        };
        let plane = |start: usize, stride, step| Plane {
            data: &buf[start..],
            stride,
            step,
        };
        let pic = YuvPicture {
            width: w,
            height: h,
            y: plane(0, layout.stride, 1),
            u: plane(chroma, stride, step),
            v: plane(chroma + v, stride, step),
        };
        for (ow, oh) in [(w, h), (w / 2, h / 2), (w / 2 + 2, h / 4)] {
            let (pw, ph) = (ow as u16, oh as u16);
            let rgba = pic.convert(DecodedPixelFormat::Rgba, pw, ph).unwrap();
            assert_eq!(rgba.len(), ow * oh * 4);
            for (qx, qy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (x, y) = (ow / 4 + qx * ow / 2, oh / 4 + qy * oh / 2);
                let got = &rgba[(y * ow + x) * 4..][..4];
                for (a, b) in got.iter().zip(colour(qx, qy)) {
                    assert!(a.abs_diff(b) <= 4, "{got:?} at {qx},{qy} in {ow}x{oh}");
                }
                assert_eq!(got[3], 255);
            }
            // As NV12 and I420 it holds the same samples.
            let nv12 = pic.convert(DecodedPixelFormat::Nv12, pw, ph).unwrap();
            let i420 = pic.convert(DecodedPixelFormat::I420, pw, ph).unwrap();
            let (l, c) = (ow * oh, ow * oh / 4);
            assert_eq!(nv12[..l], i420[..l]);
            assert!(
                (0..c)
                    .all(|i| nv12[l + 2 * i] == i420[l + i]
                        && nv12[l + 2 * i + 1] == i420[l + c + i])
            );
        }
    }

    #[test]
    fn colours_survive_every_input_layout() {
        for format in [PixelFormat::Rgb24, PixelFormat::Rgba, PixelFormat::Bgra] {
            for semi_planar in [false, true] {
                // Tight, and with the padding real devices add.
                for (stride, slice_height) in [(64, 48), (128, 64)] {
                    let layout = InputLayout {
                        semi_planar,
                        stride,
                        slice_height,
                    };
                    roundtrip(&quarters(64, 48, format, 12), (64, 48), layout);
                    // Scaled down first, as for two stacked cameras.
                    roundtrip(&quarters(100, 90, format, 0), (64, 48), layout);
                }
            }
        }
    }

    #[test]
    fn buffers_may_end_with_the_last_sample() {
        let fill = |(w, h), layout, bytes| {
            let mut buf = vec![0u8; bytes];
            let frame = quarters(w, h, PixelFormat::Rgba, 0);
            RgbToYuv::default()
                .fill(&frame, (w, h), layout, &mut buf)
                .unwrap();
            buf
        };
        // What a Pixel 9a hands out: size, stride, rows, bytes.
        for ((w, h), stride, slice_height, bytes) in [
            ((284, 638), 320, 640, 306_844),
            ((480, 640), 512, 640, 491_488),
        ] {
            for semi_planar in [true, false] {
                let layout = InputLayout {
                    semi_planar,
                    stride,
                    slice_height,
                };
                let (least, padded) = (layout.min_size(w, h), layout.size(h));
                assert!(least < padded);
                if semi_planar {
                    assert_eq!(least, bytes);
                }
                let (tight, full) = (fill((w, h), layout, least), fill((w, h), layout, padded));
                assert_eq!(tight, full[..least]);
                assert!(full[least..].iter().all(|b| *b == 0), "only padding");
            }
        }
    }

    #[test]
    fn small_buffers_are_refused() {
        let frame = quarters(64, 48, PixelFormat::Rgb24, 0);
        let layout = InputLayout {
            semi_planar: true,
            stride: 64,
            slice_height: 48,
        };
        let mut buf = vec![0u8; layout.min_size(64, 48) - 1];
        let mut conv = RgbToYuv::default();
        assert!(conv.fill(&frame, (64, 48), layout, &mut buf).is_err());
        let narrow = InputLayout {
            stride: 32,
            ..layout
        };
        assert!(conv.fill(&frame, (64, 48), narrow, &mut buf).is_err());
        let short = Plane {
            data: &buf[..100],
            stride: 64,
            step: 1,
        };
        let pic = YuvPicture {
            width: 64,
            height: 48,
            y: short,
            u: short,
            v: short,
        };
        assert!(pic.convert(DecodedPixelFormat::Rgba, 64, 48).is_err());
    }
}
