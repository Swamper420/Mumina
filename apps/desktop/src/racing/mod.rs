//! Native race window. Slint state stays on the event loop; the simulation, networking
//! and interpolation live in client-core. `frame.rs` turns views into the HUD, course and
//! cars, `editor.rs` drives the track editor.
mod art;
mod course;
mod editor;
mod frame;
mod render;
mod trails;

use crate::{RaceCar, RaceLobbyRoom, RacePose, RaceRow, RaceState, RaceWindow, UiSound, app::App};
use mumina_client_core::racing::{CIRCUITS, Draft, Driver, RaceSound, View};
use mumina_protocol::{SessionId, racing::*};
use slint::{Color, ComponentHandle, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Instant;

/// The large circuits take a moment to landscape, so build them side by side.
fn built_ins() -> Vec<Track> {
    std::thread::scope(|s| {
        let builds: Vec<_> = CIRCUITS.iter().map(|build| s.spawn(build)).collect();
        builds
            .into_iter()
            .map(|b| b.join().expect("built-in circuits are tested"))
            .collect()
    })
}

const COLORS: [u32; 10] = [
    0xf54232, 0xff9633, 0xffd92e, 0x68db47, 0x1be0cc, 0x2989ff, 0xa96cff, 0xfe67bf, 0xe3e9ee,
    0x34394d,
];

const ACCENT_COLORS: [u32; 8] = [
    0xf0f4f8, 0x181c24, 0xffd92e, 0xf54232, 0x1be0cc, 0x2989ff, 0xff9633, 0xa96cff,
];

const WHEEL_COLORS: [u32; 6] = [0x2a2f3d, 0xbfc7d2, 0xf0f4f8, 0xd4a63a, 0x996540, 0xb82e2e];

const LIVERIES: [Livery; 6] = [
    Livery::Solid,
    Livery::TwinStripe,
    Livery::CenterStripe,
    Livery::TwoTone,
    Livery::SideFlash,
    Livery::Checkered,
];

const SPOILERS: [Spoiler; 4] = [
    Spoiler::None,
    Spoiler::Lip,
    Spoiler::GtWing,
    Spoiler::Ducktail,
];

const MODELS: [Model; 4] = [Model::Korolla, Model::Nauris, Model::Vipera, Model::Brawler];

/// Scenery in the editor's order.
const PROPS: [Prop; 7] = [
    Prop::Tree,
    Prop::House,
    Prop::Stand,
    Prop::Barrier,
    Prop::Pit,
    Prop::Bridge,
    Prop::Spectator,
];

/// Background course rasters. Only the newest result is used, and edits made while it
/// was painting are repainted on top so it can't roll back a brush stroke.
#[derive(Default)]
struct Painter {
    generation: u64,
    busy: bool,
    since: Option<render::Rect>,
}

/// Car images. With GPU rendering one body per paint is rotated by Slint. The software
/// renderer can't rotate images, so it gets sprites baked in 3° steps.
#[derive(Default)]
struct Sprites {
    bodies: Vec<(Paint, slint::Image)>,
    baked: HashMap<(Paint, i32), slint::Image>,
}

impl Sprites {
    fn get(&mut self, paint: Paint, heading: f32, gpu: bool) -> slint::Image {
        if gpu {
            if let Some((_, img)) = self.bodies.iter().find(|(p, _)| *p == paint) {
                return img.clone();
            }
            let img = art::car(paint);
            self.bodies.push((paint, img.clone()));
            return img;
        }
        let angle = ((heading.to_degrees() / 3.).round() as i32 * 3).rem_euclid(360);
        let key = (paint, angle);
        if self.baked.len() > 720 {
            self.baked.clear();
        }
        self.baked
            .entry(key)
            .or_insert_with(|| art::sprite(paint, angle))
            .clone()
    }
}

pub struct Game {
    me: Weak<Game>,
    window: RaceWindow,
    driver: RefCell<Driver>,
    held: Cell<u8>,
    sent: Cell<u8>,
    view: RefCell<Option<View>>,
    /// The race circuit and fallen fans the course tiles show, when not editing.
    shown: RefCell<Option<(Arc<Track>, Vec<u16>)>>,
    painter: RefCell<Painter>,
    course: RefCell<course::Course>,
    draft: RefCell<Option<Draft>>,
    /// The draft as last opened or saved, to warn before discarding edits.
    baseline: RefCell<Option<Track>>,
    discard: Cell<bool>,
    saved: RefCell<Vec<Track>>,
    shared: RefCell<Vec<TrackEntry>>,
    saved_cars: RefCell<Vec<SavedCar>>,
    row_ids: RefCell<Vec<SessionId>>,
    lobbies: Rc<VecModel<RaceLobbyRoom>>,
    owner: Weak<App>,
    sound: RefCell<RaceSound>,
    sprites: RefCell<Sprites>,
    cars: Rc<VecModel<RaceCar>>,
    poses: Rc<VecModel<RacePose>>,
    rows: Rc<VecModel<RaceRow>>,
    trails: RefCell<trails::Trails>,
    camera: Cell<Option<(f32, f32, Instant)>>,
}

fn color(rgb: u32) -> Color {
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn time(ticks: u32) -> String {
    format!(
        "{}:{:02}.{:02}",
        ticks / (60 * HZ),
        (ticks / HZ) % 60,
        (ticks % HZ) * 100 / HZ
    )
}

pub fn install(app: &Rc<App>) {
    let weak = Rc::downgrade(app);
    app.store().on_open_racing(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        if let Some(game) = app.racing.borrow().as_ref() {
            game.window.window().set_minimized(false);
            crate::window::focus_native(game.window.window());
            return;
        }
        match open(&app) {
            Ok(game) => {
                app.store().set_game_open(true);
                *app.racing.borrow_mut() = Some(game);
            }
            Err(e) => app.error(e.to_string()),
        }
    });
}

/// Wire a `RaceState` callback to a method of the game without keeping it alive.
macro_rules! on {
    ($game:expr, $setter:ident, |$g:ident $(, $arg:ident)*| $body:expr) => {{
        let weak = Rc::downgrade($game);
        $game.state().$setter(move |$($arg),*| {
            if let Some($g) = weak.upgrade() {
                $body
            }
        });
    }};
}
pub(super) use on;

fn open(app: &Rc<App>) -> Result<Rc<Game>, slint::PlatformError> {
    let win = RaceWindow::new()?;
    let game = Rc::new_cyclic(|me| Game {
        me: me.clone(),
        window: win.clone_strong(),
        driver: RefCell::new(Driver::practice(Paint::basic(Model::Korolla, COLORS[0]))),
        held: Cell::new(0),
        sent: Cell::new(0),
        view: RefCell::default(),
        shown: RefCell::default(),
        painter: RefCell::default(),
        course: RefCell::default(),
        draft: RefCell::default(),
        baseline: RefCell::default(),
        discard: Cell::default(),
        saved: RefCell::new(built_ins()),
        shared: RefCell::default(),
        saved_cars: RefCell::default(),
        row_ids: RefCell::default(),
        lobbies: Rc::new(VecModel::default()),
        owner: Rc::downgrade(app),
        sound: RefCell::default(),
        sprites: RefCell::default(),
        cars: Rc::new(VecModel::default()),
        poses: Rc::new(VecModel::default()),
        rows: Rc::new(VecModel::default()),
        trails: RefCell::default(),
        camera: Cell::default(),
    });
    crate::sound::wire(app, &win.global::<UiSound>());
    let s = game.state();
    s.set_palette(ModelRc::new(VecModel::from(COLORS.map(color).to_vec())));
    s.set_accent_palette(ModelRc::new(VecModel::from(
        ACCENT_COLORS.map(color).to_vec(),
    )));
    s.set_wheel_palette(ModelRc::new(VecModel::from(
        WHEEL_COLORS.map(color).to_vec(),
    )));
    s.set_rooms(ModelRc::from(game.lobbies.clone()));
    s.set_surfaces(ModelRc::new(VecModel::from(
        render::SWATCH.map(color).to_vec(),
    )));
    s.set_props(ModelRc::new(VecModel::from(
        PROPS.map(|p| art::preview(p, 0)).to_vec(),
    )));
    s.set_sprite_size(art::SPRITE_SIZE);
    s.set_body_w(art::BODY_W);
    s.set_body_h(art::BODY_H);
    s.set_course(ModelRc::from(game.course.borrow().model.clone()));
    s.set_trails(ModelRc::from(game.trails.borrow().model.clone()));
    s.set_cars(ModelRc::from(game.cars.clone()));
    s.set_poses(ModelRc::from(game.poses.clone()));
    s.set_standings(ModelRc::from(game.rows.clone()));
    game.sync_stats(game.paint());
    s.set_preview(art::car(game.paint()));
    s.set_message("Practice offline, or join/create a race lobby on your Mumina server.".into());

    let weak = Rc::downgrade(&game);
    let resized = Rc::downgrade(&game);
    let owner = Rc::downgrade(app);
    crate::window::wire_detached_window(
        &win,
        move |active| {
            if !active && let Some(g) = weak.upgrade() {
                g.release();
            }
        },
        // Fullscreen can also change from the window manager. Read it back after the
        // event so the HUD and the button follow.
        move |_| {
            let weak = resized.clone();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some(g) = weak.upgrade() {
                    let on = g.is_fullscreen();
                    g.state().set_fullscreen(on);
                }
            });
        },
        move || {
            if let Some(app) = owner.upgrade() {
                app.store().set_game_open(false);
                app.racing.borrow_mut().take();
            }
        },
        |_| {},
    );
    frame::install(&game);
    wire(app, &game);
    editor::wire(app, &game);
    game.poll();
    editor::refresh_library(app, &game);
    refresh_garage(app, &game);
    win.show()?;
    Ok(game)
}

