//! Bitrate table tuning sweep: compares each screen-share preset at -20%, table, and +20%
//! bitrate on identical fast pan, scrolling text, and scene-cut footage, measuring PSNR,
//! worst 16x16 block error, keyframe peaks, and encode timing at matched frame IDs.
//!
//! Run manually on a machine with a hardware H.264 encoder:
//! ```text
//! cargo test -p mumina-video --test bitrate_sweep -- --ignored --nocapture
//! ```
//! Optional env overrides:
//! - `MUMINA_TEST_ENCODER`: force a specific encoder (e.g. `h264_vaapi`, `libx264`).
//! - `MUMINA_SHARE_VIDEO_KBPS`: evaluate a single explicit bitrate override on 1080p60.

use std::time::Instant;

use mumina_video::hw::EncoderPreference;
use mumina_video::{
    CapturedFrame, DecodeTarget, DecodedPixelFormat, H264Decoder, PixelFormat, ScreenEncoder,
    ScreenEncoderConfig,
};

struct Mode {
    label: &'static str,
    width: u16,
    height: u16,
    fps: u8,
    table_kbps: u32,
}

const MODES: &[Mode] = &[
    Mode {
        label: "360p15",
        width: 640,
        height: 360,
        fps: 15,
        table_kbps: 450,
    },
    Mode {
        label: "480p30",
        width: 854,
        height: 480,
        fps: 30,
        table_kbps: 1_200,
    },
    Mode {
        label: "720p30",
        width: 1280,
        height: 720,
        fps: 30,
        table_kbps: 2_500,
    },
    Mode {
        label: "720p60",
        width: 1280,
        height: 720,
        fps: 60,
        table_kbps: 4_000,
    },
    Mode {
        label: "1080p30",
        width: 1920,
        height: 1080,
        fps: 30,
        table_kbps: 5_000,
    },
    Mode {
        label: "1080p60",
        width: 1920,
        height: 1080,
        fps: 60,
        table_kbps: 8_000,
    },
    Mode {
        label: "1080p120",
        width: 1920,
        height: 1080,
        fps: 120,
        table_kbps: 14_000,
    },
    Mode {
        label: "1440p60",
        width: 2560,
        height: 1440,
        fps: 60,
        table_kbps: 15_000,
    },
    Mode {
        label: "1440p120",
        width: 2560,
        height: 1440,
        fps: 120,
        table_kbps: 28_000,
    },
    Mode {
        label: "4K30",
        width: 3840,
        height: 2160,
        fps: 30,
        table_kbps: 18_000,
    },
    Mode {
        label: "4K60",
        width: 3840,
        height: 2160,
        fps: 60,
        table_kbps: 32_000,
    },
];

