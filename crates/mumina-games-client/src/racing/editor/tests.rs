use super::*;
use crate::racing::{harbor_loop, pine_bay};

fn blank() -> Draft {
    let mut d = Draft::new(pine_bay());
    d.clear(Layout::Standard);
    d.take_damage();
    d
}

#[test]
fn dragged_gate_is_one_edit_and_can_be_erased_in_the_middle() {
    let mut d = blank();
    let a = Point { x: 10, y: 30 };
    let b = Point { x: 60, y: 30 };
    d.stroke(a, Tool::Gate, 1, true).unwrap();
    d.stroke(b, Tool::Gate, 1, false).unwrap();
    assert_eq!(d.anchor, Some(a));
    assert!(d.track.gates.is_empty());
    d.undo();
    assert!(d.anchor.is_none() && d.track.gates.is_empty());
    d.stroke(a, Tool::Gate, 1, true).unwrap();
    d.release(b, Tool::Gate).unwrap();
    assert_eq!(d.track.gates, vec![Gate { a, b }]);
    d.stroke(Point { x: 35, y: 31 }, Tool::Erase, 2, true)
        .unwrap();
    assert!(d.track.gates.is_empty());
    d.undo();
    assert_eq!(d.track.gates, vec![Gate { a, b }]);
    d.undo();
    assert!(d.track.gates.is_empty());
    d.redo();
    assert_eq!(d.track.gates, vec![Gate { a, b }]);
}

#[test]
fn clicking_a_road_spans_it_across_the_direction_of_travel() {
    let mut d = Draft::new(harbor_loop());
    // The start straight runs east, about 19 m wide around y = 124.
    let p = Point { x: 120, y: 124 };
    d.stroke(p, Tool::Gate, 1, true).unwrap();
    d.release(p, Tool::Gate).unwrap();
    let g = *d.track.gates.last().unwrap();
    assert!(g.a.x.abs_diff(g.b.x) <= 2, "{g:?}");
    let span = g.a.y.abs_diff(g.b.y);
    assert!((18..=26).contains(&span), "{g:?}");
    // Grass has no road to span.
    let grass = Point { x: 120, y: 90 };
    d.stroke(grass, Tool::Gate, 1, true).unwrap();
    assert!(d.release(grass, Tool::Gate).is_err());
}

#[test]
fn start_drag_aims_the_grid_in_fifteen_degree_steps() {
    let mut d = blank();
    let a = Point { x: 100, y: 80 };
    d.stroke(a, Tool::Start(0), 1, true).unwrap();
    d.release(Point { x: 100, y: 60 }, Tool::Start(0)).unwrap();
    assert_eq!((d.track.start, d.track.direction), (a, 18));
    assert!(matches!(d.take_damage(), Repaint::Area(_)));
}

#[test]
fn move_tool_drags_props_start_and_gate_ends() {
    let mut d = blank();
    d.stroke(Point { x: 40, y: 40 }, Tool::Place(Prop::House, 0), 1, true)
        .unwrap();
    d.stroke(Point { x: 41, y: 41 }, Tool::Move, 1, true)
        .unwrap();
    d.stroke(Point { x: 70, y: 50 }, Tool::Move, 1, false)
        .unwrap();
    d.release(Point { x: 70, y: 50 }, Tool::Move).unwrap();
    assert_eq!(d.track.objects[0].at, Point { x: 70, y: 50 });
    d.undo();
    assert_eq!(d.track.objects[0].at, Point { x: 40, y: 40 });
    let s = d.track.start;
    d.stroke(s, Tool::Move, 1, true).unwrap();
    d.stroke(Point { x: 20, y: 20 }, Tool::Move, 1, false)
        .unwrap();
    assert_eq!(d.track.start, Point { x: 20, y: 20 });
    assert!(
        d.stroke(Point { x: 250, y: 140 }, Tool::Move, 1, true)
            .is_err()
    );
}

