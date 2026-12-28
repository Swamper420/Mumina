//! Battle impacts and one signature sound per battle type.

use std::f32::consts::TAU;

use super::Ctx;
use super::dsp::{
    Mode, Wave, bandpass, bell, blip, burst, chime, drive, echo, fade, highpass, lowpass, midi,
    mix, noise, note, osc, perc, shape, thump,
};

/// A whoosh: noise through a band-pass whose centre sweeps `lo -> hi -> lo2`.
fn whoosh(c: &mut Ctx, secs: f32, lo: f32, hi: f32, lo2: f32) -> Vec<f32> {
    let secs = secs * c.tempo;
    let mut w = noise(secs, &mut c.rng);
    bandpass(&mut w, 1.6, |u| {
        if u < 0.5 {
            lo + (hi - lo) * (u * 2.0)
        } else {
            hi + (lo2 - hi) * ((u - 0.5) * 2.0)
        }
    });
    shape(&mut w, |u| bell(u).powf(1.5));
    w
}

pub(super) fn peck(c: &mut Ctx) -> Vec<f32> {
    let mut out = thump(0.12, 220.0 * c.pitch, 70.0);
    let crack = burst(0.05, &mut c.rng, Mode::Low, 3500.0, 0.008);
    mix(&mut out, 0.0, &crack, 0.8);
    out
}

pub(super) fn big_hit(c: &mut Ctx) -> Vec<f32> {
    let mut out = thump(0.35, 160.0 * c.pitch, 40.0);
    let crack = burst(0.18, &mut c.rng, Mode::Low, 2500.0, 0.04);
    mix(&mut out, 0.0, &crack, 0.9);
    drive(&mut out, 2.5);
    fade(&mut out, 0.0, 0.03);
    out
}

pub(super) fn critical_hit(c: &mut Ctx) -> Vec<f32> {
    let mut out = big_hit(c);
    // A bright two-note "sting" on top.
    let a = blip(0.18, Wave::Square, midi(84.0) * c.pitch, 0.06);
    let b = blip(0.3, Wave::Square, midi(91.0) * c.pitch, 0.1);
    mix(&mut out, 0.05, &a, 0.25);
    mix(&mut out, 0.13, &b, 0.25);
    out
}

pub(super) fn miss(c: &mut Ctx) -> Vec<f32> {
    whoosh(c, 0.35, 400.0, 2600.0, 700.0)
}

pub(super) fn super_effective(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.38 * c.tempo;
    let f = 500.0 * c.pitch;
    let mut z = osc(secs, Wave::Saw, |u| f * 2f32.powf(u * 2.2));
    let z2 = osc(secs, Wave::Saw, |u| f * 1.01 * 2f32.powf(u * 2.2));
    mix(&mut z, 0.0, &z2, 1.0);
    lowpass(&mut z, 5000.0);
    shape(&mut z, |u| (u / 0.05).min(1.0) * (1.0 - u));
    let mut out = peck(c);
    mix(&mut out, 0.02, &z, 0.4);
    out
}

pub(super) fn not_very_effective(c: &mut Ctx) -> Vec<f32> {
    let mut t = thump(0.22, 110.0 * c.pitch, 55.0);
    let mut dull = burst(0.1, &mut c.rng, Mode::Low, 500.0, 0.03);
    lowpass(&mut dull, 400.0);
    mix(&mut t, 0.0, &dull, 0.7);
    t
}

/// A deflating "pfffft" for moves that fail.
pub(super) fn fizzle(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.45 * c.tempo;
    let mut s = noise(secs, &mut c.rng);
    bandpass(&mut s, 3.0, |u| 3000.0 * (1.0 - 0.75 * u));
    let mut tone = osc(secs, Wave::Square, |u| 330.0 * c.pitch * (1.0 - 0.5 * u));
    lowpass(&mut tone, 1200.0);
    mix(&mut s, 0.0, &tone, 0.3);
    shape(&mut s, |u| (u / 0.05).min(1.0) * (1.0 - u));
    s
}

pub(super) fn normal(c: &mut Ctx) -> Vec<f32> {
    let mut p = osc(0.13 * c.tempo, Wave::Sine, |u| {
        420.0 * c.pitch * (1.0 + 1.3 * u)
    });
    perc(&mut p, 0.002, 0.04);
    let click = burst(0.02, &mut c.rng, Mode::Band, 1500.0, 0.004);
    mix(&mut p, 0.0, &click, 0.5);
    fade(&mut p, 0.0, 0.01);
    p
}

pub(super) fn fire(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.65 * c.tempo;
    let mut roar = noise(secs, &mut c.rng);
    lowpass(&mut roar, 900.0);
    shape(&mut roar, |u| (u / 0.15).min(1.0) * (1.0 - u));
    let mut out = roar;
    let pops = 14 + c.rng.next_u32() % 8;
    for _ in 0..pops {
        let at = c.rng.range(0.0, secs * 0.85);
        let hz = c.rng.range(1500.0, 5000.0);
        let crackle = burst(0.02, &mut c.rng, Mode::Band, hz, 0.003);
        mix(&mut out, at, &crackle, c.rng.range(0.6, 1.4));
    }
    out
}

