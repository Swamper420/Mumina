//! The chase camera: it looks further ahead and draws back as the car speeds up.
use std::time::Instant;

/// How quickly the camera closes on its target, per second.
const CHASE: f32 = 5.;
/// How quickly the view widens or closes in, per second.
const BREATHE: f32 = 1.2;
/// Share of the chosen zoom given up at `FAST`.
const WIDEN: f32 = 0.32;
/// Around the top speed of a quick car, in m/s.
const FAST: f32 = 135.;
/// A target further off than this is a restart or a recovery, never motion.
const JUMP: f32 = 120.;

#[derive(Clone, Copy, Debug)]
pub(super) struct Camera {
    pub(super) x: f32,
    pub(super) y: f32,
    zoom: f32,
    at: Instant,
}

impl Camera {
    /// Follow a car at (x, y). `half` is half the view in metres at the chosen zoom.
    pub(super) fn follow(
        last: Option<Self>,
        (x, y, heading, speed): (f32, f32, f32, f32),
        half: (f32, f32),
        now: Instant,
    ) -> Self {
        let wide = 1. - WIDEN * (speed / FAST).clamp(0., 1.);
        // Easing trails a moving target by speed / CHASE. Aim that much further ahead, so
        // the lead on screen is the one asked for and the car always stays in view.
        let trail = speed / CHASE;
        let lead = |axis: f32| (speed * 0.3).min(axis / wide * 0.45) + trail;
        let target = (
            x + heading.cos() * lead(half.0),
            y + heading.sin() * lead(half.1),
        );
        match last {
            Some(c) if (c.x - target.0).hypot(c.y - target.1) < JUMP && now >= c.at => {
                let dt = now.duration_since(c.at).as_secs_f32().min(0.1);
                let ease =
                    |from: f32, to: f32, rate: f32| from + (to - from) * (1. - (-dt * rate).exp());
                Self {
                    x: ease(c.x, target.0, CHASE),
                    y: ease(c.y, target.1, CHASE),
                    zoom: ease(c.zoom, wide, BREATHE),
                    at: now,
                }
            }
            _ => Self {
                x: target.0,
                y: target.1,
                zoom: wide,
                at: now,
            },
        }
    }

    /// Multiplier for the chosen zoom. Rounded, because every new value resizes the whole
    /// board: a steady speed then costs nothing, and a step is too small to see.
    pub(super) fn zoom(&self) -> f32 {
        (self.zoom * 400.).round() / 400.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_fast_car_stays_in_view_with_more_road_ahead_than_behind() {
        let start = Instant::now();
        for (zoom, speed) in [(10., 140.), (24., 140.), (10., 20.)] {
            let half = (640. / zoom, 360. / zoom);
            let mut camera = None;
            let mut y = 0.;
            for frame in 0..600 {
                y = frame as f32 * speed / 60.;
                let down = std::f32::consts::FRAC_PI_2;
                let now = start + Duration::from_secs_f64(f64::from(frame) / 60.);
                camera = Some(Camera::follow(camera, (0., y, down, speed), half, now));
            }
            let camera = camera.unwrap();
            let lead = camera.y - y;
            let view = half.1 / camera.zoom();
            assert!(lead > 0. && lead < view * 0.6, "{lead} of {view} m");
        }
    }

    #[test]
    fn a_recovery_cuts_instead_of_gliding() {
        let now = Instant::now();
        let a = Camera::follow(None, (0., 0., 0., 0.), (60., 40.), now);
        let b = Camera::follow(Some(a), (400., 0., 0., 0.), (60., 40.), now);
        assert_eq!((b.x, b.zoom()), (400., 1.));
    }
}
