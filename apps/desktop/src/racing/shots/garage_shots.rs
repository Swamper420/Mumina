//! The garage tab, and every body style in every state of repair.
use super::*;

#[test]
fn garage_and_car_art() {
    let mut stage = Stage::new();
    let mut d = Driver::practice(garage::stock());
    let view = d.poll().unwrap().unwrap();
    stage.show(&view, &Timing::default(), 1, None);
    let s = stage.state();
    assert_eq!((s.get_tune_max(), s.get_tune_budget()), (10, 18));
    let tuned: Rc<RefCell<Vec<(i32, i32, bool)>>> = Rc::default();
    let log = tuned.clone();
    s.on_set_tune(move |stat, value, start| log.borrow_mut().push((stat, value, start)));
    let paint = Paint {
        tires: Tires::OffRoad,
        spoiler: Spoiler::SwanNeck,
        front_wing: FrontWing::Splitter,
        livery: Livery::TwinStripe,
        number: 27,
        ..Paint::basic(Model::Nauris, 0x2989ff)
    };
    s.set_preview(art::car(paint, Wear::default()));
    s.set_tire_choice(1);
    garage::describe(&s, paint);
    s.set_lobby_tab(1);
    stage.size(1920, 1080);
    stage.shot("garage-1080");
    stage.size(960, 600);
    stage.shot("garage-600");
    for _ in 0..60 {
        stage.window.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(780., 300.),
            delta_x: 0.,
            delta_y: -60.,
        });
        stage.settle();
    }
    stage.shot("garage-600-end");
    // The last row of the garage is reachable at the smallest size.
    let saved = Rc::new(RefCell::new(0));
    let log = saved.clone();
    s.on_save_car(move |_| *log.borrow_mut() += 1);
    for y in (450..570).step_by(8) {
        stage.click(915., y as f32);
    }
    assert!(*saved.borrow() > 0, "Save is out of reach");
    s.set_menu(true);
    s.set_lobby(false);
    s.set_racing(true);
    stage.shot("menu-600");
    s.set_menu(false);
    s.set_racing(false);
    s.set_results(true);
    stage.rows.set_vec(
        (1..=16)
            .map(|i| RaceRow {
                position: i,
                name: NAMES[i as usize % 9].into(),
                result: "1:23.45".into(),
                ..RaceRow::default()
            })
            .collect::<Vec<_>>(),
    );
    stage.shot("results-600");
    s.set_results(false);
    s.set_lobby(true);
    s.set_editing(true);
    stage.shot("editor-600");
    s.set_editing(false);
    s.set_lobby_tab(0);
    stage.shot("lobby-600");
    s.set_lobby_tab(2);
    stage.shot("rooms-600");
    s.set_lobby_tab(1);
    stage.size(1280, 1240);
    stage.shot("garage");
    // Click down the middle of the bars: each answers with its own stat.
    for y in 700..1100 {
        stage.click(1130., y as f32);
    }
    let mut hits = tuned.take();
    assert!(hits.iter().all(|h| (4..=7).contains(&h.1)), "{hits:?}");
    hits.retain(|h| h.2);
    hits.dedup();
    assert_eq!(hits.iter().map(|h| h.0).collect::<Vec<_>>(), [0, 1, 2]);

    // Every model in every stage, enlarged.
    let models = [Model::Korolla, Model::Nauris, Model::Vipera, Model::Brawler];
    let zoom = 5;
    let (w, h) = (56 * zoom + 20, 30 * zoom + 20);
    let mut sheet = art::Canvas::new((w * 5) as usize, (h * 8) as usize);
    sheet.rect(0, 0, w * 5, h * 8, 0x535960);
    let wear = |n| match n {
        0 => Wear::default(),
        4 => Wear {
            front: 3,
            right: 2,
            ..Wear::default()
        },
        n => Wear {
            front: n,
            rear: n,
            left: n,
            right: n,
        },
    };
    for row in 0..8 {
        let paint = Paint {
            tires: if row < 4 { Tires::Road } else { Tires::OffRoad },
            spoiler: [Spoiler::GtWing, Spoiler::Biplane][row / 4],
            front_wing: [FrontWing::LowDrag, FrontWing::HighDownforce][row / 4],
            livery: [Livery::Solid, Livery::TwinStripe][row % 2],
            ..Paint::basic(
                models[row % 4],
                [0xf54232, 0x2989ff, 0xffd92e, 0xe3e9ee][row % 4],
            )
        };
        for col in 0..5 {
            let body = art::body(paint, wear(col));
            for (i, px) in body.px.as_slice().iter().enumerate() {
                if px.a > 0 {
                    let (x, y) = (i as i32 % 56, i as i32 / 56);
                    let at = (i32::from(col) * w + 10, row as i32 * h + 10);
                    sheet.fill(at.0 + x * zoom, at.1 + y * zoom, zoom, zoom, *px);
                }
            }
        }
    }
    let bytes: Vec<u8> = sheet
        .px
        .as_slice()
        .iter()
        .flat_map(|p| [p.r, p.g, p.b, 255])
        .collect();
    save("cars", &bytes, (w * 5) as u32, (h * 8) as u32);
}
