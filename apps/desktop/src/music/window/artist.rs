//! "Import artist releases" dialog logic: search YouTube channels, load `/releases`,
//! select albums, and import them one after another (one album each, or as one discography).
//! "New releases" of an artist we have opens the same picker with only what is missing.

use std::rc::Rc;

use mumina_protocol::{
    MAX_PLAYLIST_NAME, MusicChannel, MusicRelease, MusicRequest, MusicResponse, clip_chars,
};
use slint::Model;

use super::super::cards;
use super::{GEN_ARTIST, MusicWin, UNEXPECTED, looks_like_link, sync};
use crate::app::MusicPresenter;
use crate::{MusicChannelRow, MusicReleaseRow};

/// Max YouTube channels to show in the artist picker.
const ARTIST_CHANNEL_LIMIT: u8 = 8;
/// Releases with fewer songs are singles and EPs, listed only when asked for.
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
    /// Looking for what is missing of this artist, named as their page has it.
    pub(super) missing_of: Option<String>,
}

impl MusicWin {
    /// Open the import dialog; with `name` it searches for them right away.
    pub(super) fn artist_open_dialog(self: &Rc<Self>, app: &Rc<MusicPresenter>, name: &str) {
        self.reset_artist_dialog();
        let ms = self.state();
        ms.set_artist_query(name.into());
        ms.set_artist_open(true);
        if !name.is_empty() {
            self.artist_search(app);
        }
    }

    /// Look for releases of an artist we have that are not here yet.
    pub(super) fn artist_new_releases(self: &Rc<Self>, app: &Rc<MusicPresenter>, name: &str) {
        self.reset_artist_dialog();
        self.local.borrow_mut().import.missing_of = Some(name.to_string());
        self.state().set_artist_new(true);
        self.state().set_artist_open(true);
        let artist = name.to_string();
        self.load_releases(
            app,
            MusicRequest::NewReleases { artist },
            Some(name.to_string()),
        );
    }

    fn reset_artist_dialog(&self) {
        let _ = self.next_gen(GEN_ARTIST);
        self.local.borrow_mut().import = ArtistImportState::default();
        self.artist_channels.set_vec(Vec::new());
        self.artist_releases.set_vec(Vec::new());
        let ms = self.state();
        ms.set_artist_new(false);
        ms.set_artist_step(0);
        ms.set_artist_query("".into());
        ms.set_artist_loading(false);
        ms.set_artist_searched(false);
        ms.set_artist_error("".into());
        ms.set_artist_channel_name("".into());
        ms.set_artist_short_count(0);
        ms.set_artist_show_short(false);
        ms.set_artist_release_query("".into());
        ms.set_artist_selected_count(0);
        ms.set_artist_combine(false);
        ms.set_artist_combine_name("".into());
        ms.set_artist_importing(false);
        ms.set_artist_import_progress(0.0);
        ms.set_artist_import_text("".into());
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
            self.show_status("Artist import cancelled.", false);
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
        let query = self.state().get_artist_query().trim().to_string();
        if query.is_empty() {
            return;
        }
        // Pasting a direct YouTube channel URL jumps straight to its releases.
        if looks_like_link(&query) {
            self.load_releases(
                app,
                MusicRequest::ChannelReleases { channel_url: query },
                None,
            );
            return;
        }
        self.local.borrow_mut().import.channels.clear();
        self.artist_channels.set_vec(Vec::new());
        let ms = self.state();
        ms.set_artist_error("".into());
        ms.set_artist_loading(true);
        ms.set_artist_searched(true);
        let request = MusicRequest::SearchChannels {
            query,
            limit: ARTIST_CHANNEL_LIMIT,
        };
        self.read(app, GEN_ARTIST, request, |ui, _, res| {
            ui.state().set_artist_loading(false);
            match res {
                Ok(MusicResponse::Channels { channels, .. }) => {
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
                    ui.local.borrow_mut().import.channels = channels;
                    sync(&ui.artist_channels, rows);
                }
                Ok(_) => ui.state().set_artist_error(UNEXPECTED.into()),
                Err(e) => ui.state().set_artist_error(e.into()),
            }
        });
    }

    pub(super) fn artist_pick_channel(self: &Rc<Self>, app: &Rc<MusicPresenter>, index: i32) {
        let picked = usize::try_from(index)
            .ok()
            .and_then(|i| self.local.borrow().import.channels.get(i).cloned());
        let Some(channel) = picked else {
            return;
        };
        let request = MusicRequest::ChannelReleases {
            channel_url: channel.url,
        };
        self.load_releases(app, request, Some(channel.name));
    }

