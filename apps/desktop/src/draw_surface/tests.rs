use super::*;
use mumina_protocol::DrawCanvas;

fn stroke(color: u32, pts: &[(f64, f64, f64)]) -> DrawOp {
    DrawOp::Stroke {
        color,
        points: pts
            .iter()
            .flat_map(|&(x, y, d)| [q(x), q(y), q(d)])
            .collect(),
    }
}

#[test]
fn cut_rotate_and_resize_are_one_replayable_action() {
    let mut s = DrawingSurface::new();
    let dot = stroke(0x0000ff, &[(12., 12., 4.)]);
    let cut = DrawOp::Paste {
        transform: mumina_protocol::PasteTransform {
            cut: true,
            quarter_turns: 1,
            width: 20,
            height: 20,
            flip: false,
        },
        x: 10,
        y: 10,
        width: 10,
        height: 10,
        to_x: 100,
        to_y: 100,
        transparent: false,
        lasso: vec![],
    };
    s.apply(dot.clone());
    s.apply(cut.clone());
    assert_eq!(s.color_at(12., 12.), WHITE);
    assert_eq!(s.color_at(114., 104.), 0xff);
    let mut late = DrawingSurface::new();
    late.load(&[dot, cut, DrawOp::Undo]);
    assert_eq!(late.color_at(12., 12.), 0xff);
    late.apply(DrawOp::Redo);
    assert_eq!(s.pixels(), late.pixels());
}
#[test]
fn strokes_fill_and_undo_follow_protocol_rules() {
    let mut s = DrawingSurface::new();
    let mut reference = DrawCanvas::new();
    let ops = vec![
        stroke(
            0x000000,
            &[
                (100.0, 100.0, 6.0),
                (300.0, 100.0, 6.0),
                (300.0, 100.0, 6.0),
            ],
        ),
        DrawOp::Extend {
            points: vec![q(300.0), q(300.0), q(6.0), q(300.0), q(300.0), q(6.0)],
        },
        DrawOp::Fill {
            x: 10,
            y: 10,
            color: 0xff0000,
        },
        DrawOp::Undo,
        DrawOp::Redo,
        DrawOp::Clear,
        DrawOp::Clear, // refused: already clear
        DrawOp::Undo,
    ];
    for op in ops {
        let a = s.apply(op.clone());
        let b = reference.apply(op).is_ok();
        assert_eq!(a, b);
    }
    assert_eq!(s.point_count(), reference.point_count());
    // After undoing the clear, the red fill is visible again in the corner.
    assert_eq!(s.color_at(10.0, 10.0), 0xff0000);
    // The stroke itself stays black.
    assert_eq!(s.color_at(200.0, 100.0), 0x000000);
}

#[test]
fn replay_reproduces_identical_pixels() {
    let mut a = DrawingSurface::new();
    let mut canvas = DrawCanvas::new();
    let ops = vec![
        stroke(
            0x00ff00,
            &[(50.0, 50.0, 20.0), (400.0, 380.0, 30.0), (800.0, 90.0, 4.0)],
        ),
        DrawOp::Fill {
            x: 600,
            y: 600,
            color: 0x0000ff,
        },
        stroke(0xffffff, &[(10.0, 800.0, 60.0), (1190.0, 10.0, 60.0)]),
        DrawOp::Undo,
    ];
    for op in ops {
        a.apply(op.clone());
        let _ = canvas.apply(op);
    }
    let mut b = DrawingSurface::new();
    b.load(&canvas.replay_ops());
    assert!(a.pixels() == b.pixels(), "replay must be pixel-identical");
    assert!(a.can_redo() && b.can_redo());
}

#[test]
fn paste_copies_pixels_undoes_and_replays() {
    let mut a = DrawingSurface::new();
    let mut canvas = DrawCanvas::new();
    let ops = vec![
        stroke(0xff0000, &[(20.0, 20.0, 10.0), (60.0, 20.0, 10.0)]),
        DrawOp::Paste {
            transform: Default::default(),
            x: 10,
            y: 10,
            width: 60,
            height: 20,
            to_x: 1_180,
            to_y: 500,
            transparent: false,
            lasso: Vec::new(),
        },
    ];
    for op in ops {
        assert!(a.apply(op.clone()));
        canvas.apply(op).unwrap();
    }
    assert_eq!(a.color_at(40.0, 20.0), 0xff0000);
    assert_eq!(a.color_at(1_190.0, 510.0), 0xff0000, "clipped copy landed");
    assert_eq!(a.color_at(1_190.0, 530.0), WHITE);
    let mut b = DrawingSurface::new();
    b.load(&canvas.replay_ops());
    assert!(a.pixels() == b.pixels(), "paste replays pixel-identically");
    assert!(a.apply(DrawOp::Undo));
    assert_eq!(a.color_at(1_190.0, 510.0), WHITE);
    assert_eq!(a.point_count(), 2, "a paste costs no points");
}

