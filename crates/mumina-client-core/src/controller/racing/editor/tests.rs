use super::*;
use crate::racing::{harbor_loop, pine_bay};

fn blank() -> Draft {
    let mut d = Draft::new(pine_bay());
    d.clear();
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
    assert!(matches!(d.take_damage(), Damage::Area(_)));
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
    let Damage::Area(a) = d.take_damage() else {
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
    d.clear();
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
    assert_eq!(d.take_damage(), Damage::Full);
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
