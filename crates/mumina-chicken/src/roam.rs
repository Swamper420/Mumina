//! Channel-synced desktop roaming simulation for pet chickens.
//!
//! Pure, deterministic simulation (no I/O, no `tokio`). Coordinates live in a normalized
//! `0..=ROAM_SCALE` playfield where `(0, 0)` is top-left and `(ROAM_SCALE, ROAM_SCALE)` is
//! bottom-right. Chickens roam within [`MIN_X`]..=[`MAX_X`], [`MIN_Y`]..=[`MAX_Y`] so their
//! sprites never clip off the top or side edges of the window.

use std::collections::{BTreeMap, HashMap, HashSet};

use mumina_protocol::SessionId;
use mumina_protocol::coop::{
    MAX_ROAM_ITEMS, ROAM_SCALE, RoamAction, RoamChicken, RoamEmote, RoamItem, RoamItemKind,
    RoamPose, RoamSnapshot,
};

use crate::rng::Rng;

pub const MIN_X: f32 = 400.0;
pub const MAX_X: f32 = 9600.0;
pub const MIN_Y: f32 = 1400.0;
pub const MAX_Y: f32 = 9600.0;

const WALK_SPEED: f32 = 900.0;
const RUN_SPEED: f32 = 1850.0;
const FLEE_SPEED: f32 = 2400.0;
const EGG_SPEED_FACTOR: f32 = 0.35;

const CURSOR_FAST_DELTA: f32 = 750.0;
const CURSOR_STARTLE_DIST: f32 = 850.0;
const CURSOR_AFFECTION_DIST: f32 = 400.0;
const CURSOR_CURIOUS_DIST: f32 = 1300.0;

const ITEM_PECK_DIST: f32 = 320.0;
const TOY_KICK_DIST: f32 = 420.0;
const SEPARATION_DIST: f32 = 420.0;
const SEPARATION_STRENGTH: f32 = 600.0;

const PECK_DURATION: f32 = 1.0;
const FLEE_DURATION: f32 = 0.9;
const HAPPY_DURATION: f32 = 1.2;

#[derive(Clone, Debug)]
enum Behavior {
    Idle { timer: f32 },
    Wander { tx: f32, ty: f32, timer: f32 },
    Sleep { timer: f32 },
    Curious { timer: f32 },
    Called { tx: f32, ty: f32, timer: f32 },
    Flee { vx: f32, vy: f32, timer: f32 },
    Peck { item_id: u32, timer: f32 },
    Happy { timer: f32, music: bool },
}

#[derive(Clone, Debug)]
struct Actor {
    session_id: SessionId,
    is_egg: bool,
    x: f32,
    y: f32,
    facing_left: bool,
    pose: RoamPose,
    emote: RoamEmote,
    behavior: Behavior,
}

#[derive(Clone, Debug)]
struct Item {
    id: u32,
    kind: RoamItemKind,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    charges: u8,
    ttl: f32,
}

#[derive(Clone, Copy, Debug)]
struct Cursor {
    x: f32,
    y: f32,
    fast: bool,
    /// Seconds until the fast-movement flag decays if no new cursor packet arrives.
    fast_ttl: f32,
}

/// Deterministic roaming world shared by everyone in a single channel.
#[derive(Clone, Debug)]
pub struct RoamWorld {
    rng: Rng,
    tick: u32,
    next_item_id: u32,
    chickens: BTreeMap<SessionId, Actor>,
    items: Vec<Item>,
    cursors: HashMap<SessionId, Cursor>,
}

