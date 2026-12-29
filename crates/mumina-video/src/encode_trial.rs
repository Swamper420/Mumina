//! Whether this machine encodes a format fast enough, tried on a moving picture.

use std::time::{Duration, Instant};

use crate::screen_encoder::{ScreenEncoder, ScreenEncoderConfig};
use crate::sps::required_level;
use crate::{CapturedFrame, PixelFormat, VideoError};

/// Result of [`encode_trial`].
#[derive(Debug, Clone, PartialEq)]
pub struct EncodeTrial {
    pub encoder_name: String,
    pub hardware: bool,
    /// Frames encoded within the budget.
    pub frames: u32,
    /// Rate at which frames went through scaling, conversion and encoding one after the other.
    pub sustained_fps: f32,
    pub p95_ms: f32,
    /// The stream declares a level that covers this size and rate.
    pub level_ok: bool,
}

/// Frames that are not measured: encoders and clocks need a moment to get going.
const WARM_UP_FRAMES: u32 = 3;
/// Measured even when opening the encoder used up the budget.
const MIN_FRAMES: u32 = 6;
/// Different pictures to encode in turn.
const PICTURES: u32 = 4;

/// Encode a moving pattern of `src_w` x `src_h` the way a share with `cfg` would, for `budget` in
/// total. Nothing leaves this function; it blocks, so run it on a thread that may.
pub fn encode_trial(
    cfg: &ScreenEncoderConfig,
    src_w: u32,
    src_h: u32,
    budget: Duration,
) -> Result<EncodeTrial, VideoError> {
    let deadline = Instant::now() + budget;
    // Drawing the pictures and opening the encoder take about as long, so do both at once.
    let (pictures, encoder) = std::thread::scope(|scope| {
        let drawing: Vec<_> = (0..PICTURES)
            .map(|n| scope.spawn(move || picture(src_w, src_h, n)))
            .collect();
        let encoder = ScreenEncoder::open(cfg, src_w, src_h);
        let pictures: Vec<_> = drawing.into_iter().filter_map(|d| d.join().ok()).collect();
        (pictures, encoder)
    });
    let mut encoder = encoder?;
    if pictures.is_empty() {
        return Err(VideoError::EncodeFailed(
            "could not draw the test pattern".into(),
        ));
    }

    let mut times = Vec::new();
    let mut sent = 0u32;
    while sent < WARM_UP_FRAMES + MIN_FRAMES || Instant::now() < deadline {
        let frame = &pictures[sent as usize % pictures.len()];
        let start = Instant::now();
        encoder.encode(frame, 0, u64::from(sent) * 1000, false)?;
        if sent >= WARM_UP_FRAMES {
            times.push(start.elapsed().as_secs_f32() * 1000.0);
        }
        sent += 1;
    }
    times.sort_by(f32::total_cmp);
    let mean = times.iter().sum::<f32>() / times.len() as f32;
    let (width, height, fps) = encoder.format();
    let needed = required_level(
        u32::from(width),
        u32::from(height),
        u32::from(fps),
        encoder.bitrate_kbps(),
    );
    let info = encoder.info();
    Ok(EncodeTrial {
        encoder_name: info.encoder_name,
        hardware: info.hardware,
        frames: times.len() as u32,
        sustained_fps: 1000.0 / mean.max(0.001),
        p95_ms: times[(times.len() * 95 / 100).min(times.len() - 1)],
        level_ok: needed
            .zip(encoder.sps_info())
            .is_some_and(|(needed, sps)| sps.level_idc >= needed),
    })
}

/// Text-like detail over a gradient, moved along by `n` steps.
fn picture(width: u32, height: u32, n: u32) -> CapturedFrame {
    let mut data = vec![0u8; (width * height * 4) as usize];
    for (y, row) in data.chunks_exact_mut(width as usize * 4).enumerate() {
        let y = y as u32 + n * 7;
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = x as u32 + n * 23;
            let glyph = (x / 3 * 7 + y / 4 * 13) ^ (x / 9 * y / 12);
            let ink = y % 20 < 12 && glyph % 5 < 2;
            *px = if ink {
                [230, 230, 235, 255]
            } else {
                [(x / 8) as u8, (y / 6) as u8, ((x + y) / 16) as u8, 255]
            };
        }
    }
    CapturedFrame::cpu(width, height, width as usize * 4, PixelFormat::Bgra, data)
}
