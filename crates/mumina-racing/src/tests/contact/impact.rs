//! Rigid body contact: shape, spin, scraping, high speed and pile-ups.
use super::*;
use body::Body;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// Cars as (x, y, heading, vx, vy) on open asphalt with optional barriers.
pub(crate) struct Lot {
    pub track: Track,
    index: crowd::Index,
    pub cars: Vec<Car>,
    pub motion: Vec<Motion>,
}

impl Lot {
    pub fn new(barriers: &[(u16, u16)], cars: &[(f32, f32, f32, f32, f32)]) -> Self {
        let (mut track, car, _) = straight(0.);
        track.objects = barriers
            .iter()
            .map(|&(x, y)| Object {
                at: Point { x, y },
                kind: Prop::Barrier,
                turns: 0,
            })
            .collect();
        Self {
            index: crowd::Index::new(&track),
            track,
            cars: cars
                .iter()
                .map(|&(x, y, heading, ..)| Car {
                    x,
                    y,
                    heading,
                    ..car.clone()
                })
                .collect(),
            motion: cars
                .iter()
                .map(|&(.., vx, vy)| Motion {
                    vx,
                    vy,
                    ..Default::default()
                })
                .collect(),
        }
    }

    /// Coast without tires, so only contact changes anything.
    pub fn tick(&mut self) {
        for (c, m) in self.cars.iter_mut().zip(&self.motion) {
            c.x += m.vx / HZ as f32;
            c.y += m.vy / HZ as f32;
            c.heading += m.yaw / HZ as f32;
        }
        collision::resolve(&self.track, &self.index, &mut self.cars, &mut self.motion);
    }

    fn body(&self, i: usize) -> Body {
        let c = &self.cars[i];
        Body::new((c.x, c.y, c.heading))
    }

    fn deepest(&self) -> f32 {
        let n = self.cars.len();
        (0..n)
            .flat_map(|i| (0..i).map(move |j| (i, j)))
            .filter_map(|(i, j)| self.body(i).body(&self.body(j)))
            .fold(0., |d, hit| d.max(hit.depth))
    }
}

#[test]
fn bodies_are_rectangles_not_discs() {
    let at = Body::new((0., 0., 0.));
    // Corner to corner: the bodywork overlaps well outside the round axle discs.
    assert!(at.body(&Body::new((5.2, 2.7, 0.))).is_some());
    assert!(at.body(&Body::new((5.5, 0., 0.))).is_none());
    assert!(at.body(&Body::new((0., 3., 0.))).is_none());
    // Turned across, a car is as deep as it is wide.
    assert!(at.body(&Body::new((4.2, 0., FRAC_PI_2))).is_none());
    assert!(at.body(&Body::new((4.1, 0., FRAC_PI_2))).is_some());
    // A diamond next to a flat side: separated only by the diamond's own axes.
    assert!(at.body(&Body::new((4.8, 3.5, FRAC_PI_4))).is_none());
    // Round scenery touches a corner but not the empty space beside it.
    assert!(at.disc((3.6, 2.35), 1.3).is_some());
    assert!(at.disc((3.7, 2.45), 1.3).is_none());
    let under = at.disc((0.2, 1.3), 1.).unwrap();
    assert_eq!(under.normal, (0., -1.));
}

#[test]
fn square_hits_push_straight_and_offset_hits_spin() {
    let hit = |y: f32, speed: f32| {
        let mut lot = Lot::new(
            &[],
            &[(50., 64., 0., speed, 0.), (55.5, 64. + y, 0., 0., 0.)],
        );
        for _ in 0..12 {
            lot.tick();
        }
        (lot.motion[0], lot.motion[1])
    };
    let (a, b) = hit(0., 40.);
    assert!(a.yaw.abs() < 0.01 && b.yaw.abs() < 0.01);
    assert!((a.vx + b.vx - 40.).abs() < 0.01, "momentum is kept");
    let (a, b) = hit(1.8, 40.);
    // Pushed forward on its left rear corner, the car ahead turns right.
    assert!(b.yaw > 1. && a.yaw > 1., "{} {}", a.yaw, b.yaw);
    assert!(a.yaw.abs() <= 4.5 && b.yaw.abs() <= 4.5);
    let (_, tap) = hit(1.8, 2.5);
    assert!(tap.vx > 0.5 && tap.yaw.abs() < 0.3, "{}", tap.yaw);
}

