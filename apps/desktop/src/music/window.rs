//! The music player (a page of the main window, or its own window once detached): the queue, and
//! the playlists, artists, saved songs and history the bot keeps.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::BotPanelsStatus;
use mumina_protocol::{
    BotPanelResponse, MAX_PANEL_PAGE, MusicClear, MusicDuplicates, MusicLibrarySort, MusicPanel,
    MusicPlacement, MusicPlaylistItem, MusicPlaylistKind, MusicPlaylistSummary, MusicReleaseInfo,
    MusicReleaseKind, MusicRepeat, MusicRequest, MusicResponse, MusicSource, MusicStatus,
    MusicTrack,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::cards::{self, Artist};
use super::queue::QueueTracks;
use super::selection::Selection;
use super::volume::VolumeSender;
use super::{ART_PX, CARD_PX, ROW_PX, download, rows, thumb};
use crate::app::MusicPresenter;
use crate::pages::{self, Host};
use crate::{
    MusicCard, MusicChannelRow, MusicMenu, MusicPrompt, MusicReleaseRow, MusicRow, MusicSection,
    MusicState, MusicTab, MusicWindow,
};

mod actions;
mod artist;
mod collections;
mod controls;
mod covers;
mod import;
mod lists;
mod loaders;
mod menus;
mod online;
mod prompts;
mod render;
mod reorder;
mod requests;
mod search;
pub(super) mod way;
mod wiring;

/// Songs per history, library or search page.
const PAGE: u16 = 100;
/// Ignore panel positions this long after a seek so the slider does not jump back.
const SEEK_HOLD: Duration = Duration::from_millis(1500);
/// Wait this long after the last keystroke before asking the bot.
const SEARCH_DELAY: Duration = Duration::from_millis(250);
/// How long an action's result stays on screen, and longer when it can be undone.
const STATUS_TTL: Duration = Duration::from_secs(6);
const UNDO_TTL: Duration = Duration::from_secs(12);

const UNEXPECTED: &str = "The bot gave an unexpected answer.";

// Lists as `SongRow.list` names them.
const LIST_QUEUE: i32 = 0;
const LIST_HISTORY: i32 = 1;
const LIST_LIBRARY: i32 = 2;
const LIST_ITEMS: i32 = 3;
const LIST_ONLINE: i32 = 4;
const LIST_FOUND: i32 = 5;
const LISTS: [i32; 6] = [
    LIST_QUEUE,
    LIST_HISTORY,
    LIST_LIBRARY,
    LIST_ITEMS,
    LIST_ONLINE,
    LIST_FOUND,
];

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
    /// Songs or videos found online.
    online_songs: Rc<VecModel<MusicRow>>,
    found_songs: Rc<VecModel<MusicRow>>,
    /// The first queued songs that match the search.
    found_queue: Rc<VecModel<MusicRow>>,
    playlist_cards: Rc<VecModel<MusicCard>>,
    artist_cards: Rc<VecModel<MusicCard>>,
    album_cards: Rc<VecModel<MusicCard>>,
    album_sections: Rc<VecModel<MusicSection>>,
    /// Every handmade playlist, small.
    rail: Rc<VecModel<MusicCard>>,
    /// Artists, albums and playlists that match the search.
    found_cards: [Rc<VecModel<MusicCard>>; 3],
    /// Artists and albums found on YouTube Music.
    online_cards: [Rc<VecModel<MusicCard>>; 2],
    artist_channels: Rc<VecModel<MusicChannelRow>>,
    artist_releases: Rc<VecModel<MusicReleaseRow>>,
    search_timer: slint::Timer,
    status_timer: slint::Timer,
    volume_timer: slint::Timer,
    volume_settle: slint::Timer,
}

/// What runs after a request, knowing whether it was carried out.
type After = Box<dyn FnOnce(&Rc<MusicWin>, &Rc<MusicPresenter>, bool)>;

