use super::{App, Draft, Game, render};
use crate::ui_util::string_model;
use mumina_client_core::racing::{Tool, validate};
use mumina_protocol::racing::*;
use std::rc::Rc;

fn refresh_library(app: &Rc<App>, game: &Rc<Game>) {
    let ctrl = app.ctrl();
    let weak = Rc::downgrade(game);
    app.spawn(
        async move { ctrl.saved_tracks().await },
        move |_, result| {
            let Some(g) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(tracks) => {
                    let mut saved = g.saved.borrow_mut();
                    saved.truncate(2);
                    saved.extend(tracks);
                    let labels = [
                        "Load a circuit…".to_string(),
                        "Pine Bay (original)".into(),
                        "North Pass (original)".into(),
                    ];
                    g.window.set_tracks(string_model(
                        labels
                            .into_iter()
                            .chain(saved.iter().skip(2).map(|t| t.name.clone())),
                    ));
                }
                Err(e) => g.window.set_message(e.into()),
            }
        },
    );
}

impl Game {
    fn open_draft(&self, t: Track) {
        self.release();
        self.window.set_editing(true);
        self.window.set_message(
            "Paint roads, shape hills and place scenery. Erase removes gates and objects.".into(),
        );
        *self.draft.borrow_mut() = Some(Draft::new(t));
        self.redraw(true);
    }

    fn redraw(&self, fields: bool) {
        if let Some(d) = self.draft.borrow().as_ref() {
            if fields {
                self.window.set_draft_name(d.track.name.clone().into());
                self.window.set_direction(d.track.direction.into());
                self.window.set_laps(d.track.laps.into());
            }
            self.show_anchor(d);
            self.course(&d.track);
        }
    }

    fn finish_edit(&self) {
        self.draft.borrow_mut().take();
        self.window.set_editing(false);
        if let Some(view) = self.view.borrow().as_ref() {
            self.course(&view.track);
            self.present(view);
        }
    }

    fn validated(&self) -> Option<Track> {
        let draft = self.draft.borrow();
        let draft = draft.as_ref()?;
        if draft.anchor.is_some() {
            self.window
                .set_message("Complete the gate or press Undo first.".into());
            return None;
        }
        let mut track = draft.track.clone();
        track.name = self.window.get_draft_name().trim().into();
        track.laps = self.window.get_laps() as u8;
        if let Err(e) = validate(&track) {
            self.window.set_message(e.into());
            return None;
        }
        Some(track)
    }

    fn show_anchor(&self, d: &Draft) {
        self.window.set_anchor(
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
    }

    fn tool(&self) -> Tool {
        let w = &self.window;
        let place = |k| Tool::Place(k, w.get_turns() as u8);
        match w.get_tool() {
            0..=9 => Tool::Paint(SURFACES[w.get_tool() as usize]),
            10 => Tool::Raise,
            11 => Tool::Lower,
            12 => place(Prop::Tree),
            13 => place(Prop::House),
            14 => place(Prop::Stand),
            15 => place(Prop::Barrier),
            16 => place(Prop::Pit),
            17 => Tool::Gate,
            18 => Tool::Start(w.get_direction() as u8),
            20 => place(Prop::Bridge),
            _ => Tool::Erase,
        }
    }

    fn draw(&self, x: f32, y: f32, begin: bool) {
        let w = &self.window;
        let tool = self.tool();
        if !begin && matches!(tool, Tool::Gate | Tool::Start(_)) {
            return;
        }
        if !begin
            && let Tool::Place(k, _) = tool
            && k != Prop::Barrier
        {
            return;
        }
        let mut draft = self.draft.borrow_mut();
        let Some(d) = draft.as_mut() else {
            return;
        };
        let p = render::pick(&d.track, x, y);
        if let Err(e) = d.stroke(p, tool, w.get_size() as u8, begin) {
            w.set_message(e.into());
            return;
        }
        self.show_anchor(d);
        if d.anchor.is_some() {
            w.set_message("Click the other end of the gate.".into());
        } else {
            w.set_message("Undo reverses one stroke or placement.".into());
            self.course(&d.track);
        }
    }
}

pub(super) fn wire(app: &Rc<App>, game: &Rc<Game>) {
    let w = &game.window;
    let weak = Rc::downgrade(game);
    w.on_select_tool(move || {
        if let Some(g) = weak.upgrade() {
            if let Some(d) = g.draft.borrow_mut().as_mut() {
                d.anchor = None;
                g.show_anchor(d);
            }
            if let Tool::Place(kind, turns) = g.tool() {
                g.window.set_ghost(render::preview(kind, turns));
            }
            g.window.set_message(
                "Drag to paint or click to place. Undo reverses the last edit.".into(),
            );
        }
    });
    let weak = Rc::downgrade(game);
    let owner = Rc::downgrade(app);
    w.on_edit(move || {
        if let (Some(g), Some(app)) = (weak.upgrade(), owner.upgrade()) {
            if let Some(view) = g.view.borrow().as_ref() {
                g.open_draft((*view.track).clone());
            }
            refresh_library(&app, &g);
        }
    });
    let weak = Rc::downgrade(game);
    w.on_load(move |i| {
        if let Some(g) = weak.upgrade()
            && i > 0
            && let Some(t) = g.saved.borrow().get(i as usize - 1)
        {
            g.open_draft(t.clone());
        }
    });
    let weak = Rc::downgrade(game);
    w.on_draw(move |x, y, begin| {
        if let Some(g) = weak.upgrade() {
            g.draw(x, y, begin);
        }
    });
    let weak = Rc::downgrade(game);
    w.on_undo(move || {
        if let Some(g) = weak.upgrade() {
            if let Some(d) = g.draft.borrow_mut().as_mut() {
                d.undo();
            }
            g.redraw(false);
        }
    });
    let weak = Rc::downgrade(game);
    w.on_clear(move || {
        if let Some(g) = weak.upgrade() {
            if let Some(d) = g.draft.borrow_mut().as_mut() {
                d.clear();
            }
            g.redraw(true);
        }
    });
    let weak = Rc::downgrade(game);
    w.on_cancel(move || {
        if let Some(g) = weak.upgrade() {
            g.window.set_message("Changes discarded.".into());
            g.finish_edit();
        }
    });
    let weak = Rc::downgrade(game);
    w.on_apply(move || {
        if let Some(g) = weak.upgrade()
            && let Some(t) = g.validated()
        {
            if g.view
                .borrow()
                .as_ref()
                .is_some_and(|v| v.state.phase != Phase::Lobby)
            {
                g.window.set_message(
                    "The race has started. Save locally or wait for the lobby.".into(),
                );
                return;
            }
            if g.send(Request::Circuit(t)) {
                g.window.set_message("Circuit selected.".into());
                g.finish_edit();
            }
        }
    });
    let weak = Rc::downgrade(game);
    let owner = Rc::downgrade(app);
    w.on_save(move || {
        if let (Some(g), Some(app)) = (weak.upgrade(), owner.upgrade())
            && let Some(t) = g.validated()
        {
            let ctrl = app.ctrl();
            let target = weak.clone();
            app.spawn(
                async move { ctrl.save_track(t).await },
                move |app, result| {
                    let Some(g) = target.upgrade() else {
                        return;
                    };
                    match result {
                        Ok(()) => {
                            g.window.set_message("Saved in My circuits.".into());
                            refresh_library(app, &g);
                        }
                        Err(e) => g.window.set_message(e.into()),
                    }
                },
            );
        }
    });
}
