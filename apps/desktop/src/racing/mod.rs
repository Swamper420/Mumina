//! Native race window. Slint state stays on the event loop; the simulation, networking
//! and interpolation live in client-core. `frame.rs` turns views into the course and cars,
//! `hud.rs` into the HUD; `garage.rs` builds cars and `editor.rs` drives the track editor.
mod art;
mod camera;
mod course;
mod dents;
mod editor;
mod frame;
mod garage;
mod hud;
mod keys;
mod pit;
mod relief;
mod render;
#[cfg(test)]
mod shots;
mod smoke;
mod trails;
mod wings;

use crate::{RaceCar, RaceLobbyRoom, RacePose, RaceRow, RaceState, RaceWindow, UiSound, app::App};
use mumina_client_core::racing::{CIRCUITS, Draft, Driver, RaceSound, Spectator, View};
use mumina_protocol::{SessionId, racing::*};
use slint::{Color, ComponentHandle, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use dents::Wear;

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
    /// The painting thread reads it too, to give up on an outdated course.
    generation: Arc<AtomicU64>,
    busy: bool,
    since: Option<render::Rect>,
}

/// Car images, one per paint job and stage of damage. With GPU rendering Slint rotates one
/// body. The software renderer can't rotate images, so it gets sprites baked in 3° steps.
#[derive(Default)]
struct Sprites {
    bodies: Vec<((Paint, Wear), slint::Image)>,
    baked: HashMap<(Paint, Wear, i32), slint::Image>,
}

impl Sprites {
    fn get(&mut self, paint: Paint, wear: Wear, heading: f32, gpu: bool) -> slint::Image {
        if gpu {
            let key = (paint, wear);
            if let Some((_, img)) = self.bodies.iter().find(|(k, _)| *k == key) {
                return img.clone();
            }
            // Older stages of a long, rough race. Cars keep the images they show.
            if self.bodies.len() >= 4 * MAX_DRIVERS {
                self.bodies.drain(..MAX_DRIVERS);
            }
            let img = art::car(paint, wear);
            self.bodies.push((key, img.clone()));
            return img;
        }
        let angle = ((heading.to_degrees() / 3.).round() as i32 * 3).rem_euclid(360);
        if self.baked.len() > 720 {
            self.baked.clear();
        }
        self.baked
            .entry((paint, wear, angle))
            .or_insert_with(|| art::sprite(paint, wear, angle))
            .clone()
    }
}

pub struct Game {
    me: Weak<Game>,
    window: RaceWindow,
    driver: RefCell<Driver>,
    held: Cell<u8>,
    /// Key states on their way to the simulation.
    keys: RefCell<keys::Keys>,
    pit: RefCell<pit::Pit>,
    /// Whom you follow after finishing.
    spectator: Cell<Spectator>,
    /// The chase camera was on before spectating.
    chased: Cell<bool>,
    view: RefCell<Option<View>>,
    /// The race circuit and fallen fans the course tiles show, when not editing.
    shown: RefCell<Option<(Arc<Track>, Vec<u16>)>>,
    painter: RefCell<Painter>,
    /// Spaces out repaints while an edit is being dragged.
    pace: editor::Pace,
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
    smoke: RefCell<smoke::Smoke>,
    camera: Cell<Option<camera::Camera>>,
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
        driver: RefCell::new(Driver::practice(garage::stock())),
        held: Cell::new(0),
        keys: RefCell::default(),
        pit: RefCell::default(),
        spectator: Cell::default(),
        chased: Cell::default(),
        view: RefCell::default(),
        shown: RefCell::default(),
        painter: RefCell::default(),
        pace: editor::Pace::default(),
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
        sound: RefCell::new(app.ctrl.race_sound()),
        sprites: RefCell::default(),
        cars: Rc::new(VecModel::default()),
        poses: Rc::new(VecModel::default()),
        rows: Rc::new(VecModel::default()),
        trails: RefCell::default(),
        smoke: RefCell::default(),
        camera: Cell::default(),
    });
    crate::sound::wire(app, &win.global::<UiSound>());
    let s = game.state();
    garage::palettes(&s);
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
    s.set_puffs(ModelRc::from(game.smoke.borrow().model.clone()));
    s.set_cars(ModelRc::from(game.cars.clone()));
    s.set_poses(ModelRc::from(game.poses.clone()));
    s.set_standings(ModelRc::from(game.rows.clone()));
    game.show_build(game.paint());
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
    garage::wire(app, &game);
    editor::wire(app, &game);
    game.poll();
    editor::refresh_library(app, &game);
    garage::refresh(app, &game);
    win.show()?;
    Ok(game)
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
                g.keys.replace(keys::Keys::default());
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
    on!(game, on_spectate, |g, by| g.spectate(by));
    on!(game, on_follow, |g, row| g.follow(row));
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
        if !s.get_racing() || s.get_menu() || s.get_spectating() {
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
        let mut driver = self.driver.borrow_mut();
        self.keys
            .borrow_mut()
            .flush(keys, |keys| driver.send(Request::Input(keys)).is_ok());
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
        self.keys.replace(keys::Keys::default());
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
