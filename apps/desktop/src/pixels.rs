//! Pixel plumbing between `mumina-client-core` and Slint: decoded RGBA pictures, chat image
//! thumbnails, and the JPEG / dirty-tile screen-share compositor (the WebView used to do this
//! with `createImageBitmap`; here it is plain Rust on a worker thread).

use image::{GenericImageView, ImageReader, imageops::FilterType};
use mumina_client_core::{ClientController, VideoCodec};
use mumina_protocol::{VideoFrame, decode_jpeg_tiles};
use slint::{Rgba8Pixel, SharedPixelBuffer};

/// Owned RGBA picture that can cross threads and become a `slint::Image` on the UI thread.
pub type Rgba = SharedPixelBuffer<Rgba8Pixel>;

/// Full-size lightbox/viewer decode ceiling.
pub const FULL_IMAGE_W: u32 = 2560;
pub const FULL_IMAGE_H: u32 = 1600;

/// Download a media blob and decode it into an RGBA pixel buffer fitted to `max_w`x`max_h`.
pub async fn download_decoded(
    ctrl: &ClientController,
    id: &str,
    max_w: u32,
    max_h: u32,
) -> Result<Rgba, String> {
    let media = ctrl
        .download_media_bytes(id)
        .await
        .map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || decode_image(&media.bytes, max_w, max_h))
        .await
        .map_err(|e| e.to_string())?
}

/// Copy tightly packed RGBA bytes into a pixel buffer (`None` if the size does not add up).
#[must_use]
pub fn rgba_from_bytes(data: &[u8], width: u32, height: u32) -> Option<Rgba> {
    let expected = (width as usize) * (height as usize) * 4;
    if width == 0 || height == 0 || data.len() < expected {
        return None;
    }
    Some(SharedPixelBuffer::clone_from_slice(
        &data[..expected],
        width,
        height,
    ))
}

/// Decode an image file (PNG/JPEG/GIF first frame/WebP/BMP, plus AVIF via FFmpeg) and fit it
/// into `max_w`x`max_h`.
pub fn decode_image(bytes: &[u8], max_w: u32, max_h: u32) -> Result<Rgba, String> {
    let rust_err = match ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())
        .and_then(|r| r.decode().map_err(|e| e.to_string()))
    {
        Ok(mut img) => {
            let (w, h) = img.dimensions();
            if w > max_w || h > max_h {
                img = img.resize(max_w, max_h, FilterType::Triangle);
            }
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            return rgba_from_bytes(rgba.as_raw(), w, h).ok_or_else(|| "empty image".to_string());
        }
        Err(e) => e,
    };

    // Fallback to FFmpeg (handles AVIF and other container-backed still images).
    let mw = u16::try_from(max_w.clamp(16, u32::from(u16::MAX))).unwrap_or(u16::MAX);
    let mh = u16::try_from(max_h.clamp(16, u32::from(u16::MAX))).unwrap_or(u16::MAX);
    if let Ok((w, h, rgba)) = mumina_client_core::decode_still_image_rgba(bytes.to_vec(), mw, mh)
        && let Some(buf) = rgba_from_bytes(&rgba, w, h)
    {
        return Ok(buf);
    }

    Err(rust_err)
}

pub async fn download_video_thumb(
    ctrl: &ClientController,
    id: &str,
    max_w: u32,
    max_h: u32,
) -> Result<Rgba, String> {
    let jpeg = ctrl
        .download_video_thumbnail(id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "server did not provide a video thumbnail".to_string())?;
    tokio::task::spawn_blocking(move || decode_image(&jpeg, max_w, max_h))
        .await
        .map_err(|e| e.to_string())?
}

/// Reassembles legacy `Jpeg` / `JpegTiles` screen-share frames into a full RGBA canvas.
#[derive(Default)]
pub struct JpegCompositor {
    width: u32,
    height: u32,
    canvas: Vec<u8>,
}

