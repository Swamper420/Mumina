//! Draw & Guess lifecycle: create / join a game, show it (a page of the main window, or the
//! `DrawWindow` once detached), leave, and post the chat invite once the server lists a game we
//! just created.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::{ClientSnapshot, DrawGameRequest};
use mumina_protocol::DrawOp;
use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};

use super::{DrawUi, Local, PALETTE, view};
use crate::app::App;
use crate::draw_input::{Input, OpQueue};
use crate::draw_surface::DrawingSurface;
use crate::pages::{self, Host};
use crate::{DrawGameRow, DrawState, DrawWindow};

/// Create or join the game of `channel` and show the window.
pub fn open_game(app: &Rc<App>, channel: u16) {
    let Some(snap) = app.snapshot() else { return };
    let already = snap.draw_game_channel_id == Some(channel);
    if already {
        show_window(app);
        return;
    }
    let existing = snap.draw_games.iter().any(|g| g.channel_id == channel);
    app.st.borrow_mut().pending_invite = (!existing).then_some(channel);
    let req = if existing {
        DrawGameRequest::Join {
            channel_id: channel,
        }
    } else {
        DrawGameRequest::Create {
            channel_id: channel,
        }
    };
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.draw_game_request(req).await },
        |app, res| match res {
            Ok(()) => show_window(app),
            Err(e) => {
                app.st.borrow_mut().pending_invite = None;
                app.error(format!("Draw & Guess: {e}"));
            }
        },
    );
}

