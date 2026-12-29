//! The current song and the queue, from the bot's panel.

use super::*;

/// Queues up to this long are read to the end right away.
const READ_WHOLE: usize = 1000;

impl MusicWin {
    pub(super) fn render_now_playing(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        music: &MusicPanel,
    ) {
        let ms = self.state();
        ms.set_status(rows::status_code(music.status));
        ms.set_repeat(match music.repeat {
            MusicRepeat::Off => 0,
            MusicRepeat::All => 1,
            MusicRepeat::One => 2,
        });
        ms.set_bot_notice(music.notice.clone().unwrap_or_default().into());
        ms.set_bot_warning(music.warning.clone().unwrap_or_default().into());
        let (cache, cache_tip) = rows::cache_text(
            music.library_count,
            music.library_bytes,
            music.library_limit_bytes,
        );
        ms.set_cache_text(cache.into());
        ms.set_cache_tip(cache_tip.into());
        ms.set_undo_text(music.undo.clone().unwrap_or_default().into());
        ms.set_library_count(i32::try_from(music.library_count).unwrap_or(i32::MAX));
        ms.set_queue_total(i32::try_from(music.queue_total).unwrap_or(i32::MAX));
        self.show_volume(app, music.volume_pct);
        self.show_library_artist(app);
        // A stopped player keeps its place: Play starts with this song.
        let current = music.current.as_ref();
        ms.set_has_current(current.is_some());
        ms.set_current_cached(current.is_some_and(|t| t.cached));
        let Some(track) = current else {
            ms.set_title("".into());
            ms.set_artist("".into());
            ms.set_requested_by("".into());
            ms.set_url("".into());
            ms.set_has_art(false);
            ms.set_art(slint::Image::default());
            ms.set_duration_ms(0.0);
            ms.set_duration_text("".into());
            ms.set_position_ms(0.0);
            ms.set_position_text("".into());
            return;
        };
        ms.set_title(track.title.clone().into());
        ms.set_artist(track.artist.clone().unwrap_or_default().into());
        ms.set_requested_by(if track.requested_by.is_empty() {
            SharedString::new()
        } else {
            format!("Queued by {}", track.requested_by).into()
        });
        ms.set_url(track.url.clone().unwrap_or_default().into());
        let duration = track.duration_ms.unwrap_or(0);
        ms.set_duration_ms(duration as f32);
        ms.set_duration_text(if duration > 0 {
            rows::clock(duration).into()
        } else {
            SharedString::new()
        });
        // The next song's cover follows on its own; the last one's must not stay.
        let other = self.local.borrow().art_of.as_ref() != Some(&track.key);
        if other {
            self.local.borrow_mut().art_of = Some(track.key.clone());
            ms.set_has_art(false);
            ms.set_art(slint::Image::default());
        }
        self.fill_covers(app);
    }

    pub(super) fn render_queue(self: &Rc<Self>, app: &Rc<MusicPresenter>, music: &MusicPanel) {
        let changed = {
            let mut l = self.local.borrow_mut();
            l.queue.apply(music);
            l.queue.take_changed()
        };
        self.check_drag();
        if changed {
            self.show_queue(app);
            if self.state().get_search_open() {
                self.find_queued(app);
            }
        } else {
            self.show_queue_current();
        }
        let ms = self.state();
        ms.set_summary(rows::queue_summary(music.queue_total, music.remaining_ms).into());
        ms.set_position_in_queue(
            match music.current_index.filter(|_| music.queue_total > 0) {
                Some(i) if music.status == MusicStatus::Stopped => {
                    format!("Stopped · {} of {}", i + 1, music.queue_total)
                }
                Some(i) => format!("Song {} of {}", i + 1, music.queue_total),
                None => String::new(),
            }
            .into(),
        );
        self.load_queue_page(app);
    }

    /// Draw the queue through its filter.
    pub(super) fn show_queue(&self, app: &Rc<MusicPresenter>) {
        let query = self.state().get_queue_query().to_string();
        let rows: Vec<MusicRow> = {
            let mut l = self.local.borrow_mut();
            let rows = l.queue.matching(&query).map(|i| l.queue.row(i)).collect();
            l.queue_query = query;
            rows
        };
        self.show_rows(app, LIST_QUEUE, rows);
        self.show_queue_current();
    }

    /// The same songs, maybe another one of them playing.
    fn show_queue_current(&self) {
        let (at, filtered) = {
            let l = self.local.borrow();
            (l.queue.current_index(), !l.queue_query.trim().is_empty())
        };
        let ms = self.state();
        let number = at.map_or(0, |i| i32::try_from(i + 1).unwrap_or(0));
        let mark = |at: usize, current: bool| {
            if let Some(mut row) = self.queue.row_data(at)
                && row.current != current
            {
                row.current = current;
                self.queue.set_row_data(at, row);
            }
        };
        let row = if filtered {
            self.queue.iter().position(|r| r.number == number)
        } else {
            at
        };
        let before = usize::try_from(ms.get_queue_current()).ok();
        if let Some(before) = before.filter(|_| before != row) {
            mark(before, false);
        }
        if let Some(row) = row {
            mark(row, true);
        }
        ms.set_queue_current(row.map_or(-1, |i| i32::try_from(i).unwrap_or(-1)));
    }

    /// Read what the queue on screen lacks; all of it while something searches it.
    pub(super) fn load_queue_page(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let ms = self.state();
        let searched = ms.get_search_open() || !ms.get_queue_query().trim().is_empty();
        let request = {
            let mut l = self.local.borrow_mut();
            let (first, last) = l.on_screen[LIST_QUEUE as usize];
            let whole = searched || l.queue.len() <= READ_WHOLE;
            // Filtered rows are all there; their places say nothing about the queue.
            let (first, last) = if l.queue_query.trim().is_empty() {
                (first, last)
            } else {
                (0, 0)
            };
            l.queue.next_page(first, last, whole)
        };
        let Some(MusicRequest::QueuePage { revision, .. }) = request else {
            return;
        };
        let w = Rc::downgrade(self);
        super::super::send(app, bot, request.expect("a page"), move |app, res| {
            let Some(ui) = w.upgrade().filter(|ui| ui.bot() == Some(bot)) else {
                return;
            };
            let Ok(BotPanelResponse::Music(MusicResponse::QueuePage {
                revision,
                offset,
                tracks,
            })) = res
            else {
                // The next change of the queue asks again.
                ui.local.borrow_mut().queue.page_failed(revision);
                return;
            };
            let new = ui
                .local
                .borrow_mut()
                .queue
                .insert_page(revision, offset, tracks);
            if new.is_empty() {
                return;
            }
            ui.show_queue_page(app, new);
            ui.load_queue_page(app);
        });
    }

    fn show_queue_page(self: &Rc<Self>, app: &Rc<MusicPresenter>, new: std::ops::Range<usize>) {
        if self.state().get_search_open() {
            self.find_queued(app);
        }
        if !self.local.borrow().queue_query.trim().is_empty() {
            self.show_queue(app);
            return;
        }
        let mut rows: Vec<MusicRow> = {
            let l = self.local.borrow();
            new.clone().map(|i| l.queue.row(i)).collect()
        };
        self.mark(LIST_QUEUE, &mut rows);
        for (i, mut row) in new.zip(rows) {
            if let Some(old) = self.queue.row_data(i) {
                lists::keep_cover(&mut row, &old);
                if row != old {
                    self.queue.set_row_data(i, row);
                }
            }
        }
        self.fill_covers(app);
    }
}
