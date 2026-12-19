//! Chicken voices and body sounds: clucks, crow, peeps, squawks, trills, flaps, roaming.

use std::f32::consts::TAU;

use super::Ctx;
use super::dsp::{
    Mode, Wave, bandpass, bell, burst, drive, fade, highpass, lowpass, mix, noise, osc, perc,
    shape, thump,
};

/// One vocal syllable: a buzzy glottal source gliding from `f0` to `f1`, shaped by two
/// formants (`fa`, `fb` Hz) and a breath of noise.
fn syllable(c: &mut Ctx, secs: f32, f0: f32, f1: f32, fa: f32, fb: f32) -> Vec<f32> {
    let secs = secs * c.tempo;
    let (f0, f1) = (f0 * c.pitch, f1 * c.pitch);
    let jitter = c.rng.range(0.0, 1.0);
    let src = osc(secs, Wave::Saw, |u| {
        let glide = f0 + (f1 - f0) * u;
        glide * (1.0 + 0.03 * ((u * 37.0 + jitter) * TAU).sin())
    });
    let mut a = src.clone();
    bandpass(&mut a, 5.0, |u| fa * formant_track(u, f0, f1));
    let mut b = src;
    bandpass(&mut b, 6.0, |_| fb);
    let mut breath = noise(secs, &mut c.rng);
    bandpass(&mut breath, 2.0, |_| fb * 1.2);
    let mut out = vec![0.0; a.len()];
    mix(&mut out, 0.0, &a, 1.0);
    mix(&mut out, 0.0, &b, 0.6);
    mix(&mut out, 0.0, &breath, 0.15);
    // Fast attack, rounded body, quick close (that "buk" shape).
    shape(&mut out, |u| {
        let attack = (u / 0.08).min(1.0);
        attack * (1.0 - u).powf(1.6)
    });
    fade(&mut out, 0.002, 0.008);
    out
}

/// Formants follow the pitch a little so higher syllables sound "brighter".
fn formant_track(u: f32, f0: f32, f1: f32) -> f32 {
    ((f0 + (f1 - f0) * u) / f0).sqrt()
}

pub(super) fn cluck(c: &mut Ctx) -> Vec<f32> {
    syllable(c, 0.13, 520.0, 380.0, 950.0, 2400.0)
}

pub(super) fn cluck_double(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    let a = syllable(c, 0.09, 480.0, 400.0, 900.0, 2300.0);
    let b = syllable(c, 0.12, 560.0, 380.0, 1000.0, 2500.0);
    mix(&mut out, 0.0, &a, 0.9);
    mix(&mut out, 0.16 * c.tempo, &b, 1.0);
    out
}

pub(super) fn cluck_curious(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    let a = syllable(c, 0.08, 450.0, 420.0, 850.0, 2200.0);
    let b = syllable(c, 0.22, 420.0, 760.0, 1000.0, 2600.0);
    mix(&mut out, 0.0, &a, 0.8);
    mix(&mut out, 0.14 * c.tempo, &b, 1.0);
    out
}

/// "Buk buk buk ba-GAWK!"
pub(super) fn bagawk(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    let mut at = 0.0;
    for i in 0..3 {
        let f = 470.0 + 25.0 * i as f32;
        let s = syllable(c, 0.08, f, f * 0.85, 900.0, 2300.0);
        mix(&mut out, at, &s, 0.8);
        at += 0.13 * c.tempo;
    }
    let ba = syllable(c, 0.07, 500.0, 520.0, 950.0, 2400.0);
    mix(&mut out, at, &ba, 0.8);
    at += 0.09 * c.tempo;
    let mut gawk = syllable(c, 0.34, 700.0, 980.0, 1200.0, 2900.0);
    drive(&mut gawk, 2.0);
    mix(&mut out, at, &gawk, 1.0);
    out
}

