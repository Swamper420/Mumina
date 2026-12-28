//! The smoke and sparks of `mumina-racing` as rows for the race window.
use mumina_games_ui::RacePuff;
pub(super) use mumina_racing::render::smoke::Source;
use mumina_racing::render::smoke::{POOL, Pool};
use slint::{Model, VecModel};
use std::rc::Rc;
use std::time::Instant;

#[derive(Default)]
pub(super) struct Smoke {
    pub(super) model: Rc<VecModel<RacePuff>>,
    pool: Pool,
    last: Option<Instant>,
}

impl Smoke {
    pub(super) fn clear(&mut self) {
        if self.model.row_count() > 0 {
            self.pool = Pool::default();
            self.model.clear();
        }
        self.last = None;
    }

    pub(super) fn update(&mut self, now: Instant, cars: impl Iterator<Item = Source>) {
        let last = self.last.replace(now).unwrap_or(now);
        let dt = now.saturating_duration_since(last).as_secs_f32().min(0.1);
        let model = &self.model;
        self.pool.update(dt, cars, |i, p| {
            if model.row_count() == 0 {
                // The rows stay for the rest of the race; making and dropping them costs more.
                model.extend(vec![RacePuff::default(); POOL]);
            }
            model.set_row_data(
                i,
                RacePuff {
                    x: p.x,
                    y: p.y,
                    size: p.size,
                    alpha: p.alpha,
                    spark: p.spark,
                    dark: p.dark,
                },
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_racing::wire::Damage;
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
    fn rows_appear_with_the_first_puff_and_go_with_the_race() {
        let mut smoke = Smoke::default();
        let now = run(&mut smoke, Instant::now(), 120, 16, 20);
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
