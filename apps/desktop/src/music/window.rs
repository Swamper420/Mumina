//! The music player (a page of the main window, or its own window once detached): now playing,
//! queue, history, the bot's cached library and saved playlists.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::BotPanelsStatus;
use mumina_protocol::{
    BotPanelResponse, MusicHistoryEntry, MusicLibraryEntry, MusicLibrarySort, MusicPanel,
    MusicPlacement, MusicPlaylistItem, MusicPlaylistSummary, MusicRepeat, MusicRequest,
    MusicResponse, MusicSource, MusicStatus, MusicTrack,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::download;
use super::selection::Selection;
use super::{ART_PX, ROW_PX, rows, thumb};

mod actions;
mod artist;
mod controls;
mod loaders;
mod render;
mod wiring;
use crate::app::MusicPresenter;
use crate::pages::{self, Host};
use crate::{
    MusicChannelRow, MusicPlaylistRow, MusicReleaseRow, MusicRow, MusicState, MusicWindow,
};

/// Songs per history or library page.
const PAGE: u16 = 100;
/// Ignore panel positions this long after a seek so the slider does not jump back.
const SEEK_HOLD: Duration = Duration::from_millis(1500);
/// Wait this long after the last keystroke before searching the library.
const SEARCH_DELAY: Duration = Duration::from_millis(250);
/// How long an action's result stays in the status bar.
const STATUS_TTL: Duration = Duration::from_secs(6);

/// How many YouTube matches to show when searching from the add bar.
const YOUTUBE_SEARCH_LIMIT: u8 = 5;

const TAB_QUEUE: i32 = 0;
const TAB_HISTORY: i32 = 1;
const TAB_LIBRARY: i32 = 2;
const TAB_PLAYLISTS: i32 = 3;

// Lists as `SongRow.list` names them.
const LIST_QUEUE: i32 = 0;
const LIST_HISTORY: i32 = 1;
const LIST_LIBRARY: i32 = 2;
const LIST_ITEMS: i32 = 3;
const LIST_SEARCH: i32 = 4;

const SORTS: [(&str, MusicLibrarySort); 4] = [
    ("Recently played", MusicLibrarySort::Recent),
    ("Most played", MusicLibrarySort::MostPlayed),
    ("Title", MusicLibrarySort::Title),
    ("Recently added", MusicLibrarySort::Added),
];

pub struct MusicWin {
    host: Host<MusicWindow>,
    local: RefCell<WinLocal>,
    queue: Rc<VecModel<MusicRow>>,
    history: Rc<VecModel<MusicRow>>,
    library: Rc<VecModel<MusicRow>>,
    items: Rc<VecModel<MusicRow>>,
    search_results: Rc<VecModel<MusicRow>>,
    playlists: Rc<VecModel<MusicPlaylistRow>>,
    filtered_playlists: Rc<VecModel<MusicPlaylistRow>>,
    artist_channels: Rc<VecModel<MusicChannelRow>>,
    artist_releases: Rc<VecModel<MusicReleaseRow>>,
    search_timer: slint::Timer,
    status_timer: slint::Timer,
}

#[derive(Default)]
struct WinLocal {
    queue_ids: Vec<u64>,
    queue_revision: u64,
    queue_loading: bool,
    tracks: std::collections::HashMap<u64, mumina_protocol::MusicTrack>,
    /// The bot shown, and the bots in the picker's order.
    bot: Option<u16>,
    bots: Vec<u16>,
    history: Vec<MusicHistoryEntry>,
    history_total: u32,
    library: Vec<MusicLibraryEntry>,
    library_total: u32,
    library_bytes: u64,
    playlists: Vec<MusicPlaylistSummary>,
    items: Vec<MusicPlaylistItem>,
    search_results: Vec<MusicTrack>,
    artist: artist::ArtistImportState,
    /// Lists read for the shown bot (history, library, playlists).
    loaded: [bool; 3],
    /// Bumped per list so answers for an older request are dropped.
    generation: [u64; 6],
    /// What the lists were last refreshed for: current song and library size.
    seen_current: Option<String>,
    seen_library: u32,
    seen_volume: Option<u8>,
    seek_hold: Option<Instant>,
    /// Songs the "Add to playlist" picker is for.
    picker_sources: Vec<MusicSource>,
    /// A new playlist created from the picker gets these songs.
    add_after_create: Vec<MusicSource>,
    /// Picked rows of the shown list.
    selection: Selection,
    busy: u32,
}

const GEN_HISTORY: usize = 0;
const GEN_LIBRARY: usize = 1;
const GEN_PLAYLISTS: usize = 2;
const GEN_ITEMS: usize = 3;
const GEN_SEARCH: usize = 4;
const GEN_ARTIST: usize = 5;

/// Show the music player (a page of the main window unless it was detached), on `bot` if given.
pub fn open_for(app: &Rc<MusicPresenter>, bot: Option<u16>) {
    let existing = app.model.win.borrow().clone();
    let ui = if let Some(ui) = existing {
        ui
    } else {
        let ui = Rc::new(MusicWin {
            host: Host::new(&app.ui),
            local: RefCell::new(WinLocal::default()),
            queue: Rc::new(VecModel::default()),
            history: Rc::new(VecModel::default()),
            library: Rc::new(VecModel::default()),
            items: Rc::new(VecModel::default()),
            search_results: Rc::new(VecModel::default()),
            playlists: Rc::new(VecModel::default()),
            filtered_playlists: Rc::new(VecModel::default()),
            artist_channels: Rc::new(VecModel::default()),
            artist_releases: Rc::new(VecModel::default()),
            search_timer: slint::Timer::default(),
            status_timer: slint::Timer::default(),
        });
        {
            let ms = ui.state();
            ms.set_queue(ModelRc::from(Rc::clone(&ui.queue)));
            ms.set_history(ModelRc::from(Rc::clone(&ui.history)));
            ms.set_library(ModelRc::from(Rc::clone(&ui.library)));
            ms.set_playlist_items(ModelRc::from(Rc::clone(&ui.items)));
            ms.set_search_results(ModelRc::from(Rc::clone(&ui.search_results)));
            ms.set_playlists(ModelRc::from(Rc::clone(&ui.playlists)));
            ms.set_filtered_playlists(ModelRc::from(Rc::clone(&ui.filtered_playlists)));
            ms.set_artist_channels(ModelRc::from(Rc::clone(&ui.artist_channels)));
            ms.set_artist_releases(ModelRc::from(Rc::clone(&ui.artist_releases)));
            let sorts: Vec<SharedString> = SORTS.iter().map(|(s, _)| (*s).into()).collect();
            ms.set_sort_options(ModelRc::new(VecModel::from(sorts)));
        }
        wiring::wire(app, &ui, &ui.host.main_state());
        *app.model.win.borrow_mut() = Some(Rc::clone(&ui));
        ui
    };
    match ui.host.window() {
        Some(own) => pages::focus(own),
        None => pages::show(app, crate::PageId::Music),
    }
    if let Some(bot) = bot {
        ui.set_bot(app, Some(bot));
    }
    super::reload(app);
    super::render(app);
    download::show(app);
}

pub fn close(app: &MusicPresenter) {
    let ui = app.model.win.borrow_mut().take();
    if let Some(ui) = ui {
        ui.search_timer.stop();
        ui.status_timer.stop();
        if let Some(own) = ui.host.window() {
            let _ = own.hide();
        }
    }
    pages::hide(app, crate::PageId::Music);
}

/// Move the player into its own window.
fn detach(app: &Rc<MusicPresenter>, ui: &Rc<MusicWin>) {
    // Android has a single window: views stay pages.
    if cfg!(target_os = "android") {
        return;
    }
    let (own, created) = match ui.host.own_or_create(MusicWindow::new) {
        Ok(own) => own,
        Err(e) => {
            ui.show_error(&format!("Cannot open the Music window: {e}"));
            return;
        }
    };
    if created {
        crate::sound::wire(app, &own.global::<crate::UiSound>());
        wiring::wire(app, ui, &own.global::<MusicState>());
        wiring::wire_window(app, ui, own);
    }
    pages::copy_music_state(&ui.host.main_state(), &own.global::<MusicState>());
    ui.host.set_detached(true);
    pages::hide(app, crate::PageId::Music);
    pages::focus(own);
}

/// Put the detached player back into the main window.
fn attach(app: &Rc<MusicPresenter>, ui: &Rc<MusicWin>) {
    let Some(own) = ui.host.window() else {
        return;
    };
    pages::copy_music_state(&own.global::<MusicState>(), &ui.host.main_state());
    let _ = own.hide();
    ui.host.set_detached(false);
    pages::show(app, crate::PageId::Music);
}

fn win(app: &MusicPresenter) -> Option<Rc<MusicWin>> {
    app.model.win.borrow().clone()
}

/// Song download progress for the status bar (`None` when nothing downloads).
pub fn show_download(app: &MusicPresenter, view: Option<(f32, String)>) {
    let Some(ui) = win(app) else {
        return;
    };
    let ms = ui.state();
    ms.set_downloading(view.is_some());
    let (progress, text) = view.unwrap_or_default();
    ms.set_download_progress(progress);
    ms.set_download_text(text.into());
}

/// A short-lived result in the status bar.
pub fn show_status(app: &MusicPresenter, message: &str) {
    if let Some(ui) = win(app) {
        ui.show_status(message);
    }
}

pub fn show_error(app: &MusicPresenter, message: &str) {
    match win(app) {
        Some(ui) => ui.show_error(message),
        None => app.error(message.to_string()),
    }
}

/// The shown bot plays something (the timer moves its seek bar).
pub fn needs_tick(app: &MusicPresenter) -> bool {
    let Some(ui) = win(app) else {
        return false;
    };
    let bot = ui.local.borrow().bot;
    let local = app.model.local.borrow();
    bot.and_then(|b| local.panel(b))
        .and_then(rows::music)
        .is_some_and(|m| m.status == MusicStatus::Playing)
}

/// Move the seek bar.
pub fn tick(app: &Rc<MusicPresenter>) {
    let Some(ui) = win(app) else {
        return;
    };
    let ms = ui.state();
    if ui
        .local
        .borrow()
        .seek_hold
        .is_some_and(|t| t.elapsed() < SEEK_HOLD)
    {
        return;
    }
    let bot = ui.local.borrow().bot;
    let local = app.model.local.borrow();
    let Some(view) = bot.and_then(|b| local.panel(b)) else {
        return;
    };
    let position = local.position(view);
    ms.set_position_ms(position as f32);
    ms.set_position_text(rows::clock(position).into());
}

/// Redraw from the current panels.
pub fn render(app: &Rc<MusicPresenter>) {
    let Some(ui) = win(app) else {
        return;
    };
    let ms = ui.state();
    let (status, bots, bar_bot) = {
        let local = app.model.local.borrow();
        let bots: Vec<(u16, String, Option<u16>)> = local
            .panels
            .iter()
            .filter(|p| rows::music(p).is_some())
            .map(|p| (p.bot_session_id, p.bot_nickname.clone(), p.channel_id))
            .collect();
        (local.status.clone(), bots, local.bar_bot)
    };

    // Which bot to show: the chosen one while it is around, else the bar's, else the first.
    let chosen = ui.local.borrow().bot;
    let keep = chosen.filter(|b| bots.iter().any(|(id, _, _)| id == b));
    let bot = keep
        .or(bar_bot.filter(|b| bots.iter().any(|(id, _, _)| id == b)))
        .or_else(|| bots.first().map(|(id, _, _)| *id));
    if bot != chosen {
        ui.set_bot(app, bot);
    }
    ui.local.borrow_mut().bots = bots.iter().map(|(id, _, _)| *id).collect();
    let names: Vec<SharedString> = bots.iter().map(|(_, n, _)| n.as_str().into()).collect();
    ms.set_bots(ModelRc::new(VecModel::from(names)));
    let index = bot
        .and_then(|b| bots.iter().position(|(id, _, _)| *id == b))
        .map_or(0, |i| i32::try_from(i).unwrap_or(0));
    ms.set_bot_index(index);

    let shown = bot.and_then(|b| {
        let local = app.model.local.borrow();
        let view = local.panel(b)?;
        Some((
            view.bot_nickname.clone(),
            view.channel_id,
            rows::music(view)?.clone(),
        ))
    });
    let Some((nickname, channel, music)) = shown else {
        ms.set_has_bot(false);
        ms.set_has_current(false);
        ms.set_subtitle("".into());
        ms.set_empty_text(empty_text(app, status.as_ref()).into());
        ms.set_cache_text("".into());
        ui.queue.set_vec(Vec::new());
        ms.set_tab_labels(tab_labels(None));
        return;
    };
    ms.set_has_bot(true);
    let channel_name = channel
        .and_then(|id| channel_name(app, id))
        .unwrap_or_default();
    ms.set_bot_channel(channel_name.clone().into());
    ms.set_subtitle(
        if channel_name.is_empty() {
            nickname
        } else {
            format!("{nickname} · {channel_name}")
        }
        .into(),
    );
    ui.render_now_playing(app, &music);
    ui.render_queue(app, &music);
    ms.set_tab_labels(tab_labels(Some(&music)));
    ui.refresh_stale_lists(app, &music);
    tick(app);
}

fn empty_text(app: &MusicPresenter, status: Option<&BotPanelsStatus>) -> &'static str {
    if app.model.local.borrow().session.is_none() {
        return "Connect to a server to use its music bots.";
    }
    match status {
        None | Some(BotPanelsStatus::Loading) => "Loading…",

        Some(BotPanelsStatus::Failed(_)) => "Could not reach the server's bot players.",
        Some(BotPanelsStatus::Ready) => {
            "No music bot is online. Start mumina-music-bot on the server to play music here."
        }
    }
}

