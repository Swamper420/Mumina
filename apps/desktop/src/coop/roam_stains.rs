//! Client-side chicken dropping stains left on the roaming overlay and cleared by cursor swipes.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use mumina_client_core::chicken::{ROAM_SCALE, RoamPose, RoamSnapshot};

use super::roam_art::STAIN_VARIANTS;

/// Maximum simultaneous stains kept on screen so AFK sessions stay tidy.
pub const MAX_STAINS: usize = 24;
/// Minimum normalized travel distance before a chicken drops another stain.
const MIN_TRAVEL: f32 = 0.08;
/// Initial delay range (seconds) before a newly roaming chicken leaves its first stain.
const FIRST_DROP_MIN_SECS: f32 = 4.0;
const FIRST_DROP_SPAN_SECS: f32 = 4.0;
/// Subsequent drop cooldown range (seconds) per chicken.
const NEXT_DROP_MIN_SECS: f32 = 10.0;
const NEXT_DROP_SPAN_SECS: f32 = 10.0;
/// Hit radius in logical pixels around a stain center for cursor swiping.
const SWIPE_RADIUS_PX: f32 = 24.0;
/// Travel distance inside the hit radius that removes a full stain (`1.0` opacity).
const FULL_SCRUB_DIST_PX: f32 = 55.0;
/// Minimum per-event cursor movement in logical pixels to count as a swipe.
const MIN_SWIPE_STEP_PX: f32 = 2.0;
/// Remaining opacity threshold below which a stain snaps away completely.
const CLEAR_THRESHOLD: f32 = 0.08;
/// Offset behind the chicken's feet along X so droppings appear right behind it.
const DROP_BACK_OFFSET: f32 = 0.012;

/// A single stain currently stuck to the roaming overlay.
#[derive(Clone, Debug, PartialEq)]
pub struct Stain {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub variant: u8,
    /// `1.0` when fresh, scrubbed down towards `0.0` as the user swipes over it.
    pub opacity: f32,
}

struct ChickenDropState {
    last_x: f32,
    last_y: f32,
    traveled: f32,
    next_drop_at: Instant,
    drops: u32,
}

/// Pure stain lifecycle state: spawning behind roaming chickens and cursor-swipe scrubbing.
#[derive(Default)]
pub struct StainTracker {
    next_id: u32,
    stains: Vec<Stain>,
    chickens: HashMap<u16, ChickenDropState>,
    last_swipe_px: Option<(f32, f32)>,
}

impl StainTracker {
    pub fn stains(&self) -> &[Stain] {
        &self.stains
    }

    pub fn clear_swipe_cursor(&mut self) {
        self.last_swipe_px = None;
    }

    /// Observe a roaming snapshot and spawn stains behind moving chickens when due.
    /// Returns `true` if the visible stain list changed.
    pub fn on_snapshot(&mut self, snap: &RoamSnapshot, now: Instant) -> bool {
        let scale = f32::from(ROAM_SCALE);
        let active: HashSet<u16> = snap.chickens.iter().map(|c| c.session_id).collect();
        self.chickens.retain(|sid, _| active.contains(sid));

        let mut changed = false;
        for c in &snap.chickens {
            let x = (f32::from(c.x) / scale).clamp(0.0, 1.0);
            let y = (f32::from(c.y) / scale).clamp(0.0, 1.0);
            let Some(st) = self.chickens.get_mut(&c.session_id) else {
                let jitter = unit_hash(u32::from(c.session_id), self.next_id);
                let delay = FIRST_DROP_MIN_SECS + jitter * FIRST_DROP_SPAN_SECS;
                self.chickens.insert(
                    c.session_id,
                    ChickenDropState {
                        last_x: x,
                        last_y: y,
                        traveled: 0.0,
                        next_drop_at: now + Duration::from_secs_f32(delay),
                        drops: 0,
                    },
                );
                continue;
            };

            let dx = x - st.last_x;
            let dy = y - st.last_y;
            st.traveled += (dx * dx + dy * dy).sqrt();
            st.last_x = x;
            st.last_y = y;

            if c.pose == RoamPose::Sleep || st.traveled < MIN_TRAVEL || now < st.next_drop_at {
                continue;
            }
            if self.stains.len() >= MAX_STAINS {
                continue;
            }

            let sx = (x + if c.facing_left {
                DROP_BACK_OFFSET
            } else {
                -DROP_BACK_OFFSET
            })
            .clamp(0.03, 0.97);
            let sy = y.clamp(0.04, 0.97);
            let id = self.next_id.wrapping_add(1);
            self.next_id = id;
            let variant = ((u32::from(c.session_id).wrapping_mul(31) ^ id.wrapping_mul(17))
                % STAIN_VARIANTS as u32) as u8;
            self.stains.push(Stain {
                id,
                x: sx,
                y: sy,
                variant,
                opacity: 1.0,
            });
            st.drops = st.drops.wrapping_add(1);
            st.traveled = 0.0;
            let jitter = unit_hash(u32::from(c.session_id), st.drops);
            let delay = NEXT_DROP_MIN_SECS + jitter * NEXT_DROP_SPAN_SECS;
            st.next_drop_at = now + Duration::from_secs_f32(delay);
            changed = true;
        }
        changed
    }