#[derive(Default)]
struct WinLocal {
    queue: QueueTracks,
    /// The filter the queue's rows were last made for.
    queue_query: String,
    /// The bot shown, and the bots in the picker's order.
    bot: Option<u16>,
    bots: Vec<u16>,
    history: lists::Paged,
    library: lists::Paged,
    found: lists::Paged,
    playlists: Vec<MusicPlaylistSummary>,
    artists: Vec<Artist>,
    items: Vec<MusicPlaylistItem>,
    /// What `items` was read for: playlist, songs, last change.
    items_of: Option<(i64, u32, i64)>,
    online: online::Online,
    import: artist::ArtistImportState,
    playlists_asked: bool,
    /// Bumped per list so answers for an older request are dropped.
    generation: [u64; 7],
    /// What the lists were last refreshed for: current song and library size.
    seen_current: Option<String>,
    seen_library: u32,
    /// The song whose cover is shown large.
    art_of: Option<String>,
    volume: VolumeSender,
    seek_hold: Option<Instant>,
    /// Rows of each list, and cards of each grid, on screen (first, one past the last).
    on_screen: [(usize, usize); 6],
    cards_on_screen: [(usize, usize); 5],
    /// Row ids being dragged.
    dragged: Vec<i32>,
    /// Songs the "Add to playlist" picker is for.
    picker_sources: Vec<MusicSource>,
    /// A new playlist created from the picker gets these songs.
    add_after_create: Vec<MusicSource>,
    /// Open (or fill) the playlist with this name once the playlists are read.
    created: Option<String>,
    /// The playlist a prompt or the delete question is about.
    asked_about: i64,
    /// An addition the bot holds until we say what to do with its duplicates.
    held: Option<(u64, After)>,
    /// Picked rows of the shown list.
    selection: Selection,
    busy: u32,
}

const GEN_HISTORY: usize = 0;
const GEN_LIBRARY: usize = 1;
const GEN_PLAYLISTS: usize = 2;
const GEN_ITEMS: usize = 3;
const GEN_ONLINE: usize = 4;
const GEN_ARTIST: usize = 5;
const GEN_FOUND: usize = 6;

/// Show the music player (a page of the main window unless it was detached), on `bot` if given.
pub fn open_for(app: &Rc<MusicPresenter>, bot: Option<u16>) {
    let existing = app.model.win.borrow().clone();
    let ui = existing.unwrap_or_else(|| {
        let ui = MusicWin::new(app);
        wiring::wire(app, &ui, &ui.host.main_state());
        *app.model.win.borrow_mut() = Some(Rc::clone(&ui));
        ui
    });
    match ui.host.window() {
        Some(own) => pages::focus(own),
        None => pages::show(app, crate::PageId::Music),
    }
    if let Some(bot) = bot {
        ui.set_bot(Some(bot));
    }
    super::reload(app);
    super::render(app);
    download::show(app);
}

