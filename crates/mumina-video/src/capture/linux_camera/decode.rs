//! Decode a single UVC buffer into the caller's recyclable storage.
use super::{BGR, MJPG, Mode, NV12, RGB, YUYV};
use crate::{CapturedFrame, PixelFormat, VideoError};
use zune_jpeg::{
    JpegDecoder,
    zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions},
};

fn invalid() -> VideoError {
    VideoError::CaptureFailed("corrupt or truncated webcam frame".into())
}

pub(super) fn convert(
    mode: Mode,
    src: &[u8],
    out: &mut Vec<u8>,
) -> Result<CapturedFrame, VideoError> {
    if !mode.valid() {
        return Err(invalid());
    }
    let (w, h) = (mode.w as usize, mode.h as usize);
    let (stride, format) = match mode.code {
        MJPG => {
            let options = DecoderOptions::default()
                .set_max_width(w)
                .set_max_height(h)
                .jpeg_set_out_colorspace(ColorSpace::RGB)
                .set_strict_mode(true);
            let mut decoder = JpegDecoder::new_with_options(ZCursor::new(src), options);
            decoder.decode_headers().map_err(|_| invalid())?;
            if decoder.dimensions() != Some((w, h))
                || decoder.output_buffer_size() != Some(w * h * 3)
            {
                return Err(invalid());
            }
            out.resize(w * h * 3, 0);
            decoder.decode_into(out).map_err(|_| invalid())?;
            (w * 3, PixelFormat::Rgb24)
        }
        code => {
            let bytes = match code {
                YUYV => 2,
                NV12 => 1,
                RGB | BGR => 3,
                _ => return Err(invalid()),
            };
            let line = if mode.stride == 0 {
                w * bytes
            } else {
                mode.stride as usize
            };
            let rows = if code == NV12 { h + h / 2 } else { h };
            if line < w * bytes
                || line
                    .checked_mul(rows - 1)
                    .and_then(|n| n.checked_add(w * bytes))
                    .is_none_or(|n| n > src.len())
            {
                return Err(invalid());
            }
            out.resize(w * h * 4, 0);
            for (y, row) in out.chunks_exact_mut(w * 4).enumerate() {
                let input = &src[y * line..];
                for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    *pixel = match code {
                        RGB => [input[3 * x + 2], input[3 * x + 1], input[3 * x], 255],
                        BGR => [input[3 * x], input[3 * x + 1], input[3 * x + 2], 255],
                        YUYV => {
                            let base = x / 2 * 4;
                            bgra(
                                input[x * 2],
                                input[base + 1],
                                input[base + 3],
                                mode.full != 0,
                            )
                        }
                        _ => {
                            let base = (h + y / 2) * line + x / 2 * 2;
                            bgra(input[x], src[base], src[base + 1], mode.full != 0)
                        }
                    };
                }
            }
            (w * 4, PixelFormat::Bgra)
        }
    };
    Ok(CapturedFrame::cpu(
        mode.w,
        mode.h,
        stride,
        format,
        std::mem::take(out),
    ))
}

// BT.601 coefficients in 8-bit fixed point, including studio-range expansion.
fn bgra(y: u8, u: u8, v: u8, full: bool) -> [u8; 4] {
    let (y, u, v) = (i32::from(y), i32::from(u) - 128, i32::from(v) - 128);
    let (l, b, g, r) = if full {
        (y * 256, 454 * u, -88 * u - 183 * v, 359 * v)
    } else {
        (298 * (y - 16), 516 * u, -100 * u - 208 * v, 409 * v)
    };
    let byte = |c: i32| u8::try_from(((l + c + 128_i32) >> 8).clamp(0, 255)).unwrap_or_default();
    [byte(b), byte(g), byte(r), 255]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mode(code: u32) -> Mode {
        Mode {
            code,
            w: 2,
            h: 2,
            stride: 6,
            ..Mode::default()
        }
    }
    #[test]
    fn padded_yuyv_and_nv12_colors() {
        for (y, u, v, expected) in [
            (81, 90, 240, [0u8, 0, 255]),
            (145, 54, 34, [0, 255, 0]),
            (41, 240, 110, [255, 0, 0]),
            (235, 128, 128, [255; 3]),
            (16, 128, 128, [0; 3]),
        ] {
            for (code, src) in [
                (YUYV, vec![y, u, y, v, 7, 9, y, u, y, v]),
                (NV12, vec![y, y, 1, 1, 1, 1, y, y, 1, 1, 1, 1, u, v]),
            ] {
                let frame = convert(mode(code), &src, &mut Vec::new()).unwrap();
                for pixel in frame.data.as_chunks::<4>().0 {
                    for i in 0..3 {
                        assert!(pixel[i].abs_diff(expected[i]) <= 2);
                    }
                    assert_eq!(pixel[3], 255);
                }
                for n in 0..src.len() {
                    assert!(convert(mode(code), &src[..n], &mut Vec::new()).is_err());
                }
            }
        }
        assert_eq!(bgra(0, 128, 128, true), [0, 0, 0, 255]);
        assert_eq!(bgra(255, 128, 128, true), [255; 4]);
    }
    #[test]
    fn uvc_jpeg_without_huffman_tables() {
        let mut jpeg = Vec::new();
        crate::JpegEncoder::new(90).encode_rgb(&[200, 50, 25].repeat(256), 16, 16, &mut jpeg);
        let m = Mode {
            w: 16,
            h: 16,
            ..mode(MJPG)
        };
        let reference = convert(m, &jpeg, &mut Vec::new()).unwrap();
        let mut removed = 0;
        while let Some(i) = jpeg.windows(2).position(|pair| pair == [255, 196]) {
            let len = u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]);
            jpeg.drain(i..i + 2 + usize::from(len));
            removed += 1;
        }
        assert!(removed > 0);
        assert_eq!(
            convert(m, &jpeg, &mut Vec::new()).unwrap().data,
            reference.data
        );
        assert!(convert(m, &jpeg[..10], &mut Vec::new()).is_err());
        assert!(convert(mode(MJPG), &jpeg, &mut Vec::new()).is_err());
    }
}
