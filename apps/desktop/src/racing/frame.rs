//! Per-frame work: poll the driver, keep the HUD and course in step with the race, and
//! place the cars at their interpolated poses.
//!
//! With a GPU renderer the race is paced by the display: each frame polls the
//! simulation, then asks for the next frame while a race is running. The software
//! renderer has no frame hook, so the window's timer drives the same path instead.
use super::{Game, course, render, time};
use crate::{RaceCar, RaceMarker, RacePose, RaceRow};
use mumina_client_core::racing::{View, deck, extent, order, surface};
use mumina_protocol::racing::*;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use std::sync::Arc;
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

fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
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

fn line(t: &Track, g: Gate) -> String {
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
                self.driver.borrow().id,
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
                    let area = mumina_client_core::racing::Area::around(
                        o.at.x as f32,
                        o.at.y as f32,
                        extent(o.kind),
                    );
                    self.repaint(&t, &downed, render::damage(t.layout, area));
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
        if t.layout == Layout::Grand {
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
        let generation = {
            let mut p = self.painter.borrow_mut();
            p.generation += 1;
            p.busy = true;
            p.since = None;
            p.generation
        };
        let weak = self.me.clone();
        let layout = track.layout;
        app.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let canvas = render::paint(&track, &downed, render::Rect::full(layout));
                    course::split(layout, &canvas)
                })
                .await
            },
            move |_, result| {
                let Some(g) = weak.upgrade() else {
                    return;
                };
                let Ok(tiles) = result else {
                    return;
                };
                let since = {
                    let mut p = g.painter.borrow_mut();
                    if p.generation != generation {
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

    fn present(&self, view: &View) {
        let s = self.state();
        let st = &view.state;
        let t = &view.track;
        let id = self.driver.borrow().id;
        let Some(me) = st.cars.iter().find(|c| c.id == id) else {
            return;
        };
        let lobby = st.phase == Phase::Lobby;
        let active = matches!(st.phase, Phase::Countdown(_) | Phase::Racing);
        let results = st.phase == Phase::Results;
        if active != s.get_racing() || lobby != s.get_lobby() || results != s.get_results() {
            let message = if !lobby {
                ""
            } else if s.get_online() {
                "Anyone can choose the circuit. The host starts the race."
            } else {
                "Practice offline, or join the race on your Mumina server."
            };
            s.set_message(message.into());
            self.camera.set(None);
            if !active {
                self.release();
                s.set_menu(false);
                if s.get_paused() {
                    self.pause(false);
                }
            }
        }
        let is_host = st.cars[0].id == id;
        s.set_host(is_host);
        s.set_lobby(lobby);
        s.set_lobby_laps(t.laps as i32);
        s.set_self_ready(me.ready);
        if lobby && st.cars.len() > 1 {
            let ready_count = st
                .cars
                .iter()
                .enumerate()
                .filter(|(i, c)| *i == 0 || c.ready)
                .count();
            s.set_ready_summary(format!("{ready_count}/{} ready", st.cars.len()).into());
        } else {
            s.set_ready_summary(Default::default());
        }
        s.set_racing(active);
        s.set_results(results);

        let cars = if lobby {
            st.cars.iter().collect()
        } else {
            order(view)
        };
        let place = cars.iter().position(|c| c.id == id).unwrap_or_default() + 1;
        s.set_position(format!("{place}/{}", cars.len()).into());
        s.set_lap(format!("{}/{}", (me.laps + 1).min(t.laps), t.laps).into());
        s.set_clock(time(me.finished.unwrap_or(st.ticks)).into());
        s.set_best(
            me.best_lap
                .map(time)
                .unwrap_or_else(|| "–:––.––".into())
                .into(),
        );
        let gates = t.gates.len();
        let ahead = (me.gates as usize) < gates && me.finished.is_none();
        s.set_next(if ahead { me.gates as i32 } else { -1 });
        s.set_target_line(if ahead && active {
            line(t, t.gates[me.gates as usize]).into()
        } else {
            Default::default()
        });
        let next = if me.finished.is_some() {
            format!("Finished {}", ordinal(place))
        } else if ahead {
            format!("Checkpoint {} of {gates}", me.gates + 1)
        } else if me.laps + 1 >= t.laps {
            "Final lap · cross the finish line".into()
        } else {
            "Cross the start line".into()
        };
        s.set_next_label(next.into());
        let mut ground = if me.airborne {
            "Airborne".into()
        } else if me.on_bridge {
            "Bridge deck".into()
        } else {
            format!("{:?}", surface(t, me.x, me.y))
        };
        if me.skidding && !me.airborne {
            ground += "  ·  DRIFT";
        }
        if me.stained > 0 {
            ground += "  ·  red tires";
        }
        if me.fuel < 20. || me.tires < 20. {
            ground += "  ·  stop at a pit crew";
        }
        s.set_surface(ground.into());
        s.set_speed(me.speed * 3.6);
        s.set_fuel(me.fuel);
        s.set_tires(me.tires);
        let seconds = |ticks: u16| f32::from(ticks) / HZ as f32;
        let banner = match st.phase {
            Phase::Countdown(n) => format!("{}", u32::from(n).div_ceil(HZ)),
            Phase::Racing if me.finished.is_some() => String::new(),
            Phase::Racing if me.sinking > 0 => format!("Recovering  {:.1} s", seconds(me.sinking)),
            Phase::Racing if me.service > 0 => {
                format!("Fuel + tires  {:.1} s", seconds(me.service))
            }
            // A knock-down sets the full stain; rolling over a fallen fan only half.
            Phase::Racing if me.stained + 40 > STAIN_TICKS => "Spectator down!".into(),
            Phase::Racing if st.ticks < HZ => "GO!".into(),
            _ => String::new(),
        };
        s.set_banner(banner.into());
        let split = self.driver.borrow().split();
        s.set_split_ahead(split.is_some_and(|p| p.delta <= 0));
        s.set_split(
            split
                .map(|p| {
                    let at = if p.gate == 0 {
                        "Lap".to_string()
                    } else {
                        format!("Checkpoint {}", p.gate)
                    };
                    format!("{at}  {}", delta(p.delta))
                })
                .unwrap_or_default()
                .into(),
        );

        let ids: Vec<_> = cars.iter().map(|c| c.id).collect();
        *self.row_ids.borrow_mut() = ids;
        let rows = cars
            .iter()
            .enumerate()
            .map(|(i, c)| RaceRow {
                position: i as i32 + 1,
                name: c.name.clone().into(),
                result: if lobby {
                    if i == 0 {
                        "Host".into()
                    } else if c.ready {
                        "Ready".into()
                    } else {
                        format!("{:?}", c.paint.model).into()
                    }
                } else if let Some(finish) = c.finished {
                    time(finish).into()
                } else if c.service > 0 {
                    "PIT".into()
                } else {
                    format!("Lap {}", (c.laps + 1).min(t.laps)).into()
                },
                detail: c.best_lap.map(time).unwrap_or_else(|| "–".into()).into(),
                color: super::color(c.paint.rgb),
                mine: c.id == id,
                ready: c.ready,
                can_kick: lobby && is_host && c.id != id,
            })
            .collect();
        crate::ui_util::sync_model(&self.rows, rows);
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
        let mut sprites = self.sprites.borrow_mut();
        let mut mine = None;
        let mut cars: Vec<_> = st
            .cars
            .iter()
            .map(|c| {
                let (x, y, z, heading) = poses
                    .as_ref()
                    .and_then(|p| p.iter().find(|p| p.id == c.id))
                    .map_or((c.x, c.y, c.z, c.heading), |p| (p.x, p.y, p.z, p.heading));
                let board_y = render::at_height(y, z);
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
                let rank = ranked.iter().position(|r| r.id == c.id).unwrap_or_default();
                let look = RaceCar {
                    sprite: sprites.get(c.paint, heading, gpu),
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
        let paint = st.cars.iter().find(|c| c.id == id).map(|c| c.paint);
        match ghost.zip(paint) {
            Some((g, paint)) => {
                s.set_ghost_x(g.x);
                s.set_ghost_y(render::at_height(g.y, g.z));
                s.set_ghost_heading(g.heading.to_degrees());
                s.set_ghost_sprite(sprites.get(paint, g.heading, gpu));
                s.set_ghost_car(true);
            }
            None => s.set_ghost_car(false),
        }
        drop(sprites);
        if let Some((x, y, heading, speed)) = mine {
            self.follow(x, y, heading, speed, now);
        }
    }

    /// Ease the chase camera toward a point ahead of the car.
    fn follow(&self, x: f32, y: f32, heading: f32, speed: f32, now: Instant) {
        let look = (speed * 0.45).min(18.);
        let target = (x + heading.cos() * look, y + heading.sin() * look);
        let (cx, cy) = match self.camera.get() {
            Some((cx, cy, last)) if (cx - target.0).hypot(cy - target.1) < 60. && now >= last => {
                let dt = now.duration_since(last).as_secs_f32().min(0.1);
                let k = 1. - (-dt * 5.).exp();
                (cx + (target.0 - cx) * k, cy + (target.1 - cy) * k)
            }
            _ => target,
        };
        self.camera.set(Some((cx, cy, now)));
        let s = self.state();
        s.set_focus_x(cx);
        s.set_focus_y(cy);
    }
}

/// A split as signed seconds, "+0.42" behind or "−0.42" ahead.
fn delta(ticks: i64) -> String {
    let sign = match ticks.signum() {
        -1 => '−',
        0 => '±',
        _ => '+',
    };
    let a = ticks.unsigned_abs();
    let hz = u64::from(HZ);
    format!("{sign}{}.{:02}", a / hz, (a % hz) * 100 / hz)
}
