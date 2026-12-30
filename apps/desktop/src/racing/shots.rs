//! The race window rendered headless with made-up standings, through the same code that
//! fills it in a real race. Checks what clicks and keys may do.
//! `MUMINA_RACE_SHOTS=<dir>` saves each screen as a PNG for a visual check.
use super::dents::Wear;
use super::{art, course, garage, hud, pit, render, smoke, trails};
use mumina_games_client::racing::{Driver, Spectator, Timing, View, order};
use mumina_games_ui::{RaceCar, RacePose, RaceRow, RaceState, RaceWindow, Theme};
use mumina_protocol::SessionId;
use mumina_racing::wire::*;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model as _, ModelRc, PhysicalSize, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

mod garage_shots;

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

struct Stage {
    window: Rc<MinimalSoftwareWindow>,
    ui: RaceWindow,
    rows: Rc<VecModel<RaceRow>>,
    pit: pit::Pit,
    ids: Vec<SessionId>,
}

fn save(name: &str, bytes: &[u8], width: u32, height: u32) {
    if let Some(dir) = std::env::var_os("MUMINA_RACE_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        image::save_buffer(path, bytes, width, height, image::ColorType::Rgba8).unwrap();
    }
}

impl Stage {
    fn new() -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = RaceWindow::new().unwrap();
        let rows = Rc::new(VecModel::default());
        let s = ui.global::<RaceState>();
        s.set_gpu(false);
        s.set_sprite_size(art::SPRITE_SIZE);
        s.set_standings(ModelRc::from(rows.clone()));
        garage::palettes(&s);
        ui.show().unwrap();
        window.dispatch_event(WindowEvent::WindowActiveChanged(true));
        Self {
            window,
            ui,
            rows,
            pit: pit::Pit::default(),
            ids: vec![],
        }
    }

    fn state(&self) -> RaceState<'_> {
        self.ui.global::<RaceState>()
    }

    fn size(&self, width: u32, height: u32) {
        self.window.set_size(PhysicalSize::new(width, height));
        self.settle();
    }

    fn settle(&self) {
        for _ in 0..3 {
            platform::update_timers_and_animations();
        }
    }

    fn shot(&self, name: &str) {
        self.settle();
        let frame = self.window.take_snapshot().unwrap();
        save(name, frame.as_bytes(), frame.width(), frame.height());
    }

    fn show(&mut self, view: &View, timing: &Timing, me: SessionId, watch: Option<SessionId>) {
        let state = self.ui.global::<RaceState>();
        let hud = hud::Hud {
            view,
            me,
            watch,
            timing,
            split: None,
        };
        self.ids = hud::show(&state, &hud, &mut self.pit, &self.rows);
    }

    fn click(&self, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        for e in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            self.window.dispatch_event(e);
        }
        self.settle();
    }

    fn key(&self, text: &str) {
        let text: slint::SharedString = text.into();
        self.window
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        self.window
            .dispatch_event(WindowEvent::KeyReleased { text });
        self.settle();
    }

    /// Put the course, the marks and the cars on the board, in chase view of `focus`.
    fn board(&self, view: &View, focus: SessionId, trails: &trails::Trails) -> course::Course {
        let s = self.state();
        let t = &view.track;
        let mut course = course::Course::default();
        let tiles = course::paint(t, &[], &|| true).unwrap();
        course.replace(t.layout, tiles);
        let (_, rows) = render::size(t.layout);
        s.set_world_w(t.layout.width() as f32);
        s.set_world_h(rows as f32 / render::scale(t.layout) as f32);
        s.set_course_scale(render::scale(t.layout) as f32);
        s.set_course(ModelRc::from(course.model.clone()));
        s.set_trails(ModelRc::from(trails.model.clone()));
        s.set_chase(true);
        let mut cars = vec![];
        let mut poses = vec![];
        let ranked = order(view);
        for c in &view.state.cars {
            let y = render::project(t, c.x, c.y);
            if c.id == focus {
                s.set_focus_x(c.x + 12.);
                s.set_focus_y(y);
            }
            let degrees = c.heading.to_degrees() as i32;
            cars.push(RaceCar {
                sprite: art::sprite(c.paint, c.damage.into(), degrees),
                color: super::color(c.paint.rgb),
                tag: (1 + ranked.iter().position(|r| r.id == c.id).unwrap())
                    .to_string()
                    .into(),
                mine: c.id == focus,
            });
            poses.push(RacePose {
                x: c.x,
                y,
                heading: c.heading.to_degrees(),
                ..RacePose::default()
            });
        }
        s.set_cars(ModelRc::new(VecModel::from(cars)));
        s.set_poses(ModelRc::new(VecModel::from(poses)));
        course
    }
}

