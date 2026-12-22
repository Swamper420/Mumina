//! Channel-synced simulation of the chickens that keep people company in the main window.
//!
//! Pure, deterministic simulation (no I/O, no `tokio`). Chickens share one ledge: they mostly
//! stand or sleep, and now and then take a short slow stroll. Only an explicit [`RoamAction`]
//! makes one do more. Positions are normalized to `0..=ROAM_SCALE`; only `x` varies, `y` is
//! always [`LEDGE_Y`] (older clients draw it as a height in the window).

use std::collections::{BTreeMap, HashSet};

use mumina_protocol::SessionId;
use mumina_protocol::coop::{
    MAX_ROAM_ITEMS, ROAM_SCALE, RoamAction, RoamChicken, RoamEmote, RoamItem, RoamItemKind,
    RoamPose, RoamSnapshot,
};

use crate::rng::Rng;

pub const MIN_X: f32 = 400.0;
pub const MAX_X: f32 = 9600.0;
/// Where the ledge is in windows that still draw chickens all over: just above the composer.
pub const LEDGE_Y: u16 = 8200;

const STROLL_SPEED: f32 = 350.0;
/// Distance of a stroll taken on a whim.
const STROLL: (f32, f32) = (600.0, 1800.0);
const IDLE_SECS: (f32, f32) = (90.0, 240.0);
const SLEEP_SECS: (f32, f32) = (120.0, 420.0);
/// Chickens don't choose to stand closer together than this.
const ELBOW_ROOM: f32 = 900.0;
const CALL_SPACING: f32 = 700.0;
const SCATTER_DIST: f32 = 3500.0;
const PECK_DIST: f32 = 320.0;
const PECK_SECS: f32 = 1.0;
const HAPPY_SECS: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Behavior {
    Idle {
        timer: f32,
    },
    Sleep {
        timer: f32,
    },
    Stroll {
        to: f32,
    },
    /// Walking to an item, then pecking at it until it is gone.
    Eat {
        item: u32,
        timer: f32,
    },
    Happy {
        timer: f32,
    },
}

#[derive(Clone, Debug)]
struct Actor {
    is_egg: bool,
    x: f32,
    facing_left: bool,
    pose: RoamPose,
    emote: RoamEmote,
    behavior: Behavior,
}

impl Actor {
    fn act(&mut self, behavior: Behavior) {
        (self.pose, self.emote) = match behavior {
            Behavior::Idle { .. } => (RoamPose::Idle, RoamEmote::None),
            Behavior::Sleep { .. } => (RoamPose::Sleep, RoamEmote::Zzz),
            Behavior::Stroll { .. } | Behavior::Eat { .. } => (RoamPose::Walk, RoamEmote::None),
            Behavior::Happy { .. } => (RoamPose::Hop, RoamEmote::Heart),
        };
        self.behavior = behavior;
    }

    /// Take a step; true once there.
    fn walk(&mut self, to: f32, dt: f32) -> bool {
        let left = to - self.x;
        let step = STROLL_SPEED * dt;
        if left.abs() <= step {
            self.x = to;
            return true;
        }
        self.facing_left = left < 0.0;
        self.x += step.copysign(left);
        false
    }
}

#[derive(Clone, Debug)]
struct Item {
    id: u32,
    kind: RoamItemKind,
    x: f32,
    charges: u8,
    ttl: f32,
}

/// Deterministic roaming world shared by everyone in a single channel.
#[derive(Clone, Debug)]
pub struct RoamWorld {
    rng: Rng,
    next_item_id: u32,
    chickens: BTreeMap<SessionId, Actor>,
    items: Vec<Item>,
    /// What [`Self::take_update`] last returned.
    told: RoamSnapshot,
}