#[test]
fn transparent_paste_leaves_out_the_white_background() {
    let mut a = DrawingSurface::new();
    let mut canvas = DrawCanvas::new();
    // A black square outline (white inside) at 100..140, and a red patch at 400..520.
    let outline = stroke(
        0,
        &[
            (100.0, 100.0, 4.0),
            (140.0, 100.0, 4.0),
            (140.0, 140.0, 4.0),
            (100.0, 140.0, 4.0),
            (100.0, 100.0, 4.0),
            // Smoothing ends halfway along the last segment: repeat it to close the square.
            (100.0, 100.0, 4.0),
        ],
    );
    let patch = stroke(0xff0000, &[(410.0, 460.0, 100.0), (510.0, 460.0, 100.0)]);
    let paste = DrawOp::Paste {
        transform: Default::default(),
        x: 90,
        y: 90,
        width: 60,
        height: 60,
        to_x: 420,
        to_y: 430,
        transparent: true,
        lasso: Vec::new(),
    };
    let preview = {
        let mut s = DrawingSurface::new();
        s.apply(outline.clone());
        let mask = PasteMask {
            transparent: true,
            lasso: Vec::new(),
        };
        s.crop(90, 90, 60, 60, &mask).0
    };
    for op in [outline, patch] {
        assert!(a.apply(op.clone()));
        canvas.apply(op).unwrap();
    }
    let before = a.pixels().to_vec();
    assert!(a.apply(paste.clone()));
    canvas.apply(paste).unwrap();
    assert_eq!(a.color_at(422.0, 432.0), 0xff0000, "background left out");
    assert_eq!(a.color_at(450.0, 460.0), WHITE, "enclosed white kept");
    assert_eq!(a.color_at(430.0, 440.0), 0, "outline pasted");

    // Every pixel matches the straight-alpha preview composited over the old canvas.
    for r in 0..60 {
        for c in 0..60 {
            let p = (r * 60 + c) * 4;
            let alpha = u32::from(preview[p + 3]);
            let d = ((430 + r) * W + 420 + c) * 4;
            for ch in 0..3 {
                let want = (u32::from(preview[p + ch]) * alpha
                    + u32::from(before[d + ch]) * (255 - alpha)
                    + 127)
                    / 255;
                let got = u32::from(a.pixels()[d + ch]);
                assert!(want.abs_diff(got) <= 2, "({c}, {r}): {want} vs {got}");
            }
        }
    }
    let mut b = DrawingSurface::new();
    b.load(&canvas.replay_ops());
    assert!(
        a.pixels() == b.pixels(),
        "transparent paste replays pixel-identically"
    );
}

#[test]
fn magic_lasso_picks_only_the_drawing_it_loops_around() {
    let mut a = DrawingSurface::new();
    // A blue dot and a red dot side by side; the lasso loops loosely around the blue one
    // and cuts into the red one.
    a.apply(stroke(0x0000ff, &[(100.0, 100.0, 20.0)]));
    a.apply(stroke(0xff0000, &[(140.0, 100.0, 20.0)]));
    let lasso = vec![60, 60, 132, 60, 132, 140, 60, 140];
    assert_eq!(a.lasso_bounds(&lasso), Some((90, 90, 42, 20)));
    assert_eq!(
        a.lasso_bounds(&[300, 300, 340, 300, 320, 340]),
        None,
        "nothing drawn"
    );
    let paste = DrawOp::Paste {
        transform: Default::default(),
        x: 90,
        y: 90,
        width: 42,
        height: 20,
        to_x: 500,
        to_y: 500,
        transparent: true,
        lasso,
    };
    let mut canvas = DrawCanvas::new();
    for op in [
        stroke(0x0000ff, &[(100.0, 100.0, 20.0)]),
        stroke(0xff0000, &[(140.0, 100.0, 20.0)]),
        stroke(0x00ff00, &[(520.0, 520.0, 100.0)]),
        paste,
    ] {
        canvas.apply(op).unwrap();
    }
    let mut b = DrawingSurface::new();
    b.load(&canvas.replay_ops());
    assert_eq!(b.color_at(511.0, 511.0), 0x0000ff, "the blue dot landed");
    assert_eq!(b.color_at(535.0, 502.0), 0x00ff00, "background left out");
    assert_eq!(
        b.color_at(541.0, 511.0),
        0xff0000,
        "the red dot's cut-in slice"
    );
    assert_eq!(b.color_at(545.0, 511.0), 0x00ff00, "outside the lasso");
    assert_eq!(b.point_count(), 3 + 4, "lasso vertices count as points");
}

#[test]
fn js_rounding_matches_math_round() {
    assert_eq!(js_round(2.5), 3.0);
    assert_eq!(js_round(-2.5), -2.0);
    assert_eq!(js_round(0.49), 0.0);
}