const NAMES: [&str; 9] = [
    "Joe",
    "Maximilian the Third",
    "Bea",
    "Sir Skids-a-Lot",
    "Kalle",
    "Ninni",
    "Otto",
    "Pecksworth",
    "Anni",
];

/// Nine cars after a lap and a bit, a second or two apart; the last is lapped. You are car 1,
/// running third.
fn race(track: Arc<Track>) -> (View, Timing) {
    let mut d = Driver::practice(Paint::basic(Model::Korolla, 0xf54232));
    let template = d.poll().unwrap().unwrap().state.cars[0].clone();
    let sectors = track.gates.len() as u32 + 1;
    let paints = [0xf54232, 0x2989ff, 0xffd92e, 0x68db47, 0xa96cff];
    let ids = [2, 3, 1, 4, 5, 6, 7, 8, 9];
    let models = [Model::Korolla, Model::Vipera, Model::Nauris, Model::Brawler];
    let mut timing = Timing::default();
    let now = sectors * 260 + 230;
    // Everyone but the last is just past the line, strung out along the road.
    let (sin, cos) = mumina_games_client::racing::angle(track.direction).sin_cos();
    let mut view = None;
    for tick in (0..=now).step_by(2) {
        let cars = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let late = if i == 8 { 260 * sectors } else { 30 * i as u32 };
                let count = tick.saturating_sub(late) / 260;
                let along = if i == 8 { -30. } else { 104. - 13. * i as f32 };
                let across = if i % 2 == 0 { 2.5 } else { -2.5 };
                Car {
                    id,
                    name: NAMES[id as usize - 1].into(),
                    paint: Paint {
                        number: id as u8,
                        spoiler: Spoiler::GtWing,
                        front_wing: FrontWing::LowDrag,
                        ..Paint::basic(
                            models[usize::from(id) % 4],
                            paints[usize::from(id) % paints.len()],
                        )
                    },
                    x: f32::from(track.start.x) + along * cos - across * sin,
                    y: f32::from(track.start.y) + along * sin + across * cos,
                    heading: mumina_games_client::racing::angle(track.direction),
                    speed: 83. + i as f32,
                    laps: (count / sectors) as u8,
                    gates: (count % sectors) as u8,
                    best_lap: (count >= sectors).then_some(260 * sectors),
                    ..template.clone()
                }
            })
            .collect();
        let state = Standings {
            phase: Phase::Racing,
            ticks: tick,
            cars,
            downed: vec![],
        };
        timing.observe(&track, &state);
        view = Some(View {
            track: track.clone(),
            state,
        });
    }
    (view.unwrap(), timing)
}

fn car(view: &mut View, id: SessionId) -> &mut Car {
    view.state.cars.iter_mut().find(|c| c.id == id).unwrap()
}

/// The damaged car's own marks around it, as a trail of laps and one long slide.
fn marks(view: &View) -> trails::Trails {
    let mut trails = trails::Trails::default();
    let mut v = view.clone();
    v.state.cars.retain(|c| c.id == 1);
    let home = v.state.cars[0].clone();
    v.state.ticks = 10;
    for pass in 0..14 {
        for i in 0..90 {
            let before = v.clone();
            v.state.ticks += 1;
            let c = &mut v.state.cars[0];
            c.x = home.x - 60. + i as f32 * 1.4;
            c.y = home.y + (pass % 4) as f32 * 0.6 - 1.;
            c.skidding = pass == 9 && i > 20;
            if pass == 9 {
                c.y += i as f32 * 0.08;
            }
            c.speed = 80.;
            if i > 0 {
                trails.update(Some(&before), &v);
            }
        }
    }
    trails
}

