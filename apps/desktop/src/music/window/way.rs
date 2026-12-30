//! The way back through the player's pages, so that Forward (the mouse button) can undo a Back.

use super::*;

/// What the player shows, as far as Back changes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    bot: Option<u16>,
    tab: MusicTab,
    playlist: i32,
    artist: String,
    now_open: bool,
    results: bool,
    group: i32,
    /// The search shown, or the one this page was opened from.
    query: String,
    /// The section shown before that search.
    from: Option<MusicTab>,
}

/// Where Back came from. Kept per server connection, also while the player is closed.
#[derive(Default)]
pub struct Way {
    /// Where a Back under way started.
    start: Option<Spot>,
    /// Where each Back ended and started, the last one last.
    ahead: Vec<(Spot, Spot)>,
}

impl Way {
    pub(super) fn back_begins(&mut self, here: Spot) {
        self.start = Some(here);
    }

    pub(super) fn back_ends(&mut self, here: Spot) {
        let Some(start) = self.start.take().filter(|start| *start != here) else {
            return;
        };
        // Something else was opened in between: there is no way ahead from there.
        if self.ahead.last().is_some_and(|(end, _)| *end != start) {
            self.ahead.clear();
        }
        self.ahead.push((here, start));
    }

    /// Where Forward leads from `here`. Nowhere once something else was opened.
    pub(super) fn forward(&mut self, here: &Spot) -> Option<Spot> {
        let (end, start) = self.ahead.pop()?;
        if end == *here {
            return Some(start);
        }
        self.ahead.clear();
        None
    }
}

impl MusicWin {
    fn spot(&self) -> Spot {
        let ms = self.state();
        let results = ms.get_search_open();
        let returns = !results && ms.get_search_return();
        Spot {
            bot: self.local.borrow().bot,
            tab: ms.get_tab(),
            playlist: ms.get_playlist_id(),
            artist: ms.get_artist_name().into(),
            now_open: ms.get_now_open(),
            results,
            group: if results { ms.get_search_group() } else { 0 },
            query: if results || returns {
                ms.get_add_text().into()
            } else {
                String::new()
            },
            from: returns.then(|| ms.get_search_from()),
        }
    }

    /// A Back is about to happen (`true`), or has.
    pub(super) fn going_back(&self, app: &MusicPresenter, begins: bool) {
        let here = self.spot();
        let way = &mut app.model.local.borrow_mut().way;
        if begins {
            way.back_begins(here);
        } else {
            way.back_ends(here);
        }
    }

    /// Undo the last Back.
    pub(super) fn go_forward(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        if self.state().invoke_has_dialog() {
            return;
        }
        let here = self.spot();
        let there = app.model.local.borrow_mut().way.forward(&here);
        if let Some(there) = there {
            self.go_to(app, &here, &there);
        }
    }

    fn go_to(self: &Rc<Self>, app: &Rc<MusicPresenter>, here: &Spot, there: &Spot) {
        let ms = self.state();
        if there.results {
            if !here.results || here.query != there.query {
                ms.set_add_text(there.query.as_str().into());
                self.add_edited(app);
            }
            match there.group {
                online::MUSIC | online::VIDEOS => self.return_online(app, there.group),
                group => self.show_group(app, group),
            }
        } else if (here.tab, here.playlist, &here.artist, here.results)
            != (there.tab, there.playlist, &there.artist, false)
        {
            ms.set_search_open(false);
            ms.set_search_return(there.from.is_some());
            if let Some(from) = there.from {
                ms.set_search_from(from);
            }
            ms.set_tab(there.tab);
            ms.set_playlist_id(-1);
            ms.set_artist_name("".into());
            ms.invoke_tab_changed();
            if !there.artist.is_empty() {
                self.open_artist(app, &there.artist);
            }
            // Does nothing for a playlist that was deleted meanwhile.
            if there.playlist >= 0 {
                self.open_playlist(app, there.playlist);
            }
        }
        ms.set_now_open(there.now_open);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(playlist: i32) -> Spot {
        Spot {
            bot: Some(1),
            tab: MusicTab::Playlists,
            playlist,
            artist: String::new(),
            now_open: false,
            results: false,
            group: 0,
            query: String::new(),
            from: None,
        }
    }

    #[test]
    fn forward_follows_the_steps_back_until_something_else_is_opened() {
        let mut way = Way::default();
        let back = |way: &mut Way, from, to| {
            way.back_begins(at(from));
            way.back_ends(at(to));
        };
        back(&mut way, 3, 2);
        back(&mut way, 2, 1);
        // Closing a dialog is no step.
        back(&mut way, 1, 1);
        assert_eq!(way.forward(&at(1)), Some(at(2)));
        assert_eq!(way.forward(&at(2)), Some(at(3)));
        assert_eq!(way.forward(&at(3)), None);

        back(&mut way, 3, 2);
        assert_eq!(way.forward(&at(7)), None);
        assert_eq!(way.forward(&at(2)), None);

        // Back from elsewhere starts over.
        back(&mut way, 3, 2);
        back(&mut way, 9, 8);
        assert_eq!(way.forward(&at(8)), Some(at(9)));
        assert_eq!(way.forward(&at(9)), None);
    }
}
