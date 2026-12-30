//! Draws a picture with its changes. The same code makes the preview and the final picture.

use ab_glyph::FontArc;
use image::{GenericImageView, RgbaImage, imageops};

use crate::document::{Frame, HideStyle, Mark, Point, Rect};
use crate::text;

/// How much of each pixel something covers, 0 to 1.
#[derive(Clone)]
pub struct Mask {
    width: u32,
    height: u32,
    cover: Vec<f32>,
}

impl Mask {
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            cover: vec![0.0; width as usize * height as usize],
        }
    }

    /// Overlapping parts of one mark don't add up.
    pub fn raise(&mut self, x: i32, y: i32, cover: f32) {
        if x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height {
            let c = &mut self.cover[y as usize * self.width as usize + x as usize];
            *c = c.max(cover.min(1.0));
        }
    }

    fn at(&self, x: u32, y: u32) -> f32 {
        self.cover[y as usize * self.width as usize + x as usize]
    }

    /// Everything `reach` pixels thicker: the outline behind letters.
    fn grown(&self, reach: u32) -> Self {
        let r = reach as i32;
        let spread = |from: &Self, dx: i32, dy: i32| {
            let mut to = Self::new(from.width, from.height);
            for y in 0..from.height {
                for x in 0..from.width {
                    let c = from.at(x, y);
                    if c > 0.0 {
                        for d in -r..=r {
                            to.raise(x as i32 + d * dx, y as i32 + d * dy, c);
                        }
                    }
                }
            }
            to
        };
        spread(&spread(self, 1, 0), 0, 1)
    }

    fn turned(&self, turns: u8) -> Self {
        let (w, h) = if turns % 2 == 1 {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        let mut out = Self::new(w, h);
        for y in 0..self.height {
            for x in 0..self.width {
                let (tx, ty) = match turns % 4 {
                    0 => (x, y),
                    1 => (self.height - 1 - y, x),
                    2 => (self.width - 1 - x, self.height - 1 - y),
                    _ => (y, self.width - 1 - x),
                };
                out.raise(tx as i32, ty as i32, self.at(x, y));
            }
        }
        out
    }

    fn blend(&self, canvas: &mut RgbaImage, left: i32, top: i32, color: [u8; 3]) {
        for y in 0..self.height {
            for x in 0..self.width {
                let cover = self.at(x, y);
                let (cx, cy) = (left + x as i32, top + y as i32);
                if cover <= 0.0 || cx < 0 || cy < 0 {
                    continue;
                }
                if let Some(px) = canvas.get_pixel_mut_checked(cx as u32, cy as u32) {
                    for (i, c) in color.iter().enumerate() {
                        px[i] = (f32::from(*c) * cover + f32::from(px[i]) * (1.0 - cover)).round()
                            as u8;
                    }
                    px[3] = px[3].max((cover * 255.0) as u8);
                }
            }
        }
    }
}

/// Everything someone changed, drawn on the part of `picture` they kept. `picture_scale` is how
/// many of its pixels one pixel of the original takes (1 for the original itself).
#[must_use]
pub fn render<'a>(
    picture: &RgbaImage,
    picture_scale: f32,
    frame: &Frame,
    marks: impl Iterator<Item = &'a Mark>,
    fonts: &[FontArc],
) -> RgbaImage {
    let mut canvas = view(picture, picture_scale, frame);
    for mark in marks {
        draw(&mut canvas, frame, mark, fonts);
    }
    canvas
}

/// The part of the picture a frame shows, turned and scaled.
fn view(picture: &RgbaImage, picture_scale: f32, frame: &Frame) -> RgbaImage {
    let (pw, ph) = picture.dimensions();
    let area = frame.area;
    let x = ((area.x * picture_scale).round() as u32).min(pw - 1);
    let y = ((area.y * picture_scale).round() as u32).min(ph - 1);
    let w = ((area.w * picture_scale).round() as u32).clamp(1, pw - x);
    let h = ((area.h * picture_scale).round() as u32).clamp(1, ph - y);
    let (out_w, out_h) = frame.size();
    let (across, down) = if frame.turns % 2 == 1 {
        (out_h, out_w)
    } else {
        (out_w, out_h)
    };
    let part = picture.view(x, y, w, h);
    let sized = if (w, h) == (across, down) {
        part.to_image()
    } else {
        imageops::resize(&*part, across, down, imageops::FilterType::Triangle)
    };
    match frame.turns {
        0 => sized,
        1 => imageops::rotate90(&sized),
        2 => imageops::rotate180(&sized),
        _ => imageops::rotate270(&sized),
    }
}

