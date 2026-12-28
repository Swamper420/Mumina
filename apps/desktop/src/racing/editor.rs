//! Track editor glue: maps the tool panel onto client-core's `Draft`, repaints only the
//! part of the course an edit touched, and handles the local and server libraries.
use super::{ArcadeMenu, Draft, Game, PROPS, art, course, on, render};
use crate::ui_util::string_model;
use mumina_games_client::racing::{
    CIRCUITS, Repaint, Tool, elevation, problems, surface, validate,
};
use mumina_racing::wire::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Repaint larger edits, such as a flooded or undone landscape, off the UI thread.
const BACKGROUND: usize = 3_000_000;

/// When a dragged edit may repaint next. A wide brush on a huge circuit touches a million
/// pixels, and a fast mouse moves a thousand times a second: painting every move would fall
/// further behind the pointer. The draft itself follows every move.
#[derive(Default)]
pub(super) struct Pace {
    next: Cell<Option<Instant>>,
    waiting: Cell<bool>,
}

pub(super) fn refresh_library(app: &Rc<ArcadeMenu>, game: &Rc<Game>) {
    let games = app.games();
    let weak = Rc::downgrade(game);
    let connected = app.snapshot().is_some_and(|s| s.capabilities.racing);
    game.state().set_connected(connected);
    game.shared.borrow_mut().clear();
    game.labels();
    app.spawn(
        async move { games.saved_tracks().await },
        move |_, result| {
            let Some(g) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(tracks) => {
                    g.saved.borrow_mut().truncate(CIRCUITS.len());
                    g.saved.borrow_mut().extend(tracks);
                    g.labels();
                }
                Err(e) => g.state().set_message(e.into()),
            }
        },
    );
    if connected {
        server(app, game, TrackRequest::List, "");
    }
}

fn server(app: &Rc<ArcadeMenu>, game: &Rc<Game>, request: TrackRequest, message: &'static str) {
    let games = app.games();
    let weak = Rc::downgrade(game);
    game.state().set_busy(true);
    app.spawn(
        async move { games.server_tracks(request).await },
        move |_, result| {
            let Some(g) = weak.upgrade() else { return };
            g.state().set_busy(false);
            match result {
                Ok(TrackResponse::Loaded(t)) => g.choose(t),
                Ok(TrackResponse::Catalog(entries)) => {
                    *g.shared.borrow_mut() = entries;
                    g.labels();
                    if !message.is_empty() {
                        g.state().set_message(message.into());
                    }
                }
                Ok(TrackResponse::Error(e)) | Err(e) => g.state().set_message(e.into()),
            }
        },
    );
}

