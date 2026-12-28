//! Per-frame work: poll the driver, keep the HUD and course in step with the race, and
//! place the cars at their interpolated poses.
//!
//! With a GPU renderer the race is paced by the display: each frame polls the
//! simulation, then asks for the next frame while a race is running. The software
//! renderer has no frame hook, so the window's timer drives the same path instead.
use super::{Game, camera, course, dents::Wear, render, smoke};
use mumina_games_client::racing::{View, deck, extent, order};
use mumina_games_ui::{RaceCar, RaceMarker, RacePose};
use mumina_racing::wire::*;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

pub(super) fn install(game: &Rc<Game>) {
    let weak = Rc::downgrade(game);
    let hooked = game
        .window
        .window()
        .set_rendering_notifier(move |state, _| {
            if matches!(state, slint::RenderingState::BeforeRendering)
                && let Some(g) = weak.upgrade()
            {
                g.frame();
            }
        });
    game.state().set_gpu(hooked.is_ok());
}

/// One line per circuit for the lobby.
pub(super) fn summary(t: &Track) -> String {
    let count = |k| t.objects.iter().filter(|o| o.kind == k).count();
    format!(
        "{} × {} m  ·  {} {}  ·  {} checkpoints  ·  {} pit crews  ·  {} fans",
        t.layout.width(),
        t.layout.height(),
        t.laps,
        if t.laps == 1 { "lap" } else { "laps" },
        t.gates.len(),
        count(Prop::Pit),
        count(Prop::Spectator),
    )
}

pub(super) fn line(t: &Track, g: Gate) -> String {
    let (x, y) = (g.a.x as f32, render::project(t, g.a.x as f32, g.a.y as f32));
    let (u, v) = (g.b.x as f32, render::project(t, g.b.x as f32, g.b.y as f32));
    format!("M {x:.1} {y:.1} L {u:.1} {v:.1} ")
}

impl Game {
    /// A race is moving on screen, so every display frame should advance it.
    fn animating(&self) -> bool {
        let s = self.state();
        s.get_racing() && !s.get_paused() && !s.get_editing()
    }

    pub(super) fn frame(&self) {
        self.poll();
        self.draw_cars();
        if self.animating() {
            self.window.window().request_redraw();
        }
    }

    /// The window's timer: polls the server between frames and, without a frame hook,
    /// stands in for the display.
    pub(super) fn tick(&self) {
        if !self.state().get_gpu() {
            self.frame();
            return;
        }
        if self.poll() && !self.animating() {
            self.draw_cars();
        }
        if self.animating() {
            self.window.window().request_redraw();
        }
    }

    /// Returns whether a new race state arrived.
    pub(super) fn poll(&self) -> bool {
        self.input();
        let result = self.driver.borrow_mut().poll();
        match result {
            Ok(Some(view)) => {
                self.on_view(view);
                true
            }
            Err(e) if self.driver.borrow().closed() => {
                self.practice(&e);
                true
            }
            Err(e) => {
                self.state().set_message(e.into());
                false
            }
            Ok(None) => false,
        }
    }

    pub(super) fn on_view(&self, view: View) {
        let s = self.state();
        s.set_joining(false);
        if let Some(owner) = self.owner.upgrade()
            && let Some(snap) = owner.st.borrow().snap.as_ref()
        {
            let level = if snap.self_deafened || s.get_editing() {
                0.
            } else {
                s.get_volume() / 100.
            };
            let ok = self.sound.borrow_mut().update(
                &view,
                self.spectator
                    .get()
                    .target()
                    .unwrap_or(self.driver.borrow().id),
                &snap.settings,
                level,
            );
            s.set_audio_failed(!ok);
        }
        self.trails
            .borrow_mut()
            .update(self.view.borrow().as_ref(), &view);
        if !s.get_editing() {
            self.show(&view);
            self.present(&view);
        } else if view.state.phase != Phase::Lobby && s.get_online() {
            s.set_message(
                "The race has started. Save your circuit, then close the editor to drive.".into(),
            );
        }
        *self.view.borrow_mut() = Some(view);
    }