    /// Process a cursor position in `RoamLayer` logical pixels (`layer_w` × `layer_h`).
    /// Swiping the cursor across a stain reduces its opacity until it is wiped clean.
    /// Returns `true` if any stain changed or was removed.
    pub fn on_swipe(&mut self, cursor_px: Option<(f32, f32)>, layer_w: f32, layer_h: f32) -> bool {
        let Some(cur) = cursor_px else {
            self.last_swipe_px = None;
            return false;
        };
        let Some(prev) = self.last_swipe_px.replace(cur) else {
            return false;
        };
        if self.stains.is_empty() || layer_w <= 1.0 || layer_h <= 1.0 {
            return false;
        }
        let step_dx = cur.0 - prev.0;
        let step_dy = cur.1 - prev.1;
        let step_len = (step_dx * step_dx + step_dy * step_dy).sqrt();
        if step_len < MIN_SWIPE_STEP_PX {
            return false;
        }

        let mut changed = false;
        self.stains.retain_mut(|stain| {
            let cx = stain.x * layer_w;
            let cy = stain.y * layer_h;
            if segment_point_dist(prev, cur, (cx, cy)) <= SWIPE_RADIUS_PX {
                let scrub = (step_len / FULL_SCRUB_DIST_PX).min(1.0);
                stain.opacity = (stain.opacity - scrub).max(0.0);
                changed = true;
                stain.opacity > CLEAR_THRESHOLD
            } else {
                true
            }
        });
        changed
    }
}