#[test]
fn crowd_brush_spaces_fans_and_fill_floods_one_region() {
    let mut d = blank();
    let fan = Tool::Place(Prop::Spectator, 0);
    d.stroke(Point { x: 50, y: 50 }, fan, 1, true).unwrap();
    for x in 51..70 {
        d.stroke(Point { x, y: 50 }, fan, 1, false).unwrap();
    }
    let n = d.track.objects.len();
    assert!((9..=12).contains(&n), "{n} fans");
    assert!(d.track.objects.iter().all(|o| o.kind == Prop::Spectator));
    d.undo();
    assert!(
        d.track.objects.is_empty(),
        "the whole crowd stroke is one edit"
    );
    // Paint a ring of asphalt, then flood the inside with water.
    d.stroke(
        Point { x: 20, y: 20 },
        Tool::Paint(Surface::Asphalt),
        1,
        true,
    )
    .unwrap();
    for (x, y) in [(60, 20), (60, 60), (20, 60), (20, 20)] {
        d.stroke(Point { x, y }, Tool::Paint(Surface::Asphalt), 1, false)
            .unwrap();
    }
    d.take_damage();
    d.stroke(Point { x: 40, y: 40 }, Tool::Fill(Surface::Water), 1, true)
        .unwrap();
    let t = &d.track;
    assert_eq!(surface(t, 40., 40.), Surface::Water);
    assert_eq!(surface(t, 100., 100.), Surface::Grass);
    assert_eq!(surface(t, 20., 40.), Surface::Asphalt);
    let Repaint::Area(a) = d.take_damage() else {
        panic!("fill reports its area");
    };
    assert!(a.x1 < 70. && a.y1 < 70.);
}

#[test]
fn smoothing_levels_a_spike() {
    let mut d = blank();
    d.stroke(Point { x: 50, y: 50 }, Tool::Raise, 3, true)
        .unwrap();
    let peak = |d: &Draft| d.track.terrain[50 * d.track.layout.columns() + 50] >> 4;
    let high = peak(&d);
    assert!(high >= 2);
    d.stroke(Point { x: 50, y: 50 }, Tool::Smooth, 8, true)
        .unwrap();
    assert!(peak(&d) < high);
}

#[test]
fn standard_layout_reaches_far_corner_and_undo_restores_classic() {
    let original = pine_bay();
    let mut d = Draft::new(original.clone());
    d.clear(Layout::Standard);
    let p = Point { x: 299, y: 151 };
    d.stroke(p, Tool::Paint(Surface::Gravel), 1, true).unwrap();
    assert_eq!(surface(&d.track, 299., 151.), Surface::Gravel);
    d.stroke(
        Point { x: 260, y: 120 },
        Tool::Place(Prop::Bridge, 23),
        1,
        true,
    )
    .unwrap();
    assert_eq!(d.track.objects[0].turns, 23);
    let wire = mumina_protocol::encode_cbor_frame(&d.track).unwrap();
    assert_eq!(
        d.track,
        mumina_protocol::decode_cbor_payload::<Track>(&wire[4..]).unwrap()
    );
    for _ in 0..3 {
        d.undo();
    }
    assert_eq!(d.track, original);
    assert_eq!(d.take_damage(), Repaint::Full);
}

#[test]
fn problems_list_what_is_missing() {
    let d = blank();
    assert_eq!(
        problems(&d.track),
        vec!["Add at least two checkpoints", "Place a pit crew"]
    );
    assert!(problems(&harbor_loop()).is_empty());
}