impl JpegCompositor {
    /// Apply one frame. Returns `true` when the canvas changed and should be redrawn.
    pub fn apply(&mut self, frame: &VideoFrame) -> bool {
        if !matches!(frame.codec, VideoCodec::Jpeg | VideoCodec::JpegTiles) {
            return false;
        }
        let (w, h) = (u32::from(frame.width), u32::from(frame.height));
        if w == 0 || h == 0 {
            return false;
        }
        if w != self.width || h != self.height {
            self.width = w;
            self.height = h;
            self.canvas = vec![0; (w as usize) * (h as usize) * 4];
        }
        match frame.codec {
            VideoCodec::Jpeg => self.blit_jpeg(&frame.payload, 0, 0),
            VideoCodec::JpegTiles => {
                let Ok(tiles) = decode_jpeg_tiles(frame.payload.clone(), frame.width, frame.height)
                else {
                    return false;
                };
                let mut changed = false;
                for t in &tiles {
                    changed |= self.blit_jpeg(&t.jpeg_payload, u32::from(t.x), u32::from(t.y));
                }
                changed
            }
            VideoCodec::H264 | VideoCodec::Opus => false,
        }
    }

    fn blit_jpeg(&mut self, jpeg: &[u8], x: u32, y: u32) -> bool {
        let Ok(img) = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg) else {
            return false;
        };
        let tile = img.to_rgba8();
        let (tw, th) = tile.dimensions();
        let stride = self.width as usize * 4;
        for row in 0..th {
            let dy = y + row;
            if dy >= self.height {
                break;
            }
            let copy_w = tw.min(self.width.saturating_sub(x)) as usize * 4;
            if copy_w == 0 {
                break;
            }
            let src_off = row as usize * tw as usize * 4;
            let dst_off = dy as usize * stride + x as usize * 4;
            self.canvas[dst_off..dst_off + copy_w]
                .copy_from_slice(&tile.as_raw()[src_off..src_off + copy_w]);
        }
        true
    }

    #[must_use]
    pub fn snapshot(&self) -> Option<Rgba> {
        rgba_from_bytes(&self.canvas, self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use mumina_protocol::{VideoFlags, VideoTile, encode_jpeg_tiles};

    fn jpeg(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb(rgb));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Jpeg)
            .expect("encode jpeg");
        out.into_inner()
    }

    fn frame(codec: VideoCodec, w: u16, h: u16, payload: Bytes) -> VideoFrame {
        VideoFrame {
            version: 1,
            codec,
            flags: VideoFlags::KEYFRAME,
            channel_id: 1,
            sender_id: 1,
            seq: 0,
            width: w,
            height: h,
            timestamp_ms: 0,
            payload,
        }
    }

    #[test]
    fn composites_full_jpeg_then_tiles() {
        let mut c = JpegCompositor::default();
        assert!(c.apply(&frame(
            VideoCodec::Jpeg,
            128,
            64,
            Bytes::from(jpeg(128, 64, [0, 0, 0]))
        )));
        let tiles = vec![VideoTile {
            x: 64,
            y: 0,
            width: 64,
            height: 64,
            jpeg_payload: Bytes::from(jpeg(64, 64, [250, 250, 250])),
        }];
        let payload = encode_jpeg_tiles(&tiles).expect("pack tiles");
        assert!(c.apply(&frame(VideoCodec::JpegTiles, 128, 64, payload)));
        let snap = c.snapshot().expect("canvas");
        assert_eq!((snap.width(), snap.height()), (128, 64));
        let px = snap.as_slice();
        assert!(px[0].r < 20, "left half stays dark");
        assert!(px[100].r > 200, "right half was painted by the tile");
    }

    #[test]
    fn decodes_and_fits_images() {
        let png = {
            let img = image::RgbaImage::from_pixel(400, 200, image::Rgba([1, 2, 3, 255]));
            let mut out = std::io::Cursor::new(Vec::new());
            img.write_to(&mut out, image::ImageFormat::Png)
                .expect("png");
            out.into_inner()
        };
        let buf = decode_image(&png, 100, 100).expect("decode");
        assert_eq!((buf.width(), buf.height()), (100, 50));
        assert!(decode_image(b"not an image", 10, 10).is_err());
        assert!(rgba_from_bytes(&[0; 3], 1, 1).is_none());
    }
}
