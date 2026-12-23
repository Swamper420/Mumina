//! Smoke and sparks from badly damaged cars: a small fixed pool of puffs, so sixteen wrecks
//! cost no more than one.
use crate::RacePuff;
use mumina_protocol::racing::Damage;
use slint::{Model, VecModel};
use std::rc::Rc;
use std::time::Instant;

const POOL: usize = 40;
/// A side this broken starts to smoke, and one this broken drags metal on the ground.
const SMOKES: u8 = 55;
const SPARKS: u8 = 75;

/// A car on the board, in projected metres.
pub(super) struct Source {
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub speed: f32,
    pub damage: Damage,
}

#[derive(Clone, Copy, Default)]
struct Puff {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    spark: bool,
    dark: bool,
}

pub(super) struct Smoke {
    pub(super) model: Rc<VecModel<RacePuff>>,
    puffs: [Puff; POOL],
    next: usize,
    last: Option<Instant>,
    seed: u32,
}

impl Default for Smoke {
    fn default() -> Self {
        Self {
            model: Rc::default(),
            puffs: [Puff::default(); POOL],
            next: 0,
            last: None,
            seed: 0x9e37_79b9,
        }
    }
}

impl Smoke {
    /// 0–1.
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    pub(super) fn clear(&mut self) {
        if self.model.row_count() > 0 {
            *self = Self {
                model: self.model.clone(),
                ..Self::default()
            };
            self.model.clear();
        }
        self.last = None;
    }

    pub(super) fn update(&mut self, now: Instant, cars: impl Iterator<Item = Source>) {
        let last = self.last.replace(now).unwrap_or(now);
        let dt = now.saturating_duration_since(last).as_secs_f32().min(0.1);
        for c in cars {
            self.emit(&c, dt);
        }
        if self.model.row_count() == 0 {
            if self.puffs.iter().all(|p| p.life == 0.) {
                return;
            }
            // The rows stay for the rest of the race; making and dropping them costs more.
            self.model.extend(vec![RacePuff::default(); POOL]);
        }
        for (i, p) in self.puffs.iter_mut().enumerate() {
            if p.life == 0. {
                continue;
            }
            p.age += dt;
            if p.age >= p.life {
                *p = Puff::default();
                self.model.set_row_data(i, RacePuff::default());
                continue;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            let left = 1. - p.age / p.life;
            self.model.set_row_data(
                i,
                RacePuff {
                    x: p.x,
                    y: p.y,
                    size: if p.spark { 0.35 } else { 3.2 - 2.3 * left },
                    alpha: if p.spark { left } else { 0.5 * left },
                    spark: p.spark,
                    dark: p.dark,
                },
            );
        }
    }

    fn emit(&mut self, c: &Source, dt: f32) {
        let worst = c.damage.worst();
        if worst < SMOKES {
            return;
        }
        let heat = f32::from(worst - SMOKES) / f32::from(100 - SMOKES);
        let (sin, cos) = c.heading.sin_cos();
        // Out of the most broken side, in metres ahead and to the right of the middle.
        let d = c.damage;
        let (along, across) = if worst == d.front {
            (2.1, 0.)
        } else if worst == d.rear {
            (-2.2, 0.)
        } else if worst == d.left {
            (0.2, -1.2)
        } else {
            (0.2, 1.2)
        };
        let spot = |along: f32, across: f32| {
            (
                c.x + along * cos - across * sin,
                c.y + along * sin + across * cos,
            )
        };
        if self.random() < (4. + 9. * heat) * dt {
            let (x, y) = spot(along, across + self.random() - 0.5);
            let puff = Puff {
                x,
                y,
                vx: c.speed * 0.12 * cos + self.random() - 0.5,
                vy: c.speed * 0.12 * sin - 1.6,
                age: 0.,
                life: 0.8 + 0.5 * self.random(),
                spark: false,
                dark: heat > 0.5,
            };
            self.push(puff);
        }
        if worst >= SPARKS && c.speed > 15. && self.random() < 7. * dt {
            let (x, y) = spot(along, across);
            for _ in 0..2 {
                let (a, b) = (self.random() - 0.5, self.random() - 0.5);
                self.push(Puff {
                    x,
                    y,
                    vx: c.speed * 0.45 * cos + a * 14.,
                    vy: c.speed * 0.45 * sin + b * 14.,
                    age: 0.,
                    life: 0.22 + 0.15 * a.abs(),
                    spark: true,
                    dark: false,
                });
            }
        }
    }

    fn push(&mut self, puff: Puff) {
        self.puffs[self.next] = puff;
        self.next = (self.next + 1) % POOL;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn run(smoke: &mut Smoke, from: Instant, frames: u32, cars: usize, front: u8) -> Instant {
        let step = Duration::from_millis(16);
        for i in 1..=frames {
            let grid = (0..cars).map(|n| Source {
                x: 10. * n as f32,
                y: 50.,
                heading: 0.,
                speed: 60.,
                damage: Damage {
                    front,
                    ..Damage::default()
                },
            });
            smoke.update(from + step * i, grid);
        }
        from + step * frames
    }

    #[test]
    fn only_wrecks_smoke_and_the_pool_is_bounded() {
        let mut smoke = Smoke::default();
        let now = run(&mut smoke, Instant::now(), 120, 16, SMOKES - 1);
        assert_eq!(smoke.model.row_count(), 0, "scratches don't smoke");
        let now = run(&mut smoke, now, 200, 16, 100);
        let lit = |s: &Smoke| s.model.iter().filter(|p| p.alpha > 0.).count();
        assert_eq!(smoke.model.row_count(), POOL);
        assert!(lit(&smoke) > POOL / 2);
        assert!(smoke.model.iter().any(|p| p.spark));
        // Repaired: the last puffs drift off and nothing is left on screen.
        run(&mut smoke, now, 120, 16, 0);
        assert_eq!(lit(&smoke), 0);
        smoke.clear();
        assert_eq!(smoke.model.row_count(), 0);
    }
}
