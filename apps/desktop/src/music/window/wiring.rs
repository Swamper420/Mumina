//! Slint callback and native window event wiring for `MusicWin`.

use super::*;

pub(super) fn wire(app: &Rc<MusicPresenter>, ui: &Rc<MusicWin>, ms: &MusicState<'_>) {
    macro_rules! on {
        ($setter:ident, |$ui:ident, $app:ident $(, $arg:ident)*| $body:expr) => {{
            let w = Rc::downgrade(ui);
            let a = Rc::downgrade(app);
            ms.$setter(move |$($arg),*| {
                if let (Some($ui), Some($app)) = (w.upgrade(), a.upgrade()) {
                    $body;
                }
            });
        }};
    }
    on!(on_select_bot, |ui, app, index| {
        let bot = usize::try_from(index)
            .ok()
            .and_then(|i| ui.local.borrow().bots.get(i).copied());
        if bot.is_some() {
            ui.set_bot(&app, bot);
            render(&app);
            super::super::update_timer(&app);
        }
    });
    on!(on_transport, |ui, app, action| ui.transport(&app, action));
    on!(on_seek, |ui, app, v| ui.seek(&app, v));
    on!(on_seek_preview, |ui, app, v| {
        let _ = &app;
        ui.local.borrow_mut().seek_hold = Some(Instant::now());
        ui.state()
            .set_position_text(rows::clock(v.max(0.0) as u64).into());
    });
    on!(on_set_volume, |ui, app, pct| {
        let pct = u8::try_from(pct.clamp(0, 100)).unwrap_or(100);
        ui.act(&app, MusicRequest::SetVolume { pct }, |_, _| {});
    });
    on!(on_add, |ui, app, placement| ui.add(&app, placement));
    on!(on_add_edited, |ui, app| {
        let _ = &app;
        ui.add_edited();
    });
    on!(on_close_search, |ui, app| {
        let _ = &app;
        ui.close_search();
    });
    on!(on_tab_changed, |ui, app| {
        ui.close_search();
        ui.clear_selection();
        ui.load_tab_if_needed(&app);
    });
    on!(on_row_click, |ui, app, list, id, ctrl, shift| {
        let _ = &app;
        ui.row_click(list, id, ctrl, shift);
    });
    on!(on_selection_action, |ui, app, action| ui
        .selection_action(&app, action));
    on!(on_select_all, |ui, app| {
        let _ = &app;
        ui.select_all();
    });
    on!(on_clear_selection, |ui, app| {
        let _ = &app;
        ui.clear_selection();
    });
    on!(on_download_current, |ui, app| ui.download_current(&app));
    on!(on_cancel_download, |ui, app| {
        let _ = &ui;
        download::cancel(&app);
    });
    on!(on_row_action, |ui, app, list, id, action| ui
        .row_action(&app, list, id, action));
    on!(on_move_queued, |ui, app, from, to| ui
        .move_queued(&app, from, to));
    on!(on_open_link, |ui, app, url| {
        let _ = &ui;
        app.open_link(&url);
    });
    on!(on_copy_link, |ui, app, url| {
        app.ui.invoke_copy_to_clipboard(url);
        ui.show_status("Link copied.");
    });
    on!(on_want_thumb, |ui, app, key| {
        if let Some(bot) = ui.bot() {
            let _ = thumb(&app, bot, &key, ROW_PX);
        }
    });
    on!(on_load_more, |ui, app| match ui.state().get_tab() {
        TAB_HISTORY => ui.load_history(&app, true),
        TAB_LIBRARY => ui.load_library(&app, true),
        _ => {}
    });
    on!(on_library_changed, |ui, app| {
        let w = Rc::downgrade(&ui);
        let a = Rc::downgrade(&app);
        ui.search_timer
            .start(slint::TimerMode::SingleShot, SEARCH_DELAY, move || {
                if let (Some(ui), Some(app)) = (w.upgrade(), a.upgrade()) {
                    ui.load_library(&app, false);
                }
            });
    });
    on!(on_select_playlist, |ui, app, id| ui
        .select_playlist(&app, i64::from(id)));
    on!(on_playlist_query_changed, |ui, app| {
        let _ = &app;
        ui.apply_playlist_filter();
    });
    on!(on_playlist_item_query_changed, |ui, app| {
        ui.apply_playlist_items_filter(&app);
    });
    on!(on_playlist_action, |ui, app, action| ui
        .playlist_action(&app, action));
    on!(on_playlist_quick_action, |ui, app, id, action| ui
        .playlist_quick_action(&app, id, action));
    on!(on_prompt_accept, |ui, app| ui.prompt_accept(&app));
    on!(on_confirm_accept, |ui, app| ui.confirm_accept(&app));
    on!(on_pick_playlist, |ui, app, id| ui.pick_playlist(&app, id));
    on!(on_artist_open_dialog, |ui, app| {
        let _ = &app;
        ui.artist_open_dialog();
    });
    on!(on_artist_close, |ui, app| ui.artist_close(&app));
    on!(on_artist_search, |ui, app| ui.artist_search(&app));
    on!(on_artist_pick_channel, |ui, app, index| ui
        .artist_pick_channel(&app, index));
    on!(on_artist_back, |ui, app| {
        let _ = &app;
        ui.artist_back();
    });
    on!(on_artist_toggle_release, |ui, app, index| {
        let _ = &app;
        ui.artist_toggle_release(index);
    });
    on!(on_artist_select_all, |ui, app, checked| {
        let _ = &app;
        ui.artist_select_all(checked);
    });
    on!(on_artist_release_filter_changed, |ui, app| {
        ui.artist_apply_release_filter(&app);
    });
    on!(on_artist_import, |ui, app| ui.artist_import(&app));
    on!(on_artist_cancel_import, |ui, app| ui
        .artist_cancel_import(&app));
    on!(on_refresh, |ui, app| {
        {
            let mut l = ui.local.borrow_mut();
            l.loaded = [false; 3];
        }
        super::super::reload(&app);
        ui.load_tab(&app);
    });
    on!(on_close_window, |ui, app| {
        let _ = &ui;
        close(&app);
        super::super::update_timer(&app);
    });
    on!(on_back, |ui, app| {
        let _ = &ui;
        super::super::back(&app);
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

/// Native window events of the player's own window.
pub(super) fn wire_window(app: &Rc<MusicPresenter>, ui: &Rc<MusicWin>, own: &MusicWindow) {
    let w1 = Rc::downgrade(ui);
    let w2 = Rc::downgrade(ui);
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
            if let Some(app) = a.upgrade() {
                close(&app);
                super::super::update_timer(&app);
            }
        },
        |_| {},
    );
}