fn channel_name(app: &MusicPresenter, id: u16) -> Option<String> {
    let snap = app.current()?;
    snap.channels
        .iter()
        .find(|c| c.id == id)
        .map(|c| c.name.clone())
}

fn tab_labels(music: Option<&MusicPanel>) -> ModelRc<SharedString> {
    let labels: Vec<SharedString> = match music {
        Some(m) if m.queue_total > 0 => vec![
            format!("Queue ({})", m.queue_total).into(),
            "History".into(),
            format!("Library ({})", m.library_count).into(),
            "Playlists".into(),
        ],
        Some(m) => vec![
            "Queue".into(),
            "History".into(),
            format!("Library ({})", m.library_count).into(),
            "Playlists".into(),
        ],
        None => vec![
            "Queue".into(),
            "History".into(),
            "Library".into(),
            "Playlists".into(),
        ],
    };
    ModelRc::new(VecModel::from(labels))
}

/// A thumbnail arrived: put it on every row and picture that shows it.
pub fn on_thumb(app: &Rc<MusicPresenter>, id: &str) {
    let Some(ui) = win(app) else {
        return;
    };
    let Some((bot, px, key)) = super::parse_thumb_id(id) else {
        return;
    };
    if ui.local.borrow().bot != Some(bot) {
        return;
    }
    let Some(image) = app.model.local.borrow().thumbs.get(id) else {
        return;
    };
    if px == ART_PX {
        let current = {
            let local = app.model.local.borrow();
            local
                .panel(bot)
                .and_then(rows::music)
                .and_then(|m| m.current.as_ref().map(|t| t.key.clone()))
        };
        if current.as_deref() == Some(key) {
            ui.state().set_art(image);
            ui.state().set_has_art(true);
        }
        return;
    }
    for model in [
        &ui.queue,
        &ui.history,
        &ui.library,
        &ui.items,
        &ui.search_results,
    ] {
        for i in 0..model.row_count() {
            if let Some(mut row) = model.row_data(i)
                && row.key == key
                && !row.has_thumb
            {
                row.thumb = image.clone();
                row.has_thumb = true;
                model.set_row_data(i, row);
            }
        }
    }
    for i in 0..ui.artist_releases.row_count() {
        if let Some(mut row) = ui.artist_releases.row_data(i)
            && row.url == key
            && !row.has_thumb
        {
            row.thumb = image.clone();
            row.has_thumb = true;
            ui.artist_releases.set_row_data(i, row);
        }
    }
}