impl Game {
    fn labels(&self) {
        {
            let saved = self.saved.borrow();
            let shared = self.shared.borrow();
            self.state().set_tracks(string_model(
                saved
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        if i < CIRCUITS.len() {
                            t.name.clone()
                        } else {
                            format!("{}   (this device)", t.name)
                        }
                    })
                    .chain(shared.iter().map(|e| format!("{}   (server)", e.name))),
            ));
            self.state().set_owned(string_model(
                shared.iter().filter(|e| e.mine).map(|e| e.name.clone()),
            ));
        }
        let current = if let Some(d) = self.draft.borrow().as_ref() {
            Some(d.track.name.clone())
        } else {
            self.view.borrow().as_ref().map(|v| v.track.name.clone())
        };
        if let Some(name) = current {
            self.select_name(&name);
        }
    }

    pub(super) fn select_track(&self, t: &Track) {
        self.select_name(&t.name);
    }

    fn select_name(&self, name: &str) {
        let saved = self.saved.borrow();
        let index = saved.iter().position(|t| t.name == name).or_else(|| {
            self.shared
                .borrow()
                .iter()
                .position(|e| e.name == name)
                .map(|i| i + saved.len())
        });
        self.state().set_track_index(index.map_or(-1, |i| i as i32));
    }

    fn load(&self, i: i32) {
        let Ok(index) = usize::try_from(i) else {
            return;
        };
        let local = self.saved.borrow().get(index).cloned();
        if let Some(t) = local {
            self.choose(t);
            return;
        }
        let name = self
            .shared
            .borrow()
            .get(index.saturating_sub(self.saved.borrow().len()))
            .map(|e| e.name.clone());
        if let (Some(name), Some(app)) = (name, self.owner.upgrade())
            && let Some(me) = self.me.upgrade()
        {
            server(&app, &me, TrackRequest::Load(name), "");
        }
    }

    fn choose(&self, t: Track) {
        let s = self.state();
        if s.get_editing() {
            if self.unsaved() && !self.discard.replace(true) {
                s.set_message(
                    "This circuit has unsaved changes. Open it again to discard them.".into(),
                );
                self.labels();
                return;
            }
            self.open_draft(t);
        } else if s.get_lobby() {
            self.send(Request::Circuit(t));
        } else {
            s.set_message("Wait for the lobby to change the circuit.".into());
        }
    }

    fn unsaved(&self) -> bool {
        let draft = self.draft.borrow();
        let baseline = self.baseline.borrow();
        let s = self.state();
        match (draft.as_ref(), baseline.as_ref()) {
            (Some(d), Some(b)) => {
                d.track.objects != b.objects
                    || d.track.terrain != b.terrain
                    || d.track.hills != b.hills
                    || d.track.gates != b.gates
                    || d.track.start != b.start
                    || d.track.direction != b.direction
                    || d.track.layout != b.layout
                    || s.get_draft_name().trim() != b.name
                    || s.get_laps() != i32::from(b.laps)
            }
            _ => false,
        }
    }

    fn open_draft(&self, t: Track) {
        self.release();
        let s = self.state();
        if !s.get_editing() {
            s.set_tool(0);
            s.set_menu(false);
        }
        s.set_editing(true);
        s.invoke_fit();
        self.fit_brushes(t.layout);
        s.set_draft_name(t.name.clone().into());
        s.set_direction(t.direction.into());
        s.set_laps(t.laps.into());
        s.set_message(format!("Editing {}. Changes stay here until you save.", t.name).into());
        let draft = Draft::new(t);
        *self.baseline.borrow_mut() = Some(draft.track.clone());
        *self.draft.borrow_mut() = Some(draft);
        self.discard.set(false);
        self.edited();
        self.labels();
    }

    /// Brushes in proportion: roads are about twenty metres wide on the large layouts, and
    /// their hills span hundreds.
    fn fit_brushes(&self, layout: Layout) {
        let s = self.state();
        let large = layout.is_large();
        s.set_size(if large { 10. } else { 8. });
        s.set_hill_size(if large { 150. } else { 40. });
        s.set_hill_height(if large { 10. } else { 4. });
    }

    /// Bring the course, markers and panel up to date after any change to the draft.
    fn edited(&self) {
        self.show_edit();
        let draft = self.draft.borrow();
        let Some(d) = draft.as_ref() else {
            return;
        };
        let s = self.state();
        s.set_can_undo(d.can_undo());
        s.set_can_redo(d.can_redo());
        s.set_anchor(
            d.anchor
                .map(|p| {
                    format!(
                        "M {} {}",
                        p.x,
                        render::project(&d.track, p.x as f32, p.y as f32)
                    )
                })
                .unwrap_or_default()
                .into(),
        );
        let t = &d.track;
        s.set_problems(string_model(problems(t)));
        let count = |k| t.objects.iter().filter(|o| o.kind == k).count();
        s.set_counts(
            format!(
                "{} × {} m  ·  {}/{MAX_GATES} checkpoints  ·  {} fans  ·  {}/{MAX_OBJECTS} objects",
                t.layout.width(),
                t.layout.height(),
                t.gates.len(),
                count(Prop::Spectator),
                t.objects.len(),
            )
            .into(),
        );
        self.mark(t);
    }

    /// Paint whatever changed since the last time.
    fn show_edit(&self) {
        let damage = match self.draft.borrow_mut().as_mut() {
            Some(d) => d.take_damage(),
            None => return,
        };
        let draft = self.draft.borrow();
        let Some(t) = draft.as_ref().map(|d| &d.track) else {
            return;
        };
        let now = Instant::now();
        match damage {
            Repaint::None => return,
            Repaint::Full => self.paint_course(Arc::new(t.clone()), vec![]),
            Repaint::Area(a) => {
                let rect = course::damage(t.layout, a);
                if rect.pixels() > BACKGROUND {
                    self.paint_course(Arc::new(t.clone()), vec![]);
                } else {
                    self.repaint(t, &[], rect);
                }
            }
        }
        // Leave the event loop at least as much time as the painting took.
        let done = Instant::now();
        self.pace.next.set(Some(done + (done - now)));
    }

    /// Repaint a drag now, or once the last repaint has been digested.
    fn dragged(&self) {
        let wait = self.pace.next.get().map_or(Duration::ZERO, |t| {
            t.saturating_duration_since(Instant::now())
        });
        if wait.is_zero() {
            self.show_edit();
        } else if !self.pace.waiting.replace(true) {
            let me = self.me.clone();
            slint::Timer::single_shot(wait, move || {
                if let Some(g) = me.upgrade() {
                    g.pace.waiting.set(false);
                    g.show_edit();
                }
            });
        }
    }

    fn finish_edit(&self) {
        self.draft.borrow_mut().take();
        self.baseline.borrow_mut().take();
        self.shown.borrow_mut().take();
        let s = self.state();
        s.set_editing(false);
        s.set_anchor(Default::default());
        let view = self.view.borrow().clone();
        if let Some(view) = view {
            self.trails.borrow_mut().update(None, &view);
            self.on_view(view);
        }
        self.draw_cars();
    }

    fn validated(&self) -> Option<Track> {
        let draft = self.draft.borrow();
        let draft = draft.as_ref()?;
        let s = self.state();
        let mut track = draft.track.clone();
        track.name = s.get_draft_name().trim().into();
        track.laps = s.get_laps().clamp(1, 12) as u8;
        if track.name.is_empty() {
            s.set_message("Give the circuit a name first.".into());
            return None;
        }
        if let Err(e) = validate(&track) {
            s.set_message(e.into());
            return None;
        }
        Some(track)
    }

    fn tool(&self) -> Tool {
        let s = self.state();
        let ground = SURFACES[s.get_surface_index().clamp(0, 9) as usize];
        let metres = s.get_hill_height().round().clamp(1., 40.) as u8;
        match s.get_tool() {
            0 => Tool::Paint(ground),
            1 => Tool::Fill(ground),
            2 if s.get_hills() => Tool::RaiseHill(metres),
            3 if s.get_hills() => Tool::LowerHill(metres),
            4 if s.get_hills() => Tool::SmoothHill,
            2 => Tool::Raise,
            3 => Tool::Lower,
            4 => Tool::Smooth,
            5 => Tool::Place(
                PROPS[s.get_prop().clamp(0, PROPS.len() as i32 - 1) as usize],
                s.get_turns() as u8,
            ),
            6 => Tool::Gate,
            7 => Tool::Start(s.get_direction() as u8),
            8 => Tool::Move,
            _ => Tool::Erase,
        }
    }

    fn draw(&self, x: f32, y: f32, begin: bool) {
        let tool = self.tool();
        let size = self.state().invoke_radius().round().clamp(1., 300.) as u16;
        let result = {
            let mut draft = self.draft.borrow_mut();
            let Some(d) = draft.as_mut() else {
                return;
            };
            d.reach = self.state().get_reach();
            let p = render::pick(&d.track, x, y);
            d.stroke(p, tool, size, begin)
        };
        match result {
            Ok(()) => {
                self.discard.set(false);
                if begin {
                    self.state().set_message(Default::default());
                }
            }
            // Dragging off the edge isn't worth a message on every move.
            Err(e) if begin || e != "Outside track" => self.state().set_message(e.into()),
            Err(_) => {}
        }
        // While ground is being painted only the picture changes. The panel, which checks the
        // whole circuit, and the markers catch up when the stroke ends.
        if !begin && self.state().get_tool() <= 4 {
            self.dragged();
        } else {
            self.edited();
        }
    }

    fn release_at(&self, x: f32, y: f32) {
        let tool = self.tool();
        let result = {
            let mut draft = self.draft.borrow_mut();
            let Some(d) = draft.as_mut() else {
                return;
            };
            let p = render::pick(&d.track, x, y);
            d.release(p, tool)
        };
        if let Err(e) = result {
            self.state().set_message(e.into());
        }
        self.edited();
    }

    fn hover(&self, x: f32, y: f32) {
        let draft = self.draft.borrow();
        let Some(d) = draft.as_ref() else {
            return;
        };
        let t = &d.track;
        if x < 0. || y < 0. || x >= t.layout.width() as f32 {
            self.state().set_cursor(Default::default());
            return;
        }
        let p = render::pick(t, x, y);
        let (px, py) = (p.x as f32 + 0.5, p.y as f32 + 0.5);
        self.state().set_cursor(
            format!(
                "{:>4} {:>4}   {:?}   {:+.1} m",
                p.x,
                p.y,
                surface(t, px, py),
                elevation(t, px, py)
            )
            .into(),
        );
    }

    fn select_tool(&self) {
        if let Some(d) = self.draft.borrow_mut().as_mut() {
            d.anchor = None;
        }
        if let Tool::Place(kind, turns) = self.tool() {
            self.state().set_ghost(art::preview(kind, turns));
        }
        self.edited();
    }
}

