//! Decides when roaming chickens make a mess: regular droppings while they wander, dot trails
//! while they run, a big burst after eating, feathers when they run, get petted, get spooked or
//! bump into each other, and the occasional laid egg. Pure and deterministic (no Slint).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use mumina_client_core::chicken::{
    ROAM_SCALE, RoamChicken, RoamEmote, RoamItem, RoamItemKind, RoamPose, RoamSnapshot,
};

use super::roam_mess::{MessBoard, MessKind};

/// Minimum normalized travel before a chicken drops another regular dropping.
const MIN_TRAVEL: f32 = 0.05;
/// First regular dropping after a chicken starts roaming: `MIN + jitter * SPAN` seconds.
const FIRST_DROP: (f32, f32) = (2.0, 3.0);
/// Cooldown between regular droppings.
const NEXT_DROP: (f32, f32) = (4.0, 5.0);
/// Normalized travel between trail dots while running.
const DOT_STEP: f32 = 0.022;
/// Dots a single run leaves at most.
const DOTS_PER_RUN: u8 = 6;
/// Delay (`MIN + jitter * SPAN` seconds) after eating seeds/a treat before the burst.
const DIGEST: (f32, f32) = (2.0, 1.5);
/// Delay after drinking before a runny splat.
const DRINK_SECS: f32 = 1.5;
/// Normalized distance within which a pecking chicken is eating an item.
const EAT_DIST: f32 = 0.06;
/// Normalized distance at which two chickens bump into each other.
const BUMP_DIST: f32 = 0.035;
/// Minimum seconds between feather sheds per chicken.
const FEATHER_COOLDOWN: f32 = 1.5;
/// First egg, then the gap between eggs, per chicken.
const FIRST_EGG: (f32, f32) = (90.0, 150.0);
const NEXT_EGG: (f32, f32) = (180.0, 240.0);
/// Offset behind the chicken's feet along X so droppings appear right behind it.
const DROP_BACK_OFFSET: f32 = 0.012;

/// Used for a roaming chicken whose player entry is unknown.
const UNKNOWN_LOOK: Look = Look {
    hatched: true,
    color: 0xFF_FF_FF,
    egg_style: 0,
};

/// What the overlay knows about a roaming chicken's look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Still-unhatched eggs roam too: they still leave droppings (as in v7.9), but shed no
    /// feathers and lay no eggs.
    pub hatched: bool,
    /// Feather colour `0xRRGGBB`.
    pub color: u32,
    /// Index into the egg-style catalog.
    pub egg_style: u8,
}

struct ChickenState {
    x: f32,
    y: f32,
    traveled: f32,
    next_drop_at: Instant,
    pose: RoamPose,
    emote: RoamEmote,
    run_dots: u8,
    dot_travel: f32,
    next_egg_at: Instant,
    feather_ok_at: Instant,
    pending: Option<(Instant, MessKind)>,
    /// Bumped for every random decision so jitter differs each time.
    rolls: u32,
}

impl ChickenState {
    fn roll(&mut self, sid: u16) -> f32 {
        self.rolls = self.rolls.wrapping_add(1);
        unit_hash(u32::from(sid), self.rolls)
    }

    fn after(&mut self, sid: u16, now: Instant, (min, span): (f32, f32)) -> Instant {
        now + Duration::from_secs_f32(min + self.roll(sid) * span)
    }
}

/// Watches roam snapshots and adds mess to a [`MessBoard`].
#[derive(Default)]
pub struct MessSpawner {
    chickens: HashMap<u16, ChickenState>,
    touching: HashSet<(u16, u16)>,
    prev_items: Vec<RoamItem>,
}

impl MessSpawner {
    /// Observe a snapshot. Returns `true` if anything was added to `board`.
    pub fn observe(
        &mut self,
        snap: &RoamSnapshot,
        looks: &HashMap<u16, Look>,
        now: Instant,
        board: &mut MessBoard,
    ) -> bool {
        let active: HashSet<u16> = snap.chickens.iter().map(|c| c.session_id).collect();
        self.chickens.retain(|sid, _| active.contains(sid));
        let mut added = false;
        for c in &snap.chickens {
            // A chicken the overlay can't match to a player (its `Players` entry hasn't
            // arrived yet) still makes a mess, in plain white.
            let look = looks.get(&c.session_id).copied().unwrap_or(UNKNOWN_LOOK);
            added |= self.observe_chicken(c, &look, now, board);
        }
        added |= self.bumps(snap, looks, now, board);
        self.prev_items.clone_from(&snap.items);
        added
    }

