//! Client-side mess left on the roaming overlay: droppings, shed feathers and laid eggs.
//!
//! Pure and deterministic (no Slint): [`MessBoard`] stores what is on screen, animates it as a
//! function of time (fresh droppings settle, feathers drift down, eggs crack), grows flies on old
//! droppings, scrubs it away under cursor swipes, and queues [`MessEvent`]s for sound hooks.
//! What appears when is decided by `roam_mess_spawn`.

use std::f32::consts::PI;
use std::time::{Duration, Instant};

use super::roam_swipe::{SwipeLine, segment_point_dist};

/// Maximum droppings (all dropping kinds) on screen at once.
pub const MAX_DROPPINGS: usize = 80;
/// Maximum shed feathers on screen at once.
pub const MAX_FEATHERS: usize = 40;
/// Maximum laid eggs on screen at once.
pub const MAX_EGGS: usize = 6;
/// Maximum flies buzzing at once (bounds per-frame work).
pub const MAX_FLIES: usize = 16;
/// Undrained events beyond this are dropped oldest-first.
const MAX_EVENTS: usize = 128;
/// Seconds a fresh dropping takes to fall, squash and settle.
pub const FRESH_SECS: f32 = 0.9;
/// Age after which a dropping attracts flies.
pub const FLY_AGE: Duration = Duration::from_secs(60);
/// Seconds a shed feather takes to drift down and settle.
pub const FEATHER_FALL_SECS: f32 = 2.8;
/// Pixels above its resting spot a feather starts falling from (roughly the chicken's back).
const FEATHER_START_DY: f32 = -34.0;
/// Seconds a laid egg takes to pop in.
const EGG_POP_IN_SECS: f32 = 0.35;
/// Seconds a popped egg takes to crack open and vanish.
pub const EGG_CRACK_SECS: f32 = 0.45;
/// Remaining opacity below which a scrubbed mess snaps away completely.
const CLEAR_THRESHOLD: f32 = 0.08;

/// Kind of mess; drives art, size, scrub difficulty and flies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MessKind {
    /// Classic swirl splat (3 variants).
    Splat,
    /// Small plop (2 variants).
    Plop,
    /// Big pile (2 variants).
    Pile,
    /// Runny splat (2 variants).
    Runny,
    /// Green "sick" splat.
    Sick,
    /// Swirly soft-serve pile.
    SoftServe,
    /// Little dot from a running chicken (3 variants).
    Dot,
    /// Big burst after eating seeds or a treat.
    Burst,
    /// Shed feather, tinted with the chicken's feather colour (2 variants).
    Feather,
    /// Laid egg, tinted with the chicken's egg style.
    Egg,
}

impl MessKind {
    pub fn is_dropping(self) -> bool {
        !matches!(self, Self::Feather | Self::Egg)
    }

    /// Number of distinct art variants.
    pub fn variants(self) -> u8 {
        match self {
            Self::Splat | Self::Dot => 3,
            Self::Plop | Self::Pile | Self::Runny | Self::Feather => 2,
            Self::Sick | Self::SoftServe | Self::Burst | Self::Egg => 1,
        }
    }

    /// Side of the square sprite in logical pixels (art is drawn 1:1).
    pub fn size_px(self) -> f32 {
        match self {
            Self::Dot => 12.0,
            Self::Feather | Self::Egg => 16.0,
            Self::Splat | Self::Plop | Self::Runny | Self::Sick => 24.0,
            Self::Pile | Self::SoftServe | Self::Burst => 32.0,
        }
    }

    /// Swipe travel (px) inside the hit radius that wipes a full-opacity mess away.
    pub fn scrub_dist_px(self) -> f32 {
        match self {
            Self::Feather => 16.0,
            Self::Dot => 20.0,
            Self::Egg => 1.0,
            Self::Plop => 40.0,
            Self::Splat => 55.0,
            Self::SoftServe | Self::Pile => 80.0,
            Self::Runny | Self::Sick => 95.0,
            Self::Burst => 130.0,
        }
    }

