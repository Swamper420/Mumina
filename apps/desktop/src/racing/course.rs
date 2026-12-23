//! The course image as a grid of 256 px tiles. Slint keeps the last image it drew,
//! so changing one pixel of a single full-course buffer copies and re-uploads all of
//! it. Tiles keep repaints for brush strokes and fallen fans to the area touched.
use super::art::Canvas;
use super::render::{self, Rect};
use crate::CourseTile;
use mumina_protocol::racing::{Layout, Track};
use slint::{Image, Model, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

const TILE: usize = 256;

pub type Tiles = Vec<(usize, SharedPixelBuffer<Rgba8Pixel>)>;

#[derive(Default)]
pub struct Course {
    pub model: Rc<VecModel<CourseTile>>,
    layout: Option<Layout>,
    tiles: Vec<SharedPixelBuffer<Rgba8Pixel>>,
}

fn grid(layout: Layout) -> (usize, usize, usize, usize) {
    let (w, h) = render::size(layout);
    (w, h, w.div_ceil(TILE), h.div_ceil(TILE))
}

/// Threads for one course. Each holds a row of tiles while it paints.
const PAINTERS: usize = 6;

/// Paint the whole course as tiles, off the UI thread. No full image exists at any time: a
/// huge circuit's would be another 77 MB. Gives up as soon as `wanted` says no.
pub fn paint(t: &Track, downed: &[u16], wanted: &(dyn Fn() -> bool + Sync)) -> Option<Tiles> {
    let (_, _, cols, rows) = grid(t.layout);
    let next = AtomicUsize::new(0);
    let painter = || {
        let mut done = Tiles::new();
        loop {
            let r = next.fetch_add(1, Ordering::Relaxed);
            if r >= rows || !wanted() {
                return done;
            }
            band(t, downed, r, cols, &mut done);
        }
    };
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2);
    let mut tiles: Tiles = std::thread::scope(|s| {
        let painters: Vec<_> = (0..threads.clamp(1, PAINTERS))
            .map(|_| s.spawn(painter))
            .collect();
        painters
            .into_iter()
            .flat_map(|p| p.join().expect("course painter"))
            .collect()
    });
    tiles.sort_unstable_by_key(|(i, _)| *i);
    wanted().then_some(tiles)
}

/// Paint one row of tiles.
fn band(t: &Track, downed: &[u16], r: usize, cols: usize, out: &mut Tiles) {
    let (w, h) = render::size(t.layout);
    let canvas = render::paint(
        t,
        downed,
        Rect {
            x0: 0,
            y0: (r * TILE) as i32,
            x1: w as i32,
            y1: ((r + 1) * TILE).min(h) as i32,
        },
    );
    let src = canvas.px.as_slice();
    for c in 0..cols {
        let x0 = c * TILE;
        let tw = (w - x0).min(TILE);
        let mut tile = SharedPixelBuffer::<Rgba8Pixel>::new(tw as u32, canvas.px.height());
        for (to, from) in tile.make_mut_slice().chunks_mut(tw).zip(src.chunks(w)) {
            to.copy_from_slice(&from[x0..x0 + tw]);
        }
        out.push((r * cols + c, tile));
    }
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
        let src = canvas.px.as_slice();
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
                    dst[to..to + n].copy_from_slice(&src[from..from + n]);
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
    use crate::racing::relief::sample;
    use mumina_client_core::racing::{Area, harbor_loop};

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

    #[test]
    fn tiles_painted_side_by_side_make_the_same_picture() {
        let t = sample(Layout::Grand);
        let full = render::paint(&t, &[], Rect::full(t.layout));
        let tiles = paint(&t, &[], &|| true).unwrap();
        let (w, _, cols, rows) = grid(t.layout);
        assert_eq!(tiles.len(), cols * rows);
        for (k, (i, tile)) in tiles.iter().enumerate() {
            assert_eq!(k, *i);
            let (x, y) = (i % cols * TILE, i / cols * TILE);
            let tw = tile.width() as usize;
            for (j, row) in tile.as_slice().chunks(tw).enumerate() {
                let from = (y + j) * w + x;
                assert!(
                    row == &full.px.as_slice()[from..from + tw],
                    "tile {i} row {j}"
                );
            }
        }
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
            render::paint(
                &t,
                &[],
                render::damage(layout, Area::around(150., 75., 24.)),
            );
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
                let px: Vec<u8> = (c.px.as_slice().chunks(w).step_by(every))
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
        for build in mumina_client_core::racing::CIRCUITS {
            let t = build();
            let now = std::time::Instant::now();
            paint(&t, &[], &|| true).unwrap();
            eprintln!("{}: {:?}", t.name, now.elapsed());
            let c = render::paint(&t, &[], Rect::full(t.layout));
            let px: Vec<u8> = (c.px.as_slice().iter())
                .flat_map(|p| [p.r, p.g, p.b])
                .collect();
            let name: String = (t.name.chars())
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let path = std::path::Path::new(&dir).join(format!("{name}.png"));
            image::save_buffer(
                path,
                &px,
                c.px.width(),
                c.px.height(),
                image::ColorType::Rgb8,
            )
            .unwrap();
        }
    }

    #[test]
    fn an_outdated_course_stops_painting() {
        let asked = AtomicUsize::new(0);
        let wanted = || asked.fetch_add(1, Ordering::Relaxed) < 3;
        assert!(paint(&sample(Layout::Grand), &[], &wanted).is_none());
        // Every painter asks once per row of tiles, so none went far.
        assert!(asked.load(Ordering::Relaxed) <= 3 + PAINTERS + 1);
    }
}
