//! The car as an oriented rectangle: overlap tests against other cars, round scenery and
//! line segments. World space is y down; `u` points out of the nose, `v` out of the right side.
use crate::{CAR_LENGTH, CAR_WIDTH};

pub(crate) type Vec2 = (f32, f32);
/// Position and heading.
pub(crate) type Placement = (f32, f32, f32);

pub(crate) const HALF_LENGTH: f32 = CAR_LENGTH / 2.;
pub(crate) const HALF_BEAM: f32 = CAR_WIDTH / 2.;
/// No part of the body is further from its centre than this (half the diagonal).
pub(crate) const BODY_REACH: f32 = 3.07;

pub(crate) fn dot(a: Vec2, b: Vec2) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

pub(crate) fn cross(a: Vec2, b: Vec2) -> f32 {
    a.0 * b.1 - a.1 * b.0
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Body {
    at: Vec2,
    /// Heading as a unit vector.
    u: Vec2,
    half: Vec2,
}

/// Where and how far something reaches into a body.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Contact {
    /// Unit direction that pushes the body out.
    pub normal: Vec2,
    pub depth: f32,
    /// Contact point relative to the body's centre.
    pub arm: Vec2,
}

impl Body {
    pub fn new((x, y, heading): Placement) -> Self {
        Self::sized((x, y, heading), (HALF_LENGTH, HALF_BEAM))
    }

    pub fn sized((x, y, heading): Placement, half: Vec2) -> Self {
        let (s, c) = heading.sin_cos();
        Self {
            at: (x, y),
            u: (c, s),
            half,
        }
    }

    fn v(&self) -> Vec2 {
        (-self.u.1, self.u.0)
    }

    fn turn(&self, (a, b): Vec2) -> Vec2 {
        (a * self.u.0 - b * self.u.1, a * self.u.1 + b * self.u.0)
    }

    fn local(&self, p: Vec2) -> Vec2 {
        let d = (p.0 - self.at.0, p.1 - self.at.1);
        (dot(d, self.u), dot(d, self.v()))
    }

    /// Half the body's width measured along unit direction `n`.
    pub fn extent(&self, n: Vec2) -> f32 {
        self.half.0 * dot(self.u, n).abs() + self.half.1 * dot(self.v(), n).abs()
    }

    /// Corners relative to the centre, in order around the body.
    pub fn corners(&self) -> [Vec2; 4] {
        let (l, w) = self.half;
        [(l, w), (-l, w), (-l, -w), (l, -w)].map(|p| self.turn(p))
    }

    /// Contact with a disc of radius `r` around `p`.
    pub fn disc(&self, p: Vec2, r: f32) -> Option<Contact> {
        let (a, b) = self.local(p);
        let (l, w) = self.half;
        let near = (a.clamp(-l, l), b.clamp(-w, w));
        let gap = (near.0 - a, near.1 - b);
        let d2 = dot(gap, gap);
        if d2 >= r * r {
            return None;
        }
        let (normal, depth) = if d2 > 1e-8 {
            let d = d2.sqrt();
            ((gap.0 / d, gap.1 / d), r - d)
        } else if l - a.abs() < w - b.abs() {
            // The disc's centre is under the bodywork. Leave through the closest side.
            ((-1f32.copysign(a), 0.), l - a.abs() + r)
        } else {
            ((0., -1f32.copysign(b)), w - b.abs() + r)
        };
        Some(Contact {
            normal: self.turn(normal),
            depth,
            arm: self.turn(near),
        })
    }

    /// Contact with another body, by separating axes. The contact point is the middle of the
    /// overlapping area, so square bumper contact pushes straight and offset contact turns.
    pub fn body(&self, o: &Self) -> Option<Contact> {
        let d = (self.at.0 - o.at.0, self.at.1 - o.at.1);
        let mut best = (f32::MAX, (0., 0.));
        for n in [self.u, self.v(), o.u, o.v()] {
            let along = dot(d, n);
            let depth = self.extent(n) + o.extent(n) - along.abs();
            if depth <= 0. {
                return None;
            }
            // Nearly equal axes must not take turns between passes.
            if depth < best.0 - 0.001 {
                let side = 1f32.copysign(along);
                best = (depth, (n.0 * side, n.1 * side));
            }
        }
        let (depth, normal) = best;
        let middle = self.overlap_middle(o);
        Some(Contact {
            normal,
            depth,
            arm: (middle.0 - self.at.0, middle.1 - self.at.1),
        })
    }

    /// Clip this body's outline to the other one and average what is left.
    fn overlap_middle(&self, o: &Self) -> Vec2 {
        let mut shape = [(0., 0.); 8];
        for (p, q) in shape.iter_mut().zip(self.corners()) {
            *p = o.local((self.at.0 + q.0, self.at.1 + q.1));
        }
        let mut n = 4;
        let (l, w) = o.half;
        for (axis, limit) in [((1., 0.), l), ((-1., 0.), l), ((0., 1.), w), ((0., -1.), w)] {
            let mut out = [(0., 0.); 8];
            let mut k = 0;
            for i in 0..n {
                let (p, q): (Vec2, Vec2) = (shape[i], shape[(i + 1) % n]);
                let (a, b) = (limit - dot(p, axis), limit - dot(q, axis));
                if a >= 0. && k < 8 {
                    out[k] = p;
                    k += 1;
                }
                if (a < 0.) != (b < 0.) && k < 8 {
                    let f = a / (a - b);
                    out[k] = (p.0 + (q.0 - p.0) * f, p.1 + (q.1 - p.1) * f);
                    k += 1;
                }
            }
            (shape, n) = (out, k);
        }
        if n == 0 {
            return ((self.at.0 + o.at.0) * 0.5, (self.at.1 + o.at.1) * 0.5);
        }
        let sum = shape[..n]
            .iter()
            .fold((0., 0.), |s, p| (s.0 + p.0, s.1 + p.1));
        let p = o.turn((sum.0 / n as f32, sum.1 / n as f32));
        (o.at.0 + p.0, o.at.1 + p.1)
    }

    /// Whether any part of the segment lies on or under the body.
    pub fn touches(&self, a: Vec2, b: Vec2) -> bool {
        let (a, b) = (self.local(a), self.local(b));
        let (l, w) = self.half;
        if a.0.min(b.0) > l || a.0.max(b.0) < -l || a.1.min(b.1) > w || a.1.max(b.1) < -w {
            return false;
        }
        let d = (b.0 - a.0, b.1 - a.1);
        cross(a, d).abs() <= l * d.1.abs() + w * d.0.abs()
    }
}

/// Whether any part of the body touches or sweeps over the segment while moving between two
/// poses. A jump too long to be driving, such as a recovery, checks only where it ended.
pub(crate) fn sweeps(from: Placement, to: Placement, a: Vec2, b: Vec2) -> bool {
    use std::f32::consts::{PI, TAU};
    /// Longest move in one tick, well above any car's speed.
    const JUMP: f32 = 6.;
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let turn = (to.2 - from.2 + PI).rem_euclid(TAU) - PI;
    let far = dx.hypot(dy);
    if far > JUMP {
        return Body::new(to).touches(a, b);
    }
    // Close enough together that no corner can skip over the end of a line unseen.
    let steps = (far + turn.abs() * BODY_REACH) / 0.2;
    let steps = steps.ceil().clamp(1., 80.) as usize;
    (0..=steps).any(|i| {
        let f = i as f32 / steps as f32;
        Body::new((from.0 + dx * f, from.1 + dy * f, from.2 + turn * f)).touches(a, b)
    })
}