    /// Keep the course tiles on the race circuit, repainting only fans that changed.
    fn show(&self, view: &View) {
        let mut shown = self.shown.borrow_mut();
        if let Some((t, downed)) = shown.as_mut()
            && Arc::ptr_eq(t, &view.track)
        {
            if *downed == view.state.downed {
                return;
            }
            let fans: Vec<u16> = downed
                .iter()
                .filter(|i| !view.state.downed.contains(i))
                .chain(view.state.downed.iter().filter(|i| !downed.contains(i)))
                .copied()
                .collect();
            *downed = view.state.downed.clone();
            let (t, downed) = (t.clone(), downed.clone());
            drop(shown);
            for i in fans {
                if let Some(o) = t.objects.get(i as usize) {
                    let area = mumina_games_client::racing::Area::around(
                        o.at.x as f32,
                        o.at.y as f32,
                        extent(o.kind),
                    );
                    self.repaint(&t, &downed, course::damage(t.layout, area));
                }
            }
            return;
        }
        *shown = Some((view.track.clone(), view.state.downed.clone()));
        drop(shown);
        let t = &view.track;
        let s = self.state();
        s.set_track_title(t.name.clone().into());
        s.set_summary(summary(t).into());
        self.select_track(t);
        self.mark(t);
        // Grand circuits are too big to drive from the overview.
        if t.layout.is_large() {
            s.set_chase(true);
        }
        self.paint_course(t.clone(), view.state.downed.clone());
    }

    /// Checkpoint lines, numbers, the start arrow and pit tags.
    pub(super) fn mark(&self, t: &Track) {
        let mut markers = vec![];
        let mut lines = String::new();
        let xy = |p: Point| (p.x as f32, render::project(t, p.x as f32, p.y as f32));
        for (i, g) in t.gates.iter().enumerate() {
            let (x, y) = xy(g.a);
            let (u, v) = xy(g.b);
            lines += &line(t, *g);
            markers.push(RaceMarker {
                x: (x + u) * 0.5,
                y: (y + v) * 0.5,
                label: (i + 1).to_string().into(),
                kind: 0,
            });
        }
        let (x, y) = xy(t.start);
        markers.push(RaceMarker {
            x,
            y,
            label: ["→", "↘", "↓", "↙", "←", "↖", "↑", "↗"]
                [((t.direction as usize * 8 + ROTATIONS as usize / 2) / ROTATIONS as usize) % 8]
                .into(),
            kind: 1,
        });
        for o in t.objects.iter().filter(|o| o.kind == Prop::Pit) {
            let (x, y) = xy(o.at);
            markers.push(RaceMarker {
                x,
                y: y - 5.,
                label: "PIT".into(),
                kind: 2,
            });
        }
        let s = self.state();
        s.set_markers(ModelRc::new(VecModel::from(markers)));
        s.set_gate_lines(lines.into());
    }

    fn set_world(&self, layout: Layout) {
        let s = self.state();
        s.set_world_w(layout.width() as f32);
        s.set_world_h(layout.height() as f32 + render::PAD);
        s.set_course_scale(render::scale(layout) as f32);
    }