impl RoamWorld {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            next_item_id: 1,
            chickens: BTreeMap::new(),
            items: Vec::new(),
            told: RoamSnapshot::default(),
        }
    }

    /// Synchronize the roster of chickens in this room.
    /// Existing chickens keep their position and behavior (with `is_egg` updated).
    /// Departed sessions are removed, and newly joined chickens find a free spot.
    pub fn sync_chickens(&mut self, members: &[(SessionId, bool)]) {
        let present: HashSet<SessionId> = members.iter().map(|&(id, _)| id).collect();
        self.chickens.retain(|id, _| present.contains(id));
        for &(session_id, is_egg) in members {
            if let Some(actor) = self.chickens.get_mut(&session_id) {
                actor.is_egg = is_egg;
                continue;
            }
            let x = self.spawn_x();
            let facing_left = self.rng.below(2) == 1;
            let timer = self.range(IDLE_SECS);
            self.chickens.insert(
                session_id,
                Actor {
                    is_egg,
                    x,
                    facing_left,
                    pose: RoamPose::Idle,
                    emote: RoamEmote::None,
                    behavior: Behavior::Idle { timer },
                },
            );
        }
    }

    /// Apply a user action (`Place`, `Call`, `Scatter`, `Pet`, `ClearItems`).
    pub fn apply_action(&mut self, action: RoamAction) {
        match action {
            RoamAction::Place { kind, x, .. } => self.place_item(kind, clamp_x(f32::from(x))),
            RoamAction::Call { x, .. } => {
                let x = clamp_x(f32::from(x));
                let middle = (self.chickens.len().max(1) - 1) as f32 / 2.0;
                for (i, c) in self.chickens.values_mut().enumerate() {
                    let to = clamp_x(x + (i as f32 - middle) * CALL_SPACING);
                    c.act(Behavior::Stroll { to });
                }
            }
            RoamAction::Scatter { x, .. } => {
                let x = f32::from(x);
                for c in self.chickens.values_mut() {
                    if (c.x - x).abs() <= SCATTER_DIST {
                        let away = STROLL.1.copysign(c.x - x);
                        c.act(Behavior::Stroll {
                            to: clamp_x(c.x + away),
                        });
                    }
                }
            }
            RoamAction::Pet { target } => {
                if let Some(c) = self.chickens.get_mut(&target) {
                    c.act(Behavior::Happy { timer: HAPPY_SECS });
                }
            }
            RoamAction::ClearItems => self.items.clear(),
        }
    }

    /// Advance the simulation by `dt_secs` seconds.
    pub fn step(&mut self, dt_secs: f32) {
        let dt = dt_secs.clamp(0.0, 1.0);
        for item in &mut self.items {
            item.ttl -= dt;
        }
        self.items.retain(|it| it.ttl > 0.0);
        let ids: Vec<SessionId> = self.chickens.keys().copied().collect();
        for id in ids {
            let Some(mut actor) = self.chickens.remove(&id) else {
                continue;
            };
            self.step_actor(&mut actor, dt);
            self.chickens.insert(id, actor);
        }
    }

    /// `actor` is out of `self.chickens` meanwhile, so `self.chickens` are the others.
    fn step_actor(&mut self, actor: &mut Actor, dt: f32) {
        match actor.behavior {
            Behavior::Idle { timer } if timer > dt => {
                actor.behavior = Behavior::Idle { timer: timer - dt };
            }
            Behavior::Idle { .. } => {
                let next = if actor.is_egg {
                    self.idle()
                } else if self.rng.below(2) == 0 {
                    Behavior::Sleep {
                        timer: self.range(SLEEP_SECS),
                    }
                } else {
                    self.stroll_from(actor.x)
                };
                actor.act(next);
            }
            Behavior::Sleep { timer } if timer > dt => {
                actor.behavior = Behavior::Sleep { timer: timer - dt };
            }
            Behavior::Happy { timer } if timer > dt => {
                actor.behavior = Behavior::Happy { timer: timer - dt };
            }
            Behavior::Sleep { .. } | Behavior::Happy { .. } => actor.act(self.idle()),
            Behavior::Stroll { to } => {
                if actor.walk(to, dt) {
                    actor.act(self.idle());
                }
            }
            Behavior::Eat { item, timer } => self.eat(actor, item, timer, dt),
        }
    }

    fn eat(&mut self, actor: &mut Actor, id: u32, timer: f32, dt: f32) {
        let Some(at) = self.items.iter().position(|it| it.id == id) else {
            actor.act(self.idle());
            return;
        };
        let x = self.items[at].x;
        if (x - actor.x).abs() > PECK_DIST {
            actor.walk(x, dt);
            return;
        }
        actor.facing_left = x < actor.x;
        (actor.pose, actor.emote) = (RoamPose::Peck, RoamEmote::Crumb);
        if timer > dt {
            actor.behavior = Behavior::Eat {
                item: id,
                timer: timer - dt,
            };
            return;
        }
        self.items[at].charges -= 1;
        if self.items[at].charges == 0 {
            self.items.remove(at);
            actor.act(Behavior::Happy { timer: HAPPY_SECS });
        } else {
            actor.behavior = Behavior::Eat {
                item: id,
                timer: PECK_SECS,
            };
        }
    }

    /// Snapshot of the current room state (sorted by `session_id` for deterministic output).
    #[must_use]
    pub fn snapshot(&self) -> RoamSnapshot {
        RoamSnapshot {
            tick: self.told.tick,
            chickens: self
                .chickens
                .iter()
                .map(|(&session_id, c)| RoamChicken {
                    session_id,
                    x: to_wire(c.x),
                    y: LEDGE_Y,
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
                    x: to_wire(it.x),
                    y: LEDGE_Y,
                    charges: it.charges,
                })
                .collect(),
        }
    }

    /// The new state, if anything visible changed since the last call.
    pub fn take_update(&mut self) -> Option<RoamSnapshot> {
        let mut now = self.snapshot();
        if now == self.told {
            return None;
        }
        now.tick = now.tick.wrapping_add(1);
        self.told = now.clone();
        Some(now)
    }

    /// Put an item down. The nearest chicken comes to eat it; toys just lie there.
    fn place_item(&mut self, kind: RoamItemKind, x: f32) {
        if self.items.len() >= MAX_ROAM_ITEMS {
            self.items.remove(0);
        }
        let (charges, ttl) = match kind {
            RoamItemKind::Seeds => (4, 45.0),
            RoamItemKind::Treat => (1, 30.0),
            RoamItemKind::Water => (6, 60.0),
            RoamItemKind::Toy => (0, 45.0),
        };
        let id = self.next_item_id;
        self.next_item_id = self.next_item_id.wrapping_add(1).max(1);
        self.items.push(Item {
            id,
            kind,
            x,
            charges,
            ttl,
        });
        if charges > 0
            && let Some(c) = self
                .chickens
                .values_mut()
                .filter(|c| !c.is_egg && !matches!(c.behavior, Behavior::Eat { .. }))
                .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
        {
            c.act(Behavior::Eat {
                item: id,
                timer: PECK_SECS,
            });
        }
    }

    fn idle(&mut self) -> Behavior {
        Behavior::Idle {
            timer: self.range(IDLE_SECS),
        }
    }

    /// A short stroll to a free spot, or more standing around when it is crowded.
    fn stroll_from(&mut self, x: f32) -> Behavior {
        for _ in 0..6 {
            let dist = self.range(STROLL);
            let to = x + if self.rng.below(2) == 0 { dist } else { -dist };
            if (MIN_X..=MAX_X).contains(&to) && self.nearest(to) >= ELBOW_ROOM {
                return Behavior::Stroll { to };
            }
        }
        self.idle()
    }

    /// The roomiest of a few random spots.
    fn spawn_x(&mut self) -> f32 {
        let mut best = (0.0, -1.0);
        for _ in 0..8 {
            let x = self.range((MIN_X, MAX_X));
            let room = self.nearest(x);
            if room > best.1 {
                best = (x, room);
            }
        }
        best.0
    }

    /// Distance from `x` to the nearest chicken.
    fn nearest(&self, x: f32) -> f32 {
        self.chickens
            .values()
            .map(|c| (c.x - x).abs())
            .fold(f32::MAX, f32::min)
    }

    fn range(&mut self, (lo, hi): (f32, f32)) -> f32 {
        let t = (self.rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
        lo + (hi - lo) * t
    }
}