impl MusicWin {
    fn state(&self) -> MusicState<'_> {
        self.host.state::<MusicState>()
    }

    fn bot(&self) -> Option<u16> {
        self.local.borrow().bot
    }

    /// Show another bot: its lists are read again.
    fn set_bot(&self, app: &Rc<MusicPresenter>, bot: Option<u16>) {
        {
            let mut l = self.local.borrow_mut();
            if l.bot == bot {
                return;
            }
            let busy = l.busy;
            *l = WinLocal {
                bot,
                busy,
                generation: l.generation.map(|g| g + 1),
                ..WinLocal::default()
            };
        }
        let ms = self.state();
        self.history.set_vec(Vec::new());
        self.library.set_vec(Vec::new());
        self.items.set_vec(Vec::new());
        self.search_results.set_vec(Vec::new());
        self.playlists.set_vec(Vec::new());
        self.filtered_playlists.set_vec(Vec::new());
        self.artist_channels.set_vec(Vec::new());
        self.artist_releases.set_vec(Vec::new());
        ms.set_search_open(false);
        ms.set_search_loading(false);
        ms.set_search_query("".into());
        ms.set_artist_open(false);
        ms.set_artist_loading(false);
        ms.set_artist_importing(false);
        ms.set_playlist_id(-1);
        ms.set_playlist_title("".into());
        ms.set_playlist_detail("".into());
        ms.set_playlist_query("".into());
        ms.set_playlist_item_query("".into());
        ms.set_playlist_total_items(0);
        ms.set_history_more(false);
        ms.set_library_more(false);
        ms.set_picker_open(false);
        ms.set_prompt_kind(0);
        ms.set_confirm_open(false);
        ms.set_has_art(false);
        ms.set_art(slint::Image::default());
        let _ = app;
    }

    fn show_error(&self, message: &str) {
        self.state().set_error(message.into());
    }

    /// An action's result: shown in the status bar for a few seconds, never as a banner.
    fn show_status(&self, message: &str) {
        let ms = self.state();
        ms.set_error("".into());
        ms.set_status_text(message.into());
        // Clear it in whichever window shows the player by then.
        let main = self.host.main_weak();
        let own = self.host.own().map(ComponentHandle::as_weak);
        self.status_timer
            .start(slint::TimerMode::SingleShot, STATUS_TTL, move || {
                if let Some(main) = main.upgrade() {
                    main.global::<MusicState>().set_status_text("".into());
                }
                if let Some(own) = own.as_ref().and_then(slint::Weak::upgrade) {
                    own.global::<MusicState>().set_status_text("".into());
                }
            });
    }

    fn set_busy(&self, delta: i32) {
        let busy = {
            let mut l = self.local.borrow_mut();
            l.busy = l.busy.saturating_add_signed(delta);
            l.busy
        };
        self.state().set_busy(busy > 0);
    }

    /// Send a user action; show its answer and then run `after`.
    fn act(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        request: MusicRequest,
        after: impl FnOnce(&Rc<Self>, &Rc<MusicPresenter>) + 'static,
    ) {
        let Some(bot) = self.bot() else {
            return;
        };
        self.set_busy(1);
        let w = Rc::downgrade(self);
        super::send(app, bot, request, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            ui.set_busy(-1);
            match res {
                Ok(BotPanelResponse::Done { message }) => {
                    if let Some(m) = message {
                        ui.show_status(&m);
                    }
                    after(&ui, app);
                }
                Ok(BotPanelResponse::Failed { message }) => ui.show_error(&message),
                Ok(_) => after(&ui, app),
                Err(e) => ui.show_error(&e),
            }
        });
    }

    fn panel(&self, app: &MusicPresenter) -> Option<MusicPanel> {
        let bot = self.bot()?;
        let local = app.model.local.borrow();
        local.panel(bot).and_then(rows::music).cloned()
    }
}

/// Update `model` to `rows`, touching only rows that changed (keeps scroll and hover).
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    crate::ui_util::sync_model(model, rows);
}

fn looks_like_link(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    !text.contains(char::is_whitespace)
        && (lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("www.")
            || lower.starts_with("youtu.be/")
            || lower.starts_with("youtube.com/")
            || lower.starts_with("music.youtube.com/"))
}

fn placement_of(placement: i32) -> MusicPlacement {
    match placement {
        1 => MusicPlacement::Next,
        2 => MusicPlacement::Now,
        _ => MusicPlacement::End,
    }
}

/// Connect the callbacks of one window's copy of `MusicState`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_searches_are_told_apart() {
        assert!(looks_like_link("https://youtu.be/abc"));
        assert!(looks_like_link("www.youtube.com/watch?v=abc"));
        assert!(!looks_like_link("never gonna give you up"));
        assert!(!looks_like_link("https://x.y and more"));
        assert_eq!(placement_of(2), MusicPlacement::Now);
        assert_eq!(placement_of(7), MusicPlacement::End);
    }
}
