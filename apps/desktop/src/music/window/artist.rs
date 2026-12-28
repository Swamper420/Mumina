//! "Import artist releases" dialog logic: search YouTube channels, load `/releases`,
//! select albums/EPs/singles, and import them sequentially into saved playlists.

use std::collections::VecDeque;
use std::rc::Rc;

use mumina_protocol::{
    BotPanelResponse, MAX_PLAYLIST_NAME, MusicChannel, MusicRelease, MusicRequest, MusicResponse,
    MusicSource, clip_chars,
};
use slint::Model;

use super::{GEN_ARTIST, MusicWin, TAB_PLAYLISTS, looks_like_link, sync};
use crate::app::MusicPresenter;
use crate::{MusicChannelRow, MusicReleaseRow};

/// Max YouTube channels to show in the artist picker.
const ARTIST_CHANNEL_LIMIT: u8 = 8;
/// Only import full albums (strictly more than 4 songs).
const MIN_ALBUM_TRACKS: u32 = 5;

fn is_album_release(r: &MusicRelease) -> bool {
    r.track_count.is_some_and(|n| n >= MIN_ALBUM_TRACKS)
}

#[derive(Default)]
pub(super) struct ArtistImportState {
    pub(super) channels: Vec<MusicChannel>,
    pub(super) channel_name: String,
    pub(super) releases: Vec<MusicRelease>,
    pub(super) checked: Vec<bool>,
}

struct ImportRun {
    generation: u64,
    bot: u16,
    artist_name: String,
    combine_playlist_id: Option<i64>,
    combine_name: Option<String>,
    remaining: VecDeque<MusicRelease>,
    total: usize,
    done: usize,
    imported: usize,
    skipped: usize,
    failed: usize,
    last_error: Option<String>,
}

impl MusicWin {
    pub(super) fn artist_open_dialog(&self) {
        let _ = self.next_gen(GEN_ARTIST);
        self.local.borrow_mut().artist = ArtistImportState::default();
        self.artist_channels.set_vec(Vec::new());
        self.artist_releases.set_vec(Vec::new());
        let ms = self.state();
        ms.set_artist_step(0);
        ms.set_artist_query("".into());
        ms.set_artist_loading(false);
        ms.set_artist_searched(false);
        ms.set_artist_error("".into());
        ms.set_artist_channel_name("".into());
        ms.set_artist_hidden_count(0);
        ms.set_artist_release_query("".into());
        ms.set_artist_selected_count(0);
        ms.set_artist_combine(false);
        ms.set_artist_combine_name("".into());
        ms.set_artist_importing(false);
        ms.set_artist_import_progress(0.0);
        ms.set_artist_import_text("".into());
        ms.set_artist_open(true);
    }

    pub(super) fn artist_close(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let was_importing = self.state().get_artist_importing();
        let _ = self.next_gen(GEN_ARTIST);
        let ms = self.state();
        ms.set_artist_open(false);
        ms.set_artist_loading(false);
        ms.set_artist_importing(false);
        if was_importing {
            self.load_playlists(app);
            self.show_status("Artist import cancelled.");
        }
    }

    pub(super) fn artist_back(&self) {
        if self.state().get_artist_importing() {
            return;
        }
        let _ = self.next_gen(GEN_ARTIST);
        let ms = self.state();
        ms.set_artist_step(0);
        ms.set_artist_loading(false);
        ms.set_artist_error("".into());
    }

