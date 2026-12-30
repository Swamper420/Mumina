//! Callbacks shared by the embedded and detached browser.
use super::{
    FilesPresenter, FilesState, FilesUi, FilesWindow, Place, actions, attach, back, close, detach,
    player, preferences, transfers,
};
use crate::pages;
use slint::ComponentHandle as _;
use std::rc::Rc;

/// Connect the callbacks of one window's copy of `FilesState`.
pub(super) fn wire(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, fs: &FilesState<'_>) {
    macro_rules! on {
        ($setter:ident, |$ui:ident, $app:ident $(, $arg:ident)*| $body:expr) => {{
            let w = Rc::downgrade(ui);
            let a = Rc::downgrade(app);
            fs.$setter(move |$($arg),*| {
                if let (Some($ui), Some($app)) = (w.upgrade(), a.upgrade()) {
                    $body;
                }
            });
        }};
    }
    on!(
        on_go,
        |ui, _app, key| if let Some(place) = Place::parse(&key) {
            ui.go(place);
        }
    );
    on!(on_go_up, |ui, app| ui
        .go_up(app.ui.global::<crate::Theme>().get_touch()));
    on!(on_fold, |ui, _app, key| ui.fold(&key));
    on!(on_history, |ui, _app, dir| ui.history(dir));
    on!(on_filters_changed, |ui, _app| ui.changed());
    on!(on_clear_filters, |ui, _app| ui.clear_filters());
    on!(on_preferences, |ui, _app| preferences::save(&ui));
    on!(on_choose, |ui, app, id, ctrl, shift| ui
        .choose(&app, &id, ctrl, shift));
    on!(on_select_all, |ui, _app| ui.select_all());
    on!(on_open, |ui, app, id| actions::open(&app, &ui, &id));
    on!(on_act, |ui, app, action| {
        let ids = ui.selection();
        actions::act(&app, &ui, action, ids);
    });
    on!(on_act_menu, |ui, app, action| {
        let ids = ui.menu_ids();
        actions::act(&app, &ui, action, ids);
    });
    on!(on_place_menu, |ui, _app, key| ui.menu_for(&key));
    on!(on_drag_begin, |ui, app, id| ui.drag_begin(&app, &id));
    on!(on_drag_drop, |ui, app| ui.drop_dragged(&app));
    on!(on_undo, |ui, app| ui.undo_move(&app));
    on!(on_prompt_accept, |ui, app| ui.prompt_accept(&app));
    on!(
        on_move_pick,
        |ui, _app, key| if let Some(place) = Place::parse(&key) {
            ui.move_pick(place);
        }
    );
    on!(on_move_fold, |ui, _app, key| ui.move_fold(&key));
    on!(on_move_accept, |ui, app| ui.move_accept(&app));
    on!(on_confirm_accept, |ui, app| ui.remove_accept(&app));
    {
        let w = Rc::downgrade(ui);
        fs.on_can_drop(move |key| w.upgrade().is_some_and(|ui| ui.can_drop(&key)));
    }
    on!(on_transfer_command, |ui, app, id, action| {
        transfers::command(&app, &ui, id, &action)
    });
    on!(on_sort_by_column, |ui, app, col| {
        let _ = &app;
        let fs = ui.state();
        let cur = fs.get_sort_index();
        let next = match col {
            // Name: A-Z (2) <-> Z-A (3)
            0 => {
                if cur == 2 {
                    3
                } else {
                    2
                }
            }
            // Size: Largest (4) <-> Smallest (5)
            1 => {
                if cur == 4 {
                    5
                } else {
                    4
                }
            }
            3 => {
                if cur == 6 {
                    7
                } else {
                    6
                }
            }
            4 => {
                if cur == 8 {
                    9
                } else {
                    8
                }
            }
            5 => {
                if cur == 10 {
                    11
                } else {
                    10
                }
            }
            // Date: Newest (0) <-> Oldest (1)
            _ => {
                if cur == 0 {
                    1
                } else {
                    0
                }
            }
        };
        fs.set_sort_index(next);
        ui.changed();
    });
    on!(on_viewport, |ui, app, start, count| ui
        .viewport(&app, start, count));
    on!(on_save_file, |ui, app, id| actions::save_by_id(
        &app, &ui, &id
    ));
    on!(on_go_to_message, |ui, app, id| actions::go_to_message(
        &app, &ui, &id
    ));
    on!(on_play_for_everyone, |ui, app, id| {
        actions::play_for_everyone(&app, &ui, &id)
    });
    on!(on_apply_speed_limits, |ui, app| {
        actions::apply_speed_limits(&app, &ui);
    });
    on!(on_viewer_close, |ui, app| {
        let _ = &app;
        player::close_image(&ui);
    });
    on!(on_viewer_step, |ui, app, delta| player::step_image(
        &app, &ui, delta
    ));
    on!(on_player_play_pause, |ui, app| player::play_pause(
        &app, &ui
    ));
    on!(on_player_seek, |ui, app, ms| player::seek(&app, &ui, ms));
    on!(on_player_seek_relative, |ui, app, delta| {
        player::seek_relative(&app, &ui, delta)
    });
    on!(on_player_set_volume, |ui, app, v| player::set_volume(
        &app, &ui, v
    ));
    on!(on_player_step, |ui, app, delta| player::step_media(
        &app, &ui, delta
    ));
    on!(on_player_close, |ui, app| player::close_media(&app, &ui));
    on!(on_refresh, |ui, app| actions::refresh(&app, &ui));
    on!(on_close_window, |ui, app| {
        let _ = &ui;
        close(&app);
    });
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

/// Native window events of the Files window once detached.
pub(super) fn wire_window(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, own: &FilesWindow) {
    let w1 = Rc::downgrade(ui);
    let w2 = Rc::downgrade(ui);
    let w3 = Rc::downgrade(ui);
    let a1 = Rc::downgrade(app);
    let a2 = Rc::downgrade(app);
    let w4 = Rc::downgrade(ui);
    let a3 = Rc::downgrade(app);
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
            if let Some(app) = a1.upgrade() {
                close(&app);
            }
        },
        move |path| {
            if let (Some(ui), Some(app)) = (w3.upgrade(), a2.upgrade()) {
                transfers::queue_uploads(&app, &ui, vec![path]);
            }
        },
        move |side| {
            if let (Some(ui), Some(app)) = (w4.upgrade(), a3.upgrade())
                && !pages::is_ptt(&app, side)
            {
                let fs = ui.state();
                match side {
                    pages::Side::Back => {
                        fs.invoke_step_back();
                    }
                    pages::Side::Forward => fs.invoke_step_forward(),
                }
            }
        },
    );
}