/// Shortest Euclidean distance from point `p` to segment `a..=b`.
fn segment_point_dist(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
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

/// Deterministic `[0.0, 1.0)` hash for per-chicken drop interval jitter.
fn unit_hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    (x & 0x00FF_FFFF) as f32 / 0x0100_0000 as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_client_core::chicken::{RoamChicken, RoamEmote};

    fn snap(tick: u32, chickens: Vec<(u16, u16, u16, bool, RoamPose)>) -> RoamSnapshot {
        RoamSnapshot {
            tick,
            chickens: chickens
                .into_iter()
                .map(|(session_id, x, y, facing_left, pose)| RoamChicken {
                    session_id,
                    x,
                    y,
                    facing_left,
                    pose,
                    emote: RoamEmote::None,
                })
                .collect(),
            items: Vec::new(),
        }
    }

    #[test]
    fn moving_chicken_spawns_stain_after_delay_and_travel() {
        let mut t = StainTracker::default();
        let t0 = Instant::now();

        // First sighting initializes tracking without dropping immediately.
        assert!(!t.on_snapshot(&snap(1, vec![(1, 5000, 5000, false, RoamPose::Walk)]), t0));
        assert!(t.stains().is_empty());

        // Traveling enough before cooldown does not spawn yet.
        assert!(!t.on_snapshot(
            &snap(2, vec![(1, 6500, 5000, false, RoamPose::Walk)]),
            t0 + Duration::from_secs(1),
        ));
        assert!(t.stains().is_empty());

        // After the initial cooldown window, a walking chicken that moved leaves a stain behind it.
        assert!(t.on_snapshot(
            &snap(3, vec![(1, 6600, 5000, false, RoamPose::Walk)]),
            t0 + Duration::from_secs(9),
        ));
        assert_eq!(t.stains().len(), 1);
        let s = &t.stains()[0];
        assert!((s.x - (0.66 - DROP_BACK_OFFSET)).abs() < 0.001);
        assert!((s.y - 0.50).abs() < 0.001);
        assert_eq!(s.opacity, 1.0);
    }

    #[test]
    fn stationary_or_sleeping_chicken_does_not_drop_stain() {
        let mut t = StainTracker::default();
        let t0 = Instant::now();

        t.on_snapshot(&snap(1, vec![(1, 5000, 5000, false, RoamPose::Idle)]), t0);
        assert!(!t.on_snapshot(
            &snap(2, vec![(1, 5000, 5000, false, RoamPose::Idle)]),
            t0 + Duration::from_secs(30),
        ));
        assert!(!t.on_snapshot(
            &snap(3, vec![(1, 7000, 5000, false, RoamPose::Sleep)]),
            t0 + Duration::from_secs(30),
        ));
        assert!(t.stains().is_empty());
    }

    #[test]
    fn swipe_scrubs_and_clears_stain_even_on_fast_flick() {
        let mut t = StainTracker::default();
        let t0 = Instant::now();

        t.on_snapshot(&snap(1, vec![(1, 4000, 5000, false, RoamPose::Walk)]), t0);
        assert!(t.on_snapshot(
            &snap(2, vec![(1, 5000, 5000, false, RoamPose::Walk)]),
            t0 + Duration::from_secs(9),
        ));
        assert_eq!(t.stains().len(), 1);
        let sx = t.stains()[0].x * 1000.0;
        let sy = t.stains()[0].y * 600.0;

        // First cursor event only seeds the swipe path.
        assert!(!t.on_swipe(Some((sx - 60.0, sy)), 1000.0, 600.0));
        // Short swipe crossing into the stain partially reduces opacity.
        assert!(t.on_swipe(Some((sx - 20.0, sy)), 1000.0, 600.0));
        let mid_opacity = t.stains()[0].opacity;
        assert!(mid_opacity < 1.0 && mid_opacity > 0.0);

        // Micro-jitter does not erase the stain.
        assert!(!t.on_swipe(Some((sx - 19.5, sy)), 1000.0, 600.0));
        assert_eq!(t.stains()[0].opacity, mid_opacity);

        // Fast flick straight across the stain finishes wiping it clean.
        assert!(t.on_swipe(Some((sx + 60.0, sy)), 1000.0, 600.0));
        assert!(t.stains().is_empty());
    }

    #[test]
    fn leaving_window_resets_swipe_line() {
        let mut t = StainTracker::default();
        let t0 = Instant::now();

        t.on_snapshot(&snap(1, vec![(1, 4000, 5000, false, RoamPose::Walk)]), t0);
        t.on_snapshot(
            &snap(2, vec![(1, 5000, 5000, false, RoamPose::Walk)]),
            t0 + Duration::from_secs(9),
        );
        let sy = t.stains()[0].y * 600.0;

        // Start left of the stain, leave window, re-enter right of the stain: no phantom swipe.
        assert!(!t.on_swipe(Some((100.0, sy)), 1000.0, 600.0));
        assert!(!t.on_swipe(None, 1000.0, 600.0));
        assert!(!t.on_swipe(Some((900.0, sy)), 1000.0, 600.0));
        assert_eq!(t.stains().len(), 1);
        assert_eq!(t.stains()[0].opacity, 1.0);
    }

    #[test]
    fn stain_count_is_capped() {
        let mut t = StainTracker::default();
        let mut now = Instant::now();
        t.on_snapshot(&snap(0, vec![(1, 2000, 5000, false, RoamPose::Walk)]), now);
        for i in 1..=(MAX_STAINS + 5) as u32 {
            now += Duration::from_secs(25);
            let x = if i % 2 == 0 { 2000 } else { 8000 };
            t.on_snapshot(&snap(i, vec![(1, x, 5000, false, RoamPose::Walk)]), now);
        }
        assert_eq!(t.stains().len(), MAX_STAINS);
    }
}
