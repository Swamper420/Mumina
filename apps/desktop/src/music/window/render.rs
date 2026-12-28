//! Now Playing and Queue rendering + thumbnail hydration for `MusicWin`.

use super::*;

impl MusicWin {
    pub(super) fn render_now_playing(&self, app: &Rc<MusicPresenter>, music: &MusicPanel) {
        let ms = self.state();
        let bot = self.bot().unwrap_or_default();
        ms.set_status(rows::status_code(music.status));
        ms.set_repeat(match music.repeat {
            MusicRepeat::Off => 0,
            MusicRepeat::All => 1,
            MusicRepeat::One => 2,
        });
        ms.set_bot_notice(music.notice.clone().unwrap_or_default().into());
        let (cache, cache_tip) = rows::cache_text(
            music.library_count,
            music.library_bytes,
            music.library_limit_bytes,
        );
        ms.set_cache_text(cache.into());
        ms.set_cache_tip(cache_tip.into());
        if self.local.borrow().seen_volume != Some(music.volume_pct) {
            self.local.borrow_mut().seen_volume = Some(music.volume_pct);
            ms.set_volume(f32::from(music.volume_pct));
        }
        let current = music
            .current
            .as_ref()
            .filter(|_| music.status != MusicStatus::Stopped);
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
        let art = track
            .has_thumbnail
            .then(|| thumb(app, bot, &track.key, ART_PX))
            .flatten();
        ms.set_has_art(art.is_some());
        ms.set_art(art.unwrap_or_default());
    }

    pub(super) fn render_queue(self: &Rc<Self>, app: &Rc<MusicPresenter>, panel: &MusicPanel) {
        let Some(bot) = self.bot() else { return };
        let mut music = panel.clone();
        let revision = panel.queue_revision;
        let mut l = self.local.borrow_mut();
        if l.queue_revision != revision {
            l.queue_revision = revision;
            l.queue_loading = false;
            if l.queue_ids == panel.queue_ids {
                l.tracks.clear();
            }
            let live: std::collections::HashSet<_> = panel.queue_ids.iter().copied().collect();
            l.tracks.retain(|id, _| live.contains(id));
            l.queue_ids.clone_from(&panel.queue_ids);
        }
        l.tracks.extend(
            panel
                .queue_ids
                .iter()
                .copied()
                .zip(panel.queue.iter().cloned()),
        );
        music.queue = panel
            .queue_ids
            .iter()
            .map_while(|id| l.tracks.get(id).cloned())
            .collect();
        let offset = music.queue.len() as u32;
        let fetch = music.queue.len() < panel.queue_ids.len() && !l.queue_loading;
        if fetch {
            l.queue_loading = true;
        }
        drop(l);
        if fetch {
            let w = Rc::downgrade(self);
            super::super::send(
                app,
                bot,
                MusicRequest::QueuePage {
                    revision,
                    offset,
                    limit: mumina_protocol::MAX_PANEL_PAGE,
                },
                move |app, res| {
                    let Some(ui) = w.upgrade() else { return };
                    let mut l = ui.local.borrow_mut();
                    if l.bot != Some(bot) || l.queue_revision != revision {
                        return;
                    }
                    l.queue_loading = false;
                    if let Ok(BotPanelResponse::Music(MusicResponse::QueuePage {
                        revision: r,
                        offset: o,
                        tracks,
                    })) = res
                        && r == revision
                        && o == offset
                        && !tracks.is_empty()
                    {
                        let ids = l.queue_ids[offset as usize..].to_vec();
                        l.tracks.extend(ids.into_iter().zip(tracks));
                        drop(l);
                        render(app);
                    } else {
                        drop(l);
                        ui.show_error("Could not load queue page. Refreshing on the next update.");
                    }
                },
            );
        }
        let music = &music;
        let ms = self.state();
        let rows = self.prepare(app, LIST_QUEUE, rows::queue_rows(music));
        sync(&self.queue, rows);
        ms.set_queue_current(
            music
                .current_index
                .and_then(|i| i32::try_from(i).ok())
                .unwrap_or(-1),
        );
        let more = music.queue_total as usize - music.queue.len().min(music.queue_total as usize);
        let mut summary = match music.queue_total {
            0 => "The queue is empty.".to_string(),
            1 => "1 song in the queue".to_string(),
            n => format!("{n} songs in the queue"),
        };
        if more > 0 {
            summary.push_str(&format!(" (loading {more})"));
        }
        let left = music.remaining_ms.unwrap_or_default();
        if left > 0 {
            summary.push_str(&format!(" · {} left", rows::clock(left)));
        }
        ms.set_summary(summary.into());
    }

    /// Re-read history and library when the bot played or cached something new.
    pub(super) fn refresh_stale_lists(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        music: &MusicPanel,
    ) {
        let current = music.current.as_ref().map(|t| t.key.clone());
        let (history, library) = {
            let mut l = self.local.borrow_mut();
            let history = l.seen_current != current;
            let library = l.seen_library != music.library_count;
            l.seen_current = current;
            l.seen_library = music.library_count;
            if history {
                l.loaded[0] = false;
            }
            if library {
                l.loaded[1] = false;
            }
            (history, library)
        };
        let tab = self.state().get_tab();
        if (history && tab == TAB_HISTORY) || (library && tab == TAB_LIBRARY) {
            self.load_tab(app);
        } else if tab != TAB_QUEUE {
            self.load_tab_if_needed(app);
        }
    }

    /// Fill each row's cover from the cache, asking for the ones it lacks.
    pub(super) fn with_thumbs(
        &self,
        app: &Rc<MusicPresenter>,
        mut rows: Vec<MusicRow>,
    ) -> Vec<MusicRow> {
        let bot = self.bot().unwrap_or_default();
        for row in &mut rows {
            if row.art {
                let id = super::super::thumb_id(bot, ROW_PX, &row.key);
                if let Some(image) = app.model.local.borrow().thumbs.get(&id) {
                    row.thumb = image;
                    row.has_thumb = true;
                }
            }
        }
        rows
    }
}