    fn load_releases(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        request: MusicRequest,
        known_name: Option<String>,
    ) {
        {
            let mut l = self.local.borrow_mut();
            l.import.releases.clear();
            l.import.checked.clear();
            l.import.channel_name = known_name.clone().unwrap_or_default();
        }
        self.artist_releases.set_vec(Vec::new());
        let ms = self.state();
        ms.set_artist_step(1);
        ms.set_artist_error("".into());
        ms.set_artist_loading(true);
        ms.set_artist_short_count(0);
        ms.set_artist_show_short(false);
        ms.set_artist_release_query("".into());
        ms.set_artist_selected_count(0);
        ms.set_artist_channel_name(known_name.as_deref().unwrap_or("channel").into());
        self.read(app, GEN_ARTIST, request, move |ui, app, res| {
            let ms = ui.state();
            ms.set_artist_loading(false);
            match res {
                Ok(MusicResponse::ChannelReleases {
                    channel_name,
                    releases,
                }) => ui.show_releases(app, channel_name, known_name, releases),
                Ok(_) => ms.set_artist_error(UNEXPECTED.into()),
                Err(e) => ms.set_artist_error(e.into()),
            }
        });
    }

    fn show_releases(
        &self,
        app: &Rc<MusicPresenter>,
        channel_name: String,
        known_name: Option<String>,
        releases: Vec<MusicRelease>,
    ) {
        let checked: Vec<bool> = releases.iter().map(is_album_release).collect();
        let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let albums = checked.iter().filter(|c| **c).count();
        let short = releases.len() - albums;
        let name = {
            let mut l = self.local.borrow_mut();
            let name = match &l.import.missing_of {
                Some(name) => name.clone(),
                None if !channel_name.is_empty() => channel_name,
                None => known_name.unwrap_or_else(|| "Artist".to_string()),
            };
            l.import.channel_name.clone_from(&name);
            l.import.checked = checked;
            l.import.releases = releases;
            name
        };
        let ms = self.state();
        ms.set_artist_combine_name(
            clip_chars(cards::clean_artist(&name), MAX_PLAYLIST_NAME).into(),
        );
        ms.set_artist_channel_name(name.into());
        ms.set_artist_short_count(count(short));
        ms.set_artist_selected_count(count(albums));
        self.artist_apply_release_filter(app);
    }

    /// List the singles and EPs too, or only albums again (which unpicks the others).
    pub(super) fn artist_toggle_short(&self, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        if ms.get_artist_importing() {
            return;
        }
        let show = !ms.get_artist_show_short();
        ms.set_artist_show_short(show);
        if !show {
            let picked = {
                let mut l = self.local.borrow_mut();
                let import = &mut l.import;
                for (release, checked) in import.releases.iter().zip(&mut import.checked) {
                    *checked &= is_album_release(release);
                }
                import.checked.iter().filter(|c| **c).count()
            };
            ms.set_artist_selected_count(i32::try_from(picked).unwrap_or(i32::MAX));
        }
        self.artist_apply_release_filter(app);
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
        let short = self.state().get_artist_show_short();
        let rows: Vec<MusicReleaseRow> = {
            let l = self.local.borrow();
            let thumbs = app.model.local.borrow();
            l.import
                .releases
                .iter()
                .enumerate()
                .filter(|(_, r)| short || is_album_release(r))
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
                        checked: l.import.checked.get(i).copied().unwrap_or(false),
                    }
                })
                .collect()
        };
        sync(&self.artist_releases, rows);
        self.fill_covers(app);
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
            let Some(slot) = l.import.checked.get_mut(idx) else {
                return;
            };
            *slot = !*slot;
            let new_val = *slot;
            let count = l.import.checked.iter().filter(|c| **c).count();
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
                if let Some(slot) = l.import.checked.get_mut(idx) {
                    *slot = checked;
                }
            }
            l.import.checked.iter().filter(|c| **c).count()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_subscribers() {
        assert_eq!(format_subscribers(4_200_000), "4.2M subscribers");
        assert_eq!(format_subscribers(12_500), "12.5K subscribers");
        assert_eq!(format_subscribers(850), "850 subscribers");
    }

    #[test]
    fn albums_have_more_than_four_songs() {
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