impl RoamWorld {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            tick: 0,
            next_item_id: 1,
            chickens: BTreeMap::new(),
            items: Vec::new(),
            cursors: HashMap::new(),
        }
    }

    /// Synchronize the roster of chickens in this room.
    /// Existing chickens keep their position and behavior (with `is_egg` updated).
    /// Departed sessions are removed, and newly joined chickens spawn spread out in the lower half.
    pub fn sync_chickens(&mut self, members: &[(SessionId, bool)]) {
        let present: HashSet<SessionId> = members.iter().map(|&(id, _)| id).collect();
        self.chickens.retain(|id, _| present.contains(id));
        self.cursors.retain(|id, _| present.contains(id));

        for &(session_id, is_egg) in members {
            if let Some(actor) = self.chickens.get_mut(&session_id) {
                actor.is_egg = is_egg;
                continue;
            }
            let (x, y) = self.spawn_pos();
            let facing_left = self.rng.below(2) == 1;
            let idle_timer = self.range(1.0, 2.8);
            self.chickens.insert(
                session_id,
                Actor {
                    session_id,
                    is_egg,
                    x,
                    y,
                    facing_left,
                    pose: RoamPose::Idle,
                    emote: RoamEmote::None,
                    behavior: Behavior::Idle { timer: idle_timer },
                },
            );
        }
    }

    /// Update a session's cursor position in normalized playfield coordinates.
    pub fn set_cursor(&mut self, session_id: SessionId, pos: Option<(u16, u16)>) {
        let Some((px, py)) = pos else {
            self.cursors.remove(&session_id);
            return;
        };
        let x = f32::from(px.min(ROAM_SCALE));
        let y = f32::from(py.min(ROAM_SCALE));
        let fast = self.cursors.get(&session_id).is_some_and(|prev| {
            let dx = x - prev.x;
            let dy = y - prev.y;
            (dx * dx + dy * dy).sqrt() > CURSOR_FAST_DELTA
        });
        self.cursors.insert(
            session_id,
            Cursor {
                x,
                y,
                fast,
                fast_ttl: if fast { 0.45 } else { 0.0 },
            },
        );
    }

    /// Apply a user action (`Place`, `Call`, `Scatter`, `Pet`, `ClearItems`).
    pub fn apply_action(&mut self, _actor: SessionId, action: RoamAction) {
        match action {
            RoamAction::Place { kind, x, y } => self.place_item(kind, x, y),
            RoamAction::Call { x, y } => {
                let (cx, cy) = clamp_pos(f32::from(x), f32::from(y));
                let ids: Vec<SessionId> = self.chickens.keys().copied().collect();
                let count = ids.len().max(1);
                for (i, id) in ids.into_iter().enumerate() {
                    let angle = (i as f32 / count as f32) * std::f32::consts::TAU;
                    let radius = if count == 1 { 0.0 } else { 320.0 };
                    let (tx, ty) = clamp_pos(cx + angle.cos() * radius, cy + angle.sin() * radius);
                    if let Some(c) = self.chickens.get_mut(&id) {
                        c.behavior = Behavior::Called { tx, ty, timer: 4.5 };
                        c.emote = RoamEmote::Exclaim;
                        c.facing_left = tx < c.x;
                    }
                }
            }
            RoamAction::Scatter { x, y } => {
                let (sx, sy) = clamp_pos(f32::from(x), f32::from(y));
                let ids: Vec<SessionId> = self.chickens.keys().copied().collect();
                for id in ids {
                    let angle = self.range(0.0, std::f32::consts::TAU);
                    if let Some(c) = self.chickens.get_mut(&id) {
                        let dx = c.x - sx;
                        let dy = c.y - sy;
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist <= 3500.0 || dist < 10.0 {
                            let (nx, ny) = if dist > 1.0 {
                                (dx / dist, dy / dist)
                            } else {
                                (angle.cos(), angle.sin())
                            };
                            c.behavior = Behavior::Flee {
                                vx: nx * FLEE_SPEED,
                                vy: ny * FLEE_SPEED,
                                timer: FLEE_DURATION,
                            };
                            c.pose = RoamPose::Hop;
                            c.emote = RoamEmote::Exclaim;
                            c.facing_left = nx < 0.0;
                        }
                    }
                }
            }
            RoamAction::Pet { target } => {
                if let Some(c) = self.chickens.get_mut(&target) {
                    c.behavior = Behavior::Happy {
                        timer: HAPPY_DURATION,
                        music: false,
                    };
                    c.pose = RoamPose::Hop;
                    c.emote = RoamEmote::Heart;
                }
            }
            RoamAction::ClearItems => {
                self.items.clear();
            }
        }
    }

    /// Advance the simulation by `dt_secs` seconds.
    pub fn step(&mut self, dt_secs: f32) {
        let dt = dt_secs.clamp(0.0, 1.0);
        self.tick = self.tick.wrapping_add(1);

        // Decay cursor fast-motion flags so stationary cursors stop startling chickens.
        for cur in self.cursors.values_mut() {
            if cur.fast {
                cur.fast_ttl -= dt;
                if cur.fast_ttl <= 0.0 {
                    cur.fast = false;
                    cur.fast_ttl = 0.0;
                }
            }
        }

        // Update items: TTL expiry, toy physics & wall bounces.
        let damping = 0.88_f32.powf(dt / 0.2);
        for item in &mut self.items {
            item.ttl -= dt;
            if item.kind == RoamItemKind::Toy {
                item.x += item.vx * dt;
                item.y += item.vy * dt;
                if item.x < MIN_X {
                    item.x = MIN_X;
                    item.vx = item.vx.abs() * 0.8;
                } else if item.x > MAX_X {
                    item.x = MAX_X;
                    item.vx = -item.vx.abs() * 0.8;
                }
                if item.y < MIN_Y {
                    item.y = MIN_Y;
                    item.vy = item.vy.abs() * 0.8;
                } else if item.y > MAX_Y {
                    item.y = MAX_Y;
                    item.vy = -item.vy.abs() * 0.8;
                }
                item.vx *= damping;
                item.vy *= damping;
                if item.vx.hypot(item.vy) < 25.0 {
                    item.vx = 0.0;
                    item.vy = 0.0;
                }
            }
        }
        self.items
            .retain(|it| it.ttl > 0.0 && (it.kind == RoamItemKind::Toy || it.charges > 0));

        // Step each chicken.
        let ids: Vec<SessionId> = self.chickens.keys().copied().collect();
        let mut consumed: Vec<u32> = Vec::new();
        let mut kicks: Vec<(u32, f32, f32)> = Vec::new();

        for id in &ids {
            let Some(mut actor) = self.chickens.get(id).cloned() else {
                continue;
            };
            let speed_scale = if actor.is_egg { EGG_SPEED_FACTOR } else { 1.0 };

            // 1. Check nearest active cursor reaction.
            if let Some((cur, dist)) = self.nearest_cursor(actor.x, actor.y) {
                let fleeing = matches!(actor.behavior, Behavior::Flee { .. });
                let pecking = matches!(actor.behavior, Behavior::Peck { .. });
                if cur.fast && dist < CURSOR_STARTLE_DIST && !fleeing {
                    let dx = actor.x - cur.x;
                    let dy = actor.y - cur.y;
                    let (nx, ny) = if dist > 1.0 {
                        (dx / dist, dy / dist)
                    } else {
                        let a = self.range(0.0, std::f32::consts::TAU);
                        (a.cos(), a.sin())
                    };
                    actor.behavior = Behavior::Flee {
                        vx: nx * FLEE_SPEED,
                        vy: ny * FLEE_SPEED,
                        timer: FLEE_DURATION,
                    };
                    actor.pose = RoamPose::Hop;
                    actor.emote = RoamEmote::Exclaim;
                    actor.facing_left = nx < 0.0;
                } else if dist < CURSOR_AFFECTION_DIST && !fleeing && !pecking {
                    actor.facing_left = cur.x < actor.x;
                    actor.pose = RoamPose::Idle;
                    actor.emote = RoamEmote::Heart;
                    actor.behavior = Behavior::Curious { timer: 0.6 };
                    self.chickens.insert(*id, actor);
                    continue;
                } else if dist < CURSOR_CURIOUS_DIST
                    && matches!(
                        actor.behavior,
                        Behavior::Idle { .. } | Behavior::Wander { .. } | Behavior::Sleep { .. }
                    )
                {
                    actor.facing_left = cur.x < actor.x;
                    actor.pose = RoamPose::Idle;
                    actor.emote = RoamEmote::Question;
                    actor.behavior = Behavior::Curious { timer: 0.8 };
                }
            }

            // 2. Item attraction when in a free state.
            let can_seek_item = matches!(
                actor.behavior,
                Behavior::Idle { .. }
                    | Behavior::Wander { .. }
                    | Behavior::Sleep { .. }
                    | Behavior::Curious { .. }
            );
            if can_seek_item && let Some(target_item) = self.best_item(actor.x, actor.y) {
                let item_id = target_item.id;
                let item_kind = target_item.kind;
                let ix = target_item.x;
                let iy = target_item.y;
                let dx = ix - actor.x;
                let dy = iy - actor.y;
                let dist = dx.hypot(dy);
                if item_kind == RoamItemKind::Toy {
                    if dist <= TOY_KICK_DIST {
                        let angle = self.range(0.0, std::f32::consts::TAU);
                        let speed = self.range(1800.0, 2400.0);
                        kicks.push((item_id, angle.cos() * speed, angle.sin() * speed));
                        actor.behavior = Behavior::Happy {
                            timer: HAPPY_DURATION,
                            music: true,
                        };
                        actor.pose = RoamPose::Hop;
                        actor.emote = RoamEmote::Music;
                    } else {
                        let base_speed = if actor.is_egg { WALK_SPEED } else { RUN_SPEED };
                        move_toward(&mut actor, ix, iy, base_speed * speed_scale * dt);
                        actor.pose = if actor.is_egg {
                            RoamPose::Walk
                        } else {
                            RoamPose::Run
                        };
                        actor.emote = RoamEmote::None;
                    }
                    self.chickens.insert(*id, actor);
                    continue;
                }
                if dist <= ITEM_PECK_DIST {
                    actor.facing_left = ix < actor.x;
                    actor.behavior = Behavior::Peck {
                        item_id,
                        timer: PECK_DURATION,
                    };
                    actor.pose = RoamPose::Peck;
                    actor.emote = RoamEmote::Crumb;
                } else {
                    let urgent = item_kind == RoamItemKind::Treat && !actor.is_egg;
                    let base_speed = if urgent { RUN_SPEED } else { WALK_SPEED };
                    move_toward(&mut actor, ix, iy, base_speed * speed_scale * dt);
                    actor.pose = if urgent {
                        RoamPose::Run
                    } else {
                        RoamPose::Walk
                    };
                    actor.emote = if urgent {
                        RoamEmote::Exclaim
                    } else {
                        RoamEmote::None
                    };
                }
                self.chickens.insert(*id, actor);
                continue;
            }

            // 3. Advance current behavior.
            let next_behavior = match actor.behavior.clone() {
                Behavior::Idle { timer } => {
                    actor.pose = RoamPose::Idle;
                    actor.emote = RoamEmote::None;
                    let t = timer - dt;
                    if t <= 0.0 {
                        let roll = self.rng.below(100);
                        if roll < 18 {
                            Behavior::Sleep {
                                timer: self.range(3.0, 6.0),
                            }
                        } else {
                            let (tx, ty) = self.random_point();
                            Behavior::Wander {
                                tx,
                                ty,
                                timer: self.range(2.5, 5.5),
                            }
                        }
                    } else {
                        Behavior::Idle { timer: t }
                    }
                }
                Behavior::Wander { tx, ty, timer } => {
                    let dist = (tx - actor.x).hypot(ty - actor.y);
                    let t = timer - dt;
                    if dist <= 120.0 || t <= 0.0 {
                        actor.pose = RoamPose::Idle;
                        actor.emote = RoamEmote::None;
                        Behavior::Idle {
                            timer: self.range(1.5, 4.0),
                        }
                    } else {
                        move_toward(&mut actor, tx, ty, WALK_SPEED * speed_scale * dt);
                        actor.pose = RoamPose::Walk;
                        actor.emote = RoamEmote::None;
                        Behavior::Wander { tx, ty, timer: t }
                    }
                }
                Behavior::Sleep { timer } => {
                    actor.pose = RoamPose::Sleep;
                    actor.emote = RoamEmote::Zzz;
                    let t = timer - dt;
                    if t <= 0.0 {
                        actor.emote = RoamEmote::None;
                        Behavior::Idle {
                            timer: self.range(1.5, 3.0),
                        }
                    } else {
                        Behavior::Sleep { timer: t }
                    }
                }
                Behavior::Curious { timer } => {
                    let t = timer - dt;
                    if t <= 0.0 {
                        actor.emote = RoamEmote::None;
                        Behavior::Idle {
                            timer: self.range(1.2, 2.5),
                        }
                    } else {
                        Behavior::Curious { timer: t }
                    }
                }
                Behavior::Called { tx, ty, timer } => {
                    let dist = (tx - actor.x).hypot(ty - actor.y);
                    let t = timer - dt;
                    if dist <= 160.0 || t <= 0.0 {
                        actor.pose = RoamPose::Idle;
                        actor.emote = RoamEmote::Heart;
                        Behavior::Happy {
                            timer: 0.8,
                            music: false,
                        }
                    } else {
                        let base_speed = if actor.is_egg { WALK_SPEED } else { RUN_SPEED };
                        move_toward(&mut actor, tx, ty, base_speed * speed_scale * dt);
                        actor.pose = if actor.is_egg {
                            RoamPose::Walk
                        } else {
                            RoamPose::Run
                        };
                        actor.emote = RoamEmote::Exclaim;
                        Behavior::Called { tx, ty, timer: t }
                    }
                }
                Behavior::Flee { vx, vy, timer } => {
                    actor.x += vx * speed_scale * dt;
                    actor.y += vy * speed_scale * dt;
                    actor.facing_left = vx < 0.0;
                    actor.pose = RoamPose::Hop;
                    actor.emote = RoamEmote::Exclaim;
                    let t = timer - dt;
                    if t <= 0.0 {
                        actor.pose = RoamPose::Idle;
                        actor.emote = RoamEmote::None;
                        Behavior::Idle {
                            timer: self.range(1.0, 2.0),
                        }
                    } else {
                        Behavior::Flee { vx, vy, timer: t }
                    }
                }
                Behavior::Peck { item_id, timer } => {
                    let still_there = self.items.iter().any(|it| it.id == item_id);
                    if !still_there {
                        actor.pose = RoamPose::Idle;
                        actor.emote = RoamEmote::None;
                        Behavior::Idle {
                            timer: self.range(1.0, 2.0),
                        }
                    } else {
                        actor.pose = RoamPose::Peck;
                        actor.emote = RoamEmote::Crumb;
                        let t = timer - dt;
                        if t <= 0.0 {
                            consumed.push(item_id);
                            actor.pose = RoamPose::Hop;
                            actor.emote = RoamEmote::Heart;
                            Behavior::Happy {
                                timer: 0.7,
                                music: false,
                            }
                        } else {
                            Behavior::Peck { item_id, timer: t }
                        }
                    }
                }
                Behavior::Happy { timer, music } => {
                    actor.pose = RoamPose::Hop;
                    actor.emote = if music {
                        RoamEmote::Music
                    } else {
                        RoamEmote::Heart
                    };
                    let t = timer - dt;
                    if t <= 0.0 {
                        actor.pose = RoamPose::Idle;
                        actor.emote = RoamEmote::None;
                        Behavior::Idle {
                            timer: self.range(1.5, 3.0),
                        }
                    } else {
                        Behavior::Happy { timer: t, music }
                    }
                }
            };
            actor.behavior = next_behavior;
            self.chickens.insert(*id, actor);
        }

        // Apply item consumptions & toy kicks.
        for item_id in consumed {
            if let Some(item) = self.items.iter_mut().find(|it| it.id == item_id) {
                item.charges = item.charges.saturating_sub(1);
            }
        }
        self.items
            .retain(|it| it.kind == RoamItemKind::Toy || it.charges > 0);
        for (item_id, vx, vy) in kicks {
            if let Some(item) = self.items.iter_mut().find(|it| it.id == item_id) {
                item.vx = vx;
                item.vy = vy;
            }
        }

        // 4. Soft separation between nearby chickens & clamp to playfield.
        let coords: Vec<(SessionId, f32, f32)> = self
            .chickens
            .values()
            .map(|c| (c.session_id, c.x, c.y))
            .collect();
        for (i, &(id, x, y)) in coords.iter().enumerate() {
            let mut px = 0.0;
            let mut py = 0.0;
            for (j, &(_, ox, oy)) in coords.iter().enumerate() {
                if i == j {
                    continue;
                }
                let dx = x - ox;
                let dy = y - oy;
                let dist = dx.hypot(dy);
                if dist < SEPARATION_DIST {
                    let push =
                        ((SEPARATION_DIST - dist) / SEPARATION_DIST) * SEPARATION_STRENGTH * dt;
                    if dist > 1.0 {
                        px += (dx / dist) * push;
                        py += (dy / dist) * push;
                    } else {
                        let sign = if i < j { -1.0 } else { 1.0 };
                        px += sign * push;
                    }
                }
            }
            if let Some(c) = self.chickens.get_mut(&id) {
                let (cx, cy) = clamp_pos(c.x + px, c.y + py);
                c.x = cx;
                c.y = cy;
            }
        }
    }

    /// Snapshot of the current room state (sorted by `session_id` for deterministic output).
    #[must_use]
    pub fn snapshot(&self) -> RoamSnapshot {
        RoamSnapshot {
            tick: self.tick,
            chickens: self
                .chickens
                .values()
                .map(|c| RoamChicken {
                    session_id: c.session_id,
                    x: c.x.round().clamp(0.0, f32::from(ROAM_SCALE)) as u16,
                    y: c.y.round().clamp(0.0, f32::from(ROAM_SCALE)) as u16,
                    facing_left: c.facing_left,
                    pose: c.pose,
                    emote: c.emote,
                })
                .collect(),
            items: self
                .items
                .iter()
                .map(|it| RoamItem {
                    id: it.id,
                    kind: it.kind,
                    x: it.x.round().clamp(0.0, f32::from(ROAM_SCALE)) as u16,
                    y: it.y.round().clamp(0.0, f32::from(ROAM_SCALE)) as u16,
                    charges: it.charges,
                })
                .collect(),
        }
    }

    fn place_item(&mut self, kind: RoamItemKind, x: u16, y: u16) {
        if self.items.len() >= MAX_ROAM_ITEMS {
            self.items.remove(0);
        }
        let (cx, cy) = clamp_pos(f32::from(x), f32::from(y));
        let (charges, ttl, vx, vy) = match kind {
            RoamItemKind::Seeds => (4, 45.0, 0.0, 0.0),
            RoamItemKind::Treat => (1, 30.0, 0.0, 0.0),
            RoamItemKind::Water => (6, 60.0, 0.0, 0.0),
            RoamItemKind::Toy => {
                let angle = self.range(0.0, std::f32::consts::TAU);
                let speed = self.range(250.0, 550.0);
                (0, 45.0, angle.cos() * speed, angle.sin() * speed)
            }
        };
        let id = self.next_item_id;
        self.next_item_id = self.next_item_id.wrapping_add(1).max(1);
        self.items.push(Item {
            id,
            kind,
            x: cx,
            y: cy,
            vx,
            vy,
            charges,
            ttl,
        });
    }

    fn spawn_pos(&mut self) -> (f32, f32) {
        let mut best = (
            self.range(MIN_X + 600.0, MAX_X - 600.0),
            self.range(5000.0, 9000.0),
        );
        let mut best_min_dist = -1.0;
        for _ in 0..8 {
            let cand = (
                self.range(MIN_X + 600.0, MAX_X - 600.0),
                self.range(5000.0, 9000.0),
            );
            let min_dist = self
                .chickens
                .values()
                .map(|c| (c.x - cand.0).hypot(c.y - cand.1))
                .fold(f32::MAX, f32::min);
            if min_dist > best_min_dist {
                best_min_dist = min_dist;
                best = cand;
            }
        }
        best
    }

    fn random_point(&mut self) -> (f32, f32) {
        (self.range(MIN_X, MAX_X), self.range(MIN_Y, MAX_Y))
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        let t = (self.rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
        lo + (hi - lo) * t
    }

    fn nearest_cursor(&self, x: f32, y: f32) -> Option<(Cursor, f32)> {
        self.cursors
            .values()
            .map(|&cur| (cur, (cur.x - x).hypot(cur.y - y)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn best_item(&self, x: f32, y: f32) -> Option<&Item> {
        let priority = |kind: RoamItemKind| -> u8 {
            match kind {
                RoamItemKind::Treat => 3,
                RoamItemKind::Seeds => 2,
                RoamItemKind::Water => 1,
                RoamItemKind::Toy => 0,
            }
        };
        self.items.iter().max_by(|a, b| {
            priority(a.kind).cmp(&priority(b.kind)).then_with(|| {
                let da = (a.x - x).hypot(a.y - y);
                let db = (b.x - x).hypot(b.y - y);
                db.total_cmp(&da)
            })
        })
    }
}

fn clamp_pos(x: f32, y: f32) -> (f32, f32) {
    (x.clamp(MIN_X, MAX_X), y.clamp(MIN_Y, MAX_Y))
}

fn move_toward(actor: &mut Actor, tx: f32, ty: f32, max_step: f32) {
    let dx = tx - actor.x;
    let dy = ty - actor.y;
    let dist = dx.hypot(dy);
    if dist < 1.0 {
        return;
    }
    actor.facing_left = dx < 0.0;
    let step = dist.min(max_step);
    actor.x += (dx / dist) * step;
    actor.y += (dy / dist) * step;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_attract_and_are_consumed() {
        let mut world = RoamWorld::new(42);
        world.sync_chickens(&[(1, false)]);
        world.apply_action(
            1,
            RoamAction::Place {
                kind: RoamItemKind::Seeds,
                x: 5000,
                y: 7000,
            },
        );
        assert_eq!(world.snapshot().items.len(), 1);
        let mut saw_peck = false;
        for _ in 0..250 {
            world.step(0.2);
            let snap = world.snapshot();
            if snap.chickens[0].pose == RoamPose::Peck {
                saw_peck = true;
            }
            if snap.items.is_empty() {
                break;
            }
        }
        assert!(saw_peck, "chicken should peck at the placed seeds");
        assert!(
            world.snapshot().items.is_empty(),
            "seeds should be consumed after 4 pecks"
        );
    }

    #[test]
    fn treat_takes_priority_over_seeds() {
        let mut world = RoamWorld::new(7);
        world.sync_chickens(&[(1, false)]);
        let c = world.snapshot().chickens[0];
        let far_x = if c.x > 5000 { 1200 } else { 8800 };
        let near_x = if c.x > 5000 { c.x - 900 } else { c.x + 900 };
        world.apply_action(
            1,
            RoamAction::Place {
                kind: RoamItemKind::Seeds,
                x: near_x,
                y: c.y,
            },
        );
        world.apply_action(
            1,
            RoamAction::Place {
                kind: RoamItemKind::Treat,
                x: far_x,
                y: c.y,
            },
        );
        world.step(0.2);
        let moved = world.snapshot().chickens[0];
        let toward_treat =
            (moved.x as i32 - far_x as i32).abs() < (c.x as i32 - far_x as i32).abs();
        assert!(
            toward_treat,
            "chicken should prioritize treat over closer seeds"
        );
    }

    #[test]
    fn toy_is_kicked_and_bounces_in_bounds() {
        let mut world = RoamWorld::new(99);
        world.sync_chickens(&[(1, false)]);
        let c = world.snapshot().chickens[0];
        world.apply_action(
            1,
            RoamAction::Place {
                kind: RoamItemKind::Toy,
                x: c.x.saturating_add(100),
                y: c.y,
            },
        );
        let mut saw_music = false;
        let mut max_speed = 0.0_f32;
        for _ in 0..40 {
            world.step(0.2);
            let snap = world.snapshot();
            if snap.chickens[0].emote == RoamEmote::Music {
                saw_music = true;
            }
            if let Some(toy) = world.items.first() {
                assert!(toy.x >= MIN_X && toy.x <= MAX_X);
                assert!(toy.y >= MIN_Y && toy.y <= MAX_Y);
                max_speed = max_speed.max(toy.vx.hypot(toy.vy));
            }
        }
        assert!(saw_music, "chicken should play with toy and emote music");
        assert!(max_speed > 1000.0, "toy should gain kick velocity");
    }

    #[test]
    fn fast_cursor_startles_and_gentle_cursor_draws_curiosity() {
        let mut world = RoamWorld::new(11);
        world.sync_chickens(&[(1, false)]);
        let c = world.snapshot().chickens[0];
        // Gentle cursor ~900 units away -> Question emote
        let gentle_x = if c.x > 5000 { c.x - 900 } else { c.x + 900 };
        world.set_cursor(1, Some((gentle_x, c.y)));
        world.step(0.2);
        assert_eq!(world.snapshot().chickens[0].emote, RoamEmote::Question);

        // Fast jump close to chicken -> Exclaim & Hop (startled)
        world.set_cursor(1, Some((c.x.saturating_add(50), c.y)));
        world.step(0.2);
        let after = world.snapshot().chickens[0];
        assert_eq!(after.pose, RoamPose::Hop);
        assert_eq!(after.emote, RoamEmote::Exclaim);
    }

    #[test]
    fn actions_call_scatter_pet_clear_and_item_eviction() {
        let mut world = RoamWorld::new(123);
        world.sync_chickens(&[(1, false), (2, true)]);
        world.apply_action(1, RoamAction::Call { x: 5000, y: 5000 });
        for _ in 0..3 {
            world.step(0.2);
        }
        assert!(
            world
                .snapshot()
                .chickens
                .iter()
                .all(|c| c.emote == RoamEmote::Exclaim || c.emote == RoamEmote::Heart)
        );

        world.apply_action(1, RoamAction::Pet { target: 2 });
        let snap = world.snapshot();
        let c2 = snap.chickens.iter().find(|c| c.session_id == 2).unwrap();
        assert_eq!(c2.pose, RoamPose::Hop);
        assert_eq!(c2.emote, RoamEmote::Heart);

        world.apply_action(1, RoamAction::Scatter { x: c2.x, y: c2.y });
        let snap = world.snapshot();
        let c2 = snap.chickens.iter().find(|c| c.session_id == 2).unwrap();
        assert_eq!(c2.emote, RoamEmote::Exclaim);

        for i in 0..(MAX_ROAM_ITEMS + 5) {
            world.apply_action(
                1,
                RoamAction::Place {
                    kind: RoamItemKind::Seeds,
                    x: 1000 + (i as u16) * 200,
                    y: 5000,
                },
            );
        }
        let items = world.snapshot().items;
        assert_eq!(items.len(), MAX_ROAM_ITEMS);
        assert_eq!(items[0].id, 6);

        world.apply_action(1, RoamAction::ClearItems);
        assert!(world.snapshot().items.is_empty());
    }

    #[test]
    fn simulation_is_deterministic() {
        let run = || {
            let mut w = RoamWorld::new(2026);
            w.sync_chickens(&[(1, false), (2, false), (3, true)]);
            w.apply_action(
                1,
                RoamAction::Place {
                    kind: RoamItemKind::Seeds,
                    x: 4000,
                    y: 6000,
                },
            );
            w.set_cursor(2, Some((6000, 7000)));
            for _ in 0..30 {
                w.step(0.2);
            }
            w.snapshot()
        };
        assert_eq!(run(), run());
    }
}