    pub(super) fn artist_search(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let query = self.state().get_artist_query().trim().to_string();
        if query.is_empty() {
            return;
        }
        // Pasting a direct YouTube channel URL jumps straight to its releases.
        if looks_like_link(&query) {
            self.load_channel_releases(app, query, None);
            return;
        }
        let generation = self.next_gen(GEN_ARTIST);
        self.local.borrow_mut().artist.channels.clear();
        self.artist_channels.set_vec(Vec::new());
        let ms = self.state();
        ms.set_artist_error("".into());
        ms.set_artist_loading(true);
        ms.set_artist_searched(true);
        let w = Rc::downgrade(self);
        super::super::send(
            app,
            bot,
            MusicRequest::SearchChannels {
                query,
                limit: ARTIST_CHANNEL_LIMIT,
            },
            move |_app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_ARTIST) != generation {
                    return;
                }
                ui.state().set_artist_loading(false);
                match res {
                    Ok(BotPanelResponse::Music(MusicResponse::Channels { channels, .. })) => {
                        let rows: Vec<MusicChannelRow> = channels
                            .iter()
                            .enumerate()
                            .map(|(i, c)| MusicChannelRow {
                                index: i32::try_from(i).unwrap_or(i32::MAX),
                                name: c.name.clone().into(),
                                detail: format_channel_detail(c).into(),
                                url: c.url.clone().into(),
                            })
                            .collect();
                        ui.local.borrow_mut().artist.channels = channels;
                        sync(&ui.artist_channels, rows);
                    }
                    Ok(BotPanelResponse::Failed { message }) => {
                        ui.state().set_artist_error(message.into());
                    }
                    Ok(_) => {
                        ui.state()
                            .set_artist_error("The bot gave an unexpected answer.".into());
                    }
                    Err(e) => ui.state().set_artist_error(e.into()),
                }
            },
        );
    }

    pub(super) fn artist_pick_channel(self: &Rc<Self>, app: &Rc<MusicPresenter>, index: i32) {
        let picked = usize::try_from(index)
            .ok()
            .and_then(|i| self.local.borrow().artist.channels.get(i).cloned());
        let Some(channel) = picked else {
            return;
        };
        self.load_channel_releases(app, channel.url, Some(channel.name));
    }

    fn load_channel_releases(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        channel_url: String,
        known_name: Option<String>,
    ) {
        let Some(bot) = self.bot() else {
            return;
        };
        let generation = self.next_gen(GEN_ARTIST);
        {
            let mut l = self.local.borrow_mut();
            l.artist.releases.clear();
            l.artist.checked.clear();
            l.artist.channel_name = known_name.clone().unwrap_or_default();
        }
        self.artist_releases.set_vec(Vec::new());
        let ms = self.state();
        ms.set_artist_step(1);
        ms.set_artist_error("".into());
        ms.set_artist_loading(true);
        ms.set_artist_hidden_count(0);
        ms.set_artist_release_query("".into());
        ms.set_artist_selected_count(0);
        ms.set_artist_channel_name(known_name.as_deref().unwrap_or("channel").into());
        let w = Rc::downgrade(self);
        super::super::send(
            app,
            bot,
            MusicRequest::ChannelReleases { channel_url },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_ARTIST) != generation {
                    return;
                }
                ui.state().set_artist_loading(false);
                match res {
                    Ok(BotPanelResponse::Music(MusicResponse::ChannelReleases {
                        channel_name,
                        mut releases,
                    })) => {
                        let display_name = if !channel_name.is_empty() {
                            channel_name
                        } else {
                            known_name.unwrap_or_else(|| "Artist".to_string())
                        };
                        let total_before = releases.len();
                        releases.retain(is_album_release);
                        let hidden_count =
                            i32::try_from(total_before - releases.len()).unwrap_or(i32::MAX);
                        let count = i32::try_from(releases.len()).unwrap_or(i32::MAX);
                        {
                            let mut l = ui.local.borrow_mut();
                            l.artist.channel_name = display_name.clone();
                            l.artist.checked = vec![true; releases.len()];
                            l.artist.releases = releases;
                        }
                        let ms = ui.state();
                        ms.set_artist_channel_name(display_name.clone().into());
                        ms.set_artist_combine_name(
                            clip_chars(&display_name, MAX_PLAYLIST_NAME).into(),
                        );
                        ms.set_artist_hidden_count(hidden_count);
                        ms.set_artist_selected_count(count);
                        ui.artist_apply_release_filter(app);
                    }
                    Ok(BotPanelResponse::Failed { message }) => {
                        ui.state().set_artist_error(message.into());
                    }
                    Ok(_) => {
                        ui.state()
                            .set_artist_error("The bot gave an unexpected answer.".into());
                    }
                    Err(e) => ui.state().set_artist_error(e.into()),
                }
            },
        );
    }

    pub(super) fn artist_apply_release_filter(&self, app: &Rc<MusicPresenter>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let query = self
            .state()
            .get_artist_release_query()
            .trim()
            .to_lowercase();
        let rows: Vec<MusicReleaseRow> = {
            let l = self.local.borrow();
            let thumbs = app.model.local.borrow();
            l.artist
                .releases
                .iter()
                .enumerate()
                .filter(|(_, r)| query.is_empty() || r.title.to_lowercase().contains(&query))
                .map(|(i, r)| {
                    let thumb = if r.has_thumbnail {
                        let id = super::super::thumb_id(bot, super::ROW_PX, &r.url);
                        thumbs.thumbs.get(&id)
                    } else {
                        None
                    };
                    MusicReleaseRow {
                        index: i32::try_from(i).unwrap_or(i32::MAX),
                        title: r.title.clone().into(),
                        detail: format_track_count(r.track_count).into(),
                        url: r.url.clone().into(),
                        has_thumb: thumb.is_some(),
                        thumb: thumb.unwrap_or_default(),
                        art: r.has_thumbnail,
                        checked: l.artist.checked.get(i).copied().unwrap_or(false),
                    }
                })
                .collect()
        };
        sync(&self.artist_releases, rows);
    }

    pub(super) fn artist_toggle_release(&self, index: i32) {
        if self.state().get_artist_importing() {
            return;
        }
        let Ok(idx) = usize::try_from(index) else {
            return;
        };
        let (new_val, count) = {
            let mut l = self.local.borrow_mut();
            let Some(slot) = l.artist.checked.get_mut(idx) else {
                return;
            };
            *slot = !*slot;
            let new_val = *slot;
            let count = l.artist.checked.iter().filter(|c| **c).count();
            (new_val, count)
        };
        for row_i in 0..self.artist_releases.row_count() {
            if let Some(mut row) = self.artist_releases.row_data(row_i)
                && row.index == index
            {
                row.checked = new_val;
                self.artist_releases.set_row_data(row_i, row);
                break;
            }
        }
        self.state()
            .set_artist_selected_count(i32::try_from(count).unwrap_or(i32::MAX));
    }

    pub(super) fn artist_select_all(&self, checked: bool) {
        if self.state().get_artist_importing() {
            return;
        }
        let visible_indices: Vec<usize> = (0..self.artist_releases.row_count())
            .filter_map(|i| self.artist_releases.row_data(i))
            .filter_map(|r| usize::try_from(r.index).ok())
            .collect();
        let count = {
            let mut l = self.local.borrow_mut();
            for idx in visible_indices {
                if let Some(slot) = l.artist.checked.get_mut(idx) {
                    *slot = checked;
                }
            }
            l.artist.checked.iter().filter(|c| **c).count()
        };
        for i in 0..self.artist_releases.row_count() {
            if let Some(mut row) = self.artist_releases.row_data(i) {
                row.checked = checked;
                self.artist_releases.set_row_data(i, row);
            }
        }
        self.state()
            .set_artist_selected_count(i32::try_from(count).unwrap_or(i32::MAX));
    }

    pub(super) fn artist_cancel_import(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        if !self.state().get_artist_importing() {
            return;
        }
        let _ = self.next_gen(GEN_ARTIST);
        let ms = self.state();
        ms.set_artist_importing(false);
        ms.set_artist_import_text("".into());
        self.load_playlists(app);
        self.show_status("Artist import cancelled.");
    }

    pub(super) fn artist_import(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let (artist_name, selected): (String, VecDeque<MusicRelease>) = {
            let l = self.local.borrow();
            let list = l
                .artist
                .releases
                .iter()
                .zip(l.artist.checked.iter())
                .filter(|(_, c)| **c)
                .map(|(r, _)| r.clone())
                .collect();
            (l.artist.channel_name.clone(), list)
        };
        if selected.is_empty() {
            return;
        }
        let ms = self.state();
        let combine = ms.get_artist_combine();
        let combine_name = ms.get_artist_combine_name().trim().to_string();
        if combine && combine_name.is_empty() {
            ms.set_artist_error("Enter a name for the combined playlist.".into());
            return;
        }
        let generation = self.next_gen(GEN_ARTIST);
        let total = selected.len();
        ms.set_artist_error("".into());
        ms.set_artist_importing(true);
        ms.set_artist_import_progress(0.0);
        let run = ImportRun {
            generation,
            bot,
            artist_name,
            combine_playlist_id: None,
            combine_name: combine.then_some(combine_name.clone()),
            remaining: selected,
            total,
            done: 0,
            imported: 0,
            skipped: 0,
            failed: 0,
            last_error: None,
        };
        if combine {
            ms.set_artist_import_text(format!("Creating playlist \"{combine_name}\"…").into());
            self.start_combined_import(app, run, combine_name);
        } else {
            self.import_next_release(app, run);
        }
    }

    fn start_combined_import(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        run: ImportRun,
        name: String,
    ) {
        let bot = run.bot;
        let generation = run.generation;
        let wanted = name.to_lowercase();
        let w = Rc::downgrade(self);
        super::super::send(
            app,
            bot,
            MusicRequest::CreatePlaylist {
                name,
                from_queue: false,
            },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_ARTIST) != generation {
                    return;
                }
                match res {
                    Ok(BotPanelResponse::Done { .. }) => {
                        ui.find_combined_playlist_and_import(app, run, wanted);
                    }
                    Ok(BotPanelResponse::Failed { message }) => {
                        ui.state().set_artist_importing(false);
                        ui.state().set_artist_error(message.into());
                    }
                    Ok(_) => {
                        ui.state().set_artist_importing(false);
                        ui.state()
                            .set_artist_error("The bot gave an unexpected answer.".into());
                    }
                    Err(e) => {
                        ui.state().set_artist_importing(false);
                        ui.state().set_artist_error(e.into());
                    }
                }
            },
        );
    }

    fn find_combined_playlist_and_import(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        mut run: ImportRun,
        wanted: String,
    ) {
        let bot = run.bot;
        let generation = run.generation;
        let w = Rc::downgrade(self);
        super::super::send(app, bot, MusicRequest::Playlists, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            if ui.current_gen(GEN_ARTIST) != generation {
                return;
            }
            if let Ok(BotPanelResponse::Music(MusicResponse::Playlists(lists))) = res
                && let Some(p) = lists.iter().find(|p| p.name.to_lowercase() == wanted)
            {
                run.combine_playlist_id = Some(p.id);
                ui.import_next_release(app, run);
                return;
            }
            ui.state().set_artist_importing(false);
            ui.state()
                .set_artist_error("Could not find the newly created playlist.".into());
        });
    }

    fn import_next_release(self: &Rc<Self>, app: &Rc<MusicPresenter>, mut run: ImportRun) {
        let Some(release) = run.remaining.pop_front() else {
            self.finish_artist_import(app, run);
            return;
        };
        let step_num = run.done + 1;
        let progress = run.done as f32 / run.total.max(1) as f32;
        let ms = self.state();
        ms.set_artist_import_progress(progress);
        ms.set_artist_import_text(
            format!("Importing {step_num} of {}: {}…", run.total, release.title).into(),
        );

        let request = match run.combine_playlist_id {
            Some(playlist_id) => MusicRequest::AddToPlaylist {
                playlist_id,
                source: MusicSource::Link { url: release.url },
            },
            None => MusicRequest::CreatePlaylistFromLink {
                name: release_playlist_name(&run.artist_name, &release.title),
                url: release.url,
            },
        };
        let bot = run.bot;
        let generation = run.generation;
        let w = Rc::downgrade(self);
        super::super::send(app, bot, request, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            if ui.current_gen(GEN_ARTIST) != generation {
                return;
            }
            run.done += 1;
            match res {
                Ok(BotPanelResponse::Done { .. }) => run.imported += 1,
                Ok(BotPanelResponse::Failed { message })
                    if message.to_ascii_lowercase().contains("already exists") =>
                {
                    run.skipped += 1;
                }
                Ok(BotPanelResponse::Failed { message }) => {
                    run.failed += 1;
                    run.last_error = Some(message);
                }
                Ok(_) => run.failed += 1,
                Err(e) => {
                    run.failed += 1;
                    run.last_error = Some(e);
                }
            }
            ui.import_next_release(app, run);
        });
    }

    fn finish_artist_import(self: &Rc<Self>, app: &Rc<MusicPresenter>, run: ImportRun) {
        let ms = self.state();
        ms.set_artist_importing(false);
        ms.set_artist_import_progress(1.0);
        if run.imported == 0 && run.failed > 0 {
            let msg = run
                .last_error
                .unwrap_or_else(|| "Could not import any releases.".to_string());
            ms.set_artist_error(msg.into());
            return;
        }
        ms.set_artist_open(false);
        ms.set_tab(TAB_PLAYLISTS);
        self.load_playlists(app);

        let summary = if let Some(name) = run.combine_name {
            if run.failed > 0 {
                format!(
                    "Imported {} of {} releases into \"{name}\" ({} failed).",
                    run.imported, run.total, run.failed
                )
            } else {
                format!(
                    "Imported {} release{} into \"{name}\".",
                    run.imported,
                    if run.imported == 1 { "" } else { "s" }
                )
            }
        } else {
            let mut parts = vec![format!(
                "Imported {} playlist{}",
                run.imported,
                if run.imported == 1 { "" } else { "s" }
            )];
            if run.skipped > 0 {
                parts.push(format!("{} already existed", run.skipped));
            }
            if run.failed > 0 {
                parts.push(format!("{} failed", run.failed));
            }
            format!("{}.", parts.join(", "))
        };
        self.show_status(&summary);
    }
}