    fn observe_chicken(
        &mut self,
        c: &RoamChicken,
        look: &Look,
        now: Instant,
        board: &mut MessBoard,
    ) -> bool {
        let sid = c.session_id;
        let (x, y) = norm(c.x, c.y);
        let Some(st) = self.chickens.get_mut(&sid) else {
            let mut st = ChickenState {
                x,
                y,
                traveled: 0.0,
                next_drop_at: now,
                pose: c.pose,
                emote: c.emote,
                run_dots: 0,
                dot_travel: 0.0,
                next_egg_at: now,
                feather_ok_at: now,
                pending: None,
                rolls: 0,
            };
            st.next_drop_at = st.after(sid, now, FIRST_DROP);
            st.next_egg_at = st.after(sid, now, FIRST_EGG);
            self.chickens.insert(sid, st);
            return false;
        };

        let step = ((x - st.x).powi(2) + (y - st.y).powi(2)).sqrt();
        st.x = x;
        st.y = y;
        st.traveled += step;
        let behind = (
            x + if c.facing_left {
                DROP_BACK_OFFSET
            } else {
                -DROP_BACK_OFFSET
            },
            y,
        );
        let (prev_pose, prev_emote) = (st.pose, st.emote);
        st.pose = c.pose;
        st.emote = c.emote;
        let mut added = false;

        // Ate or drank: Peck turns into a happy Hop when the item's charge is consumed.
        if prev_pose == RoamPose::Peck
            && c.pose == RoamPose::Hop
            && let Some(kind) = nearest_item(&self.prev_items, x, y)
        {
            let delay = match kind {
                RoamItemKind::Seeds | RoamItemKind::Treat => {
                    Some((DIGEST.0 + st.roll(sid) * DIGEST.1, MessKind::Burst))
                }
                RoamItemKind::Water => Some((DRINK_SECS, MessKind::Runny)),
                RoamItemKind::Toy => None,
            };
            if let Some((secs, kind)) = delay {
                st.pending = Some((now + Duration::from_secs_f32(secs), kind));
            }
        }
        if let Some((at, kind)) = st.pending
            && now >= at
            && c.pose != RoamPose::Sleep
        {
            st.pending = None;
            let variant = (st.roll(sid) * 4.0) as u8;
            added |= board.add(kind, variant, behind, 0, now).is_some();
        }

        // Feathers: run start, petting / cursor affection, or a spook.
        let started_run = c.pose == RoamPose::Run && prev_pose != RoamPose::Run;
        let petted = c.emote == RoamEmote::Heart
            && prev_emote != RoamEmote::Heart
            && prev_pose != RoamPose::Peck;
        let spooked = c.emote == RoamEmote::Exclaim && prev_emote != RoamEmote::Exclaim;
        if look.hatched && now >= st.feather_ok_at && (started_run || petted || spooked) {
            let n = if petted {
                2 + usize::from(st.roll(sid) < 0.5)
            } else if st.roll(sid) < 0.7 {
                1
            } else {
                0
            };
            for i in 0..n {
                let jx = (st.roll(sid) - 0.5) * 0.03;
                let pos = (x + jx, y - 0.004 * i as f32);
                let variant = (st.roll(sid) * 2.0) as u8;
                added |= board
                    .add(MessKind::Feather, variant, pos, look.color, now)
                    .is_some();
            }
            if n > 0 {
                st.feather_ok_at = now + Duration::from_secs_f32(FEATHER_COOLDOWN);
            }
        }

        // Dot trail while running.
        if c.pose == RoamPose::Run {
            st.dot_travel += step;
            if st.dot_travel >= DOT_STEP && st.run_dots < DOTS_PER_RUN {
                st.dot_travel = 0.0;
                st.run_dots += 1;
                let variant = (st.roll(sid) * 3.0) as u8;
                added |= board.add(MessKind::Dot, variant, behind, 0, now).is_some();
            }
        } else {
            st.run_dots = 0;
            st.dot_travel = 0.0;
        }

        if c.pose == RoamPose::Sleep {
            return added;
        }

        // Regular droppings while wandering about.
        if st.traveled >= MIN_TRAVEL && now >= st.next_drop_at {
            let (kind, variants) = pick_dropping(st.roll(sid));
            let variant = (st.roll(sid) * f32::from(variants)) as u8;
            if board.add(kind, variant, behind, 0, now).is_some() {
                added = true;
                st.traveled = 0.0;
                st.next_drop_at = st.after(sid, now, NEXT_DROP);
            }
        }

        // The occasional egg.
        if look.hatched
            && now >= st.next_egg_at
            && matches!(c.pose, RoamPose::Idle | RoamPose::Walk)
        {
            st.next_egg_at = st.after(sid, now, NEXT_EGG);
            added |= board
                .add(MessKind::Egg, 0, behind, u32::from(look.egg_style), now)
                .is_some();
        }
        added
    }