/// Open the game browser or resume play without creating or joining a game.
pub(crate) fn show_window(app: &Rc<App>) {
    let existing = app.draw.borrow().clone();
    if let Some(ui) = existing {
        show(app, &ui);
        ui.resync(app);
        return;
    }
    let ticker = slint::Timer::default();
    let ui = Rc::new(DrawUi {
        host: Host::new(&app.ui),
        local: RefCell::new(Local {
            surface: DrawingSurface::new(),
            turn_id: 0,
            seq: 0,
            state: None,
            state_at: Instant::now(),
            phase_total_ms: 0,
            chat: Vec::new(),
            input: Input::default(),
            select: crate::draw_select::SelectTool::default(),
            float_image_for: None,
            sel_image_for: None,
            queue: OpQueue::default(),
            in_flight: false,
            flush_timer: None,
            paint_timer: None,
            own: app.session_id(),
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
    let tick_ctrl = app.ctrl();
    ui._ticker.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.tick(Some(&tick_ctrl));
            }
        },
    );
    {
        let ds = ui.host.main_state::<DrawState>();
        wire(app, &ui, &ds);
        super::word_lists::wire(app, &ui, &ds);
    }
    *app.draw.borrow_mut() = Some(Rc::clone(&ui));
    if let Some(snap) = app.snapshot() {
        on_snapshot(app, &snap);
    }
    show(app, &ui);
    ui.resync(app);
    ui.refresh_word_lists(app);
}

/// Bring the game up where it lives: its own window, or the main window's page.
fn show(app: &Rc<App>, ui: &DrawUi) {
    match ui.host.window() {
        Some(own) => pages::focus(own),
        None => pages::show(app, pages::DRAW),
    }
}

/// Leave the game page; the game goes on (Leave, or closing a detached game window, leaves it).
pub fn back(app: &Rc<App>) {
    pages::hide(app, pages::DRAW);
}

/// Move the game into its own window.
fn detach(app: &Rc<App>, ui: &Rc<DrawUi>) {
    // Android has a single window: views stay pages.
    if cfg!(target_os = "android") {
        return;
    }
    let (own, created) = match ui.host.own_or_create(DrawWindow::new) {
        Ok(own) => own,
        Err(e) => {
            ui.state()
                .set_error(format!("Cannot open the game window: {e}").into());
            return;
        }
    };
    if created {
        crate::sound::wire(app, &own.global::<crate::UiSound>());
        let ds = own.global::<DrawState>();
        wire(app, ui, &ds);
        super::word_lists::wire(app, ui, &ds);
        wire_window(app, ui, own);
    }
    pages::copy_draw_state(&ui.host.main_state(), &own.global::<DrawState>());
    ui.host.set_detached(true);
    pages::hide(app, pages::DRAW);
    pages::focus(own);
}

/// Put the detached game back into the main window.
fn attach(app: &Rc<App>, ui: &Rc<DrawUi>) {
    let Some(own) = ui.host.window() else {
        return;
    };
    pages::copy_draw_state(&own.global::<DrawState>(), &ui.host.main_state());
    let _ = own.hide();
    ui.host.set_detached(false);
    pages::show(app, pages::DRAW);
}

/// Connect the callbacks of one window's copy of `DrawState`.
fn wire(app: &Rc<App>, ui: &Rc<DrawUi>, ds: &DrawState<'_>) {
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
    on!(on_join, |ui, app, channel| ui.request(
        &app,
        DrawGameRequest::Join {
            channel_id: u16::try_from(channel).unwrap_or(0)
        }
    ));
    on!(on_invite, |ui, app| invite(&app, &ui));
    on!(on_return_lobby, |ui, app| ui
        .request(&app, DrawGameRequest::ReturnToLobby));
    on!(on_skip, |ui, app| ui
        .request(&app, DrawGameRequest::SkipTurn));
    on!(on_leave, |ui, app| leave(&app, &ui));
    on!(on_close_window, |ui, app| leave(&app, &ui));
    on!(on_send_guess, |ui, app| {
        let ds = ui.state();
        let text = ds.get_guess().trim().to_string();
        if !text.is_empty() {
            app.ctrl
                .play_cue_now(mumina_client_core::SoundCue::ChatSend);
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
                    crate::draw_input::Action::None
                }
            };
            if let crate::draw_input::Action::Emit(op) = action {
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
    on!(on_back, |ui, app| {
        let _ = &ui;
        back(&app);
    });
    on!(on_detach, |ui, app| detach(&app, &ui));
    on!(on_attach, |ui, app| attach(&app, &ui));
    on!(on_drag_window, |ui, app| {
        let _ = &app;
        if let Some(own) = ui.host.window() {
            crate::window::start_move(own);
        }
    });
    on!(on_start_resize, |ui, app, dir| {
        let _ = &app;
        if let Some(own) = ui.host.window() {
            crate::window::start_resize(own, dir);
        }
    });
    on!(on_minimize, |ui, app| {
        let _ = &app;
        if let Some(own) = ui.host.window() {
            crate::window::minimize(own);
        }
    });
    on!(on_toggle_maximize, |ui, app| {
        let _ = &app;
        if let Some(own) = ui.host.window() {
            let next = crate::window::toggle_maximize(own);
            ui.state().set_maximized(next);
        }
    });
}

/// Native window events of the game's own window.
fn wire_window(app: &Rc<App>, ui: &Rc<DrawUi>, own: &DrawWindow) {
    let w1 = Rc::downgrade(ui);
    let w2 = Rc::downgrade(ui);
    let w3 = Rc::downgrade(ui);
    let a = Rc::downgrade(app);
    crate::window::wire_detached_window(
        own,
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
                // Closing the game window leaves the game; the connection stays up.
                leave(&app, &ui);
            }
        },
        |_| {},
    );
}

fn leave(app: &Rc<App>, ui: &Rc<DrawUi>) {
    ui.close();
    pages::hide(app, pages::DRAW);
    app.draw.borrow_mut().take();
    let ctrl = app.ctrl();
    app.spawn(async move { ctrl.leave_draw_game().await }, |_, ()| {});
}

/// Mirror connection, open games and the game's channel into the window, and post the chat
/// invite for a game we just created once the server lists it.
pub fn on_snapshot(app: &Rc<App>, snap: &ClientSnapshot) {
    let channel_name = |id: u16| {
        snap.channels
            .iter()
            .find(|c| c.id == id)
            .map_or_else(|| format!("channel {id}"), |c| c.name.clone())
    };
    let ui = app.draw.borrow().clone();
    if let Some(ui) = &ui {
        let previous_session = std::mem::replace(&mut ui.local.borrow_mut().own, snap.session_id);
        let connected = crate::view::is_connected(snap);
        if !connected {
            ui.apply_state(None);
        }
        if previous_session != snap.session_id {
            ui.reset_word_lists();
            if connected {
                ui.refresh_word_lists(app);
            }
        }
        let ds = ui.state();
        ds.set_connected(connected);
        ds.set_subtitle(
            snap.draw_game_channel_id
                .map_or_else(
                    || "Draw & Guess".to_string(),
                    |id| format!("#{}", channel_name(id)),
                )
                .into(),
        );
        let games: Vec<DrawGameRow> = snap
            .draw_games
            .iter()
            .map(|g| DrawGameRow {
                channel_id: i32::from(g.channel_id),
                channel: channel_name(g.channel_id).into(),
                detail: format!(
                    "hosted by {} · {} player{} · {}",
                    g.host_nickname,
                    g.player_count,
                    if g.player_count == 1 { "" } else { "s" },
                    if g.in_progress {
                        format!("round {}/{}", g.round, g.rounds)
                    } else {
                        "in the lobby".to_string()
                    }
                )
                .into(),
            })
            .collect();
        ds.set_games(ModelRc::new(VecModel::from(games)));
    }
    let Some(channel) = app.st.borrow().pending_invite else {
        return;
    };
    if snap.draw_game_channel_id != Some(channel) {
        return;
    }
    let Some(game) = snap.draw_games.iter().find(|g| g.channel_id == channel) else {
        return;
    };
    app.st.borrow_mut().pending_invite = None;
    if game.host_nickname != snap.settings.nickname || game.player_count > 1 {
        return;
    }
    let body = crate::chat::invite_body(game.game_id);
    let game_id = game.game_id;
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.send_chat_message(channel, body, None).await },
        move |app, res| match res {
            Ok(_) => mark_invited(app, game_id),
            Err(e) => app.error(format!("Could not post the game invite: {e}")),
        },
    );
}

/// Post a Join card for the current game in its channel's chat.
fn invite(app: &Rc<App>, ui: &Rc<DrawUi>) {
    let Some((channel, game_id)) = ui
        .local
        .borrow()
        .state
        .as_ref()
        .map(|s| (s.channel_id, s.game_id))
    else {
        return;
    };
    let body = crate::chat::invite_body(game_id);
    let ctrl = app.ctrl();
    let me = Rc::clone(ui);
    app.spawn(
        async move { ctrl.send_chat_message(channel, body, None).await },
        move |app, res| match res {
            Ok(_) => mark_invited(app, game_id),
            Err(e) => me
                .state()
                .set_error(format!("Could not post the invite: {e}").into()),
        },
    );
}

fn mark_invited(app: &Rc<App>, game_id: u32) {
    if let Some(ui) = app.draw.borrow().clone() {
        ui.local.borrow_mut().invite_sent_for = Some(game_id);
        ui.render_state();
    }
}
