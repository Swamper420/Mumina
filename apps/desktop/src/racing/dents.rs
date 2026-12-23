//! Broken bodywork on the car art. Each side goes through a few stages, so a sprite only
//! changes when a side crosses a threshold. The metal is pushed in rather than painted
//! over, so wings, lights and livery bend with it.
use super::art::{Canvas, grain, pixel, shade};
use mumina_protocol::racing::{Damage, FrontWing, Paint, Spoiler};
use slint::Rgba8Pixel;

/// Damage stage of each side, 0 (straight) to 3 (wrecked).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Wear {
    pub front: u8,
    pub rear: u8,
    pub left: u8,
    pub right: u8,
}

pub(super) fn stage(percent: u8) -> u8 {
    match percent {
        0..=11 => 0,
        12..=39 => 1,
        40..=69 => 2,
        _ => 3,
    }
}

impl From<Damage> for Wear {
    fn from(d: Damage) -> Self {
        Self {
            front: stage(d.front),
            rear: stage(d.rear),
            left: stage(d.left),
            right: stage(d.right),
        }
    }
}

/// Wings are torn off with the side they are bolted to.
pub(super) fn strip(paint: Paint, wear: Wear) -> Paint {
    Paint {
        front_wing: if wear.front == 3 {
            FrontWing::None
        } else {
            paint.front_wing
        },
        spoiler: if wear.rear == 3 {
            Spoiler::None
        } else {
            paint.spoiler
        },
        ..paint
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Front,
    Rear,
    Left,
    Right,
}

const W: i32 = 56;
const H: i32 = 30;

impl Side {
    /// Length along the edge.
    fn span(self) -> i32 {
        if matches!(self, Self::Front | Self::Rear) {
            H
        } else {
            W
        }
    }
    /// How far in the metal gives way.
    fn reach(self) -> i32 {
        if self.span() == H { 16 } else { 8 }
    }
    /// The pixel `at` along the edge and `deep` in from it.
    fn place(self, at: i32, deep: i32) -> (i32, i32) {
        match self {
            Self::Front => (W - 1 - deep, at),
            Self::Rear => (deep, at),
            Self::Left => (at, deep),
            Self::Right => (at, H - 1 - deep),
        }
    }
    /// How far the edge is pushed in at `at`: a slant from the hit plus smaller dents.
    fn dent(self, stage: u8, at: i32) -> i32 {
        let seed = self as i32 as usize;
        let knot = |k: i32| (grain(k as usize + 11 * seed, 5 + seed) + 16) as f32 / 31.;
        let along = at as f32 / 5.;
        let (k, u) = (along.floor() as i32, along.fract());
        let bumps = knot(k) * (1. - u) + knot(k + 1) * u;
        let share = at as f32 / (self.span() - 1) as f32;
        // Opposite sides slant opposite ways, so a car beaten all over looks twisted.
        let slant = if matches!(self, Self::Front | Self::Left) {
            share
        } else {
            1. - share
        };
        let (bump, lean) = match (stage, self.span() == H) {
            (1, _) => (1.2, 0.),
            (2, true) => (2.4, 2.6),
            (3, true) => (4., 3.4),
            (2, false) => (1.8, 0.8),
            (_, false) => (2.6, 1.4),
            _ => (0., 0.),
        };
        (bumps * bump + slant * lean).round() as i32
    }
}

fn read(c: &Canvas, (x, y): (i32, i32)) -> Rgba8Pixel {
    c.px.as_slice()[(y * W + x) as usize]
}

fn write(c: &mut Canvas, (x, y): (i32, i32), px: Rgba8Pixel) {
    c.px.make_mut_slice()[(y * W + x) as usize] = px;
}

/// Paint one pixel, unless there is no car there.
fn scratch(c: &mut Canvas, at: (i32, i32), rgb: u32) {
    if (0..W).contains(&at.0) && (0..H).contains(&at.1) && read(c, at).a > 0 {
        write(c, at, pixel(rgb));
    }
}

/// Painted metal rather than a tire, glass or the dark outline.
fn panel(c: &Canvas, at: (i32, i32)) -> bool {
    (0..W).contains(&at.0) && (0..H).contains(&at.1) && {
        let px = read(c, at);
        px.a > 0 && px.r.max(px.g).max(px.b) > 120
    }
}

fn crumple(c: &mut Canvas, side: Side, stage: u8) {
    let reach = side.reach();
    for at in 0..side.span() {
        let d = side.dent(stage, at);
        if d == 0 {
            continue;
        }
        let row: Vec<_> = (0..reach).map(|i| read(c, side.place(at, i))).collect();
        for i in 0..reach {
            let px = if i < d {
                Rgba8Pixel::default()
            } else {
                row[((i - d) * reach / (reach - d)) as usize]
            };
            write(c, side.place(at, i), px);
        }
    }
}

/// First bodywork pixel in from the edge.
fn skin(c: &Canvas, side: Side, at: i32) -> Option<i32> {
    (0..side.reach()).find(|&i| read(c, side.place(at, i)).a > 0)
}

/// Paint worn through at the edge, in patches a few pixels long, and scrapes running in.
fn scuff(c: &mut Canvas, side: Side, stage: u8) {
    const METAL: [u32; 3] = [0x3a4048, 0x7d848c, 0x2a2f36];
    let seed = side as usize * 97;
    for at in 0..side.span() {
        let Some(edge) = skin(c, side, at) else {
            continue;
        };
        for i in 0..=i32::from(stage) {
            let noise = grain((at / 3) as usize + seed, i as usize + 40) + 16;
            if noise < i32::from(stage) * 6 - i * 4 {
                let at = side.place(at, edge + i);
                if panel(c, at) {
                    scratch(c, at, METAL[noise as usize % 3]);
                }
            }
        }
    }
    for k in 0..i32::from(stage) + 1 {
        let at = (grain(k as usize, 70 + side as usize) + 16) * (side.span() - 12) / 32 + 6;
        let length = if side.span() == H {
            4 + i32::from(stage) * 2
        } else {
            4 + i32::from(stage)
        };
        let Some(edge) = skin(c, side, at) else {
            continue;
        };
        for i in 0..length {
            let at = side.place(at + i / 3, edge + 1 + i);
            if panel(c, at) {
                scratch(c, at, if k % 2 == 0 { 0x2a2f36 } else { 0xc9ced4 });
            }
        }
    }
}

/// Panels torn off: soot, bare frame and what was under them.
fn gut(c: &mut Canvas, side: Side) {
    let ends = side.span() == H;
    let (from, to, deep) = if ends { (7, 22, 9) } else { (21, 35, 6) };
    for at in from..=to {
        let Some(edge) = skin(c, side, at) else {
            continue;
        };
        let ragged = (grain((at / 2) as usize, 90 + side as usize) + 16) / 9;
        for i in 0..deep - ragged {
            let tone = shade(0x1a1d22, grain(at as usize / 2, i as usize / 2) / 4);
            scratch(c, side.place(at, edge + i), tone);
        }
    }
    let part = |c: &mut Canvas, at: i32, from: i32, to: i32, tone: u32| {
        if let Some(edge) = skin(c, side, at) {
            for i in from..to {
                scratch(c, side.place(at, edge + i), tone);
            }
        }
    };
    if ends {
        // Frame rails, and the engine or fuel cell between them.
        for at in [10, 19] {
            part(c, at, 0, 7, 0x7d848c);
        }
        for at in 13..=16 {
            part(c, at, 2, 5, if at % 2 == 0 { 0x9a6a42 } else { 0x6e4a2e });
        }
    } else {
        for at in [24, 32] {
            part(c, at, 1, 5, 0x7d848c);
        }
    }
}

pub(super) fn draw(c: &mut Canvas, wear: Wear) {
    let sides = [
        (Side::Left, wear.left),
        (Side::Right, wear.right),
        (Side::Rear, wear.rear),
        (Side::Front, wear.front),
    ];
    for (side, stage) in sides.into_iter().filter(|s| s.1 > 0) {
        crumple(c, side, stage);
    }
    for (side, stage) in sides.into_iter().filter(|s| s.1 > 0) {
        scuff(c, side, stage);
        if stage == 3 {
            gut(c, side);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::art;
    use super::*;
    use mumina_protocol::racing::Model;

    fn solid(c: &Canvas, x: std::ops::Range<i32>, y: std::ops::Range<i32>) -> usize {
        y.flat_map(|y| x.clone().map(move |x| (x, y)))
            .filter(|&at| read(c, at).a > 0)
            .count()
    }

    #[test]
    fn each_side_breaks_in_steps_on_its_own_side() {
        let paint = Paint {
            front_wing: FrontWing::HighDownforce,
            spoiler: Spoiler::Biplane,
            ..Paint::basic(Model::Korolla, 0x2989ff)
        };
        let fresh = art::body(paint, Wear::default());
        type Zone = (std::ops::Range<i32>, std::ops::Range<i32>);
        type Case = (fn(u8) -> Wear, Zone, Zone);
        let sides: [Case; 4] = [
            (
                |front| Wear {
                    front,
                    ..Wear::default()
                },
                (46..56, 0..30),
                (0..36, 0..30),
            ),
            (
                |rear| Wear {
                    rear,
                    ..Wear::default()
                },
                (0..10, 0..30),
                (20..56, 0..30),
            ),
            (
                |left| Wear {
                    left,
                    ..Wear::default()
                },
                (0..56, 0..5),
                (0..56, 16..30),
            ),
            (
                |right| Wear {
                    right,
                    ..Wear::default()
                },
                (0..56, 25..30),
                (0..56, 0..14),
            ),
        ];
        for (n, (wear, hit, other)) in sides.into_iter().enumerate() {
            let mut left = solid(&fresh, hit.0.clone(), hit.1.clone());
            for stage in 1..=3 {
                let c = art::body(paint, wear(stage));
                let now = solid(&c, hit.0.clone(), hit.1.clone());
                assert!(now < left, "side {n} stage {stage}: {now} of {left}");
                left = now;
                for y in other.1.clone() {
                    for x in other.0.clone() {
                        assert_eq!(read(&c, (x, y)), read(&fresh, (x, y)), "side {n}");
                    }
                }
            }
        }
    }

    #[test]
    fn stages_follow_the_percentage() {
        assert_eq!([0, 11, 12, 40, 70, 100].map(stage), [0, 0, 1, 2, 3, 3]);
        let w = Wear::from(Damage {
            front: 80,
            left: 20,
            ..Damage::default()
        });
        assert_eq!((w.front, w.rear, w.left, w.right), (3, 0, 1, 0));
    }
}