#[test]
fn the_race_window_reads_well_and_only_keys_drive() {
    let mut stage = Stage::new();
    let track = Arc::new(mumina_games_client::racing::coast_run());
    let (mut view, timing) = race(track);
    {
        let me = car(&mut view, 1);
        (me.fuel, me.tires) = (64., 71.);
        (me.draft, me.dirty_air) = (0.7, 0.3);
        me.line_grip = 6;
        me.damage = Damage {
            front: 34,
            rear: 8,
            left: 0,
            right: 55,
        };
        car(&mut view, 2).damage.rear = 90;
        car(&mut view, 6).damage.left = 50;
        car(&mut view, 7).service = 60;
    }
    let trails = marks(&view);
    let _course = stage.board(&view, 1, &trails);
    let drives: Rc<RefCell<Vec<(i32, bool)>>> = Rc::default();
    let log = drives.clone();
    stage
        .state()
        .on_drive(move |bit, down| log.borrow_mut().push((bit, down)));
    let steps: Rc<RefCell<Vec<i32>>> = Rc::default();
    let log = steps.clone();
    stage
        .state()
        .on_spectate(move |by| log.borrow_mut().push(by));
    let followed: Rc<RefCell<Vec<i32>>> = Rc::default();
    let log = followed.clone();
    stage
        .state()
        .on_follow(move |row| log.borrow_mut().push(row));

    stage.show(&view, &timing, 1, None);
    let s = stage.state();
    assert_eq!((s.get_place(), s.get_field()), (3, 9));
    let result = |i: usize| stage.rows.row_data(i).unwrap().result;
    assert_eq!(result(1), "+0.50");
    assert_eq!(result(6), "PIT");
    assert_eq!(result(8), "+1 lap");
    assert_eq!(
        s.get_last_lap(),
        slint::SharedString::from(super::time(260 * 9 + 60))
    );
    for (name, w, h) in [
        ("race-1280", 1280, 720),
        ("race-1920", 1920, 1080),
        ("race-960", 960, 600),
        ("race-2560", 2560, 1080),
    ] {
        stage.size(w, h);
        stage.shot(name);
    }
    stage.ui.global::<Theme>().set_touch(true);
    stage.size(1280, 720);
    stage.shot("race-touch");
    stage.ui.global::<Theme>().set_touch(false);

    // In trouble: everything low, a wreck, and smoke.
    {
        let me = car(&mut view, 1);
        (me.fuel, me.tires, me.line_grip) = (4., 21., -9);
        me.damage = Damage {
            front: 88,
            rear: 45,
            left: 20,
            right: 72,
        };
        me.skidding = true;
        me.speed = 128.;
    }
    let mut puffs = smoke::Smoke::default();
    let start = Instant::now();
    for i in 0..60 {
        let c = &view.state.cars[2];
        let source = smoke::Source {
            x: c.x,
            y: render::project(&view.track, c.x, c.y),
            heading: c.heading,
            speed: 12.,
            damage: c.damage,
        };
        puffs.update(
            start + Duration::from_millis(16 * i),
            std::iter::once(source),
        );
    }
    stage.state().set_puffs(ModelRc::from(puffs.model.clone()));
    let _course = stage.board(&view, 1, &trails);
    stage.show(&view, &timing, 1, None);
    assert!(stage.state().get_warning_urgent());
    assert_eq!(
        stage.state().get_warning(),
        "Front wrecked, pit for repairs"
    );
    stage.shot("trouble-1280");
    stage.size(960, 600);
    stage.shot("trouble-960");
    stage.size(1280, 720);

    pit_stop(&mut stage, &mut view, &timing, &drives);
    spectating(&mut stage, &mut view, &timing, (&drives, &steps, &followed));
}

