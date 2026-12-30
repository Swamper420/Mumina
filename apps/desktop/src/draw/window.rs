//! Draw & Guess lifecycle: show `DrawWindow` with its room browser, create or join a room, leave,
//! and post chat invites.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use mumina_client_core::ClientSnapshot;
use mumina_draw::MAX_PLAYERS;
use mumina_draw::input::{Action, Input, OpQueue};
use mumina_draw::select::SelectTool;
use mumina_draw::surface::DrawingSurface;
use mumina_draw::wire::{DrawGameRequest, DrawOp, DrawRoomSummary};
use mumina_games_ui::{DrawGameRow, DrawState, DrawWindow};
use slint::{Color, ModelRc, SharedString, VecModel};

use super::{DrawUi, Local, PALETTE, view};
use crate::app::ArcadeMenu;
use crate::arcade;

/// Join a room, or go on playing in it, and show the window.
pub fn open_game(app: &Rc<ArcadeMenu>, room_id: u32) {
    if app.model.snap.borrow().draw_room_id == Some(room_id) {
        show_window(app);
        return;
    }
    let games = app.games();
    enter(app, async move { games.join_draw_room(room_id).await });
}

/// Enter a room and show it.
fn enter(app: &Rc<ArcadeMenu>, room: impl Future<Output = Result<(), String>> + Send + 'static) {
    app.spawn(room, |app, res| match res {
        Ok(()) => show_window(app),
        Err(e) => fail(app, &e),
    });
}

/// Show an error in the game window, or in the main window while there is none.
fn fail(app: &Rc<ArcadeMenu>, message: &str) {
    let ui = app.model.draw.borrow().clone();
    match ui {
        Some(ui) => ui.state().set_error(message.into()),
        None => app.error(format!("Draw & Guess: {message}")),
    }
}

/// Open the room browser, or resume play.
pub(crate) fn show_window(app: &Rc<ArcadeMenu>) {
    let existing = app.model.draw.borrow().clone();
    if let Some(ui) = existing {
        ui.state().set_error(SharedString::new());
        arcade::present(&ui.window);
        ui.resync(app);
        return;
    }
    let window = match DrawWindow::new() {
        Ok(window) => window,
        Err(e) => {
            app.error(format!("Cannot open the Draw & Guess window: {e}"));
            return;
        }
    };
    arcade::dress(app, &window);
    let ticker = slint::Timer::default();
    let ui = Rc::new(DrawUi {
        window,
        local: RefCell::new(Local {
            surface: DrawingSurface::new(),
            turn_id: 0,
            seq: 0,
            state: None,
            clock: None,
            chat: Vec::new(),
            input: Input::default(),
            select: SelectTool::default(),
            float_image_for: None,
            sel_image_for: None,
            queue: OpQueue::default(),
            in_flight: false,
            flush_timer: None,
            paint_timer: None,
            own: app.session_id(),
            invite_channel: None,
            invite_sent_for: None,
            focus_turn: 0,
            last_reveal_word: String::new(),
            last_reveal_drawer: String::new(),
            screenshot_saved_turn: 0,
            screenshot_path: String::new(),
            warned_critical_turn: None,
        }),
        word_lists: RefCell::default(),
        _ticker: ticker,
    });
    let weak = Rc::downgrade(&ui);
    let tick_app = Rc::downgrade(app);
    ui._ticker.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            if let (Some(ui), Some(app)) = (weak.upgrade(), tick_app.upgrade()) {
                ui.tick(Some(&app.ctrl));
                ui.follow_channel(&app);
            }
        },
    );
    wire(app, &ui, &ui.state());
    super::word_lists::wire(app, &ui, &ui.state());
    wire_window(app, &ui);
    *app.model.draw.borrow_mut() = Some(Rc::clone(&ui));
    if let Some(snap) = app.snapshot() {
        on_snapshot(app, &snap);
    }
    arcade::present(&ui.window);
    ui.resync(app);
    ui.refresh_word_lists(app);
}