pub(super) fn water(c: &mut Ctx) -> Vec<f32> {
    let mut splash = noise(0.35 * c.tempo, &mut c.rng);
    bandpass(&mut splash, 0.9, |u| 3200.0 - 2600.0 * u);
    perc(&mut splash, 0.004, 0.09);
    let mut out = splash;
    for _ in 0..5 {
        let at = c.rng.range(0.08, 0.45);
        let f = c.rng.range(500.0, 1100.0) * c.pitch;
        let mut b = osc(0.05, Wave::Sine, |u| f * (1.0 + 1.5 * u));
        shape(&mut b, |u| bell(u) * (1.0 - u));
        mix(&mut out, at, &b, 0.35);
    }
    out
}

pub(super) fn grass(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.5 * c.tempo;
    let mut r = noise(secs, &mut c.rng);
    highpass(&mut r, 2500.0);
    lowpass(&mut r, 7000.0);
    // Leaves rustle in irregular little gusts.
    let gusts: Vec<f32> = (0..6).map(|_| c.rng.range(0.3, 1.0)).collect();
    shape(&mut r, |u| {
        let g = gusts[((u * 6.0) as usize).min(5)];
        bell(u) * g * (0.5 + 0.5 * (u * 60.0).sin().abs())
    });
    r
}

pub(super) fn electric(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.5 * c.tempo;
    let steps: Vec<f32> = (0..50).map(|_| c.rng.range(120.0, 1600.0)).collect();
    let mut z = osc(secs, Wave::Square, |u| {
        steps[((u * 50.0) as usize).min(49)] * c.pitch
    });
    let mut fizz = noise(secs, &mut c.rng);
    highpass(&mut fizz, 4000.0);
    mix(&mut z, 0.0, &fizz, 0.5);
    let hum = note(secs, Wave::Sine, 60.0);
    shape(&mut z, |u| {
        let i = (u * hum.len() as f32) as usize;
        (0.55 + 0.45 * hum[i.min(hum.len() - 1)]) * (1.0 - u * 0.7)
    });
    lowpass(&mut z, 7000.0);
    fade(&mut z, 0.002, 0.02);
    z
}

pub(super) fn ice(c: &mut Ctx) -> Vec<f32> {
    let mut out = burst(0.06, &mut c.rng, Mode::High, 5000.0, 0.01);
    for i in 0..7 {
        let hz = c.rng.range(2200.0, 6000.0) * c.pitch;
        let ting = chime(0.4, hz, &[(1.0, 1.0), (2.76, 0.3)], 0.12);
        mix(&mut out, 0.03 + i as f32 * 0.06 * c.tempo, &ting, 0.35);
    }
    out
}

pub(super) fn fighting(c: &mut Ctx) -> Vec<f32> {
    let mut out = thump(0.22, 260.0 * c.pitch, 60.0);
    let smack = burst(0.06, &mut c.rng, Mode::Band, 1800.0, 0.012);
    mix(&mut out, 0.0, &smack, 1.0);
    let pre = whoosh(c, 0.12, 600.0, 1800.0, 1800.0);
    let mut all = Vec::new();
    mix(&mut all, 0.0, &pre, 0.4);
    mix(&mut all, 0.1, &out, 1.0);
    drive(&mut all, 2.0);
    all
}

pub(super) fn poison(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    for _ in 0..7 {
        let at = c.rng.range(0.0, 0.45) * c.tempo;
        let f = c.rng.range(250.0, 700.0) * c.pitch;
        let mut b = osc(0.07, Wave::Sine, |u| f * (1.0 + 2.5 * u * u));
        shape(&mut b, |u| bell(u.sqrt()) * (1.0 - u));
        mix(&mut out, at, &b, 0.8);
    }
    let mut goo = noise(0.5 * c.tempo, &mut c.rng);
    lowpass(&mut goo, 300.0);
    shape(&mut goo, bell);
    mix(&mut out, 0.0, &goo, 0.4);
    out
}

pub(super) fn ground(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.8 * c.tempo;
    let mut r = noise(secs, &mut c.rng);
    lowpass(&mut r, 160.0);
    let sub = osc(secs, Wave::Sine, |u| {
        48.0 * c.pitch * (1.0 + 0.1 * (u * 20.0).sin())
    });
    mix(&mut r, 0.0, &sub, 0.5);
    shape(&mut r, |u| (u / 0.1).min(1.0) * (1.0 - u).powf(0.8));
    drive(&mut r, 3.0);
    r
}

pub(super) fn rock(c: &mut Ctx) -> Vec<f32> {
    let mut out = ground(c);
    shape(&mut out, |_| 0.6);
    for _ in 0..8 {
        let at = c.rng.range(0.05, 0.6) * c.tempo;
        let hz = c.rng.range(700.0, 2000.0);
        let mut clack = burst(0.05, &mut c.rng, Mode::Band, hz, 0.01);
        let knock = thump(0.05, 300.0, 120.0);
        mix(&mut clack, 0.0, &knock, 0.6);
        mix(&mut out, at, &clack, 0.9);
    }
    out
}