fn pit_stop(
    stage: &mut Stage,
    view: &mut View,
    timing: &Timing,
    drives: &RefCell<Vec<(i32, bool)>>,
) {
    let keys = [GAS, LEFT, BRAKE, RIGHT, RIGHT, GAS, LEFT, LEFT, BRAKE, GAS];
    let mut stop = PitStop {
        keys,
        done: 3,
        fumble: 0,
        repair: 180,
    };
    let mut enter = |stage: &mut Stage, stop: PitStop, service: u16| {
        let me = car(view, 1);
        (me.pit, me.service, me.speed, me.skidding) = (Some(stop), service, 0., false);
        stage.show(view, timing, 1, None);
    };
    enter(stage, stop, 74);
    assert_eq!(stage.state().get_warning(), "", "no nagging while parked");
    stage.shot("pit-1280");

    // Clicking anywhere on the card, letters included, does nothing.
    drives.borrow_mut().clear();
    for y in (150..=330).step_by(12) {
        for x in (330..=950).step_by(16) {
            stage.click(x as f32, y as f32);
        }
    }
    let pressed = |bit: i32| drives.borrow().iter().any(|d| d.0 & bit != 0);
    assert!(!pressed(31), "clicks reached the pit crew: {drives:?}");
    // The keyboard does.
    stage.key("d");
    assert!(pressed(RIGHT.into()), "{drives:?}");

    stop.fumble = 90;
    enter(stage, stop, 90);
    stop.fumble = 54;
    enter(stage, stop, 126);
    assert!(stage.state().get_pit_locked());
    assert!((stage.state().get_pit_wait() - 0.6).abs() < 0.01);
    stage.shot("pit-wrong-1280");

    stop = PitStop {
        done: 10,
        fumble: 0,
        repair: 72,
        ..stop
    };
    enter(stage, stop, 260);
    assert!(stage.state().get_pit_repairing());
    assert!((stage.state().get_pit_repair() - 0.6).abs() < 0.01);
    stage.shot("pit-repair-1280");
    stage.size(960, 600);
    stage.shot("pit-repair-960");
    stage.size(1280, 720);
    let me = car(view, 1);
    (me.pit, me.service) = (None, 0);
}

type Log<T> = RefCell<Vec<T>>;

