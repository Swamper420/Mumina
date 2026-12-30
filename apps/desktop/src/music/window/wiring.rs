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
            ui.set_bot(bot);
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
    on!(on_set_volume, |ui, app, pct, released| ui
        .set_volume(&app, pct, released));
    on!(on_add, |ui, app, placement| ui.add(&app, placement));
    on!(on_add_edited, |ui, app| ui.add_edited(&app));
    on!(on_close_search, |ui, app| {
        let _ = &app;
        ui.close_search();
    });
    on!(on_going_back, |ui, app, begins| ui.going_back(&app, begins));
    on!(on_go_forward, |ui, app| ui.go_forward(&app));
    on!(on_search_online, |ui, app, music| ui
        .search_online(&app, music));
    on!(on_online_action, |ui, app, index, action| ui
        .online_action(&app, index, action));
    on!(on_show_group, |ui, app, group| ui.show_group(&app, group));
    on!(on_show_found_queue, |ui, app| ui.show_found_queue(&app));
    on!(on_tab_changed, |ui, app| {
        ui.state().set_drag_active(false);
        ui.clear_selection();
        ui.show_grids(&app);
        ui.load_tab(&app);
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
    on!(on_drag_begin, |ui, app, list, id| {
        let _ = &app;
        ui.drag_begin(list, id);
    });
    on!(on_drag_drop, |ui, app, list, before| ui
        .drag_drop(&app, list, before));
    on!(on_viewport, |ui, app, list, first, last| ui
        .viewport(&app, list, first, last));
    on!(on_card_viewport, |ui, app, grid, first, last| {
        let at = |v: i32| usize::try_from(v).unwrap_or(0);
        if let Some(slot) = ui.local.borrow_mut().cards_on_screen.get_mut(at(grid)) {
            *slot = (at(first), at(last));
        }
        ui.fill_covers(&app);
    });
    on!(on_queue_query_changed, |ui, app| {
        ui.show_queue(&app);
        ui.load_queue_page(&app);
    });
    on!(on_open_song_menu, |ui, app, list, id, x, y| {
        let _ = &app;
        ui.open_song_menu(list, id, x, y);
    });
    on!(on_open_card_menu, |ui, app, card, x, y| {
        if card.kind == cards::ONLINE_ARTIST {
            // There is one thing to do with them.
            ui.open_online_artist(&app, card.id);
        } else {
            ui.open_card_menu(card, x, y);
        }
    });
    on!(on_current_to_playlist, |ui, app| ui
        .current_to_playlist(&app));
    on!(on_open_link, |ui, app, url| {
        let _ = &ui;
        app.open_link(&url);
    });
    on!(on_copy_link, |ui, app, url| {
        crate::clipboard::copy_text(&app, url);
        ui.show_status("Link copied.", false);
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
    on!(on_open_playlist, |ui, app, id| ui.open_playlist(&app, id));
    on!(on_open_artist, |ui, app, name| ui.open_artist(&app, &name));
    on!(on_cards_changed, |ui, app| ui.show_grids(&app));
    on!(on_playlist_item_query_changed, |ui, app| ui
        .show_items(&app));
    on!(on_playlist_action, |ui, app, id, action| ui
        .playlist_action(&app, id, action));
    on!(on_artist_action, |ui, app, name, how| ui
        .artist_action(&app, &name, how));
    on!(on_ask_new_playlist, |ui, app, from_queue| {
        let _ = &app;
        ui.ask_new_playlist(from_queue);
    });
    on!(on_resolve_duplicates, |ui, app, all| ui
        .resolve_duplicates(&app, all));
    on!(on_prompt_accept, |ui, app| ui.prompt_accept(&app));
    on!(on_confirm_accept, |ui, app| ui.confirm_accept(&app));
    on!(on_pick_playlist, |ui, app, id| ui.pick_playlist(&app, id));
    on!(on_artist_open_dialog, |ui, app, name| ui
        .artist_open_dialog(&app, &name));
    on!(on_artist_new_releases, |ui, app, name| ui
        .artist_new_releases(&app, &name));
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
            l.history.loaded = false;
            l.library.loaded = false;
        }
        app.model.local.borrow_mut().thumbs.retry();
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
    let w3 = Rc::downgrade(ui);
    let a = Rc::downgrade(app);
    let a2 = Rc::downgrade(app);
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
        move |side| {
            if let (Some(ui), Some(app)) = (w3.upgrade(), a2.upgrade())
                && !pages::is_ptt(&app, side)
            {
                let ms = ui.state();
                match side {
                    pages::Side::Back => {
                        ms.invoke_escape();
                    }
                    pages::Side::Forward => ms.invoke_go_forward(),
                }
            }
        },
    );
}