fn clamp_x(x: f32) -> f32 {
    x.clamp(MIN_X, MAX_X)
}

fn to_wire(x: f32) -> u16 {
    x.round().clamp(0.0, f32::from(ROAM_SCALE)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.2;

    fn place(kind: RoamItemKind, x: u16) -> RoamAction {
        RoamAction::Place { kind, x, y: 1000 }
    }

    fn chicken(world: &RoamWorld, id: SessionId) -> RoamChicken {
        let snap = world.snapshot();
        *snap.chickens.iter().find(|c| c.session_id == id).unwrap()
    }

    #[test]
    fn left_alone_chickens_mostly_stand_or_sleep() {
        let mut world = RoamWorld::new(5);
        world.sync_chickens(&[(1, false), (2, false), (3, false), (4, true)]);
        world.take_update();
        let egg = chicken(&world, 4);
        let (mut updates, mut slept) = (0, false);
        let steps = 5 * 3600;
        for _ in 0..steps {
            let before = world.snapshot();
            world.step(DT);
            let Some(now) = world.take_update() else {
                continue;
            };
            updates += 1;
            for (was, is) in before.chickens.iter().zip(&now.chickens) {
                assert!(matches!(
                    is.pose,
                    RoamPose::Idle | RoamPose::Walk | RoamPose::Sleep
                ));
                assert!(matches!(is.emote, RoamEmote::None | RoamEmote::Zzz));
                assert!(is.x.abs_diff(was.x) <= (STROLL_SPEED * DT) as u16 + 1);
                assert_eq!(is.y, LEDGE_Y);
                slept |= is.pose == RoamPose::Sleep;
            }
        }
        assert!(slept);
        assert!(updates > 0, "they do stroll now and then");
        assert!(updates * 10 < steps, "{updates} updates in {steps} steps");
        assert_eq!(chicken(&world, 4), egg, "eggs don't walk");
    }

    #[test]
    fn updates_are_only_reported_when_something_changed() {
        let mut world = RoamWorld::new(3);
        assert_eq!(world.take_update(), None);
        world.sync_chickens(&[(1, false)]);
        let first = world.take_update().expect("a chicken arrived");
        assert_eq!(first, world.snapshot());
        for _ in 0..100 {
            world.step(DT);
            assert_eq!(world.take_update(), None, "just standing there");
        }
        world.apply_action(RoamAction::Pet { target: 1 });
        let petted = world.take_update().expect("petted");
        assert!(petted.tick > first.tick);
    }

    #[test]
    fn the_nearest_chicken_eats_the_seeds() {
        let mut world = RoamWorld::new(42);
        world.sync_chickens(&[(1, false), (2, false)]);
        let (one, two) = (chicken(&world, 1), chicken(&world, 2));
        let away = if one.x > two.x { 800 } else { -800 };
        world.apply_action(place(
            RoamItemKind::Seeds,
            one.x.saturating_add_signed(away),
        ));
        assert_eq!(world.snapshot().items.len(), 1);
        let mut saw_peck = false;
        for _ in 0..100 {
            world.step(DT);
            saw_peck |= chicken(&world, 1).pose == RoamPose::Peck;
            assert_eq!(chicken(&world, 2), two, "the other one doesn't care");
            if world.items.is_empty() {
                break;
            }
        }
        assert!(saw_peck);
        assert!(world.items.is_empty(), "gone after four pecks");
        assert_eq!(chicken(&world, 1).emote, RoamEmote::Heart);
    }

    #[test]
    fn toys_lie_still_and_disappear() {
        let mut world = RoamWorld::new(99);
        world.sync_chickens(&[(1, false)]);
        let before = chicken(&world, 1);
        world.apply_action(place(RoamItemKind::Toy, before.x));
        world.take_update();
        for _ in 0..200 {
            world.step(DT);
            assert_eq!(world.take_update(), None);
        }
        for _ in 0..30 {
            world.step(DT);
        }
        assert!(world.items.is_empty());
        assert_eq!(chicken(&world, 1), before);
    }

    #[test]
    fn calls_and_shoos_are_walked_calmly() {
        let mut world = RoamWorld::new(123);
        world.sync_chickens(&[(1, false), (2, false)]);
        world.apply_action(RoamAction::Call { x: 5000, y: 0 });
        for _ in 0..200 {
            world.step(DT);
        }
        assert_eq!(chicken(&world, 1).x, 4650);
        assert_eq!(chicken(&world, 2).x, 5350);
        world.apply_action(RoamAction::Scatter { x: 5000, y: 0 });
        assert_eq!(chicken(&world, 1).pose, RoamPose::Walk);
        for _ in 0..200 {
            world.step(DT);
        }
        assert_eq!(chicken(&world, 1).x, 4650 - STROLL.1 as u16);
        assert_eq!(chicken(&world, 2).x, 5350 + STROLL.1 as u16);
    }

    #[test]
    fn items_are_capped_and_cleared() {
        let mut world = RoamWorld::new(1);
        for i in 0..(MAX_ROAM_ITEMS + 5) {
            world.apply_action(place(RoamItemKind::Water, 1000 + (i as u16) * 200));
        }
        let items = world.snapshot().items;
        assert_eq!(items.len(), MAX_ROAM_ITEMS);
        assert_eq!(items[0].id, 6);
        world.apply_action(RoamAction::ClearItems);
        assert!(world.snapshot().items.is_empty());
    }

    #[test]
    fn simulation_is_deterministic() {
        let run = || {
            let mut w = RoamWorld::new(2026);
            w.sync_chickens(&[(1, false), (2, false), (3, true)]);
            w.apply_action(place(RoamItemKind::Seeds, 4000));
            for _ in 0..3000 {
                w.step(DT);
            }
            w.snapshot()
        };
        assert_eq!(run(), run());
    }
}
