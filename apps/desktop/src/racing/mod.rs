//! Native race window. Keep Slint state on the event loop and networking in client-core.
mod editor;
mod render;
mod trails;

use crate::{RaceMarker, RaceRow, RaceWindow, UiSound, app::App};
use mumina_client_core::racing::{Draft, Driver, View, north_pass, order, pine_bay, surface};
use mumina_protocol::racing::*;
use slint::{Color, ComponentHandle, Image, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

const COLORS: [u32; 10] = [
    0xf54232, 0xff9633, 0xffd92e, 0x68db47, 0x1be0cc, 0x2989ff, 0xa96cff, 0xfe67bf, 0xe3e9ee,
    0x34394d,
];

pub struct Game {
    window: RaceWindow,
    driver: RefCell<Driver>,
    held: Cell<u8>,
    sent: Cell<u8>,
    view: RefCell<Option<View>>,
    draft: RefCell<Option<Draft>>,
    saved: RefCell<Vec<Track>>,
    sprites: RefCell<Vec<(Paint, i32, Image)>>,
    rows: Rc<VecModel<RaceRow>>,
    trails: RefCell<trails::Trails>,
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
            Ok(game) => *app.racing.borrow_mut() = Some(game),
            Err(e) => app.error(e.to_string()),
        }
    });
}

fn open(app: &Rc<App>) -> Result<Rc<Game>, slint::PlatformError> {
    let win = RaceWindow::new()?;
    let game = Rc::new(Game {
        window: win.clone_strong(),
        driver: RefCell::new(Driver::practice(Paint {
            model: Model::Korolla,
            rgb: COLORS[0],
        })),
        held: Cell::new(0),
        sent: Cell::new(0),
        view: RefCell::default(),
        draft: RefCell::default(),
        saved: RefCell::new(vec![pine_bay(), north_pass()]),
        sprites: RefCell::default(),
        rows: Rc::new(VecModel::default()),
        trails: RefCell::default(),
    });
    crate::sound::wire(app, &win.global::<UiSound>());
    win.set_palette(ModelRc::new(VecModel::from(COLORS.map(color).to_vec())));
    win.set_sprite_size(render::SPRITE_SIZE);
    win.set_cars(ModelRc::from(game.rows.clone()));
    win.set_preview(render::car(game.paint()));
    win.set_message("Practice offline or connect to a Mumina server and join its grid.".into());
    let weak = Rc::downgrade(&game);
    let owner = Rc::downgrade(app);
    crate::window::wire_detached_window(
        &win,
        move |active| {
            if !active && let Some(g) = weak.upgrade() {
                g.release();
            }
        },
        |_| {},
        move || {
            if let Some(app) = owner.upgrade() {
                app.racing.borrow_mut().take();
            }
        },
        |_| {},
    );
    let weak = Rc::downgrade(&game);
    win.on_tick(move || {
        if let Some(g) = weak.upgrade() {
            g.tick();
        }
    });
    let weak = Rc::downgrade(&game);
    win.on_drive(move |bit, down| {
        if let Some(g) = weak.upgrade() {
            if bit == 0 {
                g.release();
                return;
            }
            if !g.window.get_racing() {
                return;
            }
            let keys = g.held.get();
            g.held.set(if down {
                keys | bit as u8
            } else {
                keys & !(bit as u8)
            });
            g.input();
        }
    });
    let weak = Rc::downgrade(&game);
    win.on_start(move || {
        if let Some(g) = weak.upgrade() {
            g.release();
            g.send(if g.window.get_lobby() {
                Request::Start
            } else {
                Request::Lobby
            });
        }
    });
    let weak = Rc::downgrade(&game);
    win.on_garage(move || {
        if let Some(g) = weak.upgrade() {
            let paint = g.paint();
            g.window.set_preview(render::car(paint));
            g.send(Request::Garage(paint));
        }
    });
    let weak = Rc::downgrade(&game);
    let owner = Rc::downgrade(app);
    win.on_multiplayer(move || {
        let (Some(app), Some(g)) = (owner.upgrade(), weak.upgrade()) else {
            return;
        };
        if g.window.get_online() {
            g.practice("Left the server grid.");
            return;
        }
        if app.session_id().is_none() {
            g.window
                .set_message("Connect to a server in Mumina first.".into());
            return;
        }
        let paint = g.paint();
        let ctrl = app.ctrl();
        g.window.set_joining(true);
        let target = weak.clone();
        app.spawn(
            async move { ctrl.join_race(paint).await },
            move |_, result| {
                let Some(g) = target.upgrade() else {
                    return;
                };
                match result {
                    Ok(driver) => {
                        *g.driver.borrow_mut() = driver;
                        g.window.set_online(true);
                        g.tick();
                    }
                    Err(e) => {
                        g.window.set_joining(false);
                        g.window.set_message(e.to_string().into());
                    }
                }
            },
        );
    });
    editor::wire(app, &game);
    game.tick();
    win.show()?;
    Ok(game)
}