pub(super) fn wire(app: &Rc<ArcadeMenu>, game: &Rc<Game>) {
    on!(game, on_select_tool, |g| g.select_tool());
    on!(game, on_draw, |g, x, y, begin| g.draw(x, y, begin));
    on!(game, on_release, |g, x, y| g.release_at(x, y));
    on!(game, on_hover, |g, x, y| g.hover(x, y));
    on!(game, on_load, |g, i| g.load(i));
    on!(game, on_undo, |g| {
        if let Some(d) = g.draft.borrow_mut().as_mut() {
            d.undo();
        }
        g.edited();
    });
    on!(game, on_redo, |g| {
        if let Some(d) = g.draft.borrow_mut().as_mut() {
            d.redo();
        }
        g.edited();
    });
    on!(game, on_clear, |g, size| {
        let layout = match size {
            1 => Layout::Grand,
            2 => Layout::Huge,
            _ => Layout::Standard,
        };
        if let Some(d) = g.draft.borrow_mut().as_mut() {
            d.clear(layout);
            let s = g.state();
            g.fit_brushes(layout);
            s.set_draft_name(d.track.name.clone().into());
            s.set_laps(d.track.laps.into());
            s.set_direction(d.track.direction.into());
            s.set_message(
                "Blank circuit. Paint a road, then add checkpoints, a start and a pit crew.".into(),
            );
        }
        g.edited();
    });
    on!(game, on_cancel, |g| {
        if g.unsaved() && !g.discard.replace(true) {
            g.state()
                .set_message("Unsaved changes. Press Close again to discard them.".into());
            return;
        }
        g.state().set_message("Closed the editor.".into());
        g.finish_edit();
    });
    on!(game, on_apply, |g| {
        let Some(t) = g.validated() else {
            return;
        };
        if g.view
            .borrow()
            .as_ref()
            .is_some_and(|v| v.state.phase != Phase::Lobby)
        {
            g.state()
                .set_message("A race is running. Save now, or wait for the lobby.".into());
            return;
        }
        let name = t.name.clone();
        if g.send(Request::Circuit(t)) {
            g.finish_edit();
            g.state()
                .set_message(format!("{name} is ready. Press Start race.").into());
        }
    });
    let weak = Rc::downgrade(game);
    game.state().on_remove(move |name| {
        if let Some(g) = weak.upgrade()
            && let Some(app) = g.owner.upgrade()
        {
            server(
                &app,
                &g,
                TrackRequest::Remove(name.to_string()),
                "Deleted from the server.",
            );
        }
    });
    let weak = Rc::downgrade(game);
    game.state().on_refresh(move || {
        if let Some(g) = weak.upgrade()
            && let Some(app) = g.owner.upgrade()
        {
            refresh_library(&app, &g);
        }
    });
    let owner = Rc::downgrade(app);
    let weak = Rc::downgrade(game);
    game.state().on_edit(move || {
        if let (Some(g), Some(app)) = (weak.upgrade(), owner.upgrade()) {
            let track = g.view.borrow().as_ref().map(|v| (*v.track).clone());
            if let Some(t) = track {
                g.open_draft(t);
            }
            refresh_library(&app, &g);
        }
    });
    let owner = Rc::downgrade(app);
    let weak = Rc::downgrade(game);
    game.state().on_save(move |shared| {
        let (Some(g), Some(app)) = (weak.upgrade(), owner.upgrade()) else {
            return;
        };
        let Some(t) = g.validated() else {
            return;
        };
        *g.baseline.borrow_mut() = Some(t.clone());
        g.discard.set(false);
        if shared {
            server(&app, &g, TrackRequest::Save(t), "Shared on the server.");
            return;
        }
        let games = app.games();
        let target = weak.clone();
        app.spawn(
            async move { games.save_track(t).await },
            move |app, result| {
                let Some(g) = target.upgrade() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        g.state().set_message("Saved on this device.".into());
                        refresh_library(app, &g);
                    }
                    Err(e) => g.state().set_message(e.into()),
                }
            },
        );
    });
}
