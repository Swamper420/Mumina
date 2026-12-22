use super::*;
use crate::hats::HATS;
use crate::look::set_pattern_pixel;

fn chicken(level: u8, color: u32) -> Look<'static> {
    Look {
        color,
        pattern: &[],
        hat: None,
        stage: Stage::Chicken { level },
        facing_left: false,
        breed: 0,
        egg_style: 0,
    }
}

fn opaque(img: &[u8]) -> usize {
    img.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 255)
        .count()
}

fn alpha(img: &[u8], x: usize, y: usize) -> u8 {
    img[(y * SPRITE_SIDE + x) * 4 + 3]
}

#[test]
fn every_look_is_square_with_transparent_corners() {
    let mut looks = vec![
        Look {
            stage: Stage::Egg { progress: 0.0 },
            ..chicken(1, 0)
        },
        Look {
            stage: Stage::Egg { progress: 0.95 },
            hat: Some(13),
            ..chicken(1, 0)
        },
    ];
    for level in [1, 3, 8, 20, 40, 75, 100] {
        for hat in (0..HATS.len() as u8).map(Some).chain([None, Some(250)]) {
            looks.push(Look {
                hat,
                ..chicken(level, 0xFF_FF_FF)
            });
        }
    }
    for look in &looks {
        let img = render(look);
        assert_eq!(img.len(), SPRITE_SIDE * SPRITE_SIDE * 4);
        let last = SPRITE_SIDE - 1;
        for (x, y) in [(0, 0), (last, 0), (0, last), (last, last)] {
            assert_eq!(alpha(&img, x, y), 0, "{look:?} corner {x},{y}");
        }
        assert!(opaque(&img) > 150, "{look:?} draws something");
    }
}

#[test]
fn eggs_and_chickens_differ() {
    let egg = render(&Look {
        stage: Stage::Egg { progress: 0.3 },
        ..chicken(1, 0xE0_A0_40)
    });
    let chick = render(&chicken(1, 0xE0_A0_40));
    assert_ne!(egg, chick);
    let cracked = render(&Look {
        stage: Stage::Egg { progress: 0.9 },
        ..chicken(1, 0xE0_A0_40)
    });
    assert_ne!(egg, cracked);
}

