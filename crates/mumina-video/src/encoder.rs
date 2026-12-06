//! Aspect-preserving screen frame scaler and 64x64 dirty-tile JPEG encoder.

use std::time::Instant;

use bytes::Bytes;
use mumina_protocol::{
    ChannelId, PROTOCOL_VERSION, VideoCodec, VideoFlags, VideoFrame, VideoTile, encode_jpeg_tiles,
};

use crate::jpeg::JpegEncoder;
use crate::{CapturedFrame, PixelFormat, VideoError};

/// Edge length (pixels) of each dirty-region tile. Multiple of 16 for exact 4:2:0 JPEG MCU alignment.
pub const TILE_SIZE: usize = 64;

/// If more than this fraction of tiles changed, send a single full keyframe instead of separate tiles.
const FULL_FRAME_FALLBACK_RATIO: f32 = 0.55;

/// Per-channel difference threshold to ignore 1-LSB capture/color dithering noise.
const TILE_DIFF_THRESHOLD: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderConfig {
    pub max_width: u16,
    pub max_height: u16,
    pub jpeg_quality: u8,
    pub keyframe_interval: u32,
    pub tile_delta_enabled: bool,
}

impl Default for EncoderConfig {
    fn default() -> Self {
        Self {
            max_width: 1280,
            max_height: 720,
            jpeg_quality: 75,
            keyframe_interval: 90,
            tile_delta_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VideoEncoderStats {
    pub frames_captured: u64,
    pub frames_encoded: u64,
    pub frames_skipped_unchanged: u64,
    pub keyframes_sent: u64,
    pub last_encode_ms: f32,
    pub last_frame_bytes: usize,
    pub last_dirty_tiles: usize,
    pub last_total_tiles: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodeOutcome {
    /// Output frame ready to send over `StreamKind::VideoTrack`.
    Frame(VideoFrame),
    /// Frame was identical to the previous encoded frame — skipped for zero idle bandwidth.
    Unchanged,
}

/// Compute aspect-ratio-preserving even target dimensions capped by `(max_w, max_h)`.
#[must_use]
pub fn compute_scaled_dimensions(src_w: u32, src_h: u32, max_w: u16, max_h: u16) -> (u16, u16) {
    let sw = src_w.max(2) as f64;
    let sh = src_h.max(2) as f64;
    let mw = f64::from(max_w.max(16));
    let mh = f64::from(max_h.max(16));
    let scale = (mw / sw).min(mh / sh).min(1.0);
    let mut tw = ((sw * scale).round() as u32).clamp(16, u32::from(max_w.max(16)));
    let mut th = ((sh * scale).round() as u32).clamp(16, u32::from(max_h.max(16)));
    // Keep dimensions even for clean 4:2:0 chroma subsampling.
    tw &= !1;
    th &= !1;
    (tw.max(16) as u16, th.max(16) as u16)
}

/// Stateful screen-share video encoder producing `VideoCodec::Jpeg` keyframes and
/// `VideoCodec::JpegTiles` dirty-tile deltas.
pub struct ScreenVideoEncoder {
    config: EncoderConfig,
    jpeg: JpegEncoder,
    scaled_rgb: Vec<u8>,
    prev_rgb: Vec<u8>,
    prev_width: u16,
    prev_height: u16,
    scratch_jpeg: Vec<u8>,
    seq: u32,
    frames_since_keyframe: u32,
    stats: VideoEncoderStats,
}

impl ScreenVideoEncoder {
    #[must_use]
    pub fn new(config: EncoderConfig) -> Self {
        let clamped = EncoderConfig {
            max_width: config.max_width.clamp(160, 3840),
            max_height: config.max_height.clamp(120, 2160),
            jpeg_quality: config.jpeg_quality.clamp(30, 95),
            keyframe_interval: config.keyframe_interval.clamp(1, 600),
            tile_delta_enabled: config.tile_delta_enabled,
        };
        Self {
            config: clamped,
            jpeg: JpegEncoder::new(clamped.jpeg_quality),
            scaled_rgb: Vec::new(),
            prev_rgb: Vec::new(),
            prev_width: 0,
            prev_height: 0,
            scratch_jpeg: Vec::new(),
            seq: 0,
            frames_since_keyframe: 0,
            stats: VideoEncoderStats::default(),
        }
    }

    pub fn update_config(&mut self, config: EncoderConfig) {
        let clamped = EncoderConfig {
            max_width: config.max_width.clamp(160, 3840),
            max_height: config.max_height.clamp(120, 2160),
            jpeg_quality: config.jpeg_quality.clamp(30, 95),
            keyframe_interval: config.keyframe_interval.clamp(1, 600),
            tile_delta_enabled: config.tile_delta_enabled,
        };
        if clamped.jpeg_quality != self.config.jpeg_quality {
            self.jpeg = JpegEncoder::new(clamped.jpeg_quality);
        }
        if clamped.max_width != self.config.max_width
            || clamped.max_height != self.config.max_height
        {
            self.prev_rgb.clear();
            self.prev_width = 0;
            self.prev_height = 0;
        }
        self.config = clamped;
    }

    #[must_use]
    pub const fn stats(&self) -> VideoEncoderStats {
        self.stats
    }

    /// Encode one captured raw frame into a `VideoFrame` (or skip if unchanged and not forced).
    pub fn encode_frame(
        &mut self,
        frame: &CapturedFrame,
        channel_id: ChannelId,
        timestamp_ms: u32,
        force_keyframe: bool,
    ) -> Result<EncodeOutcome, VideoError> {
        if frame.width == 0 || frame.height == 0 {
            return Err(VideoError::InvalidFrame(
                "captured frame has zero dimensions".to_string(),
            ));
        }

        let start = Instant::now();
        self.stats.frames_captured += 1;

        let (tw, th) = compute_scaled_dimensions(
            frame.width,
            frame.height,
            self.config.max_width,
            self.config.max_height,
        );
        convert_and_scale_to_rgb24(
            frame,
            usize::from(tw),
            usize::from(th),
            &mut self.scaled_rgb,
        )?;

        let dims_changed =
            tw != self.prev_width || th != self.prev_height || self.prev_rgb.is_empty();
        let periodic_key = self.frames_since_keyframe >= self.config.keyframe_interval;
        let must_keyframe =
            dims_changed || force_keyframe || periodic_key || !self.config.tile_delta_enabled;

        let cols = usize::from(tw).div_ceil(TILE_SIZE);
        let rows = usize::from(th).div_ceil(TILE_SIZE);
        let total_tiles = cols * rows;

        if !must_keyframe {
            let mut dirty_coords = Vec::new();
            for ty in 0..rows {
                let y0 = ty * TILE_SIZE;
                let h = (usize::from(th) - y0).min(TILE_SIZE);
                for tx in 0..cols {
                    let x0 = tx * TILE_SIZE;
                    let w = (usize::from(tw) - x0).min(TILE_SIZE);
                    if tile_differs(
                        &self.scaled_rgb,
                        &self.prev_rgb,
                        usize::from(tw),
                        x0,
                        y0,
                        w,
                        h,
                    ) {
                        dirty_coords.push((x0, y0, w, h));
                    }
                }
            }

            if dirty_coords.is_empty() {
                self.stats.frames_skipped_unchanged += 1;
                self.stats.last_dirty_tiles = 0;
                self.stats.last_total_tiles = total_tiles;
                self.stats.last_encode_ms = start.elapsed().as_secs_f32() * 1000.0;
                return Ok(EncodeOutcome::Unchanged);
            }

            let ratio = dirty_coords.len() as f32 / total_tiles.max(1) as f32;
            if ratio <= FULL_FRAME_FALLBACK_RATIO {
                let mut tiles = Vec::with_capacity(dirty_coords.len());
                for &(x0, y0, w, h) in &dirty_coords {
                    self.jpeg.encode_rgb_region(
                        &self.scaled_rgb,
                        usize::from(tw),
                        x0,
                        y0,
                        w,
                        h,
                        &mut self.scratch_jpeg,
                    );
                    tiles.push(VideoTile {
                        x: x0 as u16,
                        y: y0 as u16,
                        width: w as u16,
                        height: h as u16,
                        jpeg_payload: Bytes::copy_from_slice(&self.scratch_jpeg),
                    });
                }

                let payload = encode_jpeg_tiles(&tiles)?;
                let seq = self.next_seq();
                self.frames_since_keyframe += 1;
                self.commit_prev_frame(tw, th);

                self.stats.frames_encoded += 1;
                self.stats.last_frame_bytes = payload.len();
                self.stats.last_dirty_tiles = tiles.len();
                self.stats.last_total_tiles = total_tiles;
                self.stats.last_encode_ms = start.elapsed().as_secs_f32() * 1000.0;

                return Ok(EncodeOutcome::Frame(VideoFrame {
                    version: PROTOCOL_VERSION,
                    codec: VideoCodec::JpegTiles,
                    flags: VideoFlags::NONE,
                    channel_id,
                    sender_id: 0,
                    seq,
                    width: tw,
                    height: th,
                    timestamp_ms,
                    payload,
                }));
            }
        }

        // Full-frame JPEG keyframe.
        self.jpeg.encode_rgb(
            &self.scaled_rgb,
            usize::from(tw),
            usize::from(th),
            &mut self.scratch_jpeg,
        );
        let payload = Bytes::copy_from_slice(&self.scratch_jpeg);
        let seq = self.next_seq();
        self.frames_since_keyframe = 1;
        self.commit_prev_frame(tw, th);

        self.stats.frames_encoded += 1;
        self.stats.keyframes_sent += 1;
        self.stats.last_frame_bytes = payload.len();
        self.stats.last_dirty_tiles = total_tiles;
        self.stats.last_total_tiles = total_tiles;
        self.stats.last_encode_ms = start.elapsed().as_secs_f32() * 1000.0;

        Ok(EncodeOutcome::Frame(VideoFrame {
            version: PROTOCOL_VERSION,
            codec: VideoCodec::Jpeg,
            flags: VideoFlags::KEYFRAME,
            channel_id,
            sender_id: 0,
            seq,
            width: tw,
            height: th,
            timestamp_ms,
            payload,
        }))
    }

    fn next_seq(&mut self) -> u32 {
        let s = self.seq;
        self.seq = self.seq.wrapping_add(1);
        s
    }

    fn commit_prev_frame(&mut self, width: u16, height: u16) {
        self.prev_width = width;
        self.prev_height = height;
        std::mem::swap(&mut self.prev_rgb, &mut self.scaled_rgb);
    }
}

fn tile_differs(
    curr: &[u8],
    prev: &[u8],
    frame_width: usize,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
) -> bool {
    let row_stride = frame_width * 3;
    let byte_w = w * 3;
    for dy in 0..h {
        let start = (y0 + dy) * row_stride + x0 * 3;
        let a = &curr[start..start + byte_w];
        let b = &prev[start..start + byte_w];
        // Fast exact-equality check skips unchanged scanlines in one memcmp.
        if a == b {
            continue;
        }
        for (&ca, &cb) in a.iter().zip(b.iter()) {
            if ca.abs_diff(cb) > TILE_DIFF_THRESHOLD {
                return true;
            }
        }
    }
    false
}

/// Convert `frame` (RGB24 / RGBA / BGRA) to tightly-packed RGB24 at `(dst_w, dst_h)` using
/// fast nearest/bilinear sampling.
fn convert_and_scale_to_rgb24(
    frame: &CapturedFrame,
    dst_w: usize,
    dst_h: usize,
    out: &mut Vec<u8>,
) -> Result<(), VideoError> {
    let src_w = frame.width as usize;
    let src_h = frame.height as usize;
    let bpp = frame.format.bytes_per_pixel();
    let min_stride = src_w.saturating_mul(bpp);
    if frame.stride < min_stride {
        return Err(VideoError::InvalidFrame(format!(
            "stride {} smaller than row bytes {min_stride}",
            frame.stride
        )));
    }
    let needed = frame.stride.saturating_mul(src_h);
    if frame.data.len() < needed {
        return Err(VideoError::InvalidFrame(format!(
            "frame buffer too short: {} < {needed}",
            frame.data.len()
        )));
    }

    out.resize(dst_w * dst_h * 3, 0);

    // Fast path: 1:1 RGB24 with tight stride.
    if src_w == dst_w && src_h == dst_h && frame.format == PixelFormat::Rgb24 {
        if frame.stride == src_w * 3 {
            out.copy_from_slice(&frame.data[..dst_w * dst_h * 3]);
        } else {
            for y in 0..dst_h {
                let s = y * frame.stride;
                let d = y * dst_w * 3;
                out[d..d + dst_w * 3].copy_from_slice(&frame.data[s..s + dst_w * 3]);
            }
        }
        return Ok(());
    }

    // Fast path: 1:1 BGRA/RGBA without scaling.
    if src_w == dst_w && src_h == dst_h {
        let is_bgra = frame.format == PixelFormat::Bgra;
        for y in 0..dst_h {
            let src_row = &frame.data[y * frame.stride..y * frame.stride + src_w * 4];
            let dst_row = &mut out[y * dst_w * 3..(y + 1) * dst_w * 3];
            if is_bgra {
                for (px, dst) in src_row
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst_row.as_chunks_mut::<3>().0.iter_mut())
                {
                    dst[0] = px[2];
                    dst[1] = px[1];
                    dst[2] = px[0];
                }
            } else {
                for (px, dst) in src_row
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst_row.as_chunks_mut::<3>().0.iter_mut())
                {
                    dst[0] = px[0];
                    dst[1] = px[1];
                    dst[2] = px[2];
                }
            }
        }
        return Ok(());
    }

    // General bilinear downscale / scale using 16.16 fixed-point coordinates.
    let x_step =
        (((src_w.saturating_sub(1)) as u64) << 16) / (dst_w.saturating_sub(1).max(1) as u64);
    let y_step =
        (((src_h.saturating_sub(1)) as u64) << 16) / (dst_h.saturating_sub(1).max(1) as u64);
    let (r_off, g_off, b_off) = match frame.format {
        PixelFormat::Rgb24 | PixelFormat::Rgba => (0usize, 1usize, 2usize),
        PixelFormat::Bgra => (2usize, 1usize, 0usize),
    };

    for dy in 0..dst_h {
        let sy_fp = (dy as u64) * y_step;
        let sy0 = (sy_fp >> 16) as usize;
        let sy1 = (sy0 + 1).min(src_h - 1);
        let fy = (sy_fp & 0xFFFF) as u32;
        let inv_fy = 65_536 - fy;

        let row0 = sy0 * frame.stride;
        let row1 = sy1 * frame.stride;
        let dst_row = dy * dst_w * 3;

        for dx in 0..dst_w {
            let sx_fp = (dx as u64) * x_step;
            let sx0 = (sx_fp >> 16) as usize;
            let sx1 = (sx0 + 1).min(src_w - 1);
            let fx = (sx_fp & 0xFFFF) as u32;
            let inv_fx = 65_536 - fx;

            let p00 = row0 + sx0 * bpp;
            let p01 = row0 + sx1 * bpp;
            let p10 = row1 + sx0 * bpp;
            let p11 = row1 + sx1 * bpp;

            let w00 = ((inv_fx as u64 * inv_fy as u64) >> 16) as u32;
            let w01 = ((fx as u64 * inv_fy as u64) >> 16) as u32;
            let w10 = ((inv_fx as u64 * fy as u64) >> 16) as u32;
            let w11 = ((fx as u64 * fy as u64) >> 16) as u32;

            let d = dst_row + dx * 3;
            out[d] = blend4(
                frame.data[p00 + r_off],
                frame.data[p01 + r_off],
                frame.data[p10 + r_off],
                frame.data[p11 + r_off],
                w00,
                w01,
                w10,
                w11,
            );
            out[d + 1] = blend4(
                frame.data[p00 + g_off],
                frame.data[p01 + g_off],
                frame.data[p10 + g_off],
                frame.data[p11 + g_off],
                w00,
                w01,
                w10,
                w11,
            );
            out[d + 2] = blend4(
                frame.data[p00 + b_off],
                frame.data[p01 + b_off],
                frame.data[p10 + b_off],
                frame.data[p11 + b_off],
                w00,
                w01,
                w10,
                w11,
            );
        }
    }

    Ok(())
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn blend4(c00: u8, c01: u8, c10: u8, c11: u8, w00: u32, w01: u32, w10: u32, w11: u32) -> u8 {
    let acc =
        u32::from(c00) * w00 + u32::from(c01) * w01 + u32::from(c10) * w10 + u32::from(c11) * w11;
    ((acc + 32_768) >> 16).min(255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::decode_jpeg_tiles;

    fn solid_rgb_frame(w: u32, h: u32, r: u8, g: u8, b: u8) -> CapturedFrame {
        let mut data = vec![0u8; (w * h * 3) as usize];
        for px in data.as_chunks_mut::<3>().0 {
            px[0] = r;
            px[1] = g;
            px[2] = b;
        }
        CapturedFrame {
            width: w,
            height: h,
            stride: (w * 3) as usize,
            format: PixelFormat::Rgb24,
            data,
        }
    }

    #[test]
    fn scale_preserves_aspect_ratio_and_even_dimensions() {
        assert_eq!(
            compute_scaled_dimensions(1920, 1080, 1280, 720),
            (1280, 720)
        );
        assert_eq!(
            compute_scaled_dimensions(2560, 1440, 1280, 720),
            (1280, 720)
        );
        assert_eq!(compute_scaled_dimensions(800, 600, 1280, 720), (800, 600));
        let (w, h) = compute_scaled_dimensions(1920, 1200, 1280, 720);
        assert!(w <= 1280 && h <= 720);
        assert_eq!(w % 2, 0);
        assert_eq!(h % 2, 0);
    }

    #[test]
    fn keyframe_unchanged_skip_and_tile_delta_lifecycle() {
        let mut enc = ScreenVideoEncoder::new(EncoderConfig {
            max_width: 320,
            max_height: 180,
            jpeg_quality: 75,
            keyframe_interval: 60,
            tile_delta_enabled: true,
        });

        // 1. First frame is always a full JPEG keyframe.
        let mut frame = solid_rgb_frame(320, 180, 30, 50, 90);
        let out1 = enc.encode_frame(&frame, 1, 0, false).expect("encode 1");
        let EncodeOutcome::Frame(f1) = out1 else {
            panic!("expected keyframe");
        };
        assert_eq!(f1.codec, VideoCodec::Jpeg);
        assert!(f1.flags.contains(VideoFlags::KEYFRAME));
        assert_eq!(f1.width, 320);
        assert_eq!(f1.height, 180);

        // 2. Identical frame is skipped (zero bytes!).
        let out2 = enc.encode_frame(&frame, 1, 66, false).expect("encode 2");
        assert_eq!(out2, EncodeOutcome::Unchanged);
        assert_eq!(enc.stats().frames_skipped_unchanged, 1);

        // 3. Modifying a single 16x16 patch produces a compact JpegTiles delta frame.
        for y in 10..26 {
            for x in 10..26 {
                let idx = (y * 320 + x) * 3;
                frame.data[idx] = 240;
                frame.data[idx + 1] = 200;
                frame.data[idx + 2] = 40;
            }
        }
        let out3 = enc.encode_frame(&frame, 1, 132, false).expect("encode 3");
        let EncodeOutcome::Frame(f3) = out3 else {
            panic!("expected delta frame");
        };
        assert_eq!(f3.codec, VideoCodec::JpegTiles);
        assert!(!f3.flags.contains(VideoFlags::KEYFRAME));
        let tiles = decode_jpeg_tiles(f3.payload, f3.width, f3.height).expect("decode tiles");
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].x, 0);
        assert_eq!(tiles[0].y, 0);
        assert_eq!(tiles[0].width, 64);
        assert_eq!(tiles[0].height, 64);

        // 4. Forced keyframe sends full JPEG even when pixels haven't changed.
        let out4 = enc.encode_frame(&frame, 1, 200, true).expect("encode 4");
        let EncodeOutcome::Frame(f4) = out4 else {
            panic!("expected forced keyframe");
        };
        assert_eq!(f4.codec, VideoCodec::Jpeg);
        assert!(f4.flags.contains(VideoFlags::KEYFRAME));
    }

    #[test]
    fn downscales_bgra_frame_cleanly() {
        let mut enc = ScreenVideoEncoder::new(EncoderConfig {
            max_width: 320,
            max_height: 180,
            jpeg_quality: 75,
            keyframe_interval: 30,
            tile_delta_enabled: true,
        });
        let bgra = CapturedFrame {
            width: 640,
            height: 360,
            stride: 640 * 4,
            format: PixelFormat::Bgra,
            data: vec![0x80u8; 640 * 360 * 4],
        };
        let EncodeOutcome::Frame(f) = enc.encode_frame(&bgra, 2, 10, false).expect("encode bgra")
        else {
            panic!("expected frame");
        };
        assert_eq!(f.width, 320);
        assert_eq!(f.height, 180);
        assert_eq!(&f.payload[..2], &[0xFF, 0xD8]);
    }
}
