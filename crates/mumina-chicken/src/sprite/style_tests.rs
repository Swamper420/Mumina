//! Breeds and egg styles: every one draws, differs from the others and keeps hats working.

use super::*;
use crate::breeds::{BREEDS, EGG_STYLES};
use crate::look::set_pattern_pixel;

fn look(breed: u8, level: u8) -> Look<'static> {
    Look {
        color: 0xC0_60_30,
        pattern: &[],
        hat: None,
        stage: Stage::Chicken { level },
        facing_left: false,
        breed,
        egg_style: 0,
    }
}

fn egg(style: u8, progress: f32) -> Look<'static> {
    Look {
        stage: Stage::Egg { progress },
        egg_style: style,
        ..look(0, 1)
    }
}

fn opaque(img: &[u8]) -> usize {
    img.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 255)
        .count()
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .filter(|(p, q)| p != q)
        .count()
}

#[test]
fn every_catalog_entry_has_art() {
    assert_eq!(breed_art::ART_COUNT, BREEDS.len());
    assert_eq!(usize::from(egg_styles::COUNT), EGG_STYLES.len());
}

#[test]
fn breeds_draw_distinct_chickens_at_every_level() {
    for level in [1, 3, 8, 12, 25, 40, 60, 100] {
        let imgs: Vec<_> = (0..BREEDS.len() as u8)
            .map(|b| render(&look(b, level)))
            .collect();
        for (i, a) in imgs.iter().enumerate() {
            let last = SPRITE_SIDE - 1;
            for (x, y) in [(0, 0), (last, 0), (0, last), (last, last)] {
                assert_eq!(a[(y * SPRITE_SIDE + x) * 4 + 3], 0, "breed {i} corner");
            }
            assert!(opaque(a) > 150, "breed {i} level {level} draws something");
            for (j, b) in imgs.iter().enumerate().skip(i + 1) {
                let n = differing(a, b);
                // Adults differ clearly; chicks may differ only a little.
                let min = if level >= 12 { 40 } else { 4 };
                assert!(
                    n >= min,
                    "breeds {i} and {j} at level {level}: {n} pixels differ"
                );
            }
        }
    }
}

#[test]
fn unknown_breeds_and_egg_styles_draw_the_classics() {
    assert_eq!(render(&look(200, 40)), render(&look(0, 40)));
    assert_eq!(render(&egg(200, 0.6)), render(&egg(0, 0.6)));
}

#[test]
fn hats_patterns_and_mirroring_work_for_every_breed() {
    let mut pattern = Vec::new();
    for y in 12..30 {
        for x in 4..20 {
            set_pattern_pixel(&mut pattern, x, y, 8);
        }
    }
    for b in 0..BREEDS.len() as u8 {
        let bare = render(&look(b, 40));
        let hat = render(&Look {
            hat: Some(3),
            ..look(b, 40)
        });
        assert!(differing(&bare, &hat) > 20, "breed {b} shows the hat");
        let painted = render(&Look {
            pattern: &pattern,
            ..look(b, 40)
        });
        assert!(
            differing(&bare, &painted) > 100,
            "breed {b} shows the pattern"
        );
        let left = render(&Look {
            facing_left: true,
            ..look(b, 40)
        });
        for y in 0..SPRITE_SIDE {
            for x in 0..SPRITE_SIDE {
                let i = (y * SPRITE_SIDE + x) * 4;
                let j = (y * SPRITE_SIDE + SPRITE_SIDE - 1 - x) * 4;
                assert_eq!(bare[i..i + 4], left[j..j + 4]);
            }
        }
    }
}

