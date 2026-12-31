//! Lines, curves, boxes and ellipses with soft edges.

use image::RgbaImage;

use super::Mask;
use crate::document::{Point, Rect, ShapeKind};

/// A smooth line through what a hand drew: bends between the middles of neighbouring points.
/// Starts and ends where the hand did.
pub fn curve(points: &[Point]) -> Vec<Point> {
    let &[first, .., last] = points else {
        return points.to_vec();
    };
    if points.len() < 3 {
        return points.to_vec();
    }
    let middle = |a: Point, b: Point| Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let mut out = vec![first];
    let mut from = first;
    for three in points.windows(3) {
        let (bend, to) = (three[1], middle(three[1], three[2]));
        // A piece every three pixels looks round.
        let length = from.distance(bend) + bend.distance(to);
        let steps = ((length / 3.0).ceil() as u32).clamp(1, 24);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
            out.push(Point::new(
                a * from.x + b * bend.x + c * to.x,
                a * from.y + b * bend.y + c * to.y,
            ));
        }
        from = to;
    }
    out.push(last);
    out
}

pub fn shape(
    canvas: &mut RgbaImage,
    kind: ShapeKind,
    (from, to): (Point, Point),
    width: f32,
    color: [u8; 3],
    filled: bool,
) {
    let r = Rect::between(from, to);
    let (right, bottom) = (r.x + r.w, r.y + r.h);
    let outline = match kind {
        ShapeKind::Line => vec![from, to],
        ShapeKind::Box => {
            let p = Point::new;
            let start = p(r.x, r.y);
            vec![
                start,
                p(right, r.y),
                p(right, bottom),
                p(r.x, bottom),
                start,
            ]
        }
        ShapeKind::Ellipse => {
            let middle = r.center();
            let steps = ((r.w + r.h) / 4.0).clamp(24.0, 360.0) as u32;
            let at = |i: u32| {
                let a = i as f32 / steps as f32 * std::f32::consts::TAU;
                let (x, y) = (a.cos() * r.w / 2.0, a.sin() * r.h / 2.0);
                Point::new(middle.x + x, middle.y + y)
            };
            (0..=steps).map(at).collect()
        }
    };
    if filled && kind != ShapeKind::Line {
        fill(canvas, r, kind == ShapeKind::Ellipse, color);
    }
    lines(canvas, &outline, width, color, 1.0);
}

/// The inside. Its edge is under the outline, so it needs no soft one.
fn fill(canvas: &mut RgbaImage, r: Rect, round: bool, color: [u8; 3]) {
    let (cw, ch) = canvas.dimensions();
    let span = |low: f32, len: f32, max: u32| {
        let end = ((low + len).round().max(0.0) as u32).min(max);
        ((low.round().max(0.0) as u32).min(end), end)
    };
    let (x0, x1) = span(r.x, r.w, cw);
    let (y0, y1) = span(r.y, r.h, ch);
    let middle = r.center();
    for y in y0..y1 {
        let dy = (y as f32 + 0.5 - middle.y) / (r.h / 2.0).max(0.5);
        for x in x0..x1 {
            let dx = (x as f32 + 0.5 - middle.x) / (r.w / 2.0).max(0.5);
            if !round || dx * dx + dy * dy <= 1.0 {
                canvas.put_pixel(x, y, image::Rgba([color[0], color[1], color[2], 255]));
            }
        }
    }
}

/// Round lines through all points, with soft edges.
pub fn lines(canvas: &mut RgbaImage, points: &[Point], width: f32, color: [u8; 3], strength: f32) {
    let Some(&first) = points.first() else {
        return;
    };
    let radius = (width / 2.0).max(0.6);
    let reach = radius + 1.0;
    let (cw, ch) = (canvas.width() as f32, canvas.height() as f32);
    let edge = |v: f32, max: f32| v.clamp(0.0, max);
    let fold = |start: f32, f: fn(f32, f32) -> f32, axis: fn(&Point) -> f32| {
        points.iter().map(axis).fold(start, f)
    };
    let left = edge((fold(first.x, f32::min, |p| p.x) - reach).floor(), cw);
    let top = edge((fold(first.y, f32::min, |p| p.y) - reach).floor(), ch);
    let right = edge((fold(first.x, f32::max, |p| p.x) + reach).ceil(), cw);
    let bottom = edge((fold(first.y, f32::max, |p| p.y) + reach).ceil(), ch);
    if right <= left || bottom <= top {
        return;
    }
    let mut mask = Mask::new((right - left) as u32, (bottom - top) as u32);
    let mut segment = |a: Point, b: Point| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len2 = dx * dx + dy * dy;
        let x0 = (a.x.min(b.x) - reach).floor().max(left) as i32;
        let x1 = (a.x.max(b.x) + reach).ceil().min(right) as i32;
        let y0 = (a.y.min(b.y) - reach).floor().max(top) as i32;
        let y1 = (a.y.max(b.y) + reach).ceil().min(bottom) as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                let p = Point::new(x as f32 + 0.5, y as f32 + 0.5);
                let t = if len2 > 0.0 {
                    (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let gap = p.distance(Point::new(a.x + dx * t, a.y + dy * t));
                let cover = (radius - gap + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    mask.raise(x - left as i32, y - top as i32, cover);
                }
            }
        }
    };
    if points.len() == 1 {
        segment(first, first);
    }
    for pair in points.windows(2) {
        segment(pair[0], pair[1]);
    }
    mask.blend(canvas, (left as i32, top as i32), color, strength);
}