fn refresh_garage(app: &Rc<App>, game: &Rc<Game>) {
    let ctrl = app.ctrl();
    let weak = Rc::downgrade(game);
    app.spawn(async move { ctrl.saved_cars().await }, move |_, result| {
        let Some(g) = weak.upgrade() else {
            return;
        };
        if let Ok(cars) = result {
            let names: Vec<slint::SharedString> =
                cars.iter().map(|c| c.name.clone().into()).collect();
            g.state()
                .set_saved_cars(ModelRc::new(VecModel::from(names)));
            *g.saved_cars.borrow_mut() = cars;
        }
    });
}

fn connect_driver(
    app: &Rc<App>,
    game: &Rc<Game>,
    driver_fut: impl std::future::Future<Output = Result<Driver, mumina_client_core::ClientError>>
    + Send
    + 'static,
) {
    let target = Rc::downgrade(game);
    game.state().set_joining(true);
    app.spawn(driver_fut, move |_, result| {
        let Some(g) = target.upgrade() else {
            return;
        };
        match result {
            Ok(driver) => {
                *g.driver.borrow_mut() = driver;
                g.state().set_online(true);
                g.state().set_paused(false);
                g.state().set_lobby_tab(0);
                g.poll();
            }
            Err(e) => {
                g.state().set_joining(false);
                g.state().set_message(e.to_string().into());
            }
        }
    });
}