#[test]
fn egg_styles_are_distinct_and_crack() {
    let imgs: Vec<_> = (0..EGG_STYLES.len() as u8)
        .map(|s| render(&egg(s, 0.2)))
        .collect();
    for (i, a) in imgs.iter().enumerate() {
        assert!(opaque(a) > 300, "style {i} draws an egg");
        for (j, b) in imgs.iter().enumerate().skip(i + 1) {
            let n = differing(a, b);
            assert!(n > 100, "egg styles {i} and {j}: {n} pixels differ");
        }
        let s = i as u8;
        let (half, near) = (render(&egg(s, 0.6)), render(&egg(s, 0.9)));
        assert!(differing(a, &half) >= 15, "style {i} cracks at half way");
        assert!(
            differing(&half, &near) >= 15,
            "style {i} cracks more near hatching"
        );
        let hat = render(&Look {
            hat: Some(5),
            ..egg(s, 0.3)
        });
        assert!(
            differing(&render(&egg(s, 0.3)), &hat) > 20,
            "style {i} wears hats"
        );
        assert_eq!(
            render(&Look {
                breed: 4,
                ..egg(s, 0.3)
            }),
            render(&egg(s, 0.3)),
            "eggs ignore the breed"
        );
    }
}

#[test]
fn chickens_ignore_the_egg_style() {
    for b in 0..BREEDS.len() as u8 {
        assert_eq!(
            render(&Look {
                egg_style: 9,
                ..look(b, 30)
            }),
            render(&look(b, 30))
        );
    }
}

/// `CHICKEN_SPRITE_DUMP=<dir> cargo test -p mumina-chicken dump` writes `breeds.ppm` there:
/// one row per breed (levels 1 … 100 and a few colours), then the egg styles.
#[test]
fn dump_breed_sheet() {
    let Some(dir) = std::env::var_os("CHICKEN_SPRITE_DUMP") else {
        return;
    };
    let colors = [0xFF_FF_FF, 0x1A_1A_1A, 0xC8_3A_2A, 0xFF_D8_40];
    let mut rows: Vec<Vec<Look>> = Vec::new();
    for b in 0..BREEDS.len() as u8 {
        let mut row: Vec<Look> = [1u8, 5, 12, 25, 40, 100]
            .into_iter()
            .map(|level| look(b, level))
            .collect();
        row.extend(colors.map(|color| Look {
            color,
            ..look(b, 60)
        }));
        row.push(Look {
            hat: Some(5),
            ..look(b, 40)
        });
        rows.push(row);
    }
    for half in [0u8, 1] {
        let mut row = Vec::new();
        for s in half * 8..half * 8 + 8 {
            row.push(egg(s, 0.1));
        }
        for s in half * 8..half * 8 + 3 {
            row.push(egg(s, 0.9));
        }
        rows.push(row);
    }
    let (zoom, cell) = (3, SPRITE_SIDE + 2);
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1);
    let (w, h) = (cols * cell * zoom, rows.len() * cell * zoom);
    let mut sheet = vec![0u8; w * h * 3];
    for (r, row) in rows.iter().enumerate() {
        for (c, look) in row.iter().enumerate() {
            let img = render(look);
            let bg: [u32; 3] = if (r + c) % 2 == 0 {
                [120, 150, 175]
            } else {
                [200, 214, 222]
            };
            for y in 0..cell * zoom {
                for x in 0..cell * zoom {
                    let (sx, sy) = ((x / zoom).wrapping_sub(1), (y / zoom).wrapping_sub(1));
                    let mut px = bg;
                    if sx < SPRITE_SIDE && sy < SPRITE_SIDE {
                        let p = &img[(sy * SPRITE_SIDE + sx) * 4..][..4];
                        let a = u32::from(p[3]);
                        px = [0, 1, 2].map(|k| (u32::from(p[k]) * a + bg[k] * (255 - a)) / 255);
                    }
                    let o = ((r * cell * zoom + y) * w + c * cell * zoom + x) * 3;
                    sheet[o..o + 3].copy_from_slice(&px.map(|v| v as u8));
                }
            }
        }
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.extend_from_slice(&sheet);
    std::fs::write(std::path::Path::new(&dir).join("breeds.ppm"), out).expect("write sheet");
}