#[test]
fn side_swipe_scrubs_speed_without_sticking_or_spinning() {
    let mut lot = Lot::new(&[], &[(50., 64., 0., 50., 3.), (50., 67.1, 0., 40., -3.)]);
    for _ in 0..30 {
        lot.tick();
    }
    let (a, b) = (lot.motion[0], lot.motion[1]);
    assert!(a.vx > 47. && b.vx < 43., "{} {}", a.vx, b.vx);
    assert!(a.vx < 50. && b.vx > 40., "paint rubs a little speed across");
    assert!(a.vy < 0. && b.vy > 0., "they part again");
    assert!(a.yaw.abs() < 1. && b.yaw.abs() < 1.);
}

#[test]
fn fast_cars_never_pass_through_each_other_or_a_barrier() {
    for offset in 0..12 {
        let x = 60. + offset as f32 * 0.3;
        for y in [64., 64.8, 65.9] {
            let mut lot = Lot::new(
                &[],
                &[(40., 64., 0., 100., 0.), (x + 20., y, PI, -100., 0.)],
            );
            for _ in 0..30 {
                lot.tick();
                assert!(lot.cars[0].x < lot.cars[1].x, "passed through at {x}, {y}");
            }
            assert!(lot.motion[0].impact > 150. && lot.motion[0].vx < 50.);
        }
        for heading in [0., FRAC_PI_4, FRAC_PI_2] {
            let start = 60. + offset as f32 * 0.15;
            let mut lot = Lot::new(&[(80, 64)], &[(start, 64., heading, 100., 0.)]);
            for _ in 0..15 {
                lot.tick();
                assert!(lot.cars[0].x < 80. || (lot.cars[0].y - 64.).abs() > 2.5);
            }
            assert!(lot.motion[0].vx < 60.);
        }
    }
}

#[test]
fn sixteen_car_pile_up_against_the_wall_settles() {
    let cars: Vec<_> = (0..16)
        .map(|i| {
            let (row, lane) = ((i / 4) as f32, (i % 4) as f32);
            (
                12. + row * 6.,
                50. + lane * 3.3,
                PI + lane * 0.13,
                -60. + row * 5.,
                6. - lane * 4.,
            )
        })
        .collect();
    let mut lot = Lot::new(&[(4, 55)], &cars);
    for _ in 0..300 {
        lot.tick();
        for m in &mut lot.motion {
            // Tires bring the wreck to rest while drivers keep pushing into it.
            (m.vx, m.vy, m.yaw) = (m.vx * 0.95 - 0.3, m.vy * 0.95, m.yaw * 0.9);
        }
        for (i, (c, m)) in lot.cars.iter().zip(&lot.motion).enumerate() {
            assert!(c.x.is_finite() && c.y.is_finite() && m.yaw.is_finite());
            assert!(m.vx.hypot(m.vy) < 80. && m.yaw.abs() <= 4.5, "energy grew");
            let left = c.x - lot.body(i).extent((1., 0.));
            assert!(left > -0.05, "car {i} is {left} m past the edge");
        }
    }
    assert!(lot.deepest() < 0.12, "{} m of overlap", lot.deepest());
    let before: Vec<_> = lot.cars.iter().map(|c| (c.x, c.y)).collect();
    for m in &mut lot.motion {
        *m = Motion::default();
    }
    lot.tick();
    for (c, (x, y)) in lot.cars.iter().zip(before) {
        assert!((c.x - x).hypot(c.y - y) < 0.15, "jitters at rest");
    }
}