    /// Paint the whole course off the UI thread, then swap all tiles at once.
    pub(super) fn paint_course(&self, track: Arc<Track>, downed: Vec<u16>) {
        let Some(app) = self.owner.upgrade() else {
            return;
        };
        let (latest, generation) = {
            let mut p = self.painter.borrow_mut();
            p.busy = true;
            p.since = None;
            let generation = p.generation.fetch_add(1, Ordering::Relaxed) + 1;
            (p.generation.clone(), generation)
        };
        let weak = self.me.clone();
        let layout = track.layout;
        app.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let wanted = || latest.load(Ordering::Relaxed) == generation;
                    course::paint(&track, &downed, &wanted)
                })
                .await
            },
            move |_, result| {
                let Some(g) = weak.upgrade() else {
                    return;
                };
                let Ok(Some(tiles)) = result else {
                    return;
                };
                let since = {
                    let mut p = g.painter.borrow_mut();
                    if p.generation.load(Ordering::Relaxed) != generation {
                        return;
                    }
                    p.busy = false;
                    p.since.take()
                };
                g.course.borrow_mut().replace(layout, tiles);
                g.set_world(layout);
                if let Some(rect) = since {
                    g.repaint_current(rect);
                }
            },
        );
    }

    /// Repaint the part of the course an edit or a falling fan changed.
    pub(super) fn repaint(&self, t: &Track, downed: &[u16], rect: render::Rect) {
        if rect.is_empty() {
            return;
        }
        {
            let mut p = self.painter.borrow_mut();
            if p.busy {
                p.since = Some(p.since.map_or(rect, |r| r.union(rect)));
            }
        }
        let mut course = self.course.borrow_mut();
        if course.layout() == Some(t.layout) {
            course.patch(&render::paint(t, downed, rect));
        }
    }

    fn repaint_current(&self, rect: render::Rect) {
        if let Some(d) = self.draft.borrow().as_ref() {
            self.repaint(&d.track, &[], rect);
        } else if let Some((t, downed)) = self.shown.borrow().clone() {
            self.repaint(&t, &downed, rect);
        }
    }

    /// Place every car at its pose for this frame and move the chase camera.
    pub(super) fn draw_cars(&self) {
        let view = self.view.borrow();
        let Some(view) = view.as_ref() else {
            return;
        };
        let s = self.state();
        if s.get_editing() {
            return;
        }
        let now = Instant::now();
        let (t, st) = (&view.track, &view.state);
        let lobby = st.phase == Phase::Lobby;
        let (id, poses, ghost) = {
            let driver = self.driver.borrow();
            let ghost = (!lobby && s.get_show_ghost())
                .then(|| driver.ghost(now))
                .flatten();
            (driver.id, driver.poses(now), ghost)
        };
        let gpu = s.get_gpu();
        let ranked = if lobby {
            st.cars.iter().collect()
        } else {
            order(view)
        };
        // While you spectate, the car you follow takes the place of your own.
        let id = self.spectator.get().target().unwrap_or(id);
        let mut sprites = self.sprites.borrow_mut();
        let mut wrecks = vec![];
        let mut mine = None;
        let mut cars: Vec<_> = st
            .cars
            .iter()
            .map(|c| {
                let (x, y, z, heading) = poses
                    .as_ref()
                    .and_then(|p| p.iter().find(|p| p.id == c.id))
                    .map_or((c.x, c.y, c.z, c.heading), |p| (p.x, p.y, p.z, p.heading));
                let board_y = render::at_height(t, x, y, z);
                if c.id == id {
                    mine = Some((x, board_y, heading, c.speed));
                }
                let shadow_y = if c.airborne {
                    render::project(t, x, y)
                        - if c.on_bridge {
                            deck(t, x, y).unwrap_or_default() * render::LIFT
                        } else {
                            0.
                        }
                } else {
                    board_y
                };
                wrecks.push(smoke::Source {
                    x,
                    y: board_y,
                    heading,
                    speed: c.speed,
                    damage: c.damage,
                });
                let rank = ranked.iter().position(|r| r.id == c.id).unwrap_or_default();
                let look = RaceCar {
                    sprite: sprites.get(c.paint, c.damage.into(), heading, gpu),
                    color: super::color(c.paint.rgb),
                    tag: if st.cars.len() > 1 {
                        (rank + 1).to_string().into()
                    } else {
                        Default::default()
                    },
                    mine: c.id == id,
                };
                let pose = RacePose {
                    x,
                    y: board_y,
                    shadow_y,
                    heading: heading.to_degrees(),
                    sink: f32::from(c.sinking) / f32::from(SINK_TICKS),
                    hit: if c.impact_tick == 0 {
                        0.
                    } else {
                        (1. - st.ticks.saturating_sub(c.impact_tick) as f32 / 14.).max(0.)
                    },
                    under: !c.on_bridge && deck(t, x, y).is_some(),
                    airborne: c.airborne,
                };
                (look, pose)
            })
            .collect();
        // Back to front, with your own car on top.
        cars.sort_by(|(a, p), (b, q)| a.mine.cmp(&b.mine).then(p.y.total_cmp(&q.y)));
        let (looks, placed): (Vec<_>, Vec<_>) = cars.into_iter().unzip();
        crate::ui_util::sync_model(&self.cars, looks);
        crate::ui_util::sync_model(&self.poses, placed);
        let mut smoke = self.smoke.borrow_mut();
        if st.phase != Phase::Racing {
            smoke.clear();
        } else if !s.get_paused() {
            smoke.update(now, wrecks.into_iter());
        }
        drop(smoke);
        let paint = st.cars.iter().find(|c| c.id == id).map(|c| c.paint);
        match ghost.zip(paint) {
            Some((g, paint)) => {
                s.set_ghost_x(g.x);
                s.set_ghost_y(render::at_height(t, g.x, g.y, g.z));
                s.set_ghost_heading(g.heading.to_degrees());
                s.set_ghost_sprite(sprites.get(paint, Wear::default(), g.heading, gpu));
                s.set_ghost_car(true);
            }
            None => s.set_ghost_car(false),
        }
        drop(sprites);
        if let Some((x, y, heading, speed)) = mine {
            let w = self.window.window();
            let size = w.size().to_logical(w.scale_factor());
            let zoom = 2. * s.get_chase_zoom().max(1.);
            let c = camera::Camera::follow(
                self.camera.get(),
                (x, y, heading, speed),
                (size.width / zoom, size.height / zoom),
                now,
            );
            self.camera.set(Some(c));
            s.set_focus_x(c.x);
            s.set_focus_y(c.y);
            s.set_chase_ease(c.zoom());
        }
    }
}
