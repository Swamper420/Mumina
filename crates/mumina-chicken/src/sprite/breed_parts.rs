//! Breed combs and tails (see `breed_art` for what each breed uses).

use super::breed_art::{Comb, Tail, scallop};
use super::chicken::{Chick, ROYAL};
use super::shape::{ell, ell_n, rot_ell, seg, tri};
use super::{Px, Tone, ball, blend, part, px};

impl Chick<'_> {
    /// Breed comb: `None` keeps the classic comb, `Some(hit)` replaces it.
    pub(super) fn breed_comb(&self, u: f32, v: f32) -> Option<Option<Px>> {
        let color = if self.has(100) { ROYAL } else { self.t.flesh };
        let big = self.has(12);
        let lobe =
            |e: [f32; 4]| on_ball(u, v, e).and_then(|(a, b)| px(color, ball(a, b), part::COMB));
        Some(match self.t.comb {
            Comb::Single => return None,
            Comb::None => None,
            Comb::Tall => {
                let k = if big { 1.0 } else { 0.62 };
                let base = 19.9;
                let spikes = [
                    (35.4, 4.4),
                    (38.1, 6.4),
                    (40.9, 7.6),
                    (43.7, 6.4),
                    (46.2, 4.2),
                ];
                let w = 1.5 * k + 0.2;
                let spike = spikes.iter().any(|&(x, h)| {
                    let x = 40.8 + (x - 40.8) * k;
                    let top = base - h * k;
                    tri(u, v, (x - w, base), (x + w, base), (x, top))
                        || ell(u, v, x, top + 0.6, 0.8, 0.8)
                });
                if spike {
                    let t = if v < base - 3.0 * k {
                        Tone::Light
                    } else {
                        Tone::Base
                    };
                    px(color, t, part::COMB)
                } else {
                    lobe([40.8, base, 6.6 * k, 2.4])
                }
            }
            Comb::Walnut => {
                let (rx, ry) = if big { (2.5, 1.9) } else { (1.9, 1.4) };
                lobe([44.0, 20.0, rx, ry]).or_else(|| lobe([42.4, 20.4, rx * 0.7, ry * 0.8]))
            }
            Comb::Rose => {
                let k = if big { 1.0 } else { 0.7 };
                let leader = tri(u, v, (37.0, 19.2), (38.0, 20.8), (40.6 - 8.0 * k, 18.0));
                if leader {
                    px(color, Tone::Shadow, part::COMB)
                } else {
                    let bumps =
                        (0..5).find_map(|i| lobe([38.6 + 1.5 * k * i as f32, 18.6, 0.95, 0.95]));
                    bumps.or_else(|| lobe([41.4, 19.8, 4.6 * k, 1.7]))
                }
            }
            Comb::Pea => {
                let k = if big { 1.0 } else { 0.75 };
                lobe([40.6, 18.9, 2.0 * k, 0.9]).or_else(|| lobe([40.6, 19.9, 3.3 * k, 1.2]))
            }
        })
    }

    /// Breed tail: `None` keeps the classic tail, `Some(hit)` replaces it.
    pub(super) fn breed_tail(&self, u: f32, v: f32) -> Option<Option<Px>> {
        let grown = self.has(8);
        match self.t.tail {
            Tail::Classic => None,
            Tail::None => Some(None),
            Tail::Cascade if grown => self.cascade(u, v).map(Some),
            Tail::Streamers => self.streamers(u, v).map(Some),
            Tail::Cascade => None,
            Tail::Upright => Some(if grown {
                let fan = [
                    (19.0, 25.0, -78.0, Tone::Base),
                    (16.6, 26.0, -100.0, Tone::Shadow),
                    (14.8, 28.4, -122.0, Tone::Base),
                ];
                fan.into_iter()
                    .find(|&(cx, cy, angle, _)| rot_ell(u, v, cx, cy, 7.2, 2.4, angle))
                    .and_then(|(.., t)| px(self.color, self.lace(u, v, t, None), part::TAIL))
            } else {
                tri(u, v, (21.5, 34.0), (17.5, 24.0), (14.8, 32.5))
                    .then(|| px(self.color, Tone::Base, part::TAIL))
                    .flatten()
            }),
            Tail::Puff => {
                let e = if grown {
                    [17.4, 33.6, 6.6, 6.0]
                } else {
                    [18.6, 34.6, 4.6, 4.2]
                };
                Some(
                    scallop(u, v, e, 9.0, 0.2)
                        .and_then(|(a, b, _)| px(self.color, ball(a, b), part::TAIL)),
                )
            }
            Tail::Curly if grown => Some(self.curls(u, v)),
            Tail::Curly => None,
        }
    }

    fn cascade(&self, u: f32, v: f32) -> Option<Px> {
        let sheen = blend(self.color, 0x12_3A_38, 0.45);
        let arcs = [
            (15.0, 33.6, 10.4, 12.0, -36.0, 138.0),
            (15.4, 34.4, 7.8, 9.2, -44.0, 148.0),
            (15.8, 35.0, 5.2, 6.4, -52.0, 160.0),
        ];
        arcs.into_iter().find_map(|(cx, cy, r0, r1, a0, a1)| {
            let (dx, dy) = (u - cx, v - cy);
            let r = dx.hypot(dy);
            let a = dy.atan2(dx).to_degrees();
            (r >= r0 && r <= r1 && (a <= a0 || a >= a1)).then(|| {
                let t = if r < r0 + 0.7 {
                    if dy < 0.0 { Tone::Light } else { Tone::Base }
                } else {
                    Tone::Shadow
                };
                Px {
                    color: sheen,
                    tone: t,
                    part: part::SICKLE,
                }
            })
        })
    }

    fn streamers(&self, u: f32, v: f32) -> Option<Px> {
        let reach = 38.0 + 40.0 * f32::from(self.level.clamp(1, 40) - 1) / 39.0;
        let sheen = blend(self.color, 0x1C_24_44, 0.35);
        let (dx, dy) = (u - 21.0, v - 58.0);
        let r = dx.hypot(dy);
        let a = dy.atan2(dx).to_degrees();
        if !(-100.0 - reach..=-100.0).contains(&a) {
            return None;
        }
        [(20.8, 22.0), (23.0, 24.0), (25.2, 26.4)]
            .into_iter()
            .enumerate()
            .find(|&(_, (r0, r1))| r >= r0 && r <= r1)
            .and_then(|(i, _)| {
                let t = if i == 1 { Tone::Shadow } else { Tone::Base };
                px(if i == 1 { sheen } else { self.color }, t, part::SICKLE)
            })
    }

    fn curls(&self, u: f32, v: f32) -> Option<Px> {
        let rings = [(15.0, 26.6, 3.4), (11.4, 31.0, 3.2), (12.0, 36.6, 2.8)];
        for (i, &(cx, cy, r)) in rings.iter().enumerate() {
            let d = (u - cx).hypot(v - cy);
            let gap = v > cy && u > cx;
            let stem = seg(u, v, (20.0, 34.0), (cx + r * 0.7, cy + r * 0.7), 1.0);
            if (d <= r && d >= r - 1.4 && !gap) || (stem && d > r - 1.4) {
                let t = if i == 1 { Tone::Shadow } else { Tone::Base };
                return px(self.color, t, part::TAIL);
            }
        }
        None
    }
}

fn on_ball(u: f32, v: f32, [cx, cy, rx, ry]: [f32; 4]) -> Option<(f32, f32)> {
    ell_n(u, v, cx, cy, rx, ry)
}
