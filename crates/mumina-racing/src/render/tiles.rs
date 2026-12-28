//! The course as a grid of 256 px tiles, painted by a few threads. No full image exists at any
//! time: a huge circuit's would be another 77 MB.
use super::{Pixel, Rect, size};
use crate::wire::{Layout, Track};
use std::sync::atomic::{AtomicUsize, Ordering};

pub const TILE: usize = 256;

/// Course size in pixels, then in columns and rows of tiles.
pub fn grid(layout: Layout) -> (usize, usize, usize, usize) {
    let (w, h) = size(layout);
    (w, h, w.div_ceil(TILE), h.div_ceil(TILE))
}

/// A painted tile, still part of the row of tiles it was painted with.
pub struct Tile<'a> {
    band: &'a [Pixel],
    stride: usize,
    x: usize,
    pub width: usize,
    pub height: usize,
}

impl<'a> Tile<'a> {
    pub fn rows(&self) -> impl Iterator<Item = &'a [Pixel]> + use<'a> {
        let (x, width) = (self.x, self.width);
        self.band
            .chunks(self.stride)
            .map(move |row| &row[x..x + width])
    }
}

/// Threads for one course. Each holds a row of tiles while it paints.
const PAINTERS: usize = 6;

/// Paint the whole course as tiles, off the UI thread. `keep` copies each one into the
/// caller's own buffer. Gives up as soon as `wanted` says no.
pub fn paint<T: Send>(
    t: &Track,
    downed: &[u16],
    wanted: &(dyn Fn() -> bool + Sync),
    keep: &(dyn Fn(Tile) -> T + Sync),
) -> Option<Vec<(usize, T)>> {
    let (_, _, cols, rows) = grid(t.layout);
    let next = AtomicUsize::new(0);
    let painter = || {
        let mut done = Vec::new();
        loop {
            let r = next.fetch_add(1, Ordering::Relaxed);
            if r >= rows || !wanted() {
                return done;
            }
            band(t, downed, r, |c, tile| {
                done.push((r * cols + c, keep(tile)))
            });
        }
    };
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2);
    let mut tiles: Vec<(usize, T)> = std::thread::scope(|s| {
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
fn band(t: &Track, downed: &[u16], r: usize, mut out: impl FnMut(usize, Tile)) {
    let (w, h, cols, _) = grid(t.layout);
    let (top, bottom) = (r * TILE, ((r + 1) * TILE).min(h));
    let canvas = super::paint(
        t,
        downed,
        Rect {
            x0: 0,
            y0: top as i32,
            x1: w as i32,
            y1: bottom as i32,
        },
    );
    for c in 0..cols {
        let x = c * TILE;
        out(
            c,
            Tile {
                band: &canvas.px,
                stride: w,
                x,
                width: (w - x).min(TILE),
                height: bottom - top,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::sample::sample;
    use super::*;

    #[test]
    fn tiles_painted_side_by_side_make_the_same_picture() {
        let t = sample(Layout::Grand);
        let full = super::super::paint(&t, &[], Rect::full(t.layout));
        let tiles = paint(&t, &[], &|| true, &|tile: Tile| {
            (
                tile.width,
                tile.rows().flatten().copied().collect::<Vec<_>>(),
            )
        })
        .unwrap();
        let (w, _, cols, rows) = grid(t.layout);
        assert_eq!(tiles.len(), cols * rows);
        for (k, (i, (tw, tile))) in tiles.iter().enumerate() {
            assert_eq!(k, *i);
            let (x, y) = (i % cols * TILE, i / cols * TILE);
            for (j, row) in tile.chunks(*tw).enumerate() {
                let from = (y + j) * w + x;
                assert!(row == &full.px[from..from + tw], "tile {i} row {j}");
            }
        }
    }

    #[test]
    fn an_outdated_course_stops_painting() {
        let asked = AtomicUsize::new(0);
        let wanted = || asked.fetch_add(1, Ordering::Relaxed) < 3;
        assert!(paint(&sample(Layout::Grand), &[], &wanted, &|_| ()).is_none());
        // Every painter asks once per row of tiles, so none went far.
        assert!(asked.load(Ordering::Relaxed) <= 3 + PAINTERS + 1);
    }
}
