//! "Import artist releases" dialog logic: search artists on YouTube Music, list their releases,
//! select albums, and import them one after another (one album each, or as one discography).
//! "New releases" of an artist we have opens the same picker with only what is missing.

use std::rc::Rc;

use mumina_protocol::{
    MAX_PLAYLIST_NAME, MusicChannel, MusicRelease, MusicRequest, MusicResponse, clip_chars,
};
use slint::{Model, ModelRc, SharedString, VecModel};

use super::super::cards::{self, Shelf};
use super::super::rows;
use super::{GEN_ARTIST, MusicWin, UNEXPECTED, looks_like_link, sync};
use crate::app::MusicPresenter;
use crate::{MusicChannelRow, MusicReleaseRow};

/// Most artists to show in the picker.
const ARTIST_CHANNEL_LIMIT: u8 = 8;

/// Its kind, guessed by its length when the bot does not know. One we know nothing about counts
/// as an album.
fn shelf_of(r: &MusicRelease) -> Shelf {
    r.release
        .kind_or_guess(r.track_count.unwrap_or_default())
        .into()
}

/// Albums are picked to begin with, unless that is only a guess about nothing.
fn picked_at_first(r: &MusicRelease) -> bool {
    shelf_of(r) == Shelf::Album && (r.release.kind.is_some() || r.track_count.is_some())
}

/// The kinds there are, and how the choice between them reads ("All" is the last).
fn kinds_of(releases: &[MusicRelease]) -> (Vec<Shelf>, Vec<SharedString>) {
    let count = |shelf| releases.iter().filter(|r| shelf_of(r) == shelf).count();
    let kinds: Vec<Shelf> = [Shelf::Album, Shelf::Ep, Shelf::Single]
        .into_iter()
        .filter(|s| count(*s) > 0)
        .collect();
    let mut names: Vec<SharedString> = kinds
        .iter()
        .map(|s| format!("{} ({})", s.title(), count(*s)).into())
        .collect();
    names.push(format!("All ({})", releases.len()).into());
    (kinds, names)
}