/// Deterministic BGRA footage mixing three motion regimes:
/// - frames `0..third`: fast diagonal pan with fine detail
/// - frames `third..2*third`: scrolling crisp text lines over a dark desktop
/// - frames `2*third..total`: scene cut into bright mixed panels + moving sprite
fn render_frame(w: u32, h: u32, idx: u32, total: u32) -> CapturedFrame {
    let third = (total / 3).max(1);
    let mut data = vec![0u8; (w * h * 4) as usize];
    for (y, row) in data.chunks_exact_mut(w as usize * 4).enumerate() {
        let y = y as u32;
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = x as u32;
            let [r, g, b] = if idx < third {
                // Fast diagonal pan over textured tiles.
                let px_x = x.wrapping_add(idx * 19);
                let px_y = y.wrapping_add(idx * 11);
                let tile = ((px_x / 48) ^ (px_y / 48)) & 3;
                let fine = ((px_x * 3 + px_y * 5) & 31) as u8;
                match tile {
                    0 => [35u8.saturating_add(fine), 70 + fine, 140 + fine],
                    1 => [140 + fine, 55 + fine, 45 + fine],
                    2 => [45 + fine, 130 + fine, 70 + fine],
                    _ => [90 + fine, 90 + fine, 100 + fine],
                }
            } else if idx < third * 2 {
                // Scrolling fine text over a dark UI surface.
                let sy = y.wrapping_add((idx - third) * 7);
                let line = sy / 18;
                let in_line = sy % 18;
                let col = x / 8;
                let in_col = x % 8;
                let hash = (line.wrapping_mul(2_654_435_761) ^ col.wrapping_mul(40_503)) >> 16;
                let glyph = (3..=13).contains(&in_line)
                    && (1..=6).contains(&in_col)
                    && ((hash >> ((in_line + in_col) & 15)) & 1) == 1
                    && (col % 24) < 18;
                if glyph { [232, 236, 242] } else { [24, 28, 34] }
            } else {
                // Scene cut: bright split panels with a fast-moving high-contrast box.
                let t = idx - third * 2;
                let bx = (t * 29) % w.saturating_sub(160).max(1);
                let by = (t * 17) % h.saturating_sub(120).max(1);
                if x >= bx && x < bx + 160 && y >= by && y < by + 120 {
                    if (x - bx) < 4 || (y - by) < 4 {
                        [250, 220, 40]
                    } else {
                        [210, 50, 60]
                    }
                } else if x < w / 3 {
                    let stripe = ((y / 24) & 1) as u8 * 16;
                    [200 + stripe, 206 + stripe, 214 + stripe]
                } else {
                    let checker = (((x / 32) ^ (y / 32)) & 1) as u8 * 28;
                    [36 + checker, 56 + checker, 88 + checker]
                }
            };
            *px = [b, g, r, 255];
        }
    }
    CapturedFrame::cpu(w, h, w as usize * 4, PixelFormat::Bgra, data)
}

/// PSNR (dB) and worst 16x16 block average channel error between BGRA source and RGBA decoded.
fn quality_metrics(src_bgra: &[u8], dec_rgba: &[u8], width: usize, height: usize) -> (f64, f64) {
    assert_eq!(src_bgra.len(), dec_rgba.len());
    let mut sse = 0u64;
    let pixels = width * height;
    for i in 0..pixels {
        let at = i * 4;
        let dr = i64::from(src_bgra[at + 2]) - i64::from(dec_rgba[at]);
        let dg = i64::from(src_bgra[at + 1]) - i64::from(dec_rgba[at + 1]);
        let db = i64::from(src_bgra[at]) - i64::from(dec_rgba[at + 2]);
        sse += (dr * dr + dg * dg + db * db) as u64;
    }
    let mse = sse as f64 / (pixels * 3) as f64;
    let psnr = if mse <= 1e-9 {
        99.0
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    };

    const BLOCK: usize = 16;
    let mut worst = 0i32;
    for top in (0..=height.saturating_sub(BLOCK)).step_by(BLOCK) {
        for left in (0..=width.saturating_sub(BLOCK)).step_by(BLOCK) {
            let mut sum = [0i32; 3];
            for y in top..top + BLOCK {
                for x in left..left + BLOCK {
                    let at = (y * width + x) * 4;
                    sum[0] += i32::from(src_bgra[at + 2]) - i32::from(dec_rgba[at]);
                    sum[1] += i32::from(src_bgra[at + 1]) - i32::from(dec_rgba[at + 1]);
                    sum[2] += i32::from(src_bgra[at]) - i32::from(dec_rgba[at + 2]);
                }
            }
            worst = sum.iter().fold(worst, |w, s| w.max(s.abs()));
        }
    }
    (psnr, f64::from(worst) / (BLOCK * BLOCK) as f64)
}

