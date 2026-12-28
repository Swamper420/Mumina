//! Row actions of the Music window: single songs, the multi-selection (Ctrl/Shift+click),
//! batches of requests sent in order, the "Add to playlist" picker and song downloads.

use std::collections::VecDeque;
use std::rc::Rc;

use mumina_protocol::{BotPanelResponse, MusicPlacement, MusicRequest, MusicSource};
use slint::{Model, VecModel};

use super::super::download::{self, Job};
use super::super::selection::RowRef;
use super::{
    LIST_HISTORY, LIST_ITEMS, LIST_LIBRARY, LIST_QUEUE, LIST_SEARCH, MusicWin, TAB_HISTORY,
    TAB_LIBRARY, TAB_PLAYLISTS, TAB_QUEUE,
};
use crate::MusicRow;
use crate::app::MusicPresenter;

/// What runs once a batch of requests is through.
type After = Option<Box<dyn FnOnce(&Rc<MusicWin>, &Rc<MusicPresenter>)>>;

impl MusicWin {
    /// The song row `id` of `list` points at, as a request source.
    pub(super) fn source_of(&self, list: i32, id: i32) -> Option<MusicSource> {
        Some(match list {
            LIST_QUEUE => MusicSource::Queue {
                entry_id: *self
                    .local
                    .borrow()
                    .queue_ids
                    .get(usize::try_from(id).ok()?)?,
            },
            LIST_HISTORY => MusicSource::History {
                entry_id: i64::from(id),
            },
            LIST_LIBRARY => MusicSource::Library {
                track_id: i64::from(id),
            },
            LIST_ITEMS => MusicSource::PlaylistItem {
                playlist_id: i64::from(self.state().get_playlist_id()),
                item_id: i64::from(id),
            },
            LIST_SEARCH => MusicSource::Link {
                url: self
                    .local
                    .borrow()
                    .search_results
                    .get(usize::try_from(id).ok()?)?
                    .url
                    .clone()?,
            },
            _ => return None,
        })
    }

    pub(super) fn row_action(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        list: i32,
        id: i32,
        action: i32,
    ) {
        // A button on a row of a multi-selection acts on all of it.
        let multi = {
            let l = self.local.borrow();
            l.selection.contains(list, id) && l.selection.len() > 1
        };
        // Moves and "play this queued song" stay on the clicked row.
        let single_only = matches!(action, 4 | 5) || (list == LIST_QUEUE && action == 0);
        if multi && !single_only {
            self.selection_action(app, action);
            return;
        }
        let Some(source) = self.source_of(list, id) else {
            return;
        };
        let index = u32::try_from(id).unwrap_or(0);
        let revision = self.local.borrow().queue_revision;
        let entry_id = match &source {
            MusicSource::Queue { entry_id } => *entry_id,
            _ => 0,
        };
        let request = match (list, action) {
            (LIST_QUEUE, 0) => MusicRequest::PlayQueued { entry_id },
            (LIST_QUEUE, 3) => MusicRequest::RemoveQueued {
                entry_ids: vec![entry_id],
                revision,
            },
            (LIST_QUEUE, 4) if index > 0 => MusicRequest::MoveQueued {
                entry_id,
                revision,
                to: index - 1,
            },
            (LIST_QUEUE, 5) => MusicRequest::MoveQueued {
                entry_id,
                revision,
                to: index + 1,
            },
            (LIST_ITEMS, 3) => MusicRequest::RemoveFromPlaylist {
                playlist_id: i64::from(self.state().get_playlist_id()),
                item_id: i64::from(id),
            },
            (_, 6) => {
                self.open_picker(app, vec![source]);
                return;
            }
            (_, 7) => {
                self.download_rows(app, list, &[id]);
                return;
            }
            (_, 0..=2) => MusicRequest::Enqueue {
                source,
                placement: match action {
                    0 => MusicPlacement::Now,
                    2 => MusicPlacement::Next,
                    _ => MusicPlacement::End,
                },
            },
            _ => return,
        };
        let playlist_edit = list == LIST_ITEMS && action == 3;
        self.act(app, request, move |ui, app| {
            if playlist_edit {
                ui.load_playlists(app);
            }
        });
    }