fn format_subscribers(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M subscribers", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K subscribers", n as f64 / 1_000.0)
    } else {
        format!("{n} subscribers")
    }
}

fn format_channel_detail(c: &MusicChannel) -> String {
    match (c.subscribers, c.description.as_deref()) {
        (Some(n), Some(desc)) if !desc.is_empty() => format!("{} · {desc}", format_subscribers(n)),
        (Some(n), _) => format_subscribers(n),
        (None, Some(desc)) => desc.to_string(),
        (None, None) => String::new(),
    }
}

fn format_track_count(count: Option<u32>) -> String {
    match count {
        Some(1) => "1 track".to_string(),
        Some(n) => format!("{n} tracks"),
        None => String::new(),
    }
}

/// Format `"Artist - Release"`, avoiding `"Artist - Artist - ..."` and clipping to the playlist limit.
fn release_playlist_name(artist: &str, release_title: &str) -> String {
    let artist = artist.trim();
    let release = release_title.trim();
    let combined = if artist.is_empty()
        || release
            .to_ascii_lowercase()
            .starts_with(&artist.to_ascii_lowercase())
    {
        release.to_string()
    } else {
        format!("{artist} - {release}")
    };
    clip_chars(&combined, MAX_PLAYLIST_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_subscribers_and_playlist_names() {
        assert_eq!(format_subscribers(4_200_000), "4.2M subscribers");
        assert_eq!(format_subscribers(12_500), "12.5K subscribers");
        assert_eq!(format_subscribers(850), "850 subscribers");
        assert_eq!(
            release_playlist_name("Daft Punk", "Discovery"),
            "Daft Punk - Discovery"
        );
        assert_eq!(
            release_playlist_name("Daft Punk", "Daft Punk - Alive 2007"),
            "Daft Punk - Alive 2007"
        );
    }

    #[test]
    fn filters_artist_releases_to_albums_over_four_songs() {
        let rel = |track_count| MusicRelease {
            title: "Test".into(),
            url: "https://example.com".into(),
            track_count,
            has_thumbnail: false,
        };
        assert!(!is_album_release(&rel(None)));
        assert!(!is_album_release(&rel(Some(0))));
        assert!(!is_album_release(&rel(Some(1))));
        assert!(!is_album_release(&rel(Some(4))));
        assert!(is_album_release(&rel(Some(5))));
        assert!(is_album_release(&rel(Some(14))));
    }
}