#[test]
fn hats_and_patterns_change_pixels() {
    let bare = render(&chicken(30, 0xC0_60_30));
    let mut seen = Vec::new();
    for id in 0..HATS.len() as u8 {
        let img = render(&Look {
            hat: Some(id),
            ..chicken(30, 0xC0_60_30)
        });
        assert_ne!(img, bare, "hat {id} shows");
        assert!(!seen.contains(&img), "hat {id} looks unique");
        seen.push(img);
    }
    assert_eq!(
        render(&Look {
            hat: Some(99),
            ..chicken(30, 0xC0_60_30)
        }),
        bare
    );

    let mut pattern = Vec::new();
    for y in 12..30 {
        for x in 4..20 {
            set_pattern_pixel(&mut pattern, x, y, 8);
        }
    }
    let painted = render(&Look {
        pattern: &pattern,
        ..chicken(30, 0xC0_60_30)
    });
    let changed = bare
        .as_chunks::<4>()
        .0
        .iter()
        .zip(painted.as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    assert!(changed > 100, "{changed} pixels changed");
    let egg = Look {
        stage: Stage::Egg { progress: 0.1 },
        ..chicken(1, 0)
    };
    assert_eq!(
        render(&Look {
            pattern: &pattern,
            ..egg
        }),
        render(&egg),
        "eggs ignore patterns"
    );
}

#[test]
fn facing_left_mirrors() {
    let mut pattern = Vec::new();
    set_pattern_pixel(&mut pattern, 10, 20, 3);
    let right = Look {
        pattern: &pattern,
        hat: Some(7),
        ..chicken(60, 0x44_88_CC)
    };
    let (a, b) = (
        render(&right),
        render(&Look {
            facing_left: true,
            ..right
        }),
    );
    assert_ne!(a, b);
    for y in 0..SPRITE_SIDE {
        for x in 0..SPRITE_SIDE {
            let i = (y * SPRITE_SIDE + x) * 4;
            let j = (y * SPRITE_SIDE + SPRITE_SIDE - 1 - x) * 4;
            assert_eq!(a[i..i + 4], b[j..j + 4]);
        }
    }
}

#[test]
fn chickens_grow() {
    let sizes: Vec<usize> = [1, 10, 20, 40]
        .iter()
        .map(|&l| opaque(&render(&chicken(l, 0x80_80_80))))
        .collect();
    assert!(sizes.windows(2).all(|w| w[0] < w[1]), "{sizes:?}");
    assert!(opaque(&render(&chicken(100, 0x80_80_80))) > 2 * sizes[0]);
    // Anchored at the feet: the bottom-most opaque row is the same.
    let bottom = |img: &[u8]| {
        (0..SPRITE_SIDE)
            .rev()
            .find(|&y| (0..SPRITE_SIDE).any(|x| alpha(img, x, y) > 0))
    };
    assert_eq!(
        bottom(&render(&chicken(1, 0))),
        bottom(&render(&chicken(40, 0)))
    );
}

#[test]
fn rendering_is_deterministic_and_fast() {
    let look = Look {
        hat: Some(15),
        ..chicken(100, 0x33_99_66)
    };
    let first = render(&look);
    let start = std::time::Instant::now();
    for _ in 0..20 {
        assert_eq!(render(&look), first);
    }
    // Debug builds are ~10× slower than release; the release target is < 1 ms.
    let per = start.elapsed() / 20;
    assert!(per.as_millis() < 75, "{per:?} per sprite");
}

/// `CHICKEN_SPRITE_DUMP=<dir> cargo test -p mumina-chicken dump` writes `sheet.ppm` there.
#[test]
fn dump_contact_sheet() {
    let Some(dir) = std::env::var_os("CHICKEN_SPRITE_DUMP") else {
        return;
    };
    let mut pattern = Vec::new();
    for y in 0..32 {
        for x in 0..32 {
            let v = match (x / 4 + y / 4) % 3 {
                0 => 2,
                1 => 3,
                _ => 0,
            };
            set_pattern_pixel(&mut pattern, x, y, if (8..12).contains(&y) { 5 } else { v });
        }
    }
    let egg = |progress, hat| Look {
        stage: Stage::Egg { progress },
        hat,
        ..chicken(1, 0x8B_5A_2B)
    };
    let mut looks = vec![
        egg(0.1, None),
        egg(0.6, None),
        egg(0.9, None),
        egg(0.3, Some(5)),
    ];
    let colors = [
        0xFF_D8_40, 0xFF_FF_FF, 0x1A_1A_1A, 0xC8_3A_2A, 0x3A_7B_E8, 0x5C_B8_4A,
    ];
    for (i, level) in [1u8, 3, 5, 8, 12, 16, 20, 25, 30, 40, 50, 60, 75, 100]
        .into_iter()
        .enumerate()
    {
        looks.push(chicken(level, colors[i % colors.len()]));
    }
    for level in [1u8, 100] {
        for c in colors {
            looks.push(chicken(level, c));
        }
    }
    for id in 0..HATS.len() as u8 {
        looks.push(Look {
            hat: Some(id),
            ..chicken(40, colors[usize::from(id) % colors.len()])
        });
    }
    looks.push(Look {
        pattern: &pattern,
        ..chicken(40, 0x8B_5A_2B)
    });
    looks.push(Look {
        pattern: &pattern,
        facing_left: true,
        hat: Some(6),
        ..chicken(100, 0x8B_5A_2B)
    });
    looks.push(Look {
        pattern: &pattern,
        hat: Some(18),
        ..chicken(1, 0x8B_5A_2B)
    });
    looks.push(Look {
        hat: Some(7),
        ..chicken(10, 0xFF_FF_FF)
    });

    let start = std::time::Instant::now();
    for look in &looks {
        std::hint::black_box(render(look));
    }
    eprintln!("{:?} per sprite", start.elapsed() / looks.len() as u32);
    let (cols, cell) = (8, SPRITE_SIDE + 2);
    let rows = looks.len().div_ceil(cols);
    let (w, h) = (cols * cell, rows * cell);
    let mut sheet = vec![0u8; w * h * 3];
    for (n, look) in looks.iter().enumerate() {
        let img = render(look);
        let bg: [u8; 3] = if (n / cols + n % cols) % 2 == 0 {
            [120, 150, 175]
        } else {
            [200, 214, 222]
        };
        for y in 0..cell {
            for x in 0..cell {
                let (sx, sy) = (x.wrapping_sub(1), y.wrapping_sub(1));
                let mut c = bg.map(u32::from);
                if sx < SPRITE_SIDE && sy < SPRITE_SIDE {
                    let p = &img[(sy * SPRITE_SIDE + sx) * 4..][..4];
                    let a = u32::from(p[3]);
                    c = [0, 1, 2].map(|k| (u32::from(p[k]) * a + c[k] * (255 - a)) / 255);
                }
                let o = ((n / cols * cell + y) * w + n % cols * cell + x) * 3;
                sheet[o..o + 3].copy_from_slice(&c.map(|v| v as u8));
            }
        }
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.extend_from_slice(&sheet);
    std::fs::write(std::path::Path::new(&dir).join("sheet.ppm"), out).expect("write sheet");
}

/// FNV-1a over a spread of classic (breed 0, egg style 0) renders. Pins the original art so
/// new breeds and egg styles never change how existing chickens look.
fn classic_digest() -> u64 {
    let mut pattern = Vec::new();
    for y in 0..32 {
        for x in 0..32 {
            set_pattern_pixel(&mut pattern, x, y, ((x * 7 + y * 3) % 16) as u8);
        }
    }
    let mut looks = Vec::new();
    for progress in [0.0, 0.3, 0.5, 0.6, 0.85, 0.95, 1.0] {
        for hat in [None, Some(5), Some(13)] {
            looks.push(Look {
                stage: Stage::Egg { progress },
                hat,
                ..chicken(1, 0x8B_5A_2B)
            });
        }
    }
    for level in [1u8, 3, 5, 8, 12, 16, 20, 25, 30, 40, 50, 60, 75, 100] {
        for hat in (0..HATS.len() as u8).map(Some).chain([None]) {
            looks.push(Look {
                hat,
                ..chicken(level, 0xC0_60_30)
            });
        }
        looks.push(Look {
            pattern: &pattern,
            facing_left: true,
            ..chicken(level, 0x1A_1A_1A)
        });
    }
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for look in &looks {
        for b in render(look) {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    let mask = crate::look::pattern_mask();
    for m in mask {
        h = (h ^ u64::from(m)).wrapping_mul(0x100_0000_01b3);
    }
    h
}

#[test]
fn classic_art_is_unchanged() {
    assert_eq!(
        classic_digest(),
        0x9df9_3ea2_03a8_056c,
        "digest {:#x}",
        classic_digest()
    );
}

#[test]
fn lone_hats_fit_the_canvas() {
    for id in 0..crate::hats::HATS.len() as u8 {
        let rgba = render_hat(id);
        let solid = |x: usize, y: usize| rgba[(y * SPRITE_SIDE + x) * 4 + 3] != 0;
        let count = (0..SPRITE_SIDE * SPRITE_SIDE)
            .filter(|i| solid(i % SPRITE_SIDE, i / SPRITE_SIDE))
            .count();
        assert!(count > 40, "hat {id}: {count} pixels");
        for i in 0..SPRITE_SIDE {
            let edge = solid(i, 0) || solid(0, i) || solid(i, 63) || solid(63, i);
            assert!(!edge, "hat {id} is cut off");
        }
    }
    assert!(render_hat(255).iter().all(|&b| b == 0));
}