fn measure_mode(mode: &Mode, kbps: u32, frames: &[CapturedFrame], forced: Option<String>) {
    let cfg = ScreenEncoderConfig {
        encoder_preference: EncoderPreference::Auto,
        forced_encoder: forced,
        max_width: mode.width,
        max_height: mode.height,
        fps: mode.fps,
        bitrate_kbps: kbps,
        keyframe_interval_secs: 2,
        low_latency: true,
    };
    let mut encoder = match ScreenEncoder::open(&cfg, u32::from(mode.width), u32::from(mode.height))
    {
        Ok(enc) => enc,
        Err(err) => {
            println!("{:<9} {:>6} kbps: skipped ({err})", mode.label, kbps);
            return;
        }
    };
    let mut decoder = H264Decoder::open(false).expect("decoder");
    let target = DecodeTarget {
        format: DecodedPixelFormat::Rgba,
        max_width: mode.width,
        max_height: mode.height,
        allow_gpu: false,
    };

    let mut total_bytes = 0usize;
    let mut max_kf_bytes = 0usize;
    let mut enc_ms = Vec::with_capacity(frames.len());
    let mut psnrs = Vec::new();
    let mut worst_block = 0.0f64;
    let step_us = 1_000_000u64 / u64::from(mode.fps);
    let mut decoded_idx = 0usize;

    for (i, frame) in frames.iter().enumerate() {
        let t0 = Instant::now();
        let units = encoder
            .encode(frame, 1, i as u64 * step_us, false)
            .expect("encode");
        enc_ms.push(t0.elapsed().as_secs_f32() * 1000.0);
        for unit in units {
            total_bytes += unit.payload.len();
            if unit.is_keyframe() {
                max_kf_bytes = max_kf_bytes.max(unit.payload.len());
            }
            for pic in decoder.decode(&unit.payload, &target).expect("decode") {
                // Sample matched frame IDs (every 6th frame to keep CPU PSNR fast).
                if decoded_idx < frames.len() && decoded_idx.is_multiple_of(6) {
                    let (psnr, blk) = quality_metrics(
                        &frames[decoded_idx].data,
                        &pic.data,
                        usize::from(pic.width),
                        usize::from(pic.height),
                    );
                    psnrs.push(psnr);
                    worst_block = worst_block.max(blk);
                }
                decoded_idx += 1;
            }
        }
    }
    enc_ms.sort_by(f32::total_cmp);
    let p50 = enc_ms[enc_ms.len() / 2];
    let p95 = enc_ms[(enc_ms.len() * 95 / 100).min(enc_ms.len() - 1)];
    let avg_psnr = psnrs.iter().sum::<f64>() / psnrs.len().max(1) as f64;
    let secs = frames.len() as f64 / f64::from(mode.fps);
    let actual_kbps = (total_bytes as f64 * 8.0 / secs) / 1000.0;
    println!(
        "{:<9} {:>6} kbps -> actual {:>6.0} kbps | PSNR {:>5.2} dB | blk {:>4.1} | IDR {:>5.1} KiB | enc p50/p95 {:>4.1}/{:>4.1} ms ({})",
        mode.label,
        kbps,
        actual_kbps,
        avg_psnr,
        worst_block,
        max_kf_bytes as f64 / 1024.0,
        p50,
        p95,
        encoder.info().encoder_name
    );
}

#[test]
#[ignore = "bitrate tuning sweep across modes (-20%, table, +20%)"]
fn bitrate_table_sweep() {
    let forced = std::env::var("MUMINA_TEST_ENCODER").ok();
    if let Ok(raw) = std::env::var("MUMINA_SHARE_VIDEO_KBPS")
        && let Ok(kbps) = raw.parse::<u32>()
    {
        let mode = MODES.iter().find(|m| m.label == "1080p60").unwrap();
        let total = 60u32;
        let frames: Vec<_> = (0..total)
            .map(|i| render_frame(u32::from(mode.width), u32::from(mode.height), i, total))
            .collect();
        measure_mode(mode, kbps, &frames, forced);
        return;
    }

    for mode in MODES {
        // 1.5 seconds of motion (enough for pan, scrolling text, and scene cut, fast to sweep).
        let total = (u32::from(mode.fps) * 3 / 2).clamp(24, 90);
        let frames: Vec<_> = (0..total)
            .map(|i| render_frame(u32::from(mode.width), u32::from(mode.height), i, total))
            .collect();
        for pct in [80u32, 100, 120] {
            let kbps = mode.table_kbps * pct / 100;
            measure_mode(mode, kbps, &frames, forced.clone());
        }
        println!();
    }
}
