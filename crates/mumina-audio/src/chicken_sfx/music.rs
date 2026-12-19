//! Little tunes and status stings: stat arpeggios, heal, protect, fanfares, the dirge.

use std::f32::consts::TAU;

use super::Ctx;
use super::dsp::{
    Mode, Wave, bandpass, bell, blip, burst, chime, echo, fade, lowpass, midi, mix, note, osc,
    shape,
};

/// Semitone offset applied to every tune so variants sit slightly higher or lower.
fn transpose(c: &Ctx) -> f32 {
    12.0 * c.pitch.log2()
}

/// Play `(midi, beats)` steps with `voice`, one beat lasting `beat` seconds.
fn melody(
    c: &Ctx,
    steps: &[(f32, f32)],
    beat: f32,
    voice: impl Fn(f32, f32) -> Vec<f32>,
) -> Vec<f32> {
    let mut out = Vec::new();
    let mut at = 0.0;
    let beat = beat * c.tempo;
    for &(n, beats) in steps {
        if n > 0.0 {
            let tone = voice(midi(n + transpose(c)), beats * beat);
            mix(&mut out, at, &tone, 1.0);
        }
        at += beats * beat;
    }
    out
}

/// A chiptune-ish square lead with a soft tail.
fn lead(hz: f32, secs: f32) -> Vec<f32> {
    let mut t = note(secs * 1.1, Wave::Pulse(0.25), hz);
    let tri = note(secs * 1.1, Wave::Triangle, hz * 0.5);
    mix(&mut t, 0.0, &tri, 0.6);
    lowpass(&mut t, 4500.0);
    shape(&mut t, |u| (u / 0.04).min(1.0) * (1.0 - 0.6 * u));
    fade(&mut t, 0.003, 0.02);
    t
}

pub(super) fn stat_up(c: &mut Ctx) -> Vec<f32> {
    let steps = [(72.0, 1.0), (76.0, 1.0), (79.0, 1.0), (84.0, 2.0)];
    melody(c, &steps, 0.07, |hz, secs| {
        blip(secs, Wave::Square, hz, secs * 0.6)
    })
}

pub(super) fn stat_down(c: &mut Ctx) -> Vec<f32> {
    let steps = [(79.0, 1.0), (75.0, 1.0), (72.0, 1.0), (67.0, 2.0)];
    melody(c, &steps, 0.08, |hz, secs| {
        blip(secs, Wave::Triangle, hz, secs * 0.6)
    })
}

/// A queasy, detuned wobble (burned, poisoned, paralysed...).
pub(super) fn status(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.5 * c.tempo;
    let f = 320.0 * c.pitch;
    let mut a = osc(secs, Wave::Square, |u| {
        f * (1.0 - 0.25 * u) * (1.0 + 0.04 * (u * 40.0).sin())
    });
    let b = osc(secs, Wave::Square, |u| f * 1.06 * (1.0 - 0.25 * u));
    mix(&mut a, 0.0, &b, 0.8);
    lowpass(&mut a, 1800.0);
    shape(&mut a, |u| (u / 0.05).min(1.0) * (1.0 - u));
    a
}

pub(super) fn heal(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.8 * c.tempo;
    let mut out = Vec::new();
    for (i, n) in [72.0, 76.0, 79.0].into_iter().enumerate() {
        let hz = midi(n + transpose(c));
        let mut s = osc(secs, Wave::Sine, |u| hz * (1.0 + 0.5 * u));
        shape(&mut s, |u| {
            bell(u) * (0.7 + 0.3 * (u * 50.0 + i as f32).sin())
        });
        mix(&mut out, i as f32 * 0.04, &s, 0.5);
    }
    for i in 0..6 {
        let hz = c.rng.range(3000.0, 6000.0);
        let ting = chime(0.2, hz, &[(1.0, 1.0)], 0.05);
        mix(&mut out, 0.1 + i as f32 * 0.1 * c.tempo, &ting, 0.2);
    }
    out
}

/// A shield going up: a quick shimmer into a clear "ding".
pub(super) fn protect(c: &mut Ctx) -> Vec<f32> {
    let hz = midi(88.0 + transpose(c));
    let ding = chime(0.7, hz, &[(1.0, 1.0), (2.76, 0.4), (5.4, 0.15)], 0.25);
    let mut rise = osc(0.12, Wave::Sine, |u| hz * (0.5 + 0.5 * u));
    shape(&mut rise, bell);
    let mut all = Vec::new();
    mix(&mut all, 0.0, &rise, 0.4);
    mix(&mut all, 0.1, &ding, 1.0);
    all
}

pub(super) fn victory(c: &mut Ctx) -> Vec<f32> {
    let t = 1.0 / 3.0;
    let steps = [
        (67.0, t),
        (67.0, t),
        (67.0, t),
        (72.0, 1.0),
        (0.0, 0.25),
        (69.0, 0.5),
        (71.0, 0.5),
        (72.0, 0.5),
        (76.0, 0.5),
        (79.0, 2.0),
    ];
    let mut out = melody(c, &steps, 0.26, lead);
    let bass = [(48.0, 2.0), (53.0, 1.25), (55.0, 1.0), (48.0, 2.0)];
    let low = melody(c, &bass, 0.26, |hz, secs| {
        let mut b = note(secs, Wave::Triangle, hz);
        fade(&mut b, 0.005, 0.03);
        b
    });
    mix(&mut out, 0.0, &low, 0.5);
    out
}