pub fn close(app: &MusicPresenter) {
    let ui = app.model.win.borrow_mut().take();
    if let Some(ui) = ui {
        for timer in [
            &ui.search_timer,
            &ui.status_timer,
            &ui.volume_timer,
            &ui.volume_settle,
        ] {
            timer.stop();
        }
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

/// The player in its own window, for tests that draw that window.
#[cfg(test)]
pub fn detach_for_test(app: &Rc<MusicPresenter>) -> MusicWindow {
    let ui = win(app).expect("the player is open");
    detach(app, &ui);
    ui.host
        .window()
        .expect("a window of its own")
        .clone_strong()
}

/// Rows of `list` on screen (first, one past the last).
#[cfg(test)]
pub fn on_screen(app: &MusicPresenter, list: usize) -> std::ops::Range<usize> {
    let ui = win(app).expect("the player is open");
    let (first, last) = ui.local.borrow().on_screen[list];
    first..last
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

/// Song download progress (`None` when nothing downloads).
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

/// A short-lived result above the player.
pub fn show_status(app: &MusicPresenter, message: &str) {
    if let Some(ui) = win(app) {
        ui.show_status(message, false);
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
        ui.set_bot(bot);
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
        ms.set_now_open(false);
        ms.set_subtitle("".into());
        ms.set_empty_text(empty_text(app, status.as_ref()).into());
        ms.set_cache_text("".into());
        ui.queue.set_vec(Vec::new());
        return;
    };
    ms.set_has_bot(true);
    let channel_name = channel
        .and_then(|id| channel_name(app, id))
        .unwrap_or_default();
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

/// A thumbnail request is through: fill in the covers on screen, asking again for those whose
/// request was dropped while others went first.
pub fn on_thumb(app: &Rc<MusicPresenter>) {
    if let Some(ui) = win(app) {
        ui.fill_covers(app);
    }
}

impl MusicWin {
    fn state(&self) -> MusicState<'_> {
        self.host.state::<MusicState>()
    }

    fn bot(&self) -> Option<u16> {
        self.local.borrow().bot
    }

    fn new(app: &MusicPresenter) -> Rc<Self> {
        let ui = Rc::new(Self {
            host: Host::new(&app.ui),
            local: RefCell::default(),
            queue: Rc::default(),
            history: Rc::default(),
            library: Rc::default(),
            items: Rc::default(),
            online_songs: Rc::default(),
            found_songs: Rc::default(),
            found_queue: Rc::default(),
            playlist_cards: Rc::default(),
            artist_cards: Rc::default(),
            album_cards: Rc::default(),
            album_sections: Rc::default(),
            rail: Rc::default(),
            found_cards: Default::default(),
            online_cards: Default::default(),
            artist_channels: Rc::default(),
            artist_releases: Rc::default(),
            search_timer: slint::Timer::default(),
            status_timer: slint::Timer::default(),
            volume_timer: slint::Timer::default(),
            volume_settle: slint::Timer::default(),
        });
        let ms = ui.state();
        ms.set_queue(ModelRc::from(Rc::clone(&ui.queue)));
        ms.set_history(ModelRc::from(Rc::clone(&ui.history)));
        ms.set_library(ModelRc::from(Rc::clone(&ui.library)));
        ms.set_playlist_items(ModelRc::from(Rc::clone(&ui.items)));
        ms.set_search_results(ModelRc::from(Rc::clone(&ui.online_songs)));
        ms.set_found_songs(ModelRc::from(Rc::clone(&ui.found_songs)));
        ms.set_found_queue(ModelRc::from(Rc::clone(&ui.found_queue)));
        ms.set_playlist_cards(ModelRc::from(Rc::clone(&ui.playlist_cards)));
        ms.set_artist_cards(ModelRc::from(Rc::clone(&ui.artist_cards)));
        ms.set_album_cards(ModelRc::from(Rc::clone(&ui.album_cards)));
        ms.set_album_sections(ModelRc::from(Rc::clone(&ui.album_sections)));
        ms.set_rail_playlists(ModelRc::from(Rc::clone(&ui.rail)));
        let [artists, albums, playlists] = &ui.found_cards;
        ms.set_found_artists(ModelRc::from(Rc::clone(artists)));
        ms.set_found_albums(ModelRc::from(Rc::clone(albums)));
        ms.set_found_playlists(ModelRc::from(Rc::clone(playlists)));
        let [artists, albums] = &ui.online_cards;
        ms.set_online_artists(ModelRc::from(Rc::clone(artists)));
        ms.set_online_albums(ModelRc::from(Rc::clone(albums)));
        ms.set_artist_channels(ModelRc::from(Rc::clone(&ui.artist_channels)));
        ms.set_artist_releases(ModelRc::from(Rc::clone(&ui.artist_releases)));
        let sorts: Vec<SharedString> = SORTS.iter().map(|(s, _)| (*s).into()).collect();
        ms.set_sort_options(ModelRc::new(VecModel::from(sorts)));
        ui
    }

    /// Show another bot: its lists are read again.
    fn set_bot(&self, bot: Option<u16>) {
        {
            let mut l = self.local.borrow_mut();
            if l.bot == bot {
                return;
            }
            *l = WinLocal {
                bot,
                busy: l.busy,
                generation: l.generation.map(|g| g + 1),
                on_screen: l.on_screen,
                cards_on_screen: l.cards_on_screen,
                ..WinLocal::default()
            };
        }
        for list in LISTS {
            self.model(list).set_vec(Vec::new());
        }
        self.found_queue.set_vec(Vec::new());
        for model in [
            &self.playlist_cards,
            &self.artist_cards,
            &self.album_cards,
            &self.rail,
        ]
        .into_iter()
        .chain(&self.found_cards)
        .chain(&self.online_cards)
        {
            model.set_vec(Vec::new());
        }
        self.album_sections.set_vec(Vec::new());
        self.artist_channels.set_vec(Vec::new());
        self.artist_releases.set_vec(Vec::new());
        self.volume_timer.stop();
        let ms = self.state();
        ms.set_add_text("".into());
        ms.set_search_open(false);
        ms.set_search_return(false);
        ms.set_search_group(0);
        ms.set_search_loading(false);
        ms.set_found_loading(false);
        ms.set_artist_open(false);
        ms.set_artist_loading(false);
        ms.set_artist_importing(false);
        ms.set_playlist_id(-1);
        ms.set_artist_name("".into());
        ms.set_playlist_query("".into());
        ms.set_artist_filter("".into());
        ms.set_playlist_item_query("".into());
        ms.set_queue_query("".into());
        ms.set_playlist_total_items(0);
        ms.set_playlist_count(0);
        ms.set_artist_count(0);
        ms.set_album_count(0);
        ms.set_selected_count(0);
        ms.set_drag_active(false);
        ms.set_menu(MusicMenu::None);
        ms.set_picker_open(false);
        ms.set_duplicates_open(false);
        ms.set_prompt(MusicPrompt::None);
        ms.set_confirm_open(false);
        ms.set_has_art(false);
        ms.set_art(slint::Image::default());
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