/// Build a circuit on a blank board with the editor's tools only, then drive a lap of it
/// in the race simulation, following the painted road.
#[test]
fn circuit_built_from_blank_with_the_tools_is_raced_for_a_lap() {
    use std::f32::consts::{PI, TAU};
    let mut d = blank();
    // An oval road, 16 m wide, painted as one brush stroke. With y pointing down,
    // driving toward larger `t` runs west along the bottom straight.
    let (cx, cy, ax, ay) = (150., 76., 115., 55.);
    let oval = |t: f32| (cx + ax * t.cos(), cy + ay * t.sin());
    let at = |t: f32| {
        let (x, y) = oval(t);
        Point {
            x: x.round() as u16,
            y: y.round() as u16,
        }
    };
    let road = Tool::Paint(Surface::Asphalt);
    d.stroke(at(0.), road, 8, true).unwrap();
    for k in 1..=90 {
        d.stroke(at(k as f32 / 90. * TAU), road, 8, false).unwrap();
    }
    d.release(at(TAU), road).unwrap();
    // Start mid-way along the bottom straight, dragged to aim the grid west.
    let start = at(PI / 2.);
    d.stroke(start, Tool::Start(0), 1, true).unwrap();
    d.release(
        Point {
            x: start.x - 20,
            ..start
        },
        Tool::Start(0),
    )
    .unwrap();
    // Click the road at each end and at the top for three checkpoints, in driving order.
    for t in [PI, 1.5 * PI, 0.] {
        d.stroke(at(t), Tool::Gate, 1, true).unwrap();
        d.release(at(t), Tool::Gate).unwrap();
    }
    assert_eq!(problems(&d.track), vec!["Place a pit crew"]);
    let pit = Point { x: 150, y: 100 };
    d.stroke(pit, Tool::Place(Prop::Pit, 0), 1, true).unwrap();
    d.release(pit, Tool::Place(Prop::Pit, 0)).unwrap();
    assert!(problems(&d.track).is_empty(), "{:?}", problems(&d.track));

    let mut race = mumina_racing::Race::default();
    let paint = Paint::basic(Model::Korolla, 0xd03030);
    race.join(1, "Builder".into(), paint).unwrap();
    race.apply(1, Request::Circuit(d.track.clone())).unwrap();
    race.apply(1, Request::Start).unwrap();
    // Waypoints every 10° around the oval from the start, then just past the line.
    let mut points: Vec<_> = (1..=36)
        .map(|k| oval(PI / 2. + k as f32 * TAU / 36.))
        .collect();
    points.push(oval(PI / 2. + 0.15));
    let (mut next, mut on_road, mut racing) = (0, 0, 0);
    for _ in 0..150 * HZ {
        let c = &race.state().cars[0];
        if c.laps == 1 {
            break;
        }
        while next + 1 < points.len() && (points[next].0 - c.x).hypot(points[next].1 - c.y) < 14. {
            next += 1;
        }
        let (tx, ty) = points[next];
        let turn = ((ty - c.y).atan2(tx - c.x) - c.heading + PI).rem_euclid(TAU) - PI;
        // A steady pace keeps the car on this small oval; flat out it would run wide.
        let mut keys = if c.speed < 8. || (c.speed < 24. && turn.abs() < 0.9) {
            GAS
        } else {
            0
        };
        if turn > 0.04 {
            keys |= RIGHT;
        } else if turn < -0.04 {
            keys |= LEFT;
        }
        if race.state().phase == Phase::Racing {
            racing += 1;
            on_road += usize::from(surface(&d.track, c.x, c.y) == Surface::Asphalt);
        }
        race.apply(1, Request::Input(keys)).unwrap();
        race.step();
    }
    let c = &race.state().cars[0];
    assert_eq!(
        c.laps, 1,
        "no lap: stuck at waypoint {next} near ({}, {})",
        c.x, c.y
    );
    assert!(c.best_lap.is_some());
    assert!(
        on_road * 10 >= racing * 9,
        "drove the road for only {on_road} of {racing} ticks"
    );
}

fn at(x: u16, y: u16) -> Point {
    Point { x, y }
}

/// One press at `a`, a drag to `b` and a release.
fn sweep(d: &mut Draft, tool: Tool, radius: u16, a: Point, b: Point) {
    d.stroke(a, tool, radius, true).unwrap();
    d.stroke(b, tool, radius, false).unwrap();
    d.release(b, tool).unwrap();
}