fn refresh_lobbies(app: &Rc<App>, game: &Rc<Game>) {
    if app.session_id().is_none() {
        game.lobbies.clear();
        return;
    }
    let ctrl = app.ctrl();
    let target = Rc::downgrade(game);
    app.spawn(
        async move { ctrl.list_race_lobbies().await },
        move |_, result| {
            let Some(g) = target.upgrade() else {
                return;
            };
            match result {
                Ok(list) => {
                    let rows: Vec<RaceLobbyRoom> = list
                        .into_iter()
                        .map(|r| {
                            let (status, open) = match r.phase {
                                Phase::Lobby => (
                                    if (r.drivers as usize) < MAX_DRIVERS {
                                        "Open"
                                    } else {
                                        "Full"
                                    },
                                    (r.drivers as usize) < MAX_DRIVERS,
                                ),
                                Phase::Countdown(_) => ("Starting", false),
                                Phase::Racing => ("Racing", false),
                                Phase::Results => ("Results", false),
                            };
                            RaceLobbyRoom {
                                id: r.id as i32,
                                name: r.name.into(),
                                host: r.host.into(),
                                track: r.track.into(),
                                drivers: r.drivers as i32,
                                status: status.into(),
                                open,
                            }
                        })
                        .collect();
                    crate::ui_util::sync_model(&g.lobbies, rows);
                }
                Err(e) => g.state().set_message(e.to_string().into()),
            }
        },
    );
}

