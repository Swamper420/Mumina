//! What a song's buttons and menu do, for one song or everything picked.

use super::super::download::Job;
use super::controls::enqueue_request;
use super::*;

impl MusicWin {
    /// Row `id`, or everything picked when it is one of those, in list order.
    pub(super) fn acted_on(&self, list: i32, id: i32) -> Vec<i32> {
        let l = self.local.borrow();
        if l.selection.contains(list, id) && l.selection.len() > 1 {
            l.selection.ordered(list, &self.ids(list))
        } else {
            vec![id]
        }
    }

    fn sources(&self, list: i32, ids: &[i32]) -> Vec<MusicSource> {
        let l = self.local.borrow();
        if list == LIST_QUEUE {
            return l
                .queue
                .entries(ids)
                .into_iter()
                .map(|entry_id| MusicSource::Queue { entry_id })
                .collect();
        }
        let playlist_id = l.items_of.map_or(-1, |(id, ..)| id);
        ids.iter()
            .filter_map(|&id| {
                let row = i64::from(id);
                Some(match list {
                    LIST_HISTORY => MusicSource::History { entry_id: row },
                    LIST_LIBRARY | LIST_FOUND => MusicSource::Library { track_id: row },
                    LIST_ITEMS => MusicSource::PlaylistItem {
                        playlist_id,
                        item_id: row,
                    },
                    LIST_ONLINE => MusicSource::Link {
                        url: l.online.songs.get(usize::try_from(id).ok()?)?.url.clone()?,
                    },
                    _ => return None,
                })
            })
            .collect()
    }

    pub(super) fn enqueue(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        sources: Vec<MusicSource>,
        placement: MusicPlacement,
        shuffle: bool,
    ) {
        if !sources.is_empty() {
            self.act(app, enqueue_request(sources, placement, shuffle), |_, _| {});
        }
    }

    pub(super) fn row_action(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        list: i32,
        id: i32,
        action: i32,
    ) {
        let ids = self.acted_on(list, id);
        self.run_action(app, list, &ids, id, action);
    }

    /// `row_action` on everything picked.
    pub(super) fn selection_action(self: &Rc<Self>, app: &Rc<MusicPresenter>, action: i32) {
        let Some(list) = self.local.borrow().selection.list() else {
            return;
        };
        let ids = self.local.borrow().selection.ordered(list, &self.ids(list));
        if let Some(first) = ids.first() {
            self.run_action(app, list, &ids, *first, action);
        }
    }

    /// `clicked` is the row to start with where only one can be.
    fn run_action(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        list: i32,
        ids: &[i32],
        clicked: i32,
        action: i32,
    ) {
        match (list, action) {
            (LIST_QUEUE, 0) => {
                let entry = self.local.borrow().queue.entry(clicked);
                if let Some(entry_id) = entry {
                    self.control(app, MusicRequest::PlayQueued { entry_id });
                }
            }
            (LIST_QUEUE, 1) => {
                let end = self.local.borrow().queue.len();
                self.move_queued(app, ids, end);
            }
            (LIST_QUEUE, 2) => {
                let next = self.local.borrow().queue.after_current();
                self.move_queued(app, ids, next);
            }
            (LIST_QUEUE, 3) => {
                let request = {
                    let l = self.local.borrow();
                    MusicRequest::RemoveQueued {
                        entry_ids: l.queue.entries(ids),
                        revision: l.queue.revision(),
                    }
                };
                self.clear_selection();
                self.act(app, request, |_, _| {});
            }
            (LIST_ITEMS, 3) => {
                let Some((playlist_id, ..)) = self.local.borrow().items_of else {
                    return;
                };
                self.clear_selection();
                let request = MusicRequest::RemoveFromPlaylist {
                    playlist_id,
                    item_ids: ids.iter().map(|id| i64::from(*id)).collect(),
                };
                self.act(app, request, |ui, app| ui.load_playlists(app));
            }
            (_, 0..=2) => {
                let placement = match action {
                    0 => MusicPlacement::Now,
                    2 => MusicPlacement::Next,
                    _ => MusicPlacement::End,
                };
                self.enqueue(app, self.sources(list, ids), placement, false);
            }
            (_, 6) => {
                let title = match ids {
                    [one] => self
                        .row_of(list, *one)
                        .map(|r| r.title.to_string())
                        .unwrap_or_default(),
                    many => format!("{} songs", many.len()),
                };
                self.open_picker(title, self.sources(list, ids));
            }
            (_, 7) => self.download_rows(app, list, ids),
            _ => {}
        }
    }

    /// Save the cached songs among rows `ids` of `list` to the Downloads folder.
    fn download_rows(&self, app: &Rc<MusicPresenter>, list: i32, ids: &[i32]) {
        let Some(bot) = self.bot() else {
            return;
        };
        let rows: Vec<MusicRow> = match ids {
            [one] => self.row_of(list, *one).into_iter().collect(),
            many => {
                let many: std::collections::HashSet<_> = many.iter().collect();
                self.model(list)
                    .iter()
                    .filter(|r| many.contains(&r.id))
                    .collect()
            }
        };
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
            self.show_status(
                &format!(
                    "Skipping {skipped} song{} the bot has not saved yet.",
                    if skipped == 1 { "" } else { "s" }
                ),
                false,
            );
        }
        download::enqueue(app, jobs);
    }

    pub(super) fn download_current(&self, app: &Rc<MusicPresenter>) {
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

    /// "Add to playlist" for the song playing now.
    pub(super) fn current_to_playlist(&self, app: &MusicPresenter) {
        let Some(music) = self.panel(app) else {
            return;
        };
        let entry = music
            .current_index
            .and_then(|i| music.queue_ids.get(usize::try_from(i).ok()?).copied());
        if let (Some(entry_id), Some(track)) = (entry, music.current) {
            self.open_picker(track.title, vec![MusicSource::Queue { entry_id }]);
        }
    }
}