    /// Cursor hit radius in logical pixels around the sprite centre.
    pub fn hit_radius_px(self) -> f32 {
        match self {
            Self::Dot => 12.0,
            Self::Feather | Self::Egg => 15.0,
            Self::Splat | Self::Plop | Self::Runny | Self::Sick => 22.0,
            Self::Pile | Self::SoftServe | Self::Burst => 28.0,
        }
    }

    /// Flies an old dropping of this kind attracts.
    pub fn fly_count(self) -> usize {
        match self {
            Self::Plop | Self::Splat | Self::Runny => 1,
            Self::Pile | Self::SoftServe | Self::Sick | Self::Burst => 2,
            Self::Dot | Self::Feather | Self::Egg => 0,
        }
    }
}

/// What happened since the last [`MessBoard::drain_events`] (for sound effects).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessEvent {
    /// A dropping or feather landed.
    Dropped {
        kind: MessKind,
    },
    /// A dropping or feather was swiped away.
    Cleared {
        kind: MessKind,
    },
    EggLaid,
    /// An egg was clicked, swiped or hosed and is cracking open.
    EggPopped,
    /// "Hose it all off" washed away `count` messes.
    Hosed {
        count: usize,
    },
}

/// A single piece of mess stuck to the overlay.
#[derive(Clone, Debug, PartialEq)]
pub struct Mess {
    pub id: u32,
    pub kind: MessKind,
    pub variant: u8,
    /// Normalized resting position (`0.0..=1.0` of the layer).
    pub x: f32,
    pub y: f32,
    /// `1.0` when fresh, scrubbed down towards `0.0`.
    pub opacity: f32,
    pub born: Instant,
    /// Feather colour `0xRRGGBB` or egg style index; `0` otherwise.
    pub tint: u32,
    /// When an egg was popped (cracking animation running).
    pub popped_at: Option<Instant>,
}

/// Per-frame drawing transform of a [`Mess`], relative to its resting centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visual {
    pub dx: f32,
    pub dy: f32,
    pub sx: f32,
    pub sy: f32,
    /// Degrees.
    pub angle: f32,
    pub opacity: f32,
    /// Art frame (egg crack stage); `0` otherwise.
    pub frame: u8,
}

impl Mess {
    fn age(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.born).as_secs_f32()
    }

    fn seed(&self) -> f32 {
        (self.id.wrapping_mul(2_654_435_761) >> 8) as f32 / (1u32 << 24) as f32 * 2.0 * PI
    }

    /// Whether this mess is still animating by itself at `now`.
    pub fn animating(&self, now: Instant) -> bool {
        let age = self.age(now);
        match self.kind {
            MessKind::Feather => age < FEATHER_FALL_SECS,
            MessKind::Egg => self.popped_at.is_some() || age < EGG_POP_IN_SECS,
            _ => age < FRESH_SECS,
        }
    }

    pub fn has_flies(&self, now: Instant) -> bool {
        self.kind.fly_count() > 0 && now.saturating_duration_since(self.born) >= FLY_AGE
    }

    pub fn visual(&self, now: Instant) -> Visual {
        let age = self.age(now);
        let mut v = Visual {
            dx: 0.0,
            dy: 0.0,
            sx: 1.0,
            sy: 1.0,
            angle: 0.0,
            opacity: self.opacity,
            frame: 0,
        };
        match self.kind {
            MessKind::Feather => {
                let p = (age / FEATHER_FALL_SECS).min(1.0);
                let seed = self.seed();
                let rest = (seed / (2.0 * PI)) * 70.0 - 35.0;
                let sway = (age * 2.4 + seed).sin();
                v.dy = FEATHER_START_DY * (1.0 - p) * (1.0 - p * 0.3);
                v.dx = sway * 11.0 * (1.0 - p);
                v.angle = rest + (age * 2.4 + seed + 0.6).sin() * 40.0 * (1.0 - p);
            }
            MessKind::Egg => {
                if let Some(at) = self.popped_at {
                    let c =
                        (now.saturating_duration_since(at).as_secs_f32() / EGG_CRACK_SECS).min(1.0);
                    v.frame = if c < 0.4 { 1 } else { 2 };
                    v.opacity = 1.0 - c * c;
                    v.dy = -c * 3.0;
                } else if age < EGG_POP_IN_SECS {
                    let p = age / EGG_POP_IN_SECS;
                    let s = 0.6 + 0.4 * p + (p * PI).sin() * 0.15;
                    v.sx = s;
                    v.sy = s;
                }
            }
            _ if age < FRESH_SECS => {
                let p = age / FRESH_SECS;
                if p < 0.35 {
                    // Falling: stretched and above the floor.
                    v.dy = -(1.0 - p / 0.35) * 8.0;
                    v.sx = 0.8;
                    v.sy = 1.2;
                } else {
                    // Landing: damped squash-and-stretch wobble.
                    let q = (p - 0.35) / 0.65;
                    let s = 0.3 * (1.0 - q) * (q * 2.5 * PI).cos();
                    v.sx = 1.0 + s;
                    v.sy = 1.0 - s;
                }
            }
            _ => {
                // Scrubbed messes smear wider and flatter as they fade.
                v.sx = 1.0 + (1.0 - self.opacity) * 0.25;
                v.sy = 0.75 + self.opacity * 0.25;
            }
        }
        v
    }
}

