//! Transport, add-to-queue, seek and playlist CRUD controls for `MusicWin`.

use super::*;

impl MusicWin {
    pub(super) fn transport(self: &Rc<Self>, app: &Rc<MusicPresenter>, action: i32) {
        let Some(music) = self.panel(app) else {
            return;
        };
        let request = match action {
            0 if music.status == MusicStatus::Playing => MusicRequest::Pause,
            0 => MusicRequest::Resume,
            1 => MusicRequest::Stop,
            2 => MusicRequest::Next,
            3 => MusicRequest::Previous,
            4 => MusicRequest::Shuffle,
            5 => MusicRequest::SetRepeat(match music.repeat {
                MusicRepeat::Off => MusicRepeat::All,
                MusicRepeat::All => MusicRepeat::One,
                MusicRepeat::One => MusicRepeat::Off,
            }),
            6 => MusicRequest::ClearQueue {
                revision: music.queue_revision,
            },
            _ => return,
        };
        self.act(app, request, |_, _| {});
    }

    pub(super) fn add_edited(&self) {
        let ms = self.state();
        let text = ms.get_add_text();
        ms.set_add_is_link(looks_like_link(text.trim()));
    }

    pub(super) fn add(self: &Rc<Self>, app: &Rc<MusicPresenter>, placement: i32) {
        let ms = self.state();
        let text = ms.get_add_text().trim().to_string();
        if text.is_empty() {
            return;
        }
        if looks_like_link(&text) {
            self.act(
                app,
                MusicRequest::Enqueue {
                    source: MusicSource::Link { url: text },
                    placement: placement_of(placement),
                },
                |ui, _| {
                    let ms = ui.state();
                    ms.set_add_text("".into());
                    ms.set_add_is_link(false);
                },
            );
        } else {
            self.search_youtube(app, text);
        }
    }

    pub(super) fn search_youtube(self: &Rc<Self>, app: &Rc<MusicPresenter>, query: String) {
        let Some(bot) = self.bot() else {
            return;
        };
        let generation = self.next_gen(GEN_SEARCH);
        self.clear_selection();
        self.local.borrow_mut().search_results.clear();
        self.search_results.set_vec(Vec::new());
        let ms = self.state();
        ms.set_error("".into());
        ms.set_search_query(query.clone().into());
        ms.set_search_open(true);
        ms.set_search_loading(true);
        let w = Rc::downgrade(self);
        super::super::send(
            app,
            bot,
            MusicRequest::Search {
                query,
                limit: YOUTUBE_SEARCH_LIMIT,
            },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_SEARCH) != generation {
                    return;
                }
                ui.state().set_search_loading(false);
                match res {
                    Ok(BotPanelResponse::Music(MusicResponse::SearchResults { query, tracks })) => {
                        ui.state().set_search_query(query.into());
                        let rows = rows::search_rows(&tracks);
                        ui.local.borrow_mut().search_results = tracks;
                        sync(&ui.search_results, ui.prepare(app, LIST_SEARCH, rows));
                    }
                    Ok(BotPanelResponse::Failed { message }) => ui.show_error(&message),
                    Ok(_) => ui.show_error("The bot gave an unexpected answer."),
                    Err(e) => ui.show_error(&e),
                }
            },
        );
    }

    pub(super) fn close_search(&self) {
        let _ = self.next_gen(GEN_SEARCH);
        if self.local.borrow().selection.list() == Some(LIST_SEARCH) {
            self.clear_selection();
        }
        let ms = self.state();
        ms.set_search_open(false);
        ms.set_search_loading(false);
    }

    pub(super) fn playlist_action(self: &Rc<Self>, app: &Rc<MusicPresenter>, action: i32) {
        let ms = self.state();
        let id = i64::from(ms.get_playlist_id());
        match action {
            0 | 1 | 6 if id >= 0 => self.playlist_quick_action(app, id as i32, action),
            2 if id >= 0 => {
                ms.set_prompt_text(ms.get_playlist_title());
                ms.set_prompt_kind(3);
            }
            3 if id >= 0 => {
                ms.set_confirm_text(
                    format!(
                        "Delete the playlist \"{}\"? Its songs stay in the library.",
                        ms.get_playlist_title()
                    )
                    .into(),
                );
                ms.set_confirm_open(true);
            }
            4 | 5 => {
                self.local.borrow_mut().add_after_create.clear();
                ms.set_prompt_text("".into());
                ms.set_prompt_kind(if action == 4 { 1 } else { 2 });
            }
            _ => {}
        }
    }

    pub(super) fn playlist_quick_action(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        playlist_id: i32,
        action: i32,
    ) {
        let placement = match action {
            1 => MusicPlacement::Now,
            6 => MusicPlacement::Next,
            0 => MusicPlacement::End,
            _ => return,
        };
        if playlist_id < 0 {
            return;
        }
        self.act(
            app,
            MusicRequest::Enqueue {
                source: MusicSource::Playlist {
                    playlist_id: i64::from(playlist_id),
                },
                placement,
            },
            |_, _| {},
        );
    }

    pub(super) fn prompt_accept(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        let name = ms.get_prompt_text().trim().to_string();
        let kind = ms.get_prompt_kind();
        if name.is_empty() {
            return;
        }
        ms.set_prompt_kind(0);
        let request = match kind {
            1 | 2 => MusicRequest::CreatePlaylist {
                name,
                from_queue: kind == 2,
            },
            3 => MusicRequest::RenamePlaylist {
                playlist_id: i64::from(ms.get_playlist_id()),
                name,
            },
            _ => return,
        };
        if kind == 2 || kind == 1 {
            // A new playlist opens in the Playlists tab.
            ms.set_tab(TAB_PLAYLISTS);
            ms.set_playlist_id(-1);
        }
        let created = kind != 3;
        self.act(app, request, move |ui, app| {
            if created {
                ui.select_new_playlist_after_load(app);
            } else {
                ui.load_playlists(app);
            }
        });
    }

    /// Reload the playlists and open the one named in the prompt.
    pub(super) fn select_new_playlist_after_load(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let wanted = self.state().get_prompt_text().trim().to_lowercase();
        let w = Rc::downgrade(self);
        super::super::send(app, bot, MusicRequest::Playlists, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            if let Ok(BotPanelResponse::Music(MusicResponse::Playlists(lists))) = res
                && let Some(p) = lists.iter().find(|p| p.name.to_lowercase() == wanted)
            {
                ui.state()
                    .set_playlist_id(i32::try_from(p.id).unwrap_or(-1));
            }
            ui.load_playlists(app);
        });
    }

    pub(super) fn confirm_accept(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        ms.set_confirm_open(false);
        let id = i64::from(ms.get_playlist_id());
        if id < 0 {
            return;
        }
        self.act(
            app,
            MusicRequest::DeletePlaylist { playlist_id: id },
            |ui, app| {
                ui.state().set_playlist_id(-1);
                ui.load_playlists(app);
            },
        );
    }

    pub(super) fn seek(self: &Rc<Self>, app: &Rc<MusicPresenter>, position: f32) {
        self.local.borrow_mut().seek_hold = Some(Instant::now());
        let position_ms = position.max(0.0) as u64;
        self.state()
            .set_position_text(rows::clock(position_ms).into());
        self.act(app, MusicRequest::Seek { position_ms }, |ui, _| {
            // Follow the bot again once its new position has arrived.
            ui.local.borrow_mut().seek_hold = Some(Instant::now() - SEEK_HOLD / 2);
        });
    }
}
