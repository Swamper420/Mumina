//! Cursor swipe tracking for scrubbing mess off the roaming overlay.

/// Minimum per-event cursor movement in logical pixels to count as a swipe.
const MIN_SWIPE_STEP_PX: f32 = 2.0;

/// A swept cursor segment: `(from, to, length)` in layer pixels.
pub type SwipeStep = ((f32, f32), (f32, f32), f32);

/// Remembers the previous cursor position so each move event becomes a swipe segment.
#[derive(Default)]
pub struct SwipeLine {
    last: Option<(f32, f32)>,
}

impl SwipeLine {
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// Feed a cursor position (`None` = cursor left the layer). Returns the swept segment
    /// `(from, to, length)` once the cursor moved far enough, ignoring micro-jitter.
    pub fn step(&mut self, cursor: Option<(f32, f32)>) -> Option<SwipeStep> {
        let Some(cur) = cursor else {
            self.last = None;
            return None;
        };
        let Some(prev) = self.last else {
            self.last = Some(cur);
            return None;
        };
        let len = ((cur.0 - prev.0).powi(2) + (cur.1 - prev.1).powi(2)).sqrt();
        if len < MIN_SWIPE_STEP_PX {
            // Keep the anchor so slow drags accumulate into a real step.
            return None;
        }
        self.last = Some(cur);
        Some((prev, cur, len))
    }
}

/// Shortest Euclidean distance from point `p` to segment `a..=b`.
pub fn segment_point_dist(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    let abx = b.0 - a.0;
    let aby = b.1 - a.1;
    let ab_len_sq = abx * abx + aby * aby;
    if ab_len_sq <= f32::EPSILON {
        return ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt();
    }
    let t = (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / ab_len_sq).clamp(0.0, 1.0);
    let qx = a.0 + abx * t;
    let qy = a.1 + aby * t;
    ((p.0 - qx).powi(2) + (p.1 - qy).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distance_clamps_to_endpoints() {
        assert!((segment_point_dist((0.0, 0.0), (10.0, 0.0), (5.0, 3.0)) - 3.0).abs() < 1e-5);
        assert!((segment_point_dist((0.0, 0.0), (10.0, 0.0), (13.0, 4.0)) - 5.0).abs() < 1e-5);
        assert!((segment_point_dist((1.0, 1.0), (1.0, 1.0), (4.0, 5.0)) - 5.0).abs() < 1e-5);
    }

    #[test]
    fn swipe_line_seeds_ignores_jitter_and_resets() {
        let mut s = SwipeLine::default();
        assert_eq!(s.step(Some((0.0, 0.0))), None);
        assert_eq!(s.step(Some((1.0, 0.0))), None);
        // Accumulated slow drag from the original anchor counts.
        let (a, b, len) = s.step(Some((3.0, 0.0))).unwrap();
        assert_eq!((a, b), ((0.0, 0.0), (3.0, 0.0)));
        assert!((len - 3.0).abs() < 1e-5);
        assert_eq!(s.step(None), None);
        assert_eq!(s.step(Some((100.0, 0.0))), None);
    }
}