#[derive(Default)]
pub(super) struct ArtistImportState {
    pub(super) channels: Vec<MusicChannel>,
    pub(super) channel_name: String,
    pub(super) releases: Vec<MusicRelease>,
    /// Kinds of release there are, as the dialog offers them.
    kinds: Vec<Shelf>,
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
        ms.set_artist_kinds(ModelRc::default());
        ms.set_artist_kind(0);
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
        // A link to an artist's channel jumps straight to their releases.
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
        self.read(app, GEN_ARTIST, request, |ui, app, res| {
            ui.state().set_artist_loading(false);
            match res {
                Ok(MusicResponse::Channels { channels, .. }) => ui.show_channels(app, channels),
                Ok(_) => ui.state().set_artist_error(UNEXPECTED.into()),
                Err(e) => ui.state().set_artist_error(e.into()),
            }
        });
    }

    fn show_channels(&self, app: &Rc<MusicPresenter>, channels: Vec<MusicChannel>) {
        let rows: Vec<MusicChannelRow> = channels
            .iter()
            .enumerate()
            .map(|(i, c)| MusicChannelRow {
                index: i32::try_from(i).unwrap_or(i32::MAX),
                name: c.name.clone().into(),
                detail: format_channel_detail(c).into(),
                url: c.url.clone().into(),
                art: c.has_thumbnail,
                ..MusicChannelRow::default()
            })
            .collect();
        self.local.borrow_mut().import.channels = channels;
        sync(&self.artist_channels, rows);
        self.fill_covers(app);
    }

    /// Open the dialog on the releases of one of the artists that were found already.
    pub(super) fn artist_open_found(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        artists: Vec<MusicChannel>,
        index: usize,
    ) {
        self.reset_artist_dialog();
        let ms = self.state();
        ms.set_artist_query(ms.get_search_query());
        ms.set_artist_searched(true);
        ms.set_artist_open(true);
        self.show_channels(app, artists);
        self.artist_pick_channel(app, i32::try_from(index).unwrap_or(-1));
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
        ms.set_artist_kinds(ModelRc::default());
        ms.set_artist_kind(0);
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
        mut releases: Vec<MusicRelease>,
    ) {
        // Newest first; those of one year stay as the channel lists them.
        releases.sort_by_key(|r| std::cmp::Reverse(r.release.year));
        let checked: Vec<bool> = releases.iter().map(picked_at_first).collect();
        let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let picked = checked.iter().filter(|c| **c).count();
        let (kinds, names) = kinds_of(&releases);
        // Albums, or everything when there are none.
        let shown = match kinds.first() {
            Some(Shelf::Album) => 0,
            _ => kinds.len(),
        };
        let name = {
            let mut l = self.local.borrow_mut();
            let name = match &l.import.missing_of {
                Some(name) => name.clone(),
                None if !channel_name.is_empty() => channel_name,
                None => known_name.unwrap_or_else(|| "Artist".to_string()),
            };
            l.import.channel_name.clone_from(&name);
            l.import.checked = checked;
            l.import.kinds = kinds;
            l.import.releases = releases;
            name
        };
        let ms = self.state();
        ms.set_artist_combine_name(
            clip_chars(cards::clean_artist(&name), MAX_PLAYLIST_NAME).into(),
        );
        ms.set_artist_channel_name(name.into());
        ms.set_artist_kinds(ModelRc::new(VecModel::from(names)));
        ms.set_artist_kind(count(shown));
        ms.set_artist_selected_count(count(picked));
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
        let kind = usize::try_from(self.state().get_artist_kind()).unwrap_or(0);
        let rows: Vec<MusicReleaseRow> = {
            let l = self.local.borrow();
            let thumbs = app.model.local.borrow();
            let shelf = l.import.kinds.get(kind).copied();
            l.import
                .releases
                .iter()
                .enumerate()
                .filter(|(_, r)| shelf.is_none_or(|s| shelf_of(r) == s))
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
                        detail: format_release(r, shelf.is_none()).into(),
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

/// "2001 · 14 songs", or "EP · 2006 · 6 songs" among other kinds.
fn format_release(r: &MusicRelease, with_kind: bool) -> String {
    let kind = match shelf_of(r) {
        Shelf::Ep => "EP",
        Shelf::Single => "Single",
        _ => "Album",
    };
    let parts = [
        with_kind.then(|| kind.to_string()),
        r.release.year.map(|y| y.to_string()),
        r.track_count.map(rows::songs),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::{MusicReleaseInfo, MusicReleaseKind};

    #[test]
    fn formats_subscribers() {
        assert_eq!(format_subscribers(4_200_000), "4.2M subscribers");
        assert_eq!(format_subscribers(12_500), "12.5K subscribers");
        assert_eq!(format_subscribers(850), "850 subscribers");
    }

    fn release(track_count: Option<u32>, release: MusicReleaseInfo) -> MusicRelease {
        MusicRelease {
            title: "Test".into(),
            url: "https://example.com".into(),
            track_count,
            has_thumbnail: false,
            release,
            artist: None,
        }
    }

    #[test]
    fn kinds_come_from_the_bot_or_the_length() {
        let known = |kind, year| MusicReleaseInfo {
            kind: Some(kind),
            year: Some(year),
        };
        let guess = MusicReleaseInfo::default();
        let all = [
            release(Some(2), known(MusicReleaseKind::Album, 2001)),
            release(Some(9), known(MusicReleaseKind::Single, 2013)),
            release(Some(12), guess),
            release(Some(2), guess),
            release(None, guess),
        ];
        let picked: Vec<_> = all.iter().map(picked_at_first).collect();
        assert_eq!(picked, [true, false, true, false, false]);
        let (kinds, names) = kinds_of(&all);
        assert_eq!(kinds, [Shelf::Album, Shelf::Single]);
        assert_eq!(names, ["Albums (3)", "Singles (2)", "All (5)"]);
        assert_eq!(kinds_of(&[]).1, ["All (0)"]);

        assert_eq!(format_release(&all[0], false), "2001 · 2 songs");
        assert_eq!(format_release(&all[1], true), "Single · 2013 · 9 songs");
        assert_eq!(format_release(&all[4], false), "");
    }
}