    /// Move a queued song from 0-based `from` to 0-based `to` (drag-and-drop reorder).
    pub(super) fn move_queued(self: &Rc<Self>, app: &Rc<MusicPresenter>, from: i32, to: i32) {
        let (Ok(from), Ok(to)) = (u32::try_from(from), u32::try_from(to)) else {
            return;
        };
        if from == to {
            return;
        }
        let Some(MusicSource::Queue { entry_id }) = self.source_of(LIST_QUEUE, from as i32) else {
            return;
        };
        let revision = self.local.borrow().queue_revision;
        self.act(
            app,
            MusicRequest::MoveQueued {
                entry_id,
                revision,
                to,
            },
            |_, _| {},
        );
    }

    /// Run `action` (as in `row-action`) on every picked row, in list order.
    pub(super) fn selection_action(self: &Rc<Self>, app: &Rc<MusicPresenter>, action: i32) {
        let (list, ids) = {
            let l = self.local.borrow();
            let Some(list) = l.selection.list() else {
                return;
            };
            (list, l.selection.ordered(list, &self.row_refs(list)))
        };
        if ids.is_empty() {
            return;
        }
        let sources: Vec<MusicSource> = ids
            .iter()
            .filter_map(|id| self.source_of(list, *id))
            .collect();
        let n = sources.len();
        let songs = if n == 1 {
            "1 song".to_string()
        } else {
            format!("{n} songs")
        };
        let enqueue = |source: MusicSource, placement| MusicRequest::Enqueue { source, placement };
        match (list, action) {
            (LIST_QUEUE, 0) => {
                let Some(MusicSource::Queue { entry_id }) = self.source_of(LIST_QUEUE, ids[0])
                else {
                    return;
                };
                self.act(app, MusicRequest::PlayQueued { entry_id }, |_, _| {});
            }
            (LIST_QUEUE, 1 | 2) => {}
            // The first plays now; the rest go right after it, in order.
            (_, 0) => {
                let mut requests: VecDeque<MusicRequest> = VecDeque::new();
                let mut rest = sources.into_iter();
                if let Some(first) = rest.next() {
                    requests.push_back(enqueue(first, MusicPlacement::Now));
                }
                for source in rest.rev() {
                    requests.push_back(enqueue(source, MusicPlacement::Next));
                }
                self.run_batch(app, requests, format!("Playing {songs}."), None);
            }
            (_, 1) => {
                let requests = sources
                    .into_iter()
                    .map(|s| enqueue(s, MusicPlacement::End))
                    .collect();
                self.run_batch(app, requests, format!("Added {songs} to the queue."), None);
            }
            // Each "next" lands right after the current song: send them last to first.
            (_, 2) => {
                let requests = sources
                    .into_iter()
                    .rev()
                    .map(|s| enqueue(s, MusicPlacement::Next))
                    .collect();
                self.run_batch(app, requests, format!("Added {songs} to play next."), None);
            }
            (LIST_QUEUE, 3) => {
                let l = self.local.borrow();
                let revision = l.queue_revision;
                let entry_ids = ids
                    .iter()
                    .filter_map(|id| l.queue_ids.get(*id as usize).copied())
                    .collect();
                drop(l);
                self.clear_selection();
                self.act(
                    app,
                    MusicRequest::RemoveQueued {
                        entry_ids,
                        revision,
                    },
                    |_, _| {},
                );
            }
            (LIST_ITEMS, 3) => {
                let playlist_id = i64::from(self.state().get_playlist_id());
                let requests = ids
                    .iter()
                    .map(|id| MusicRequest::RemoveFromPlaylist {
                        playlist_id,
                        item_id: i64::from(*id),
                    })
                    .collect();
                self.clear_selection();
                self.run_batch(
                    app,
                    requests,
                    format!("Removed {songs} from the playlist."),
                    Some(Box::new(|ui, app| ui.load_playlists(app))),
                );
            }
            (_, 6) => self.open_picker(app, sources),
            (_, 7) => self.download_rows(app, list, &ids),
            _ => {}
        }
    }

    /// Send `requests` one after another (the bot answers some concurrently, so order needs
    /// waiting); stop at the first failure. `message` sums up a batch of more than one.
    pub(super) fn run_batch(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        requests: VecDeque<MusicRequest>,
        message: String,
        after: After,
    ) {
        if requests.len() == 1 {
            let request = requests.into_iter().next().expect("one request");
            self.act(app, request, move |ui, app| {
                if let Some(after) = after {
                    after(ui, app);
                }
            });
            return;
        }
        self.batch_step(app, requests, message, after);
    }