#[test]
fn hills_rise_by_the_height_asked_for_and_fall_back_to_flat_ground() {
    use mumina_racing::hill;
    for (layout, radius) in [
        (Layout::Standard, 40),
        (Layout::Grand, 100),
        (Layout::Huge, 250),
    ] {
        let mut d = Draft::new(pine_bay());
        d.clear(layout);
        assert!(d.track.hills.is_empty());
        let (w, h) = (layout.width() as u16, layout.height() as u16);
        let top = at(w / 2 / 25 * 25, h / 2 / 25 * 25);
        let up = Tool::RaiseHill(8);
        d.take_damage();
        d.stroke(top, up, radius, true).unwrap();
        // Lingering doesn't build a tower.
        for _ in 0..20 {
            d.stroke(top, up, radius, false).unwrap();
        }
        d.release(top, up).unwrap();
        let peak = |d: &Draft| hill(&d.track, top.x as f32, top.y as f32);
        let once = peak(&d);
        assert!((6. ..=9.).contains(&once), "{layout:?}: {once} m");
        assert!(matches!(d.take_damage(), Repaint::Area(a) if a.x0 < top.x as f32));
        assert_eq!(hill(&d.track, 0., 0.), 0.);
        d.stroke(top, up, radius, true).unwrap();
        d.release(top, up).unwrap();
        assert!(peak(&d) > once * 1.8);
        // A rougher neighbour evens out.
        let slope = |d: &Draft| {
            let x = top.x as f32 + f32::from(radius) / 2.;
            hill(&d.track, x - 10., top.y as f32) - hill(&d.track, x + 10., top.y as f32)
        };
        let steep = slope(&d);
        for _ in 0..6 {
            sweep(&mut d, Tool::SmoothHill, radius, top, top);
        }
        assert!(slope(&d) < steep && slope(&d) > 0.);
        let hills = d.track.hills.clone();
        // Flat ground needs no grid, so the last of these strokes drops it.
        for _ in 0..3 {
            if !d.track.hills.is_empty() {
                sweep(&mut d, Tool::LowerHill(20), 300, top, top);
            }
        }
        assert!(d.track.hills.is_empty());
        while d.track.hills != hills {
            assert!(d.can_undo());
            d.undo();
        }
        assert!(matches!(d.take_damage(), Repaint::Area(_)));
        let frame = mumina_protocol::encode_cbor_frame(&d.track).unwrap();
        let back: Track = mumina_protocol::decode_cbor_payload(&frame[4..]).unwrap();
        assert_eq!(back, d.track);
    }
}

#[test]
fn there_is_nothing_to_lower_on_flat_land() {
    let mut d = blank();
    assert!(d.stroke(at(150, 75), Tool::LowerHill(5), 60, true).is_err());
    d.release(at(150, 75), Tool::LowerHill(5)).unwrap();
    assert!(d.track.hills.is_empty());
    // The refused stroke leaves no undo step: this goes straight back to Pine Bay.
    d.undo();
    assert_eq!(d.track, pine_bay());
}