/// Connect the callbacks of `DrawState`.
fn wire(app: &Rc<ArcadeMenu>, ui: &Rc<DrawUi>, ds: &DrawState<'_>) {
    view::set_options(ds);
    let palette: Vec<Color> = PALETTE
        .iter()
        .map(|c| Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, *c as u8))
        .collect();
    ds.set_palette(ModelRc::new(VecModel::from(palette)));

    macro_rules! on {
        ($setter:ident, |$ui:ident, $app:ident $(, $arg:ident)*| $body:expr) => {{
            let w = Rc::downgrade(ui);
            let a = Rc::downgrade(app);
            ds.$setter(move |$($arg),*| {
                if let (Some($ui), Some($app)) = (w.upgrade(), a.upgrade()) {
                    $body;
                }
            });
        }};
    }

    on!(on_pointer, |ui, app, kind, x, y, shift, alt| ui
        .pointer(&app, kind, x, y, shift, alt));
    on!(on_choose_word, |ui, app, i| ui.request(
        &app,
        DrawGameRequest::ChooseWord {
            index: u8::try_from(i).unwrap_or(0)
        }
    ));
    on!(on_start, |ui, app| ui.request(&app, DrawGameRequest::Start));
    on!(on_configure, |ui, app| {
        ui.configure(&app);
    });
    on!(on_join, |ui, app, room_id| {
        let _ = &ui;
        open_game(&app, u32::try_from(room_id).unwrap_or(0));
    });
    on!(on_create, |ui, app| {
        let name = ui.state().get_room_name().to_string();
        let games = app.games();
        enter(&app, async move { games.create_draw_room(name).await });
    });
    on!(on_refresh, |ui, app| refresh_rooms(&app, &ui));
    on!(on_invite, |ui, app| invite(&app, &ui));
    on!(on_return_lobby, |ui, app| ui
        .request(&app, DrawGameRequest::ReturnToLobby));
    on!(on_skip, |ui, app| ui
        .request(&app, DrawGameRequest::SkipTurn));
    on!(on_leave, |ui, app| back_to_rooms(&app, &ui));
    on!(on_close_window, |ui, app| close(&app, &ui));
    on!(on_send_guess, |ui, app| {
        let ds = ui.state();
        let text = ds.get_guess().trim().to_string();
        if !text.is_empty() {
            app.sound(mumina_client_core::SoundCue::ChatSend);
            ds.set_guess(SharedString::new());
            ui.request(&app, DrawGameRequest::Guess { text });
        }
    });
    ds.on_count_letters(|text| view::letter_count(&text).into());
    on!(on_submit_words, |ui, app| {
        let ds = ui.state();
        let words: Vec<String> = ds
            .get_words_input()
            .split([',', '\n', ';'])
            .map(|w| w.trim().to_string())
            .filter(|w| !w.is_empty())
            .collect();
        if !words.is_empty() {
            ds.set_words_input(SharedString::new());
            ui.request(&app, DrawGameRequest::SubmitWords { words });
        }
    });
    on!(on_remove_word, |ui, app, word| ui.request(
        &app,
        DrawGameRequest::RemoveWord {
            word: word.to_string()
        }
    ));
    on!(on_undo, |ui, app| if ui.can_draw() {
        ui.cancel_selection();
        ui.emit(&app, DrawOp::Undo);
    });
    on!(on_redo, |ui, app| if ui.can_draw() {
        ui.cancel_selection();
        ui.emit(&app, DrawOp::Redo);
    });
    on!(on_clear, |ui, app| if ui.can_draw() {
        ui.cancel_selection();
        ui.emit(&app, DrawOp::Clear);
    });
    on!(on_polygon_end, |ui, app, commit| {
        if ui.can_draw() {
            let tools = ui.tools();
            let action = {
                let mut l = ui.local.borrow_mut();
                if commit {
                    l.input.finish_polygon(&tools)
                } else {
                    l.input.reset();
                    Action::None
                }
            };
            if let Action::Emit(op) = action {
                ui.emit(&app, op);
            }
            let path = ui.local.borrow().input.polygon_path();
            ui.state().set_preview(path.into());
        }
    });
    on!(on_transform_selection, |ui, app, action| {
        let _ = app;
        if ui.can_draw() {
            {
                let mut l = ui.local.borrow_mut();
                l.select.transform(action);
                l.float_image_for = None;
            }
            ui.render_selection();
        }
    });
    on!(on_copy_selection, |ui, app| {
        let _ = &app;
        ui.copy_selection();
    });
    on!(on_paste_selection, |ui, app| ui.paste_selection(&app));
    on!(on_commit_selection, |ui, app| ui.commit_selection(&app));
    on!(on_cancel_selection, |ui, app| {
        let _ = &app;
        ui.cancel_selection();
    });
    on!(on_save_words_as_list, |ui, app| {
        let _ = &app;
        ui.save_words_as_list();
    });
    on!(on_save_screenshot, |ui, app| ui.save_screenshot(&app));
    on!(on_drag_window, |ui, app| {
        let _ = &app;
        crate::window::start_move(&ui.window);
    });
    on!(on_start_resize, |ui, app, dir| {
        let _ = &app;
        crate::window::start_resize(&ui.window, dir);
    });
    on!(on_minimize, |ui, app| {
        let _ = &app;
        crate::window::minimize(&ui.window);
    });
    on!(on_toggle_maximize, |ui, app| {
        let _ = &app;
        let next = crate::window::toggle_maximize(&ui.window);
        ui.state().set_maximized(next);
    });
}

/// Native window events.
fn wire_window(app: &Rc<ArcadeMenu>, ui: &Rc<DrawUi>) {
    let w1 = Rc::downgrade(ui);
    let w2 = Rc::downgrade(ui);
    let w3 = Rc::downgrade(ui);
    let a = Rc::downgrade(app);
    crate::window::wire_detached_window(
        &ui.window,
        move |focused| {
            if let Some(ui) = w1.upgrade() {
                ui.state().set_focused(focused);
            }
        },
        move |maximized| {
            if let Some(ui) = w2.upgrade() {
                ui.state().set_maximized(maximized);
            }
        },
        move || {
            if let (Some(ui), Some(app)) = (w3.upgrade(), a.upgrade()) {
                close(&app, &ui);
            }
        },
        |_| {},
        |_| {},
    );
}