fn wire(app: &Rc<App>, game: &Rc<Game>) {
    on!(game, on_tick, |g| g.tick());
    on!(game, on_drive, |g, bit, down| g.drive(bit, down));
    on!(game, on_start, |g| {
        g.release();
        g.send(Request::Start);
    });
    on!(game, on_restart, |g| {
        g.release();
        g.state().set_menu(false);
        g.pause(false);
        if g.send(Request::Lobby) {
            g.send(Request::Start);
        }
    });
    on!(game, on_lobby_return, |g| {
        g.release();
        g.state().set_menu(false);
        g.pause(false);
        g.send(Request::Lobby);
    });
    on!(game, on_pause, |g, on| g.pause(on));
    on!(game, on_toggle_fullscreen, |g| g.toggle_fullscreen());
    on!(game, on_garage, |g| {
        let paint = g.paint();
        g.sync_stats(paint);
        g.state().set_preview(art::car(paint));
        g.send(Request::Garage(paint));
    });
    on!(game, on_pick_preset_color, |g, i| {
        let idx = i.clamp(0, COLORS.len() as i32 - 1) as usize;
        let rgb = COLORS[idx];
        let s = g.state();
        s.set_paint(idx as i32);
        s.set_primary_r(((rgb >> 16) & 255) as f32);
        s.set_primary_g(((rgb >> 8) & 255) as f32);
        s.set_primary_b((rgb & 255) as f32);
        let paint = g.paint();
        g.sync_stats(paint);
        s.set_preview(art::car(paint));
        g.send(Request::Garage(paint));
    });
    on!(game, on_ready, |g| {
        let next = !g.state().get_self_ready();
        g.send(Request::Ready(next));
    });
    on!(game, on_set_laps, |g, delta| {
        let next = (g.state().get_lobby_laps() + delta).clamp(1, 12) as u8;
        g.send(Request::Laps(next));
    });
    on!(game, on_kick, |g, idx| {
        if let Ok(i) = usize::try_from(idx)
            && let Some(&target) = g.row_ids.borrow().get(i)
        {
            g.send(Request::Kick(target));
        }
    });
    on!(game, on_load_car, |g, idx| {
        if let Ok(i) = usize::try_from(idx)
            && let Some(saved) = g.saved_cars.borrow().get(i).cloned()
        {
            g.apply_paint_to_ui(saved.paint);
            g.state().set_car_name(saved.name.clone().into());
            g.state()
                .set_message(format!("Loaded car {}.", saved.name).into());
            g.send(Request::Garage(saved.paint));
        }
    });
    let owner = Rc::downgrade(app);
    let weak = Rc::downgrade(game);
    game.state().on_save_car(move |name| {
        let (Some(app), Some(g)) = (owner.upgrade(), weak.upgrade()) else {
            return;
        };
        let car = SavedCar {
            name: name.to_string(),
            paint: g.paint(),
        };
        let ctrl = app.ctrl();
        let target = weak.clone();
        app.spawn(
            async move { ctrl.save_car(car).await },
            move |app, result| {
                let Some(g) = target.upgrade() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        g.state().set_message("Saved car to your garage.".into());
                        refresh_garage(app, &g);
                    }
                    Err(e) => g.state().set_message(e.into()),
                }
            },
        );
    });
    let owner = Rc::downgrade(app);
    let weak = Rc::downgrade(game);
    game.state().on_delete_car(move |idx| {
        let (Some(app), Some(g)) = (owner.upgrade(), weak.upgrade()) else {
            return;
        };
        let Ok(i) = usize::try_from(idx) else {
            return;
        };
        let Some(name) = g.saved_cars.borrow().get(i).map(|c| c.name.clone()) else {
            return;
        };
        let ctrl = app.ctrl();
        let target = weak.clone();
        app.spawn(
            async move { ctrl.delete_car(name).await },
            move |app, result| {
                let Some(g) = target.upgrade() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        g.state().set_message("Deleted car from garage.".into());
                        refresh_garage(app, &g);
                    }
                    Err(e) => g.state().set_message(e.into()),
                }
            },
        );
    });
    let owner = Rc::downgrade(app);
    let weak = Rc::downgrade(game);
    game.state().on_refresh_lobbies(move || {
        if let (Some(app), Some(g)) = (owner.upgrade(), weak.upgrade()) {
            refresh_lobbies(&app, &g);
        }
    });
    let owner = Rc::downgrade(app);
    let weak = Rc::downgrade(game);
    game.state().on_create_lobby(move |room_name| {
        let (Some(app), Some(g)) = (owner.upgrade(), weak.upgrade()) else {
            return;
        };
        if app.session_id().is_none() {
            g.state()
                .set_message("Connect to a server in Mumina first.".into());
            return;
        }
        let paint = g.paint();
        let ctrl = app.ctrl();
        let name = room_name.to_string();
        connect_driver(&app, &g, async move {
            ctrl.create_race_lobby(name, paint).await
        });
    });
    let owner = Rc::downgrade(app);
    let weak = Rc::downgrade(game);
    game.state().on_join_lobby(move |lobby_id| {
        let (Some(app), Some(g)) = (owner.upgrade(), weak.upgrade()) else {
            return;
        };
        if app.session_id().is_none() {
            g.state()
                .set_message("Connect to a server in Mumina first.".into());
            return;
        }
        let paint = g.paint();
        let ctrl = app.ctrl();
        connect_driver(&app, &g, async move {
            ctrl.join_race_lobby(lobby_id as u32, paint).await
        });
    });
    let weak = Rc::downgrade(game);
    let owner = Rc::downgrade(app);
    game.state().on_multiplayer(move || {
        let (Some(app), Some(g)) = (owner.upgrade(), weak.upgrade()) else {
            return;
        };
        g.state().set_menu(false);
        if g.state().get_online() {
            g.practice("Left the server race.");
            return;
        }
        if app.session_id().is_none() {
            g.state()
                .set_message("Connect to a server in Mumina first.".into());
            return;
        }
        let paint = g.paint();
        let ctrl = app.ctrl();
        connect_driver(&app, &g, async move { ctrl.join_race(paint).await });
    });
}