pub(super) fn flying(c: &mut Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    let a = whoosh(c, 0.3, 500.0, 2200.0, 900.0);
    let b = whoosh(c, 0.35, 700.0, 3000.0, 1200.0);
    mix(&mut out, 0.0, &a, 0.8);
    mix(&mut out, 0.2 * c.tempo, &b, 1.0);
    out
}

pub(super) fn psychic(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.7 * c.tempo;
    let f = 600.0 * c.pitch;
    let mut w = osc(secs, Wave::Sine, |u| {
        f * (1.0 + 0.5 * u) * (1.0 + 0.25 * (u * secs * 7.0 * TAU).sin())
    });
    let ring = osc(secs, Wave::Sine, |u| f * 1.5 * (1.0 - 0.3 * u));
    for (x, r) in w.iter_mut().zip(&ring) {
        *x = 0.6 * *x + 0.4 * *x * r;
    }
    shape(&mut w, bell);
    echo(&mut w, 0.09, 0.35, 3);
    w
}

pub(super) fn bug(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.6 * c.tempo;
    let f = c.rng.range(180.0, 230.0) * c.pitch;
    let mut b = osc(secs, Wave::Saw, |u| {
        f * (1.0 + 0.04 * (u * secs * 18.0 * TAU).sin())
    });
    bandpass(&mut b, 2.0, |u| 900.0 + 400.0 * bell(u));
    shape(&mut b, |u| {
        bell(u) * (0.6 + 0.4 * (u * secs * 30.0 * TAU).sin())
    });
    b
}

pub(super) fn ghost(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.85 * c.tempo;
    let f = 420.0 * c.pitch;
    let mut w = osc(secs, Wave::Sine, |u| {
        let glide = if u < 0.4 {
            f * (1.0 + 0.7 * u / 0.4)
        } else {
            f * 1.7 * (1.0 - 0.5 * (u - 0.4) / 0.6)
        };
        glide * (1.0 + 0.03 * (u * secs * 5.0 * TAU).sin())
    });
    let over = osc(secs, Wave::Triangle, |u| f * 2.01 * (1.0 + 0.3 * bell(u)));
    mix(&mut w, 0.0, &over, 0.2);
    shape(&mut w, |u| {
        bell(u) * (0.75 + 0.25 * (u * secs * 4.0 * TAU).sin())
    });
    echo(&mut w, 0.13, 0.4, 3);
    w
}

pub(super) fn dragon(c: &mut Ctx) -> Vec<f32> {
    let secs = 0.9 * c.tempo;
    let f = 85.0 * c.pitch;
    let wob: Vec<f32> = (0..30).map(|_| c.rng.range(0.9, 1.1)).collect();
    let mut r = osc(secs, Wave::Saw, |u| {
        f * (1.0 + 0.4 * bell(u)) * wob[((u * 30.0) as usize).min(29)]
    });
    let mut breath = noise(secs, &mut c.rng);
    lowpass(&mut breath, 1500.0);
    mix(&mut r, 0.0, &breath, 0.6);
    bandpass(&mut r, 1.8, |u| 450.0 + 450.0 * bell(u));
    drive(&mut r, 4.0);
    shape(&mut r, |u| (u / 0.12).min(1.0) * (1.0 - u).powf(0.6));
    fade(&mut r, 0.003, 0.03);
    r
}

pub(super) fn dark(c: &mut Ctx) -> Vec<f32> {
    let mut w = whoosh(c, 0.5, 200.0, 900.0, 150.0);
    let mut sub = osc(0.5 * c.tempo, Wave::Sine, |u| {
        80.0 * c.pitch * (1.0 - 0.3 * u)
    });
    shape(&mut sub, bell);
    mix(&mut w, 0.0, &sub, 0.5);
    w
}

pub(super) fn steel(c: &mut Ctx) -> Vec<f32> {
    let hz = 520.0 * c.pitch;
    let mut out = chime(
        0.8,
        hz,
        &[
            (1.0, 1.0),
            (2.39, 0.7),
            (3.87, 0.5),
            (5.73, 0.35),
            (7.1, 0.2),
        ],
        0.35,
    );
    let hit = burst(0.03, &mut c.rng, Mode::High, 3000.0, 0.005);
    mix(&mut out, 0.0, &hit, 0.8);
    out
}

pub(super) fn fairy(c: &mut Ctx) -> Vec<f32> {
    let scale = [0.0, 2.0, 4.0, 7.0, 9.0, 12.0, 14.0, 16.0, 19.0, 21.0];
    let mut out = Vec::new();
    let root = 88.0 + 12.0 * (c.pitch - 1.0);
    for i in 0..9 {
        let step = scale[(i + c.rng.next_u32() as usize % 2).min(scale.len() - 1)];
        let ting = chime(0.25, midi(root + step), &[(1.0, 1.0), (3.0, 0.15)], 0.07);
        mix(&mut out, i as f32 * 0.05 * c.tempo, &ting, 0.5);
    }
    out
}
