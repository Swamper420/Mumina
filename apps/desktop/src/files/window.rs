//! Callbacks shared by the embedded and detached browser.
use super::{
    App, FilesState, FilesUi, FilesWindow, actions, attach, back, close, detach, player,
    preferences, transfers,
};
use slint::ComponentHandle;
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use std::rc::Rc;

/// Connect the callbacks of one window's copy of `FilesState`.
pub(super) fn wire(app: &Rc<App>, ui: &Rc<FilesUi>, fs: &FilesState<'_>) {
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
    on!(on_filters_changed, |ui, _app| {
        ui.changed();
    });
    on!(on_history, |ui, _app, dir| ui.history(dir));
    on!(on_preferences, |ui, _app| preferences::save(&ui));
    on!(on_copy_text, |_ui, app, text| app
        .ui
        .invoke_copy_to_clipboard(text));
    on!(on_choose, |ui, app, id, ctrl, shift| ui
        .choose(&app, &id, ctrl, shift));
    on!(on_select_all, |ui, _app| ui.select_all());
    on!(on_navigate, |ui, app, delta, shift| ui
        .navigate(&app, delta, shift));
    on!(on_save_selection, |ui, app| transfers::download(
        &app,
        &ui,
        &ui.selection()
    ));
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
    on!(on_columns_changed, |ui, app, n| {
        let _ = &app;
        let n = usize::try_from(n).unwrap_or(1).max(1);
        if ui.local.borrow().columns != n {
            ui.local.borrow_mut().columns = n;
            ui.render();
        }
    });
    on!(on_select, |ui, app, id| {
        ui.choose(&app, &id, false, false);
    });
    on!(on_viewport, |ui, app, start, count| ui
        .viewport(&app, start, count));
    on!(on_want_thumb, |ui, app, id| ui.want_thumb(&app, &id));
    on!(on_open, |ui, app, id| actions::open(&app, &ui, &id));
    on!(on_upload, |ui, app| transfers::pick_uploads(&app, &ui));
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
    on!(on_post, |ui, app| actions::post(&app, &ui));
    on!(on_publish, |ui, app| actions::publish(&app, &ui));
    on!(on_rename_start, |ui, app| {
        let _ = &app;
        actions::rename_start(&ui);
    });
    on!(on_rename_commit, |ui, app| actions::rename_commit(
        &app, &ui
    ));
    on!(on_remove_ask, |ui, app| {
        let _ = &app;
        actions::remove_ask(&ui);
    });
    on!(on_remove_confirm, |ui, app| actions::remove_confirm(
        &app, &ui
    ));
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
pub(super) fn wire_window(app: &Rc<App>, ui: &Rc<FilesUi>, own: &FilesWindow) {
    let w = Rc::downgrade(ui);
    let a = Rc::downgrade(app);
    own.window().on_winit_window_event(move |window, event| {
        if let (Some(ui), Some(app)) = (w.upgrade(), a.upgrade()) {
            let fs = ui.state();
            match event {
                WindowEvent::Focused(focused) => fs.set_focused(*focused),
                WindowEvent::Resized(_) => fs.set_maximized(window.is_maximized()),
                WindowEvent::DroppedFile(path) => {
                    transfers::queue_uploads(&app, &ui, vec![path.clone()]);
                }
                _ => {}
            }
        }
        EventResult::Propagate
    });
    let a = Rc::downgrade(app);
    own.window().on_close_requested(move || {
        if let Some(app) = a.upgrade() {
            close(&app);
        }
        slint::CloseRequestResponse::HideWindow
    });
}