#[test]
fn sixty_edits_of_a_huge_circuit_stay_small_and_undo_exactly() {
    let mut d = Draft::new(pine_bay());
    d.clear(Layout::Huge);
    let mut states = vec![d.track.clone()];
    let road = Tool::Paint(Surface::Asphalt);
    for k in 0..59u16 {
        let (a, b) = (
            at(60 + k * 48, 100 + k * 20),
            at(2900 - k * 40, 1500 - k * 9),
        );
        match k % 5 {
            0 => sweep(&mut d, Tool::RaiseHill(9), 200, a, b),
            1 => sweep(&mut d, Tool::Raise, 60, a, b),
            2 => sweep(&mut d, Tool::Place(Prop::Tree, 3), 1, a, b),
            3 => {
                d.stroke(a, Tool::Start(4), 1, true).unwrap();
                d.release(a, Tool::Start(4)).unwrap();
            }
            _ => sweep(&mut d, road, 10, a, b),
        }
        if d.track != *states.last().unwrap() {
            states.push(d.track.clone());
        }
    }
    // As many copies of the map would be 70 MB.
    let (steps, bytes) = (states.len() - 1, d.history.bytes());
    eprintln!("{steps} steps take {bytes} bytes");
    assert!(
        steps > 40 && bytes < 6 << 20,
        "{steps} steps, {bytes} bytes"
    );
    for t in states.iter().rev() {
        assert_eq!(d.track, *t);
        d.undo();
    }
    assert_eq!(d.track, pine_bay());
    for t in &states {
        d.redo();
        assert_eq!(d.track, *t);
    }
    assert!(!d.can_redo());
}

#[test]
fn floods_of_a_huge_circuit_are_quick_and_capped() {
    let mut d = Draft::new(pine_bay());
    d.clear(Layout::Huge);
    // A winding wall makes the flood turn back on itself.
    for k in 0..28u16 {
        let (from, to) = if k % 2 == 0 { (0, 1500) } else { (99, 1599) };
        let x = 100 + k * 100;
        sweep(
            &mut d,
            Tool::Paint(Surface::Gravel),
            2,
            at(x, from),
            at(x, to),
        );
    }
    let now = std::time::Instant::now();
    for k in 0..60 {
        let s = [Surface::Snow, Surface::Sand][k % 2];
        d.stroke(at(5, 5), Tool::Fill(s), 1, true).unwrap();
        d.release(at(5, 5), Tool::Fill(s)).unwrap();
    }
    eprintln!("60 floods of 1.2 M cells with undo: {:?}", now.elapsed());
    assert_eq!(surface(&d.track, 2990., 1590.), Surface::Sand);
    assert!(d.history.bytes() <= 24 << 20);
    let mut undone = 0;
    while d.can_undo() {
        d.undo();
        undone += 1;
    }
    assert!(undone > 10);
}

#[test]
fn undo_repaints_only_what_it_brings_back() {
    let mut d = Draft::new(pine_bay());
    d.clear(Layout::Huge);
    let house = Tool::Place(Prop::House, 0);
    d.stroke(at(500, 500), house, 1, true).unwrap();
    d.release(at(500, 500), house).unwrap();
    let ground = Tool::Paint(Surface::Dirt);
    sweep(&mut d, ground, 10, at(800, 900), at(900, 900));
    d.take_damage();
    d.undo();
    let Repaint::Area(a) = d.take_damage() else {
        panic!("a local undo");
    };
    assert!(a.x0 > 770. && a.x1 < 930. && a.y0 > 870. && a.y1 < 930.);
    d.undo();
    let Repaint::Area(a) = d.take_damage() else {
        panic!("a local undo");
    };
    assert!(a.x0 > 480. && a.x1 < 520.);
    d.redo();
    assert_eq!(d.track.objects.len(), 1);
}

#[test]
fn a_far_view_makes_things_easier_to_grab() {
    let mut d = Draft::new(pine_bay());
    d.clear(Layout::Huge);
    let house = Tool::Place(Prop::House, 0);
    d.stroke(at(500, 500), house, 1, true).unwrap();
    d.release(at(500, 500), house).unwrap();
    assert!(d.stroke(at(518, 500), Tool::Move, 1, true).is_err());
    d.reach = 24.;
    sweep(&mut d, Tool::Move, 1, at(518, 500), at(600, 520));
    assert_eq!(d.track.objects[0].at, at(600, 520));
    // A shaky click is still a click, not a tiny line.
    d.stroke(at(900, 900), Tool::Start(5), 1, true).unwrap();
    d.release(at(910, 905), Tool::Start(5)).unwrap();
    assert_eq!((d.track.start, d.track.direction), (at(900, 900), 5));
}