    pub(super) fn batch_step(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        mut requests: VecDeque<MusicRequest>,
        message: String,
        after: After,
    ) {
        let (Some(bot), Some(request)) = (self.bot(), requests.pop_front()) else {
            self.show_status(&message);
            if let Some(after) = after {
                after(self, app);
            }
            return;
        };
        self.set_busy(1);
        let w = Rc::downgrade(self);
        super::super::send(app, bot, request, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            ui.set_busy(-1);
            let error = match res {
                Ok(BotPanelResponse::Failed { message }) => Some(message),
                Ok(_) => None,
                Err(e) => Some(e),
            };
            match error {
                Some(e) => {
                    ui.show_error(&e);
                    if let Some(after) = after {
                        after(&ui, app);
                    }
                }
                None => ui.batch_step(app, requests, message, after),
            }
        });
    }

    /// Save the cached songs among rows `ids` of `list` to the Downloads folder.
    pub(super) fn download_rows(self: &Rc<Self>, app: &Rc<MusicPresenter>, list: i32, ids: &[i32]) {
        let Some(bot) = self.bot() else {
            return;
        };
        let Some(model) = self.model(list) else {
            return;
        };
        let rows: Vec<MusicRow> = model.iter().filter(|r| ids.contains(&r.id)).collect();
        let jobs: Vec<Job> = rows
            .iter()
            .filter(|r| r.cached)
            .map(|r| Job {
                bot,
                key: r.key.to_string(),
                title: r.title.to_string(),
            })
            .collect();
        let skipped = rows.len() - jobs.len();
        if jobs.is_empty() {
            self.show_error(if rows.len() == 1 {
                "That song is not saved on the bot yet: it is saved the first time it plays."
            } else {
                "None of these songs is saved on the bot yet: songs are saved the first time they play."
            });
            return;
        }
        if skipped > 0 {
            self.show_status(&format!(
                "Skipping {skipped} song{} the bot has not saved yet.",
                if skipped == 1 { "" } else { "s" }
            ));
        }
        download::enqueue(app, jobs);
    }

    pub(super) fn download_current(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let (Some(bot), Some(music)) = (self.bot(), self.panel(app)) else {
            return;
        };
        match music.current.filter(|t| t.cached) {
            Some(track) => download::enqueue(
                app,
                vec![Job {
                    bot,
                    key: track.key,
                    title: track.title,
                }],
            ),
            None => self.show_error("The current song is not saved on the bot yet."),
        }
    }

    pub(super) fn model(&self, list: i32) -> Option<&Rc<VecModel<MusicRow>>> {
        match list {
            LIST_QUEUE => Some(&self.queue),
            LIST_HISTORY => Some(&self.history),
            LIST_LIBRARY => Some(&self.library),
            LIST_ITEMS => Some(&self.items),
            LIST_SEARCH => Some(&self.search_results),
            _ => None,
        }
    }

    /// The rows of `list` as shown, for the selection.
    pub(super) fn row_refs(&self, list: i32) -> Vec<RowRef> {
        self.model(list).map_or_else(Vec::new, |m| {
            m.iter().map(|r| (r.id, r.key.to_string())).collect()
        })
    }

    /// Covers from the cache and selection marks for fresh rows of `list` (picks whose row is
    /// gone are dropped).
    pub(super) fn prepare(
        &self,
        app: &Rc<MusicPresenter>,
        list: i32,
        rows: Vec<MusicRow>,
    ) -> Vec<MusicRow> {
        let mut rows = self.with_thumbs(app, rows);
        let refs: Vec<RowRef> = rows.iter().map(|r| (r.id, r.key.to_string())).collect();
        let count = {
            let mut l = self.local.borrow_mut();
            l.selection.retain_shown(list, &refs);
            for row in &mut rows {
                row.selected = l.selection.contains(list, row.id);
            }
            l.selection.len()
        };
        self.state()
            .set_selected_count(i32::try_from(count).unwrap_or(i32::MAX));
        rows
    }

    /// Put the selection's marks on every list's rows.
    pub(super) fn mark_selection(&self) {
        let count = {
            let l = &self.local.borrow().selection;
            for list in [
                LIST_QUEUE,
                LIST_HISTORY,
                LIST_LIBRARY,
                LIST_ITEMS,
                LIST_SEARCH,
            ] {
                let Some(model) = self.model(list) else {
                    continue;
                };
                for i in 0..model.row_count() {
                    if let Some(mut row) = model.row_data(i) {
                        let selected = l.contains(list, row.id);
                        if row.selected != selected {
                            row.selected = selected;
                            model.set_row_data(i, row);
                        }
                    }
                }
            }
            l.len()
        };
        self.state()
            .set_selected_count(i32::try_from(count).unwrap_or(i32::MAX));
    }

    pub(super) fn row_click(&self, list: i32, id: i32, ctrl: bool, shift: bool) {
        let refs = self.row_refs(list);
        self.local
            .borrow_mut()
            .selection
            .click(list, id, ctrl, shift, &refs);
        self.mark_selection();
    }

    pub(super) fn select_all(&self) {
        let list = if self.state().get_search_open() {
            LIST_SEARCH
        } else {
            match self.state().get_tab() {
                TAB_QUEUE => LIST_QUEUE,
                TAB_HISTORY => LIST_HISTORY,
                TAB_LIBRARY => LIST_LIBRARY,
                TAB_PLAYLISTS => LIST_ITEMS,
                _ => return,
            }
        };
        let refs = self.row_refs(list);
        self.local.borrow_mut().selection.select_all(list, &refs);
        self.mark_selection();
    }

    pub(super) fn clear_selection(&self) {
        self.local.borrow_mut().selection.clear();
        self.mark_selection();
    }

    pub(super) fn open_picker(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        sources: Vec<MusicSource>,
    ) {
        let title = match sources.as_slice() {
            [one] => self.song_title(app, one).unwrap_or_default(),
            many => format!("{} songs", many.len()),
        };
        self.local.borrow_mut().picker_sources = sources;
        let ms = self.state();
        ms.set_picker_song(title.into());
        ms.set_picker_open(true);
        if !self.local.borrow().loaded[2] {
            self.load_playlists(app);
        }
    }

    pub(super) fn song_title(&self, _app: &MusicPresenter, source: &MusicSource) -> Option<String> {
        let l = self.local.borrow();
        match source {
            MusicSource::Queue { entry_id } => l.tracks.get(entry_id).map(|t| t.title.clone()),
            MusicSource::History { entry_id } => l
                .history
                .iter()
                .find(|e| e.id == *entry_id)
                .map(|e| e.track.title.clone()),
            MusicSource::Library { track_id } => l
                .library
                .iter()
                .find(|e| e.id == *track_id)
                .map(|e| e.track.title.clone()),
            MusicSource::PlaylistItem { item_id, .. } => l
                .items
                .iter()
                .find(|i| i.id == *item_id)
                .map(|i| i.track.title.clone()),
            MusicSource::Link { url } => l
                .search_results
                .iter()
                .find(|t| t.url.as_deref() == Some(url.as_str()))
                .map(|t| t.title.clone()),
            _ => None,
        }
    }

    pub(super) fn pick_playlist(self: &Rc<Self>, app: &Rc<MusicPresenter>, id: i32) {
        let ms = self.state();
        ms.set_picker_open(false);
        let sources = std::mem::take(&mut self.local.borrow_mut().picker_sources);
        if sources.is_empty() {
            return;
        }
        if id < 0 {
            self.local.borrow_mut().add_after_create = sources;
            ms.set_prompt_text("".into());
            ms.set_prompt_kind(1);
            return;
        }
        self.add_to_playlist(app, i64::from(id), sources);
    }

    pub(super) fn add_to_playlist(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        playlist_id: i64,
        sources: Vec<MusicSource>,
    ) {
        let name = self
            .local
            .borrow()
            .playlists
            .iter()
            .find(|p| p.id == playlist_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "the playlist".into());
        let n = sources.len();
        let requests = sources
            .into_iter()
            .map(|source| MusicRequest::AddToPlaylist {
                playlist_id,
                source,
            })
            .collect();
        self.run_batch(
            app,
            requests,
            format!("Added {n} songs to \"{name}\"."),
            Some(Box::new(|ui, app| ui.load_playlists(app))),
        );
    }

    /// After "New playlist…" from the picker: add the songs to the playlist just made.
    pub(super) fn finish_add_after_create(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let sources = std::mem::take(&mut self.local.borrow_mut().add_after_create);
        if sources.is_empty() {
            return;
        }
        let wanted = self.state().get_prompt_text().trim().to_lowercase();
        let id = self
            .local
            .borrow()
            .playlists
            .iter()
            .find(|p| p.name.to_lowercase() == wanted)
            .map(|p| p.id);
        if let Some(playlist_id) = id {
            self.add_to_playlist(app, playlist_id, sources);
        }
    }
}