/// Draw one mark onto a canvas that shows `frame`.
pub fn draw(canvas: &mut RgbaImage, frame: &Frame, mark: &Mark, fonts: &[FontArc]) {
    match mark {
        Mark::Stroke {
            points,
            width,
            color,
        } => {
            let points: Vec<Point> = points.iter().map(|&p| frame.map(p)).collect();
            lines(canvas, &points, width * frame.scale, *color);
        }
        Mark::Arrow {
            from,
            to,
            width,
            color,
        } => {
            let (from, to) = (frame.map(*from), frame.map(*to));
            let width = width * frame.scale;
            let length = from.distance(to);
            let head = (width * 4.5).min(length * 0.6);
            let along = (to.y - from.y).atan2(to.x - from.x);
            let barb = |turn: f32| {
                let a = along + std::f32::consts::PI + turn;
                Point::new(to.x + a.cos() * head, to.y + a.sin() * head)
            };
            // One line through all of it, so that the joints are round.
            lines(
                canvas,
                &[from, to, barb(0.5), to, barb(-0.5)],
                width,
                *color,
            );
        }
        Mark::Text {
            at,
            text,
            size,
            color,
            turns,
        } => {
            let size = size * frame.scale;
            let halo = ((size * 0.05).round() as u32).max(1);
            let upright = text::rasterize(fonts, text, size, halo + 1);
            let mask = upright.turned((frame.turns + 4 - turns) % 4);
            let at = frame.map(*at);
            let left = (at.x - mask.width as f32 / 2.0).round() as i32;
            let top = (at.y - mask.height as f32 / 2.0).round() as i32;
            // Readable on any background: dark letters get a light outline and the other way.
            let light = color.iter().map(|&c| u32::from(c)).sum::<u32>() > 330;
            let outline = if light { [0x14; 3] } else { [0xf5; 3] };
            mask.grown(halo).blend(canvas, left, top, outline);
            mask.blend(canvas, left, top, *color);
        }
        Mark::Hide { area, style } => hide(canvas, frame, *area, *style),
    }
}

/// Round lines through all points, with soft edges.
fn lines(canvas: &mut RgbaImage, points: &[Point], width: f32, color: [u8; 3]) {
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
    mask.blend(canvas, left as i32, top as i32, color);
}

/// Averages the area into a few cells and fades between them. What was there is gone: each cell
/// is taller than a line of text in it.
fn hide(canvas: &mut RgbaImage, frame: &Frame, area: Rect, style: HideStyle) {
    let r = frame.map_rect(area);
    let (cw, ch) = canvas.dimensions();
    // Outwards, so that no half-covered pixel shows what is below.
    let x0 = (r.x.floor().max(0.0) as u32).min(cw);
    let y0 = (r.y.floor().max(0.0) as u32).min(ch);
    let x1 = ((r.x + r.w).ceil().max(0.0) as u32).min(cw);
    let y1 = ((r.y + r.h).ceil().max(0.0) as u32).min(ch);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    if style == HideStyle::BlackOut {
        for y in y0..y1 {
            for x in x0..x1 {
                canvas.put_pixel(x, y, image::Rgba([0, 0, 0, 255]));
            }
        }
        return;
    }
    let (w, h) = (x1 - x0, y1 - y0);
    // Both sides in relation to the whole area, so that the preview looks like the result.
    let cell = blur_cell(area) * frame.scale;
    let across = ((w as f32 / cell).round() as u32).clamp(1, w);
    let down = ((h as f32 / cell).round() as u32).clamp(1, h);
    let mut cells = RgbaImage::new(across, down);
    for cy in 0..down {
        for cx in 0..across {
            let (l, r) = (x0 + cx * w / across, x0 + (cx + 1) * w / across);
            let (t, b) = (y0 + cy * h / down, y0 + (cy + 1) * h / down);
            let mut sum = [0u64; 4];
            for y in t..b {
                for x in l..r {
                    for (s, v) in sum.iter_mut().zip(canvas.get_pixel(x, y).0) {
                        *s += u64::from(v);
                    }
                }
            }
            let n = u64::from((r - l) * (b - t)).max(1);
            cells.put_pixel(cx, cy, image::Rgba(sum.map(|s| (s / n) as u8)));
        }
    }
    let smooth = imageops::resize(&cells, w, h, imageops::FilterType::Triangle);
    imageops::replace(canvas, &smooth, i64::from(x0), i64::from(y0));
}

