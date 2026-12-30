//! The small dialogs: names, deleting, "Add to playlist", and songs that are already there.

use super::*;

impl MusicWin {
    pub(super) fn ask_new_playlist(&self, from_queue: bool) {
        self.local.borrow_mut().add_after_create.clear();
        let ms = self.state();
        ms.set_prompt_text("".into());
        ms.set_prompt(if from_queue {
            MusicPrompt::SaveQueue
        } else {
            MusicPrompt::NewPlaylist
        });
    }

    pub(super) fn prompt_accept(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        let name = ms.get_prompt_text().trim().to_string();
        if name.is_empty() {
            return;
        }
        let playlist_id = self.local.borrow().asked_about;
        let prompt = ms.get_prompt();
        ms.set_prompt(MusicPrompt::None);
        match prompt {
            MusicPrompt::None => {}
            MusicPrompt::AlbumArtist => {
                self.file_as(app, playlist_id, MusicPlaylistKind::Album, Some(name), None);
            }
            MusicPrompt::Rename => {
                // Albums are called "Artist - Title"; only the title is shown and edited.
                let name = match self.list(playlist_id) {
                    Some(p) if p.title() != p.name => {
                        import::album_name(p.artist.as_deref().unwrap_or_default(), &name)
                    }
                    _ => name,
                };
                let request = MusicRequest::RenamePlaylist { playlist_id, name };
                self.act(app, request, |ui, app| ui.load_playlists(app));
            }
            MusicPrompt::NewPlaylist | MusicPrompt::SaveQueue => {
                let request = MusicRequest::CreatePlaylist {
                    name: name.clone(),
                    from_queue: prompt == MusicPrompt::SaveQueue,
                    kind: MusicPlaylistKind::Playlist,
                    artist: None,
                };
                self.act(app, request, move |ui, app| {
                    ui.local.borrow_mut().created = Some(name);
                    ui.load_playlists(app);
                });
            }
        }
    }

    /// The playlist just made is in the list: fill it with the picker's songs, or open it.
    pub(super) fn use_created(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let (id, sources) = {
            let mut l = self.local.borrow_mut();
            let Some(name) = l.created.take() else {
                return;
            };
            let name = name.to_lowercase();
            let id = l
                .playlists
                .iter()
                .find(|p| p.name.to_lowercase() == name)
                .map(|p| p.id);
            (id, std::mem::take(&mut l.add_after_create))
        };
        let Some(id) = id else {
            return;
        };
        if sources.is_empty() {
            self.state().invoke_go(MusicTab::Playlists);
            self.open_playlist(app, rows::to_int(id));
        } else {
            self.add_to_playlist(app, id, sources);
        }
    }

    pub(super) fn confirm_accept(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        self.state().set_confirm_open(false);
        let playlist_id = self.local.borrow().asked_about;
        let request = MusicRequest::DeletePlaylist { playlist_id };
        self.act(app, request, |ui, app| ui.load_playlists(app));
    }

    // ---- "Add to playlist" ----

    pub(super) fn open_picker(&self, title: String, sources: Vec<MusicSource>) {
        self.local.borrow_mut().picker_sources = sources;
        let ms = self.state();
        ms.set_picker_song(title.into());
        ms.set_picker_open(true);
    }

    pub(super) fn pick_playlist(self: &Rc<Self>, app: &Rc<MusicPresenter>, id: i32) {
        self.state().set_picker_open(false);
        let sources = std::mem::take(&mut self.local.borrow_mut().picker_sources);
        if sources.is_empty() {
            return;
        }
        if id >= 0 {
            self.add_to_playlist(app, i64::from(id), sources);
        } else {
            self.ask_new_playlist(false);
            self.local.borrow_mut().add_after_create = sources;
        }
    }

    fn add_to_playlist(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        playlist_id: i64,
        sources: Vec<MusicSource>,
    ) {
        let request = MusicRequest::AddToPlaylist {
            playlist_id,
            sources,
            ask_duplicates: true,
        };
        self.act(app, request, |ui, app| ui.load_playlists(app));
    }

    // ---- Songs that are already there ----

    pub(super) fn ask_duplicates(
        &self,
        playlist: Option<i64>,
        duplicates: u32,
        total: u32,
        titles: &[String],
    ) {
        let place = match playlist.and_then(|id| self.list(id)) {
            Some(p) => format!("in “{}”", p.title()),
            None => "in the queue".to_string(),
        };
        let ms = self.state();
        ms.set_duplicates_text(duplicates_text(&place, duplicates, total, titles).into());
        ms.set_duplicates_titles(if total == 1 {
            SharedString::new()
        } else {
            duplicate_titles(duplicates, titles).into()
        });
        ms.set_duplicates_all(duplicates >= total);
        ms.set_duplicates_open(true);
    }

    pub(super) fn resolve_duplicates(self: &Rc<Self>, app: &Rc<MusicPresenter>, all: bool) {
        self.state().set_duplicates_open(false);
        let Some((ticket, after)) = self.local.borrow_mut().held.take() else {
            return;
        };
        let request = MusicRequest::ResolveDuplicates {
            ticket,
            choice: if all {
                MusicDuplicates::AddAll
            } else {
                MusicDuplicates::Skip
            },
        };
        self.try_act(app, request, after);
    }
}

fn duplicates_text(place: &str, duplicates: u32, total: u32, titles: &[String]) -> String {
    match (duplicates, total) {
        (_, 1) => match titles {
            [title, ..] => format!("“{title}” is already {place}."),
            [] => format!("This song is already {place}."),
        },
        (d, t) if d >= t => format!("All {t} songs are already {place}."),
        (1, t) => format!("1 of {t} songs is already {place}."),
        (d, t) => format!("{d} of {t} songs are already {place}."),
    }
}

fn duplicate_titles(duplicates: u32, titles: &[String]) -> String {
    const MOST: usize = 4;
    let shown = titles.len().min(MOST);
    let mut lines: Vec<String> = titles[..shown].iter().map(|t| format!("•  {t}")).collect();
    let left = duplicates as usize - shown.min(duplicates as usize);
    if left > 0 && shown > 0 {
        lines.push(format!("and {left} more"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicates_are_told_plainly() {
        let titles = ["A", "B", "C", "D", "E"].map(String::from);
        let text = |d, t| duplicates_text("in the queue", d, t, &titles);
        assert_eq!(text(12, 14), "12 of 14 songs are already in the queue.");
        assert_eq!(text(1, 14), "1 of 14 songs is already in the queue.");
        assert_eq!(text(14, 14), "All 14 songs are already in the queue.");
        assert_eq!(text(1, 1), "“A” is already in the queue.");
        let list = duplicate_titles(12, &titles);
        assert!(list.starts_with("•  A\n") && list.ends_with("•  D\nand 8 more"));
        assert_eq!(duplicate_titles(2, &titles[..2]), "•  A\n•  B");
    }
}
