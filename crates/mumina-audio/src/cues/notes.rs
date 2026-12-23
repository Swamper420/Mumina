//! The race game's beeps: short sine notes, one after another.
use std::f32::consts::TAU;

const RATE: f32 = 48_000.0;
const NOTE_FRAMES: usize = 5_520;
/// Quiet tail, so a single beep isn't cut short by the output closing.
const TAIL_FRAMES: usize = 4_080;
const LEVEL: f32 = 0.24;

pub(super) fn render(notes: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity((notes.len() * NOTE_FRAMES + TAIL_FRAMES) * 2);
    for hz in notes {
        for i in 0..NOTE_FRAMES {
            #[allow(clippy::cast_precision_loss)]
            let (t, u) = (i as f32 / RATE, i as f32 / NOTE_FRAMES as f32);
            let s = LEVEL * (t * 400.0).min(1.0) * (1.0 - u).powi(2) * (TAU * t * hz).sin();
            out.extend([s, s]);
        }
    }
    out.resize(out.len() + TAIL_FRAMES * 2, 0.0);
    out
}