/// The sad trombone: "womp womp womp wommmp".
pub(super) fn defeat(c: &mut Ctx) -> Vec<f32> {
    let steps = [(62.0, 1.0), (61.0, 1.0), (60.0, 1.0), (59.0, 3.0)];
    melody(c, &steps, 0.33, |hz, secs| {
        let long = secs > 0.6;
        let mut t = osc(secs, Wave::Saw, |u| {
            let vib = if long {
                0.03 * (u * secs * 6.0 * TAU).sin() * u
            } else {
                0.0
            };
            hz * (1.0 - 0.02 * u) * (1.0 + vib)
        });
        lowpass(&mut t, 1100.0);
        shape(&mut t, |u| (u / 0.12).min(1.0) * (1.0 - u).powf(0.6));
        fade(&mut t, 0.004, 0.03);
        t
    })
}

pub(super) fn level_up(c: &mut Ctx) -> Vec<f32> {
    let steps = [
        (72.0, 1.0),
        (76.0, 1.0),
        (79.0, 1.0),
        (84.0, 1.0),
        (79.0, 1.0),
        (84.0, 1.0),
        (88.0, 4.0),
    ];
    melody(c, &steps, 0.075, |hz, secs| {
        blip(secs * 1.3, Wave::Pulse(0.25), hz, secs)
    })
}

pub(super) fn hat_found(c: &mut Ctx) -> Vec<f32> {
    let steps = [(88.0, 1.0), (91.0, 1.0), (95.0, 1.0), (100.0, 3.0)];
    let mut out = melody(c, &steps, 0.09, |hz, secs| {
        chime(secs + 0.3, hz, &[(1.0, 1.0), (2.0, 0.3), (3.0, 0.1)], 0.15)
    });
    for i in 0..8 {
        let hz = c.rng.range(4000.0, 8000.0);
        let ting = chime(0.15, hz, &[(1.0, 1.0)], 0.03);
        mix(&mut out, 0.05 + i as f32 * 0.07, &ting, 0.25);
    }
    out
}

/// "Hey, fight me!": a two-tone alert with a squawky edge.
pub(super) fn challenge(c: &mut Ctx) -> Vec<f32> {
    let steps = [(81.0, 1.0), (86.0, 1.0), (81.0, 1.0), (86.0, 1.5)];
    melody(c, &steps, 0.11, |hz, secs| {
        let mut t = note(secs * 0.9, Wave::Square, hz);
        lowpass(&mut t, 3500.0);
        fade(&mut t, 0.004, 0.02);
        t
    })
}

/// A short funeral march (Chopin's opening) on a mournful organ, with an echo.
pub(super) fn dirge(c: &mut Ctx) -> Vec<f32> {
    let e = 0.5;
    let steps = [
        (58.0, 1.0),
        (58.0, 1.5),
        (58.0, e),
        (58.0, 1.0),
        (61.0, 1.5),
        (60.0, e),
        (60.0, 1.5),
        (58.0, e),
        (58.0, 2.0),
    ];
    let organ = |hz: f32, secs: f32| {
        let mut o = note(secs * 0.95, Wave::Sine, hz);
        let h2 = note(secs * 0.95, Wave::Sine, hz * 2.0);
        let h3 = note(secs * 0.95, Wave::Triangle, hz * 3.0);
        mix(&mut o, 0.0, &h2, 0.5);
        mix(&mut o, 0.0, &h3, 0.15);
        shape(&mut o, |u| (u / 0.15).min(1.0) * (1.0 - u * 0.5));
        fade(&mut o, 0.01, 0.04);
        o
    };
    let mut out = melody(c, &steps, 0.24, organ);
    let drone_secs = out.len() as f32 / 48_000.0;
    let mut drone = note(drone_secs, Wave::Sine, midi(34.0 + transpose(c)));
    shape(&mut drone, |u| (u / 0.1).min(1.0) * (1.0 - u));
    mix(&mut out, 0.0, &drone, 0.4);
    echo(&mut out, 0.18, 0.25, 1);
    out
}

/// A wet "plop" (something small dropping).
pub(super) fn plop(c: &mut Ctx) -> Vec<f32> {
    let f = 240.0 * c.pitch;
    let mut p = osc(0.16 * c.tempo, Wave::Sine, |u| f * (1.0 + 2.0 * u * u));
    shape(&mut p, |u| (u / 0.05).min(1.0) * (1.0 - u).powf(2.0));
    let mut body = burst(0.08, &mut c.rng, Mode::Low, 500.0, 0.02);
    lowpass(&mut body, 400.0);
    mix(&mut p, 0.0, &body, 0.5);
    p
}

/// A gloopy "splat".
pub(super) fn splat(c: &mut Ctx) -> Vec<f32> {
    let mut s = burst(0.3 * c.tempo, &mut c.rng, Mode::Low, 1400.0 * c.pitch, 0.06);
    let thud = super::dsp::thump(0.15, 140.0, 60.0);
    mix(&mut s, 0.0, &thud, 0.7);
    for _ in 0..4 {
        let at = c.rng.range(0.05, 0.25);
        let hz = c.rng.range(800.0, 2000.0);
        let drop = burst(0.03, &mut c.rng, Mode::Band, hz, 0.006);
        mix(&mut s, at, &drop, 0.5);
    }
    s
}

/// Back-and-forth scrubbing strokes.
pub(super) fn scrub(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    for i in 0..3 {
        let secs = 0.14 * c.tempo;
        let mut s = super::dsp::noise(secs, &mut c.rng);
        let up = i % 2 == 0;
        bandpass(&mut s, 1.4, |u| {
            let u = if up { u } else { 1.0 - u };
            1500.0 + 2500.0 * u
        });
        shape(&mut s, bell);
        mix(&mut out, i as f32 * 0.15 * c.tempo, &s, 1.0);
    }
    out
}