fn spectating(
    stage: &mut Stage,
    view: &mut View,
    timing: &Timing,
    (drives, steps, followed): (&Log<(i32, bool)>, &Log<i32>, &Log<i32>),
) {
    let ticks = view.state.ticks;
    car(view, 2).finished = Some(ticks - 200);
    car(view, 1).finished = Some(ticks - 100);
    let mut spectator = Spectator::default();
    let target = spectator.update(1, Phase::Racing, &order(view));
    assert_eq!(target, Some(3), "the leader of those still racing");
    stage.show(view, timing, 1, target);
    let s = stage.state();
    assert!(s.get_spectating());
    assert_eq!(s.get_watched(), "Bea");
    assert!(s.get_result().starts_with("You finished 2nd, 0:"));
    assert_eq!(s.get_place(), 3);
    let _course = stage.board(view, 3, &trails::Trails::default());
    for (name, w, h) in [
        ("spectate-1920", 1920, 1080),
        ("spectate-960", 960, 600),
        ("spectate-1280", 1280, 720),
    ] {
        stage.size(w, h);
        stage.shot(name);
    }

    // Keys and the arrows on the card switch cars, and nothing drives.
    drives.borrow_mut().clear();
    for k in ["d", "a", "w", "s", " "] {
        stage.key(k);
    }
    stage.key(&String::from(char::from(platform::Key::RightArrow)));
    stage.key(&String::from(char::from(platform::Key::LeftArrow)));
    assert_eq!(steps.take(), [1, -1, 1, -1]);
    let half = 1280. / 2.;
    let y = 720. - 8. - 12. - 50.;
    stage.click(half - 150., y);
    stage.click(half + 150., y);
    assert_eq!(steps.take(), [-1, 1], "arrows at {y}");
    assert!(
        drives.borrow().iter().all(|d| d.0 == 0),
        "no driving while spectating: {drives:?}"
    );
    // The longest things it has to say.
    stage
        .state()
        .set_watched("Sir Archibald Skids-a-Lot of Lestijoki".into());
    stage
        .state()
        .set_watched_note("In the pits, repairs".into());
    stage
        .state()
        .set_result("You finished 12th, 12:41.16".into());
    stage.shot("spectate-long");
    // C still toggles the overview.
    stage.key("c");
    assert!(!stage.state().get_chase());
    stage.shot("spectate-overview");
    stage.key("c");

    // Click the lines of the standings. Finishers can't be followed.
    for y in (90..330).step_by(4) {
        stage.click(1100., y as f32);
    }
    let mut rows = followed.take();
    rows.dedup();
    assert!(rows.starts_with(&[2, 3, 4]), "{rows:?}");
    assert_eq!(stage.ids[..2], [2, 1]);

    stage.state().set_menu(true);
    stage.shot("menu");
    stage.state().set_menu(false);
    stage.state().set_split("Checkpoint 3  −0.42".into());
    stage.state().set_banner("3".into());
    stage.shot("split");
    for c in &mut view.state.cars {
        c.finished = Some(c.finished.unwrap_or(ticks) + u32::from(c.id));
    }
    view.state.phase = Phase::Results;
    let target = spectator.update(1, Phase::Results, &order(view));
    stage.show(view, timing, 1, target);
    assert!(!stage.state().get_spectating());
    stage.shot("results");
}

#[test]
fn a_hilly_huge_circuit_reads_as_well() {
    let mut stage = Stage::new();
    let (view, timing) = race(Arc::new(render::sample::sample(Layout::Huge)));
    let trails = marks(&view);
    assert!(trails.model.row_count() > 0, "marks on the largest layout");
    let _course = stage.board(&view, 1, &trails);
    stage.show(&view, &timing, 1, None);
    stage.size(1280, 720);
    stage.shot("race-huge");
}

#[test]
#[ignore = "refreshes the site's Nordschleife screenshot"]
fn site_pictures_race() {
    let mut stage = Stage::new();
    let (mut view, timing) = race(Arc::new(mumina_racing::nordschleife()));
    for (car, name) in view.state.cars.iter_mut().zip([
        "Maya", "Sam", "Alice", "Bob", "Otto", "Kalle", "Nina", "Tom", "Bea",
    ]) {
        car.name = name.into();
        car.tires = 82.;
        car.fuel = 64.;
    }
    // Hohenrain, following the surveyed bend from the straight into the left-hander.
    let bend: [(f32, f32); 10] = [
        (384., 745.),
        (392., 750.),
        (402., 757.),
        (413., 756.),
        (422., 759.),
        (433., 753.),
        (443., 755.),
        (451., 749.),
        (460., 746.),
        (469., 742.),
    ];
    for (car, pair) in view.state.cars.iter_mut().zip(bend.windows(2)) {
        let ((x, y), (px, py)) = (pair[0], pair[1]);
        (car.x, car.y) = (x, y);
        car.heading = (y - py).atan2(x - px);
        car.speed = 36.;
    }
    let _course = stage.board(&view, 1, &trails::Trails::default());
    stage.show(&view, &timing, 1, None);
    stage
        .state()
        .set_track_title(view.track.name.clone().into());
    stage.state().set_online(true);
    stage.state().set_chase_zoom(13.);
    stage.state().set_focus_x(409.);
    stage.size(1200, 750);
    let frame = stage.window.take_snapshot().unwrap();
    crate::fit::save_game(
        "nordschleife",
        frame.as_bytes(),
        frame.width(),
        frame.height(),
    );
}