impl Game {
    fn paint(&self) -> Paint {
        Paint {
            model: if self.window.get_vehicle() == 0 {
                Model::Korolla
            } else {
                Model::Nauris
            },
            rgb: COLORS[self.window.get_paint() as usize],
        }
    }

    fn send(&self, req: Request) -> bool {
        let result = self.driver.borrow_mut().send(req);
        if let Err(e) = result {
            self.window.set_message(e.into());
            return false;
        }
        self.tick();
        true
    }

    fn input(&self) {
        let keys = self.held.get();
        if self.sent.get() != keys && self.driver.borrow_mut().send(Request::Input(keys)).is_ok() {
            self.sent.set(keys);
        }
    }
    fn release(&self) {
        self.held.set(0);
        self.input();
    }

    fn practice(&self, message: &str) {
        self.release();
        let mut driver = Driver::practice(self.paint());
        if let Some(view) = self.view.borrow().as_ref() {
            let _ = driver.send(Request::Circuit((*view.track).clone()));
        }
        *self.driver.borrow_mut() = driver;
        self.window.set_online(false);
        self.window.set_joining(false);
        self.tick();
        self.window.set_message(message.into());
    }

    fn tick(&self) {
        self.input();
        let result = self.driver.borrow_mut().poll();
        match result {
            Ok(Some(view)) => {
                self.window.set_joining(false);
                let changed = self
                    .view
                    .borrow()
                    .as_ref()
                    .is_none_or(|old| !Arc::ptr_eq(&old.track, &view.track));
                if let Some(img) = self
                    .trails
                    .borrow_mut()
                    .update(self.view.borrow().as_ref(), &view)
                {
                    self.window.set_trails(img);
                }
                if !self.window.get_editing() {
                    if changed {
                        self.course(&view.track);
                    }
                    self.present(&view);
                } else if view.state.phase != Phase::Lobby {
                    self.window
                        .set_message("Race started. Save your draft and cancel to drive.".into());
                }
                *self.view.borrow_mut() = Some(view);
            }
            Err(e) if self.driver.borrow().closed() => self.practice(&e),
            Err(e) => self.window.set_message(e.into()),
            Ok(None) => {}
        }
    }

    fn course(&self, t: &Track) {
        let w = &self.window;
        let unit = if t.laps == 1 { "lap" } else { "laps" };
        w.set_track_title(format!("{}    ·    {} {unit}", t.name, t.laps).into());
        w.set_circuit(render::circuit(t));
        let mut markers = vec![];
        let xy = |p: Point| (p.x as f32, render::project(t, p.x as f32, p.y as f32));
        for (i, g) in t.gates.iter().enumerate() {
            let (x, y) = xy(g.a);
            let (u, v) = xy(g.b);
            markers.push(RaceMarker {
                x: (x + u) * 0.5,
                y: (y + v) * 0.5,
                label: (i + 1).to_string().into(),
                pit: false,
                line: format!("M {x} {y} L {u} {v}").into(),
            });
        }
        let (x, y) = xy(t.start);
        markers.push(RaceMarker {
            x,
            y,
            label: ["GO →", "GO ↓", "GO ←", "GO ↑"][t.direction as usize].into(),
            ..Default::default()
        });
        for o in &t.objects {
            if o.kind == Prop::Pit {
                let (x, y) = xy(o.at);
                markers.push(RaceMarker {
                    x,
                    y,
                    label: "PIT".into(),
                    pit: true,
                    ..Default::default()
                });
            }
        }
        w.set_markers(ModelRc::new(VecModel::from(markers)));
    }