/// Leave the room for the room browser.
fn back_to_rooms(app: &Rc<ArcadeMenu>, ui: &Rc<DrawUi>) {
    let games = app.games();
    let ui = Rc::clone(ui);
    app.spawn(
        async move { games.leave_draw_game().await },
        move |app, ()| ui.resync(app),
    );
}

/// Close the window, which also leaves the room. The connection stays up.
fn close(app: &Rc<ArcadeMenu>, ui: &Rc<DrawUi>) {
    ui.close();
    app.model.draw.borrow_mut().take();
    let games = app.games();
    app.spawn(async move { games.leave_draw_game().await }, |_, ()| {});
}

fn refresh_rooms(app: &Rc<ArcadeMenu>, ui: &Rc<DrawUi>) {
    let games = app.games();
    let ui = Rc::clone(ui);
    app.spawn(
        async move { games.refresh_draw_rooms().await },
        move |_, res| ui.state().set_error(res.err().unwrap_or_default().into()),
    );
}

/// Mirror the connection and the open rooms into the window.
pub fn on_snapshot(app: &Rc<ArcadeMenu>, snap: &ClientSnapshot) {
    let Some(ui) = app.model.draw.borrow().clone() else {
        return;
    };
    let previous_session = std::mem::replace(&mut ui.local.borrow_mut().own, snap.session_id);
    let connected = crate::view::is_connected(snap);
    let available = arcade::Game::Draw.available(snap);
    if !connected {
        ui.apply_state(None, None);
    }
    if previous_session != snap.session_id {
        ui.reset_word_lists();
        if connected && available {
            ui.refresh_word_lists(app);
        }
    }
    let ds = ui.state();
    ds.set_connected(connected);
    ds.set_offered(available);
    let rooms: Vec<DrawGameRow> = app
        .model
        .snap
        .borrow()
        .draw_rooms
        .iter()
        .map(room_row)
        .collect();
    ds.set_games(ModelRc::new(VecModel::from(rooms)));
    ui.show_channel(snap);
}

fn room_row(room: &DrawRoomSummary) -> DrawGameRow {
    let status = if room.in_progress {
        format!("round {}/{}", room.round, room.rounds)
    } else {
        "in the lobby".to_string()
    };
    DrawGameRow {
        room_id: i32::try_from(room.room_id).unwrap_or(0),
        name: room.name.as_str().into(),
        detail: format!(
            "hosted by {} · {}/{MAX_PLAYERS} players · {status}",
            room.host_name, room.player_count
        )
        .into(),
        full: usize::from(room.player_count) >= MAX_PLAYERS,
    }
}

impl Local {
    /// Our room's invite is already in the selected channel.
    pub(super) fn invite_sent(&self) -> bool {
        let room = self.state.as_ref().map(|s| s.room_id);
        room.zip(self.invite_channel)
            .is_some_and(|here| self.invite_sent_for == Some(here))
    }
}

impl DrawUi {
    /// Invites follow the channel selected in the main window.
    fn follow_channel(&self, app: &ArcadeMenu) {
        let selected = u16::try_from(app.store().get_selected_channel()).ok();
        if self.local.borrow().invite_channel == selected {
            return;
        }
        self.local.borrow_mut().invite_channel = selected;
        if let Some(snap) = app.snapshot() {
            self.show_channel(&snap);
        }
    }

    fn show_channel(&self, snap: &ClientSnapshot) {
        let l = self.local.borrow();
        let name = l
            .invite_channel
            .and_then(|id| snap.channels.iter().find(|c| c.id == id))
            .map(|c| c.name.as_str().into())
            .unwrap_or_default();
        let ds = self.state();
        ds.set_invite_channel(name);
        ds.set_invite_sent(l.invite_sent());
    }
}

/// Post a Join card for our room in the channel the button names.
fn invite(app: &Rc<ArcadeMenu>, ui: &Rc<DrawUi>) {
    let target = {
        let l = ui.local.borrow();
        l.state.as_ref().map(|s| s.room_id).zip(l.invite_channel)
    };
    let Some((room_id, channel)) = target else {
        return;
    };
    let body = crate::chat::invite_body(room_id);
    let ctrl = app.ctrl();
    let ui = Rc::clone(ui);
    app.spawn(
        async move { ctrl.send_chat_message(channel, body, None).await },
        move |_, res| match res {
            Ok(_) => {
                let mut l = ui.local.borrow_mut();
                l.invite_sent_for = Some((room_id, channel));
                ui.state().set_invite_sent(l.invite_sent());
            }
            Err(e) => ui
                .state()
                .set_error(format!("Could not post the invite: {e}").into()),
        },
    );
}