impl Game {
    fn state(&self) -> RaceState<'_> {
        self.window.global::<RaceState>()
    }

    fn paint(&self) -> Paint {
        let s = self.state();
        let r = s.get_primary_r().round().clamp(0., 255.) as u32;
        let g = s.get_primary_g().round().clamp(0., 255.) as u32;
        let b = s.get_primary_b().round().clamp(0., 255.) as u32;
        Paint {
            model: MODELS[s.get_vehicle().clamp(0, MODELS.len() as i32 - 1) as usize],
            rgb: (r << 16) | (g << 8) | b,
            accent: ACCENT_COLORS[s
                .get_accent_index()
                .clamp(0, ACCENT_COLORS.len() as i32 - 1)
                as usize],
            livery: LIVERIES[s.get_livery().clamp(0, LIVERIES.len() as i32 - 1) as usize],
            spoiler: SPOILERS[s.get_spoiler().clamp(0, SPOILERS.len() as i32 - 1) as usize],
            wheel_rgb: WHEEL_COLORS
                [s.get_wheel_index().clamp(0, WHEEL_COLORS.len() as i32 - 1) as usize],
            number: s.get_car_number().clamp(0, 99) as u8,
            tune: Tune {
                engine: s.get_tune_engine().clamp(0, TUNE_MAX as i32) as u8,
                handling: s.get_tune_handling().clamp(0, TUNE_MAX as i32) as u8,
                drift: s.get_tune_drift().clamp(0, TUNE_MAX as i32) as u8,
            },
        }
        .normalized()
    }

    fn apply_paint_to_ui(&self, paint: Paint) {
        let paint = paint.normalized();
        let s = self.state();
        s.set_vehicle(MODELS.iter().position(|&m| m == paint.model).unwrap_or(0) as i32);
        s.set_paint(
            COLORS
                .iter()
                .position(|&c| c == paint.rgb)
                .map_or(-1, |i| i as i32),
        );
        s.set_primary_r(((paint.rgb >> 16) & 255) as f32);
        s.set_primary_g(((paint.rgb >> 8) & 255) as f32);
        s.set_primary_b((paint.rgb & 255) as f32);
        s.set_accent_index(
            ACCENT_COLORS
                .iter()
                .position(|&c| c == paint.accent)
                .unwrap_or(0) as i32,
        );
        s.set_wheel_index(
            WHEEL_COLORS
                .iter()
                .position(|&c| c == paint.wheel_rgb)
                .unwrap_or(0) as i32,
        );
        s.set_livery(
            LIVERIES
                .iter()
                .position(|&l| l == paint.livery)
                .unwrap_or(0) as i32,
        );
        s.set_spoiler(
            SPOILERS
                .iter()
                .position(|&sp| sp == paint.spoiler)
                .unwrap_or(0) as i32,
        );
        s.set_car_number(paint.number as i32);
        s.set_tune_engine(paint.tune.engine as i32);
        s.set_tune_handling(paint.tune.handling as i32);
        s.set_tune_drift(paint.tune.drift as i32);
        self.sync_stats(paint);
        s.set_preview(art::car(paint));
    }

    fn sync_stats(&self, paint: Paint) {
        let p = paint.normalized();
        let (base_spd, base_acc, base_grip, base_drift) = match p.model {
            Model::Korolla => (74., 66., 70., 68.),
            Model::Nauris => (62., 84., 82., 72.),
            Model::Vipera => (86., 74., 78., 62.),
            Model::Brawler => (70., 78., 66., 86.),
        };
        let eng = p.tune.engine as f32 - 4.;
        let hnd = p.tune.handling as f32 - 4.;
        let drf = p.tune.drift as f32 - 4.;
        let s = self.state();
        s.set_stat_speed((base_spd + eng * 5.5).clamp(15., 100.));
        s.set_stat_accel((base_acc + eng * 5.5).clamp(15., 100.));
        s.set_stat_grip((base_grip + hnd * 6.).clamp(15., 100.));
        s.set_stat_drift((base_drift + drf * 6.).clamp(15., 100.));
    }

    fn send(&self, req: Request) -> bool {
        let result = self.driver.borrow_mut().send(req);
        if let Err(e) = result {
            self.state().set_message(e.into());
            return false;
        }
        self.poll();
        self.window.window().request_redraw();
        true
    }

    fn drive(&self, bit: i32, down: bool) {
        if bit == 0 {
            self.release();
            return;
        }
        let s = self.state();
        if !s.get_racing() || s.get_menu() {
            return;
        }
        let keys = self.held.get();
        self.held.set(if down {
            keys | bit as u8
        } else {
            keys & !(bit as u8)
        });
        self.input();
    }

    fn input(&self) {
        let keys = self.held.get();
        self.state().set_held(keys.into());
        if self.sent.get() != keys && self.driver.borrow_mut().send(Request::Input(keys)).is_ok() {
            self.sent.set(keys);
        }
    }

    fn release(&self) {
        self.held.set(0);
        self.input();
    }

    fn pause(&self, on: bool) {
        if on {
            self.release();
        }
        self.driver.borrow_mut().pause(on);
        let paused = self.driver.borrow().paused();
        self.state().set_paused(paused);
        self.window.window().request_redraw();
    }

    fn is_fullscreen(&self) -> bool {
        let w = self.window.window();
        #[cfg(not(target_os = "android"))]
        if let Some(on) = slint::winit_030::WinitWindowAccessor::with_winit_window(w, |ww| {
            ww.fullscreen().is_some()
        }) {
            return on;
        }
        w.is_fullscreen()
    }

    fn toggle_fullscreen(&self) {
        let on = !self.is_fullscreen();
        crate::window::set_fullscreen(&self.window, on);
        self.state().set_fullscreen(on);
    }

    fn practice(&self, message: &str) {
        self.release();
        let mut driver = Driver::practice(self.paint());
        if let Some(view) = self.view.borrow().as_ref() {
            let _ = driver.send(Request::Circuit((*view.track).clone()));
        }
        *self.driver.borrow_mut() = driver;
        let s = self.state();
        s.set_online(false);
        s.set_joining(false);
        s.set_menu(false);
        s.set_paused(false);
        self.poll();
        s.set_message(message.into());
    }
}