/// Two cells across the shorter side for thin areas (a line of text), more for large ones.
fn blur_cell(area: Rect) -> f32 {
    let (short, long) = (area.w.min(area.h), area.w.max(area.h));
    (short / 2.0).max(long / 12.0).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const RED: [u8; 3] = [255, 0, 0];

    fn white(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba([255; 4]))
    }

    fn full(w: u32, h: u32) -> Frame {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            w: w as f32,
            h: h as f32,
        };
        Frame::new(area, 0, 1.0)
    }

    #[test]
    fn crop_and_turn_show_the_right_part() {
        let mut img = white(40, 20);
        img.put_pixel(30, 5, Rgba([1, 2, 3, 255]));
        let area = Rect {
            x: 30.0,
            y: 5.0,
            w: 6.0,
            h: 4.0,
        };
        for turns in 0..4 {
            let frame = Frame::new(area, turns, 1.0);
            let out = render(&img, 1.0, &frame, std::iter::empty(), &[]);
            assert_eq!(out.dimensions(), frame.size());
            let (x, y) = [(0, 0), (3, 0), (5, 3), (0, 5)][turns as usize];
            assert_eq!(out.get_pixel(x, y).0, [1, 2, 3, 255], "{turns} turns");
        }
    }

    #[test]
    fn marks_stay_on_their_spot_when_turned() {
        let img = white(100, 60);
        let dot = Mark::Stroke {
            points: vec![Point::new(80.0, 10.0)],
            width: 8.0,
            color: RED,
        };
        for turns in 0..4 {
            let frame = Frame::new(full(100, 60).area, turns, 1.0);
            let out = render(&img, 1.0, &frame, std::iter::once(&dot), &[]);
            let at = frame.map(Point::new(80.0, 10.0));
            assert_eq!(out.get_pixel(at.x as u32, at.y as u32).0, [255, 0, 0, 255]);
        }
        let arrow = Mark::Arrow {
            from: Point::new(10.0, 30.0),
            to: Point::new(90.0, 30.0),
            width: 4.0,
            color: RED,
        };
        let out = render(&img, 1.0, &full(100, 60), std::iter::once(&arrow), &[]);
        assert_eq!(out.get_pixel(50, 30).0, [255, 0, 0, 255]);
        assert_eq!(out.get_pixel(50, 40).0, [255; 4]);
        // The head is wider than the line.
        assert_ne!(out.get_pixel(78, 36).0, [255; 4]);
    }

    #[test]
    fn hidden_text_is_really_gone() {
        // Two different "words" of black bars on white, with as much black in each cell.
        let word = |bars: &[u32]| {
            let mut img = white(120, 30);
            for &x in bars {
                for y in 5..25 {
                    img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                }
            }
            img
        };
        let area = Rect {
            x: 0.0,
            y: 0.0,
            w: 120.0,
            h: 30.0,
        };
        let one = word(&[2, 5, 18, 21, 33, 47]);
        let other = word(&[7, 11, 16, 27, 36, 55]);
        for style in [HideStyle::Blur, HideStyle::BlackOut] {
            let mark = Mark::Hide { area, style };
            let a = render(&one, 1.0, &full(120, 30), std::iter::once(&mark), &[]);
            let b = render(&other, 1.0, &full(120, 30), std::iter::once(&mark), &[]);
            let apart = a
                .pixels()
                .zip(b.pixels())
                .map(|(a, b)| a[0].abs_diff(b[0]))
                .max();
            assert!(apart < Some(20), "{style:?} still shows {apart:?}");
        }
        // Half a pixel at the edge is covered as well.
        let mark = Mark::Hide {
            area: Rect {
                x: 1.5,
                y: 4.4,
                w: 2.2,
                h: 22.0,
            },
            style: HideStyle::BlackOut,
        };
        let out = render(&one, 1.0, &full(120, 30), std::iter::once(&mark), &[]);
        assert_eq!(out.get_pixel(1, 4).0, [0, 0, 0, 255]);
        assert_eq!(out.get_pixel(3, 26).0, [0, 0, 0, 255]);
    }

    #[test]
    fn a_small_preview_looks_like_the_result() {
        let img = RgbaImage::from_fn(400, 200, |x, y| Rgba([(x / 2) as u8, y as u8, 80, 255]));
        let marks = [
            Mark::Hide {
                area: Rect {
                    x: 40.0,
                    y: 40.0,
                    w: 160.0,
                    h: 90.0,
                },
                style: HideStyle::Blur,
            },
            Mark::Arrow {
                from: Point::new(20.0, 20.0),
                to: Point::new(350.0, 160.0),
                width: 10.0,
                color: RED,
            },
        ];
        let result = render(&img, 1.0, &full(400, 200), marks.iter(), &[]);
        let result = imageops::resize(&result, 200, 100, imageops::FilterType::Triangle);
        let frame = Frame::fitted(full(400, 200).area, 0, (200, 200));
        let preview = render(&img, 1.0, &frame, marks.iter(), &[]);
        let off: u64 = result
            .pixels()
            .zip(preview.pixels())
            .map(|(a, b)| (0..3).map(|i| u64::from(a[i].abs_diff(b[i]))).sum::<u64>())
            .sum();
        assert!(off / (200 * 100) < 4, "average difference {off}");
    }
}