/// "Cock-a-doodle-doo!": five syllables, the last one long and wobbling.
pub(super) fn crow(c: &mut Ctx) -> Vec<f32> {
    let parts: [(f32, f32, f32, f32); 5] = [
        (0.12, 620.0, 700.0, 0.0),
        (0.10, 560.0, 600.0, 0.15),
        (0.13, 760.0, 820.0, 0.28),
        (0.13, 700.0, 640.0, 0.44),
        (0.70, 880.0, 620.0, 0.60),
    ];
    let mut out = Vec::new();
    for (i, &(secs, f0, f1, at)) in parts.iter().enumerate() {
        let last = i == parts.len() - 1;
        let secs = secs * c.tempo;
        let (f0, f1) = (f0 * c.pitch, f1 * c.pitch);
        let mut s = osc(secs, Wave::Saw, |u| {
            // The final "doo" rises, holds with vibrato, then sags.
            let contour = if last {
                f0 * (1.0 + 0.12 * bell(u * 1.4)) * (1.0 - 0.3 * u * u)
            } else {
                f0 + (f1 - f0) * u
            };
            contour * (1.0 + 0.02 * (u * secs * 38.0).sin())
        });
        let mut rasp = noise(secs, &mut c.rng);
        bandpass(&mut rasp, 3.0, |_| 2600.0);
        mix(&mut s, 0.0, &rasp, 0.25);
        bandpass(
            &mut s,
            3.5,
            |u| if last { 1300.0 - 300.0 * u } else { 1100.0 },
        );
        drive(&mut s, 1.8);
        shape(&mut s, |u| {
            (u / 0.1).min(1.0) * (1.0 - u).powf(if last { 0.8 } else { 1.2 })
        });
        fade(&mut s, 0.003, 0.02);
        mix(&mut out, at * c.tempo, &s, 1.0);
    }
    out
}

fn peep_one(c: &mut Ctx, secs: f32, f0: f32, f1: f32) -> Vec<f32> {
    let (f0, f1) = (f0 * c.pitch, f1 * c.pitch);
    let mut p = osc(secs * c.tempo, Wave::Sine, |u| {
        // Rise quickly to the top, then fall: a chick's "peep".
        if u < 0.3 {
            f0 + (f1 - f0) * (u / 0.3)
        } else {
            f1 - (f1 - f0) * 0.5 * ((u - 0.3) / 0.7)
        }
    });
    shape(&mut p, bell);
    p
}

pub(super) fn peep(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    let a = peep_one(c, 0.09, 3000.0, 4300.0);
    let b = peep_one(c, 0.11, 3200.0, 4600.0);
    mix(&mut out, 0.0, &a, 0.9);
    mix(&mut out, 0.17 * c.tempo, &b, 1.0);
    out
}

pub(super) fn squawk(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.42 * c.tempo;
    let f = 900.0 * c.pitch;
    let seed = c.rng.range(0.0, 6.0);
    let mut s = osc(secs, Wave::Saw, |u| {
        f * (1.0 + 0.35 * bell(u)) * (1.0 + 0.06 * ((u * 90.0 + seed).sin()))
    });
    let mut rasp = noise(secs, &mut c.rng);
    highpass(&mut rasp, 1500.0);
    mix(&mut s, 0.0, &rasp, 0.5);
    bandpass(&mut s, 2.5, |u| 1500.0 + 900.0 * bell(u));
    drive(&mut s, 3.0);
    shape(&mut s, |u| (u / 0.05).min(1.0) * (1.0 - u).powf(0.7));
    fade(&mut s, 0.002, 0.02);
    s
}

/// A happy warbling trill.
pub(super) fn trill(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.45 * c.tempo;
    let f = 2100.0 * c.pitch;
    let rate = c.rng.range(18.0, 24.0);
    let mut t = osc(secs, Wave::Sine, |u| {
        f * (1.0 + 0.15 * u) * (1.0 + 0.08 * (u * secs * rate * TAU).sin())
    });
    shape(&mut t, |u| {
        bell(u) * (0.6 + 0.4 * (u * secs * rate * TAU).cos().abs())
    });
    t
}

/// A contented low purr (yes, hens purr).
pub(super) fn purr(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.7 * c.tempo;
    let f = 170.0 * c.pitch;
    let mut p = osc(secs, Wave::Saw, |u| f * (1.0 - 0.1 * u));
    let mut n = noise(secs, &mut c.rng);
    lowpass(&mut n, 600.0);
    mix(&mut p, 0.0, &n, 0.6);
    bandpass(&mut p, 2.0, |_| 520.0);
    let rate = c.rng.range(24.0, 30.0);
    shape(&mut p, |u| {
        bell(u) * (0.5 + 0.5 * (u * secs * rate * TAU).sin().max(0.0))
    });
    p
}