    fn present(&self, view: &View) {
        let w = &self.window;
        let s = &view.state;
        let t = &view.track;
        let id = self.driver.borrow().id;
        let Some(me) = s.cars.iter().find(|c| c.id == id) else {
            return;
        };
        let lobby = s.phase == Phase::Lobby;
        let active = matches!(s.phase, Phase::Countdown(_) | Phase::Racing);
        let host = s.cars[0].id == id;
        if active != w.get_racing()
            || host != w.get_host()
            || w.get_online() && !w.get_editing() && lobby
        {
            let message = if active {
                "Cross the gold gates in order, then cross the checkered line in the arrow direction."
            } else if w.get_online() {
                "Anyone can choose a track in the lobby. The first driver starts the race."
            } else {
                "Practice offline or join the shared server grid."
            };
            w.set_message(message.into());
        }
        if !active {
            self.release();
        }
        w.set_host(host);
        w.set_lobby(lobby);
        w.set_racing(active);
        w.set_next(if me.finished.is_some() {
            -1
        } else {
            me.gates as i32
        });
        w.set_clock(time(s.ticks).into());
        w.set_fuel(me.fuel);
        w.set_tires(me.tires);
        w.set_progress(
            format!(
                "Lap {} / {}    ·    Gates {} / {}",
                (me.laps + 1).min(t.laps),
                t.laps,
                me.gates,
                t.gates.len()
            )
            .into(),
        );
        w.set_telemetry(
            format!(
                "{:.0} km/h   ·   {}   ·   {:.1} m",
                me.speed * 3.6,
                if me.airborne {
                    "AIR".into()
                } else if me.on_bridge {
                    "Bridge".into()
                } else {
                    format!("{:?}", surface(t, me.x, me.y))
                },
                me.z
            )
            .into(),
        );
        let cars = if lobby {
            s.cars.iter().collect()
        } else {
            order(view)
        };
        let banner = match s.phase {
            Phase::Countdown(n) => format!("{}", u32::from(n).div_ceil(HZ)),
            Phase::Results => format!("Winner   ·   {}", cars[0].name),
            Phase::Racing if me.finished.is_some() => "Finished".into(),
            Phase::Racing if me.service > 0 => {
                format!("Fuel + tires   ·   {:.1} s", me.service as f32 / HZ as f32)
            }
            Phase::Racing if s.ticks < HZ => "GO!".into(),
            _ => String::new(),
        };
        w.set_banner(banner.into());
        if let Some(best) = me.best_lap {
            w.set_message(
                format!(
                    "Best lap   {}      ·      {} of {} laps complete",
                    time(best),
                    me.laps,
                    t.laps
                )
                .into(),
            );
        }
        let mut sprites = self.sprites.borrow_mut();
        let rows = cars
            .iter()
            .map(|c| {
                let number = s.cars.iter().position(|v| v.id == c.id).unwrap_or_default() + 1;
                let angle = (c.heading.to_degrees().round() as i32).rem_euclid(360);
                let sprite = if let Some((_, _, img)) = sprites
                    .iter()
                    .find(|(p, a, _)| *p == c.paint && *a == angle)
                {
                    img.clone()
                } else {
                    let img = render::sprite(c.paint, angle);
                    if sprites.len() >= 32 {
                        sprites.clear();
                    }
                    sprites.push((c.paint, angle, img.clone()));
                    img
                };
                let result = if lobby {
                    if number == 1 {
                        "Host".to_string()
                    } else {
                        format!("{:?}", c.paint.model)
                    }
                } else if let Some(finish) = c.finished {
                    time(finish)
                } else if c.service > 0 {
                    "PIT".into()
                } else {
                    format!("L{} · G{}", c.laps + 1, c.gates)
                };
                RaceRow {
                    mine: c.id == id,
                    name: format!("#{number}  {}", c.name).into(),
                    number: number as i32,
                    x: c.x,
                    y: render::at_height(c.y, c.z),
                    shadow_y: if c.airborne {
                        render::project(t, c.x, c.y)
                            - if c.on_bridge {
                                mumina_client_core::racing::deck(t, c.x, c.y).unwrap_or_default()
                                    * 0.48
                            } else {
                                0.
                            }
                    } else {
                        render::at_height(c.y, c.z)
                    },
                    under: !c.on_bridge && mumina_client_core::racing::deck(t, c.x, c.y).is_some(),
                    color: color(c.paint.rgb),
                    sprite,
                    service: c.service > 0,
                    result: result.into(),
                }
            })
            .collect();
        crate::ui_util::sync_model(&self.rows, rows);
    }
}
