//! The course image as a grid of 256 px tiles. Slint keeps the last image it drew,
//! so changing one pixel of a single full-course buffer copies and re-uploads all of
//! it. Tiles keep repaints for brush strokes and fallen fans to the area touched.
use super::art::Canvas;
use super::render::{self, Rect};
use crate::CourseTile;
use mumina_protocol::racing::Layout;
use slint::{Image, Model, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::rc::Rc;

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

/// Cut a full-course canvas into tiles. Runs off the UI thread.
pub fn split(layout: Layout, canvas: &Canvas) -> Tiles {
    let (w, h, cols, rows) = grid(layout);
    let src = canvas.px.as_slice();
    let mut out = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        for c in 0..cols {
            let (x0, y0) = (c * TILE, r * TILE);
            let (tw, th) = ((w - x0).min(TILE), (h - y0).min(TILE));
            let mut tile = SharedPixelBuffer::<Rgba8Pixel>::new(tw as u32, th as u32);
            let dst = tile.make_mut_slice();
            for y in 0..th {
                let from = (y0 + y) * w + x0;
                dst[y * tw..(y + 1) * tw].copy_from_slice(&src[from..from + tw]);
            }
            out.push((r * cols + c, tile));
        }
    }
    out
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
    use mumina_client_core::racing::harbor_loop;

    #[test]
    fn patches_only_touch_overlapping_tiles() {
        let t = harbor_loop();
        let full = render::paint(&t, &[], Rect::full(t.layout));
        let mut course = Course::default();
        course.replace(t.layout, split(t.layout, &full));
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
}