/// One buzzing fly, positioned relative to its dropping's resting centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fly {
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    /// Wing frame (`0` or `1`).
    pub frame: u8,
}

/// How soon the overlay must redraw the mess by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schedule {
    /// Something is falling, settling or cracking: redraw at animation rate.
    Fast,
    /// Only flies are buzzing: redraw at a low rate.
    Slow,
    /// Nothing moves until this instant (the next dropping old enough for flies).
    WakeAt(Instant),
    /// Nothing will change by itself.
    Idle,
}

/// Everything messy currently on the overlay.
#[derive(Default)]
pub struct MessBoard {
    next_id: u32,
    items: Vec<Mess>,
    events: Vec<MessEvent>,
    swipe: SwipeLine,
}

impl MessBoard {
    pub fn items(&self) -> &[Mess] {
        &self.items
    }

    pub fn count(&self, pred: impl Fn(MessKind) -> bool) -> usize {
        self.items.iter().filter(|m| pred(m.kind)).count()
    }

    /// Messes that can still be cleaned (everything except eggs already cracking).
    pub fn cleanable(&self) -> usize {
        self.items.iter().filter(|m| m.popped_at.is_none()).count()
    }

    fn cap_reached(&self, kind: MessKind) -> bool {
        match kind {
            MessKind::Feather => self.count(|k| k == MessKind::Feather) >= MAX_FEATHERS,
            MessKind::Egg => self.count(|k| k == MessKind::Egg) >= MAX_EGGS,
            _ => self.count(MessKind::is_dropping) >= MAX_DROPPINGS,
        }
    }

    /// Add a mess at a normalized position unless its category is full.
    /// Returns the new id.
    pub fn add(
        &mut self,
        kind: MessKind,
        variant: u8,
        (x, y): (f32, f32),
        tint: u32,
        now: Instant,
    ) -> Option<u32> {
        if self.cap_reached(kind) {
            return None;
        }
        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id;
        self.items.push(Mess {
            id,
            kind,
            variant: variant % kind.variants(),
            x: x.clamp(0.02, 0.98),
            y: y.clamp(0.03, 0.98),
            opacity: 1.0,
            born: now,
            tint,
            popped_at: None,
        });
        self.push_event(if kind == MessKind::Egg {
            MessEvent::EggLaid
        } else {
            MessEvent::Dropped { kind }
        });
        Some(id)
    }

    fn push_event(&mut self, e: MessEvent) {
        if self.events.len() >= MAX_EVENTS {
            self.events.remove(0);
        }
        self.events.push(e);
    }

    /// Take everything that happened since the last call.
    pub fn drain_events(&mut self) -> Vec<MessEvent> {
        std::mem::take(&mut self.events)
    }

    /// Pop (crack) an egg by id; `true` if it was an intact egg.
    pub fn pop_egg(&mut self, id: u32, now: Instant) -> bool {
        let Some(m) = self
            .items
            .iter_mut()
            .find(|m| m.id == id && m.kind == MessKind::Egg && m.popped_at.is_none())
        else {
            return false;
        };
        m.popped_at = Some(now);
        self.push_event(MessEvent::EggPopped);
        true
    }

