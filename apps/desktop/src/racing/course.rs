//! The course image as a grid of 256 px tiles. Slint keeps the last image it drew,
//! so changing one pixel of a single full-course buffer copies and re-uploads all of
//! it. Tiles keep repaints for brush strokes and fallen fans to the area touched.
use super::art::copy;
use mumina_games_client::racing::Area;
use mumina_games_ui::CourseTile;
use mumina_racing::render::tiles::{self, TILE, grid};
use mumina_racing::render::{self, Canvas, Rect};
use mumina_racing::wire::{Layout, Track};
use slint::{Image, Model, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::rc::Rc;

pub type Tiles = Vec<(usize, SharedPixelBuffer<Rgba8Pixel>)>;

#[derive(Default)]
pub struct Course {
    pub model: Rc<VecModel<CourseTile>>,
    layout: Option<Layout>,
    tiles: Vec<SharedPixelBuffer<Rgba8Pixel>>,
}

/// Paint the whole course as tiles, off the UI thread. Gives up as soon as `wanted` says no.
pub fn paint(t: &Track, downed: &[u16], wanted: &(dyn Fn() -> bool + Sync)) -> Option<Tiles> {
    tiles::paint(t, downed, wanted, &|tile| {
        let mut buffer =
            SharedPixelBuffer::<Rgba8Pixel>::new(tile.width as u32, tile.height as u32);
        let rows = buffer.make_mut_slice().chunks_mut(tile.width);
        for (to, from) in rows.zip(tile.rows()) {
            copy(to, from);
        }
        buffer
    })
}

/// Pixels an edit of `a` can change.
pub fn damage(layout: Layout, a: Area) -> Rect {
    render::damage(layout, (a.x0, a.y0), (a.x1, a.y1))
}

impl Course {
    pub fn layout(&self) -> Option<Layout> {
        self.layout
    }

    /// Replace every tile, for a new circuit or after undo.
    pub fn replace(&mut self, layout: Layout, tiles: Tiles) {
        let (_, _, cols, rows) = grid(layout);
        if self.layout != Some(layout) || self.tiles.len() != cols * rows {
            self.layout = Some(layout);
            self.tiles = vec![SharedPixelBuffer::new(1, 1); cols * rows];
            self.model.set_vec(Vec::new());
        }
        let scale = render::scale(layout) as f32;
        let fresh = self.model.row_count() == 0;
        let mut rowsv = Vec::new();
        for (i, buffer) in tiles {
            let data = CourseTile {
                x: ((i % cols) * TILE) as f32 / scale,
                y: ((i / cols) * TILE) as f32 / scale,
                w: buffer.width() as f32 / scale,
                h: buffer.height() as f32 / scale,
                pixels: Image::from_rgba8(buffer.clone()),
            };
            self.tiles[i] = buffer;
            if fresh {
                rowsv.push(data);
            } else {
                self.model.set_row_data(i, data);
            }
        }
        if fresh {
            self.model.set_vec(rowsv);
        }
    }

    /// Copy a repainted region into the tiles it overlaps and publish only those.
    pub fn patch(&mut self, canvas: &Canvas) {
        let Some(layout) = self.layout else {
            return;
        };
        let (_, _, cols, _) = grid(layout);
        let (ox, oy) = canvas.origin;
        let area = Rect {
            x0: ox,
            y0: oy,
            x1: ox + canvas.width(),
            y1: oy + canvas.height(),
        };
        if area.is_empty() {
            return;
        }
        let src = &canvas.px;
        let cw = canvas.width() as usize;
        let scale = render::scale(layout) as f32;
        for r in area.y0 as usize / TILE..=(area.y1 as usize - 1) / TILE {
            for c in area.x0 as usize / TILE..=(area.x1 as usize - 1) / TILE {
                let i = r * cols + c;
                let Some(tile) = self.tiles.get_mut(i) else {
                    continue;
                };
                let (tx, ty) = ((c * TILE) as i32, (r * TILE) as i32);
                let tw = tile.width() as i32;
                let th = tile.height() as i32;
                let x0 = area.x0.max(tx);
                let x1 = area.x1.min(tx + tw);
                let y0 = area.y0.max(ty);
                let y1 = area.y1.min(ty + th);
                if x0 >= x1 || y0 >= y1 {
                    continue;
                }
                let dst = tile.make_mut_slice();
                let n = (x1 - x0) as usize;
                for y in y0..y1 {
                    let from = (y - oy) as usize * cw + (x0 - ox) as usize;
                    let to = (y - ty) as usize * tw as usize + (x0 - tx) as usize;
                    copy(&mut dst[to..to + n], &src[from..from + n]);
                }
                if i < self.model.row_count() {
                    self.model.set_row_data(
                        i,
                        CourseTile {
                            x: tx as f32 / scale,
                            y: ty as f32 / scale,
                            w: tw as f32 / scale,
                            h: th as f32 / scale,
                            pixels: Image::from_rgba8(tile.clone()),
                        },
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_games_client::racing::{Draft, harbor_loop};
    use mumina_racing::render::sample::sample;

    #[test]
    fn a_blank_editor_keeps_the_size_of_the_default_circuit() {
        let mut draft = Draft::new(harbor_loop());
        assert_eq!(render::size(draft.track.layout), (1500, 800));
        draft.clear(Layout::Standard);
        assert_eq!(render::size(draft.track.layout), (1500, 800));
    }

    #[test]
    fn patches_only_touch_overlapping_tiles() {
        let t = harbor_loop();
        let mut course = Course::default();
        course.replace(t.layout, paint(&t, &[], &|| true).unwrap());
        // 1500 × 800 px in 256 px tiles.
        assert_eq!(course.model.row_count(), 6 * 4);
        let before: Vec<_> = course.model.iter().map(|t| t.pixels).collect();
        let area = Rect {
            x0: 300,
            y0: 300,
            x1: 400,
            y1: 340,
        };
        course.patch(&render::paint(&t, &[], area));
        let changed = course
            .model
            .iter()
            .zip(&before)
            .filter(|(now, old)| now.pixels != **old)
            .count();
        // x 300–400 spans tile columns 1; y 300–340 spans row 1.
        assert_eq!(changed, 1);
    }

    /// Not a check: prints what a course costs. With `MUMINA_RACE_SHOTS=<dir>` it also saves
    /// the synthetic hills, whole and close up, for a look.
    #[test]
    #[ignore = "a measurement"]
    fn cost_of_a_course() {
        for layout in [Layout::Standard, Layout::Grand, Layout::Huge] {
            let t = sample(layout);
            let now = std::time::Instant::now();
            let tiles = paint(&t, &[], &|| true).unwrap();
            let took = now.elapsed();
            let bytes: usize = tiles.iter().map(|(_, t)| t.as_bytes().len()).sum();
            let now = std::time::Instant::now();
            render::paint(&t, &[], damage(layout, Area::around(150., 75., 24.)));
            eprintln!(
                "{layout:?}: {took:?}, {} MB in {} tiles; a brush stroke {:?}",
                bytes >> 20,
                tiles.len(),
                now.elapsed()
            );
            let Some(dir) = std::env::var_os("MUMINA_RACE_SHOTS") else {
                continue;
            };
            let save = |name: &str, c: &Canvas, every: usize| {
                let w = c.width() as usize;
                let px: Vec<u8> = (c.px.chunks(w).step_by(every))
                    .flat_map(|row| row.iter().step_by(every).flat_map(|p| [p.r, p.g, p.b]))
                    .collect();
                let size = [w, c.height() as usize].map(|n| n.div_ceil(every) as u32);
                let path = std::path::Path::new(&dir).join(format!("{layout:?}-{name}.png"));
                image::save_buffer(path, &px, size[0], size[1], image::ColorType::Rgb8).unwrap();
            };
            let full = Rect::full(layout);
            save(
                "whole",
                &render::paint(&t, &[], full),
                full.x1 as usize / 1500,
            );
            let (x, y) = (full.x1 * 6 / 10, full.y1 / 4);
            let close = Rect {
                x0: x,
                y0: y,
                x1: x + 900,
                y1: (y + 600).min(full.y1),
            };
            save("close", &render::paint(&t, &[], close), 1);
            if layout == Layout::Standard {
                save("steps", &render::paint(&harbor_loop(), &[], full), 1);
            }
        }
    }

    /// Not a check: saves every built-in circuit to `MUMINA_RACE_SHOTS`, for a look.
    #[test]
    #[ignore = "writes pictures"]
    fn portraits_of_the_circuits() {
        let Some(dir) = std::env::var_os("MUMINA_RACE_SHOTS") else {
            return;
        };
        for build in mumina_games_client::racing::CIRCUITS {
            let t = build();
            let now = std::time::Instant::now();
            paint(&t, &[], &|| true).unwrap();
            eprintln!("{}: {:?}", t.name, now.elapsed());
            let c = render::paint(&t, &[], Rect::full(t.layout));
            let px: Vec<u8> = (c.px.iter()).flat_map(|p| [p.r, p.g, p.b]).collect();
            let name: String = (t.name.chars())
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let path = std::path::Path::new(&dir).join(format!("{name}.png"));
            image::save_buffer(
                path,
                &px,
                c.width() as u32,
                c.height() as u32,
                image::ColorType::Rgb8,
            )
            .unwrap();
        }
    }
}