/// A few feathery whumps.
pub(super) fn wing_flap(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    let count = 3 + c.rng.next_u32() % 3;
    for i in 0..count {
        let hz = c.rng.range(600.0, 1100.0) * c.pitch;
        let mut f = noise(0.09, &mut c.rng);
        bandpass(&mut f, 1.2, |u| hz * (1.4 - 0.6 * u));
        shape(&mut f, |u| bell(u.powf(0.6)));
        let thud = thump(0.06, 180.0, 90.0);
        mix(&mut f, 0.0, &thud, 0.4);
        mix(&mut out, i as f32 * 0.085 * c.tempo, &f, 1.0);
    }
    out
}

/// Tiny pecking ticks (eating crumbs).
pub(super) fn nibble(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    for i in 0..3 {
        let hz = c.rng.range(2500.0, 3800.0) * c.pitch;
        let tick = burst(0.03, &mut c.rng, Mode::Band, hz, 0.006);
        mix(&mut out, i as f32 * 0.11 * c.tempo, &tick, 1.0);
    }
    out
}

/// A cartoon snore: a rough inhale and a whistling exhale.
pub(super) fn snore(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.45 * c.tempo;
    let mut inhale = osc(secs, Wave::Saw, |u| 90.0 * c.pitch * (1.0 + 0.2 * u));
    let mut n = noise(secs, &mut c.rng);
    lowpass(&mut n, 900.0);
    mix(&mut inhale, 0.0, &n, 0.8);
    bandpass(&mut inhale, 1.5, |u| 400.0 + 300.0 * u);
    shape(&mut inhale, bell);
    let mut whistle = osc(0.3 * c.tempo, Wave::Sine, |u| {
        1800.0 * c.pitch * (1.0 - 0.4 * u)
    });
    shape(&mut whistle, bell);
    let mut out = Vec::new();
    mix(&mut out, 0.0, &inhale, 1.0);
    mix(&mut out, secs + 0.05, &whistle, 0.35);
    out
}

/// "Ah-ooooo...": a descending wail, then a thump on the ground.
pub(super) fn faint(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.85 * c.tempo;
    let f = 820.0 * c.pitch;
    let mut wail = osc(secs, Wave::Saw, |u| {
        f * (1.0 - 0.8 * u.powf(0.8)) * (1.0 + 0.03 * (u * secs * 30.0).sin())
    });
    bandpass(&mut wail, 3.0, |u| 1400.0 - 900.0 * u);
    shape(&mut wail, |u| (u / 0.05).min(1.0) * (1.0 - u).powf(0.5));
    fade(&mut wail, 0.003, 0.03);
    let mut thud = thump(0.3, 140.0, 45.0);
    let dust = burst(0.2, &mut c.rng, Mode::Low, 900.0, 0.05);
    mix(&mut thud, 0.0, &dust, 0.5);
    let mut out = Vec::new();
    mix(&mut out, 0.0, &wail, 0.9);
    mix(&mut out, secs + 0.03, &thud, 1.0);
    out
}

/// Eggshell cracks, then a newborn peep.
pub(super) fn hatch(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    let mut at = 0.0;
    for _ in 0..3 {
        let mut crack = burst(0.05, &mut c.rng, Mode::High, 2500.0, 0.008);
        let tick = burst(0.03, &mut c.rng, Mode::Band, 4200.0, 0.004);
        mix(&mut crack, 0.01, &tick, 0.8);
        mix(&mut out, at, &crack, 1.0);
        at += c.rng.range(0.16, 0.24) * c.tempo;
    }
    let pop = burst(0.12, &mut c.rng, Mode::Band, 1800.0, 0.03);
    mix(&mut out, at, &pop, 0.9);
    let chirp = peep(c);
    mix(&mut out, at + 0.15, &chirp, 0.9);
    out
}

/// A cork-like "pop" of an egg being laid.
pub(super) fn egg_pop(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.14 * c.tempo;
    let f = 700.0 * c.pitch;
    let mut p = osc(secs, Wave::Sine, |u| {
        f * (1.0 + 1.2 * (-u * 8.0).exp()) * (1.0 - 0.4 * u)
    });
    perc(&mut p, 0.001, 0.035);
    let click = burst(0.02, &mut c.rng, Mode::Band, 2200.0, 0.003);
    mix(&mut p, 0.0, &click, 0.7);
    fade(&mut p, 0.0, 0.01);
    p
}