    /// Wash everything off: droppings and feathers vanish, eggs crack.
    /// Returns `true` if anything changed.
    pub fn hose(&mut self, now: Instant) -> bool {
        let before = self.cleanable();
        if before == 0 {
            return false;
        }
        self.items.retain(|m| m.kind == MessKind::Egg);
        let mut popped = 0;
        for m in &mut self.items {
            if m.popped_at.is_none() {
                m.popped_at = Some(now);
                popped += 1;
            }
        }
        for _ in 0..popped {
            self.push_event(MessEvent::EggPopped);
        }
        self.push_event(MessEvent::Hosed { count: before });
        true
    }

    /// Drop finished animations (cracked eggs). Returns `true` if the list changed.
    pub fn advance(&mut self, now: Instant) -> bool {
        let before = self.items.len();
        self.items.retain(|m| {
            m.popped_at
                .is_none_or(|at| now.saturating_duration_since(at).as_secs_f32() < EGG_CRACK_SECS)
        });
        self.items.len() != before
    }

    pub fn clear_swipe_cursor(&mut self) {
        self.swipe.reset();
    }

    /// Process a cursor position in layer logical pixels (`layer_w` × `layer_h`).
    /// Swiping scrubs droppings and feathers (harder messes need more passes) and pops eggs.
    /// Returns `true` if anything changed.
    pub fn on_swipe(
        &mut self,
        cursor_px: Option<(f32, f32)>,
        (layer_w, layer_h): (f32, f32),
        now: Instant,
    ) -> bool {
        let Some((prev, cur, step_len)) = self.swipe.step(cursor_px) else {
            return false;
        };
        if self.items.is_empty() || layer_w <= 1.0 || layer_h <= 1.0 {
            return false;
        }
        let mut changed = false;
        let mut events = Vec::new();
        self.items.retain_mut(|m| {
            if m.popped_at.is_some() {
                return true;
            }
            let v = m.visual(now);
            let centre = (m.x * layer_w + v.dx, m.y * layer_h + v.dy);
            if segment_point_dist(prev, cur, centre) > m.kind.hit_radius_px() {
                return true;
            }
            changed = true;
            if m.kind == MessKind::Egg {
                m.popped_at = Some(now);
                events.push(MessEvent::EggPopped);
                return true;
            }
            m.opacity = (m.opacity - step_len / m.kind.scrub_dist_px()).max(0.0);
            if m.opacity > CLEAR_THRESHOLD {
                true
            } else {
                events.push(MessEvent::Cleared { kind: m.kind });
                false
            }
        });
        for e in events {
            self.push_event(e);
        }
        changed
    }

    /// Positions of buzzing flies at `now` (at most [`MAX_FLIES`]), written into `out`.
    pub fn flies(&self, now: Instant, out: &mut Vec<Fly>) {
        out.clear();
        for m in self.items.iter().filter(|m| m.has_flies(now)) {
            let seed = m.seed();
            let t = m.age(now) % 3600.0;
            // Half-scrubbed messes keep only one fly.
            let n = if m.opacity < 0.5 {
                1
            } else {
                m.kind.fly_count()
            };
            for i in 0..n {
                if out.len() >= MAX_FLIES {
                    return;
                }
                let ph = seed + i as f32 * 2.1;
                let w = 2.3 + i as f32 * 0.7;
                out.push(Fly {
                    x: m.x,
                    y: m.y,
                    dx: (t * w + ph).cos() * (9.0 + 3.0 * i as f32),
                    dy: -10.0 + (t * w * 1.7 + ph).sin() * 5.0,
                    frame: ((t * 18.0) as u32 + i as u32) as u8 % 2,
                });
            }
        }
    }

    /// When the overlay must redraw next without new input.
    pub fn schedule(&self, now: Instant) -> Schedule {
        if self.items.iter().any(|m| m.animating(now)) {
            return Schedule::Fast;
        }
        if self.items.iter().any(|m| m.has_flies(now)) {
            return Schedule::Slow;
        }
        self.items
            .iter()
            .filter(|m| m.kind.fly_count() > 0)
            .map(|m| m.born + FLY_AGE)
            .min()
            .map_or(Schedule::Idle, Schedule::WakeAt)
    }
}

#[cfg(test)]
#[path = "roam_mess_tests.rs"]
mod tests;
