//! The tire marks of `mumina-racing` as image tiles for the race window.
use super::{View, art};
use mumina_games_ui::TrailTile;
use mumina_racing::render::trails::{self, Moment, SIDE};
use slint::{Model, VecModel};
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Trails {
    pub(super) model: Rc<VecModel<TrailTile>>,
    marks: trails::Trails,
}

fn moment(v: &View) -> Moment<'_> {
    Moment {
        track: &v.track,
        state: &v.state,
    }
}

impl Trails {
    pub(super) fn update(&mut self, prev: Option<&View>, view: &View) {
        let model = &self.model;
        self.marks.update(prev.map(moment), moment(view), |tile| {
            // Slint keeps the image it drew last, so every upload needs a buffer of its own.
            let data = TrailTile {
                x: tile.x,
                y: tile.y,
                span: tile.span,
                pixels: art::image(SIDE, SIDE, tile.pixels),
            };
            if tile.row < model.row_count() {
                model.set_row_data(tile.row, data);
            } else {
                model.push(data);
            }
        });
        if self.marks.is_empty() && model.row_count() > 0 {
            model.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_games_client::racing::Driver;
    use mumina_racing::wire::{Model as CarModel, Paint, Phase};

    #[test]
    fn marks_fill_rows_and_going_back_in_time_clears_them() {
        let mut d = Driver::practice(Paint::basic(CarModel::Korolla, 0));
        let first = d.poll().unwrap().unwrap();
        let mut v = first.clone();
        v.state.phase = Phase::Racing;
        let mut trails = Trails::default();
        for _ in 0..80 {
            let prev = v.clone();
            v.state.ticks += 1;
            let c = &mut v.state.cars[0];
            c.x += 0.75;
            c.speed = 45.;
            c.skidding = true;
            trails.update(Some(&prev), &v);
        }
        let rows = trails.model.row_count();
        assert!(rows > 1, "60 m cross several 16 m tiles");
        let before: Vec<_> = trails.model.iter().collect();
        let prev = v.clone();
        v.state.ticks += 1;
        v.state.cars[0].x += 0.75;
        trails.update(Some(&prev), &v);
        let mut rows = trails.model.iter().zip(&before);
        assert!(rows.all(|(a, b)| (a.x, a.y) == (b.x, b.y)));
        trails.update(Some(&v), &first);
        assert_eq!(trails.model.row_count(), 0);
    }
}