    /// One feather each when two hatched chickens newly bump into each other.
    fn bumps(
        &mut self,
        snap: &RoamSnapshot,
        looks: &HashMap<u16, Look>,
        now: Instant,
        board: &mut MessBoard,
    ) -> bool {
        let hatched: Vec<&RoamChicken> = snap
            .chickens
            .iter()
            .filter(|c| looks.get(&c.session_id).is_some_and(|l| l.hatched))
            .collect();
        let mut touching = HashSet::new();
        let mut added = false;
        for (i, a) in hatched.iter().enumerate() {
            for b in &hatched[i + 1..] {
                let (ax, ay) = norm(a.x, a.y);
                let (bx, by) = norm(b.x, b.y);
                if ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt() > BUMP_DIST {
                    continue;
                }
                let pair = (
                    a.session_id.min(b.session_id),
                    a.session_id.max(b.session_id),
                );
                touching.insert(pair);
                if self.touching.contains(&pair) {
                    continue;
                }
                for c in [a, b] {
                    let Some(st) = self.chickens.get_mut(&c.session_id) else {
                        continue;
                    };
                    if now < st.feather_ok_at {
                        continue;
                    }
                    st.feather_ok_at = now + Duration::from_secs_f32(FEATHER_COOLDOWN);
                    let color = looks.get(&c.session_id).map_or(0xFFFFFF, |l| l.color);
                    let variant = (st.roll(c.session_id) * 2.0) as u8;
                    added |= board
                        .add(MessKind::Feather, variant, (st.x, st.y), color, now)
                        .is_some();
                }
            }
        }
        self.touching = touching;
        added
    }
}

/// Weighted pick of a regular dropping kind and its variant count from a `[0, 1)` roll.
fn pick_dropping(r: f32) -> (MessKind, u8) {
    let kind = match r {
        r if r < 0.30 => MessKind::Plop,
        r if r < 0.55 => MessKind::Splat,
        r if r < 0.70 => MessKind::Pile,
        r if r < 0.82 => MessKind::Runny,
        r if r < 0.93 => MessKind::SoftServe,
        _ => MessKind::Sick,
    };
    (kind, kind.variants())
}

fn nearest_item(items: &[RoamItem], x: f32, y: f32) -> Option<RoamItemKind> {
    items
        .iter()
        .map(|it| {
            let (ix, iy) = norm(it.x, it.y);
            (((ix - x).powi(2) + (iy - y).powi(2)).sqrt(), it.kind)
        })
        .filter(|(d, _)| *d <= EAT_DIST)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, k)| k)
}

fn norm(x: u16, y: u16) -> (f32, f32) {
    let scale = f32::from(ROAM_SCALE);
    (
        (f32::from(x) / scale).clamp(0.0, 1.0),
        (f32::from(y) / scale).clamp(0.0, 1.0),
    )
}

/// Deterministic `[0.0, 1.0)` hash for per-chicken jitter.
fn unit_hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    (x & 0x00FF_FFFF) as f32 / 0x0100_0000 as f32
}
