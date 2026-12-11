//! The Music window: now playing, queue, history, the bot's cached library and saved playlists.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::BotPanelsStatus;
use mumina_protocol::{
    BotPanelResponse, MusicHistoryEntry, MusicLibraryEntry, MusicLibrarySort, MusicPanel,
    MusicPlacement, MusicPlaylistItem, MusicPlaylistSummary, MusicRepeat, MusicRequest,
    MusicResponse, MusicSource, MusicStatus,
};
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::{ART_PX, ROW_PX, rows, thumb};
use crate::app::App;
use crate::{MusicPlaylistRow, MusicRow, MusicState, MusicWindow};

/// Songs per history or library page.
const PAGE: u16 = 100;
/// Ignore panel positions this long after a seek so the slider does not jump back.
const SEEK_HOLD: Duration = Duration::from_millis(1500);
/// Wait this long after the last keystroke before searching the library.
const SEARCH_DELAY: Duration = Duration::from_millis(250);

const TAB_QUEUE: i32 = 0;
const TAB_HISTORY: i32 = 1;
const TAB_LIBRARY: i32 = 2;
const TAB_PLAYLISTS: i32 = 3;

const SORTS: [(&str, MusicLibrarySort); 4] = [
    ("Recently played", MusicLibrarySort::Recent),
    ("Most played", MusicLibrarySort::MostPlayed),
    ("Title", MusicLibrarySort::Title),
    ("Recently added", MusicLibrarySort::Added),
];

pub struct MusicWin {
    win: MusicWindow,
    local: RefCell<WinLocal>,
    queue: Rc<VecModel<MusicRow>>,
    history: Rc<VecModel<MusicRow>>,
    library: Rc<VecModel<MusicRow>>,
    items: Rc<VecModel<MusicRow>>,
    playlists: Rc<VecModel<MusicPlaylistRow>>,
    search_timer: slint::Timer,
}

#[derive(Default)]
struct WinLocal {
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
    /// Lists read for the shown bot (history, library, playlists).
    loaded: [bool; 3],
    /// Bumped per list so answers for an older request are dropped.
    generation: [u64; 4],
    /// What the lists were last refreshed for: current song and library size.
    seen_current: Option<String>,
    seen_library: u32,
    seen_volume: Option<u8>,
    seek_hold: Option<Instant>,
    /// Song the "Add to playlist" picker is for.
    picker_source: Option<MusicSource>,
    /// A new playlist created from the picker gets this song.
    add_after_create: Option<MusicSource>,
    busy: u32,
}

const GEN_HISTORY: usize = 0;
const GEN_LIBRARY: usize = 1;
const GEN_PLAYLISTS: usize = 2;
const GEN_ITEMS: usize = 3;

/// Show the Music window (creating it on first use), on `bot` if given.
pub fn open_for(app: &Rc<App>, bot: Option<u16>) {
    let existing = app.music.win.borrow().clone();
    let ui = if let Some(ui) = existing {
        let _ = ui.win.show();
        ui.win.window().with_winit_window(|w| w.focus_window());
        ui
    } else {
        let win = match MusicWindow::new() {
            Ok(w) => w,
            Err(e) => {
                app.error(format!("Cannot open the Music window: {e}"));
                return;
            }
        };
        let ui = Rc::new(MusicWin {
            win,
            local: RefCell::new(WinLocal::default()),
            queue: Rc::new(VecModel::default()),
            history: Rc::new(VecModel::default()),
            library: Rc::new(VecModel::default()),
            items: Rc::new(VecModel::default()),
            playlists: Rc::new(VecModel::default()),
            search_timer: slint::Timer::default(),
        });
        {
            let ms = ui.state();
            ms.set_queue(ModelRc::from(Rc::clone(&ui.queue)));
            ms.set_history(ModelRc::from(Rc::clone(&ui.history)));
            ms.set_library(ModelRc::from(Rc::clone(&ui.library)));
            ms.set_playlist_items(ModelRc::from(Rc::clone(&ui.items)));
            ms.set_playlists(ModelRc::from(Rc::clone(&ui.playlists)));
            let sorts: Vec<SharedString> = SORTS.iter().map(|(s, _)| (*s).into()).collect();
            ms.set_sort_options(ModelRc::new(VecModel::from(sorts)));
        }
        wire(app, &ui);
        *app.music.win.borrow_mut() = Some(Rc::clone(&ui));
        let _ = ui.win.show();
        ui
    };
    if let Some(bot) = bot {
        ui.set_bot(app, Some(bot));
    }
    super::reload(app);
    super::render(app);
}

pub fn close(app: &App) {
    if let Some(ui) = app.music.win.borrow_mut().take() {
        ui.search_timer.stop();
        let _ = ui.win.hide();
    }
}

fn win(app: &App) -> Option<Rc<MusicWin>> {
    app.music.win.borrow().clone()
}

/// The shown bot plays something (the timer moves its seek bar).
pub fn needs_tick(app: &App) -> bool {
    let Some(ui) = win(app) else {
        return false;
    };
    let bot = ui.local.borrow().bot;
    let local = app.music.local.borrow();
    bot.and_then(|b| local.panel(b))
        .and_then(rows::music)
        .is_some_and(|m| m.status == MusicStatus::Playing)
}

/// Move the seek bar.
pub fn tick(app: &Rc<App>) {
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
    let local = app.music.local.borrow();
    let Some(view) = bot.and_then(|b| local.panel(b)) else {
        return;
    };
    let position = local.position(view);
    ms.set_position_ms(position as f32);
    ms.set_position_text(rows::clock(position).into());
}

/// Redraw from the current panels.
pub fn render(app: &Rc<App>) {
    let Some(ui) = win(app) else {
        return;
    };
    let ms = ui.state();
    let (status, bots, bar_bot) = {
        let local = app.music.local.borrow();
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
        let local = app.music.local.borrow();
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

fn empty_text(app: &App, status: Option<&BotPanelsStatus>) -> &'static str {
    if app.music.local.borrow().session.is_none() {
        return "Connect to a server to use its music bots.";
    }
    match status {
        None | Some(BotPanelsStatus::Loading) => "Loading…",
        Some(BotPanelsStatus::Unsupported) => {
            "This server is too old for bot players. Update mumina-server to use the Music window."
        }
        Some(BotPanelsStatus::Failed(_)) => "Could not reach the server's bot players.",
        Some(BotPanelsStatus::Ready) => {
            "No music bot is online. Start mumina-music-bot on the server to play music here."
        }
    }
}

fn channel_name(app: &App, id: u16) -> Option<String> {
    let st = app.st.borrow();
    let snap = st.snap.as_ref()?;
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
pub fn on_thumb(app: &Rc<App>, id: &str) {
    let Some(ui) = win(app) else {
        return;
    };
    let mut parts = id.splitn(3, '|');
    let (Some(bot), Some(px), Some(key)) = (
        parts.next().and_then(|b| b.parse::<u16>().ok()),
        parts.next().and_then(|p| p.parse::<u16>().ok()),
        parts.next(),
    ) else {
        return;
    };
    if ui.local.borrow().bot != Some(bot) {
        return;
    }
    let Some(image) = app.music.local.borrow().thumbs.get(id) else {
        return;
    };
    if px == ART_PX {
        let current = {
            let local = app.music.local.borrow();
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
    for model in [&ui.queue, &ui.history, &ui.library, &ui.items] {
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
}

impl MusicWin {
    fn state(&self) -> MusicState<'_> {
        self.win.global::<MusicState>()
    }

    fn bot(&self) -> Option<u16> {
        self.local.borrow().bot
    }

    /// Show another bot: its lists are read again.
    fn set_bot(&self, app: &Rc<App>, bot: Option<u16>) {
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
        self.playlists.set_vec(Vec::new());
        ms.set_playlist_id(-1);
        ms.set_playlist_title("".into());
        ms.set_playlist_detail("".into());
        ms.set_history_more(false);
        ms.set_library_more(false);
        ms.set_picker_open(false);
        ms.set_prompt_kind(0);
        ms.set_confirm_open(false);
        ms.set_has_art(false);
        ms.set_art(slint::Image::default());
        let _ = app;
    }

    fn render_now_playing(&self, app: &Rc<App>, music: &MusicPanel) {
        let ms = self.state();
        let bot = self.bot().unwrap_or_default();
        ms.set_status(rows::status_code(music.status));
        ms.set_repeat(match music.repeat {
            MusicRepeat::Off => 0,
            MusicRepeat::All => 1,
            MusicRepeat::One => 2,
        });
        ms.set_bot_notice(music.notice.clone().unwrap_or_default().into());
        if self.local.borrow().seen_volume != Some(music.volume_pct) {
            self.local.borrow_mut().seen_volume = Some(music.volume_pct);
            ms.set_volume(f32::from(music.volume_pct));
        }
        let current = music
            .current
            .as_ref()
            .filter(|_| music.status != MusicStatus::Stopped);
        ms.set_has_current(current.is_some());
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

    fn render_queue(&self, app: &Rc<App>, music: &MusicPanel) {
        let ms = self.state();
        let rows = self.with_thumbs(app, rows::queue_rows(music));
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
            summary.push_str(&format!(" ({more} not shown)"));
        }
        let left: u64 = music
            .queue
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                music
                    .current_index
                    .is_none_or(|c| *i as u64 >= u64::from(c))
            })
            .filter_map(|(_, t)| t.duration_ms)
            .sum();
        if left > 0 {
            summary.push_str(&format!(" · {} left", rows::clock(left)));
        }
        ms.set_summary(summary.into());
    }

    /// Re-read history and library when the bot played or cached something new.
    fn refresh_stale_lists(self: &Rc<Self>, app: &Rc<App>, music: &MusicPanel) {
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
    fn with_thumbs(&self, app: &Rc<App>, mut rows: Vec<MusicRow>) -> Vec<MusicRow> {
        let bot = self.bot().unwrap_or_default();
        for row in &mut rows {
            if row.art {
                let id = super::thumb_id(bot, ROW_PX, &row.key);
                if let Some(image) = app.music.local.borrow().thumbs.get(&id) {
                    row.thumb = image;
                    row.has_thumb = true;
                }
            }
        }
        rows
    }

    fn load_tab_if_needed(self: &Rc<Self>, app: &Rc<App>) {
        let loaded = self.local.borrow().loaded;
        let needed = match self.state().get_tab() {
            TAB_HISTORY => !loaded[0],
            TAB_LIBRARY => !loaded[1],
            TAB_PLAYLISTS => !loaded[2],
            _ => false,
        };
        if needed {
            self.load_tab(app);
        }
    }

    fn load_tab(self: &Rc<Self>, app: &Rc<App>) {
        match self.state().get_tab() {
            TAB_HISTORY => self.load_history(app, false),
            TAB_LIBRARY => self.load_library(app, false),
            TAB_PLAYLISTS => self.load_playlists(app),
            _ => {}
        }
    }

    fn next_gen(&self, list: usize) -> u64 {
        let mut l = self.local.borrow_mut();
        l.generation[list] += 1;
        l.generation[list]
    }

    fn current_gen(&self, list: usize) -> u64 {
        self.local.borrow().generation[list]
    }

    fn load_history(self: &Rc<Self>, app: &Rc<App>, more: bool) {
        let Some(bot) = self.bot() else {
            return;
        };
        let offset = if more {
            u32::try_from(self.local.borrow().history.len()).unwrap_or(u32::MAX)
        } else {
            0
        };
        let generation = self.next_gen(GEN_HISTORY);
        self.state().set_list_loading(true);
        let w = Rc::downgrade(self);
        super::send(
            app,
            bot,
            MusicRequest::History {
                offset,
                limit: PAGE,
            },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_HISTORY) != generation {
                    return;
                }
                ui.state().set_list_loading(false);
                match res {
                    Ok(BotPanelResponse::Music(MusicResponse::History { entries, total })) => {
                        {
                            let mut l = ui.local.borrow_mut();
                            if !more {
                                l.history.clear();
                            }
                            l.history.extend(entries);
                            l.history_total = total;
                            l.loaded[0] = true;
                        }
                        let (rows, has_more) = {
                            let l = ui.local.borrow();
                            (
                                rows::history_rows(&l.history, rows::now_ms()),
                                (l.history.len() as u64) < u64::from(l.history_total),
                            )
                        };
                        sync(&ui.history, ui.with_thumbs(app, rows));
                        ui.state().set_history_more(has_more);
                    }
                    Ok(_) => ui.show_error("The bot gave an unexpected answer."),
                    Err(e) => ui.show_error(&e),
                }
            },
        );
    }

    fn load_library(self: &Rc<Self>, app: &Rc<App>, more: bool) {
        let Some(bot) = self.bot() else {
            return;
        };
        let ms = self.state();
        let offset = if more {
            u32::try_from(self.local.borrow().library.len()).unwrap_or(u32::MAX)
        } else {
            0
        };
        let sort = usize::try_from(ms.get_library_sort())
            .ok()
            .and_then(|i| SORTS.get(i))
            .map_or(MusicLibrarySort::Recent, |(_, s)| *s);
        let query = ms.get_library_query().trim().to_string();
        let generation = self.next_gen(GEN_LIBRARY);
        ms.set_list_loading(true);
        let w = Rc::downgrade(self);
        super::send(
            app,
            bot,
            MusicRequest::Library {
                query,
                sort,
                offset,
                limit: PAGE,
            },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_LIBRARY) != generation {
                    return;
                }
                ui.state().set_list_loading(false);
                match res {
                    Ok(BotPanelResponse::Music(MusicResponse::Library {
                        entries,
                        total,
                        total_bytes,
                    })) => {
                        {
                            let mut l = ui.local.borrow_mut();
                            if !more {
                                l.library.clear();
                            }
                            l.library.extend(entries);
                            l.library_total = total;
                            l.library_bytes = total_bytes;
                            l.loaded[1] = true;
                        }
                        let (rows, has_more) = {
                            let l = ui.local.borrow();
                            (
                                rows::library_rows(&l.library),
                                (l.library.len() as u64) < u64::from(l.library_total),
                            )
                        };
                        sync(&ui.library, ui.with_thumbs(app, rows));
                        ui.state().set_library_more(has_more);
                    }
                    Ok(_) => ui.show_error("The bot gave an unexpected answer."),
                    Err(e) => ui.show_error(&e),
                }
            },
        );
    }

    fn load_playlists(self: &Rc<Self>, app: &Rc<App>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let generation = self.next_gen(GEN_PLAYLISTS);
        let w = Rc::downgrade(self);
        super::send(app, bot, MusicRequest::Playlists, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            if ui.current_gen(GEN_PLAYLISTS) != generation {
                return;
            }
            match res {
                Ok(BotPanelResponse::Music(MusicResponse::Playlists(lists))) => {
                    sync(&ui.playlists, rows::playlist_rows(&lists));
                    {
                        let mut l = ui.local.borrow_mut();
                        l.playlists = lists;
                        l.loaded[2] = true;
                    }
                    ui.finish_add_after_create(app);
                    // Keep the open playlist if it still exists, else open the first.
                    let selected = i64::from(ui.state().get_playlist_id());
                    let keep = {
                        let l = ui.local.borrow();
                        l.playlists
                            .iter()
                            .find(|p| p.id == selected)
                            .or_else(|| l.playlists.first())
                            .map(|p| p.id)
                    };
                    match keep {
                        Some(id) => ui.select_playlist(app, id),
                        None => {
                            ui.state().set_playlist_id(-1);
                            ui.items.set_vec(Vec::new());
                        }
                    }
                }
                Ok(_) => ui.show_error("The bot gave an unexpected answer."),
                Err(e) => ui.show_error(&e),
            }
        });
    }

    fn select_playlist(self: &Rc<Self>, app: &Rc<App>, id: i64) {
        let Some(bot) = self.bot() else {
            return;
        };
        let ms = self.state();
        let previous = i64::from(ms.get_playlist_id());
        ms.set_playlist_id(i32::try_from(id).unwrap_or(-1));
        if let Some(p) = self.local.borrow().playlists.iter().find(|p| p.id == id) {
            ms.set_playlist_title(p.name.clone().into());
            ms.set_playlist_detail(rows::playlist_detail(p).into());
        }
        if previous != id {
            self.items.set_vec(Vec::new());
        }
        let generation = self.next_gen(GEN_ITEMS);
        let w = Rc::downgrade(self);
        super::send(
            app,
            bot,
            MusicRequest::PlaylistItems { playlist_id: id },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_ITEMS) != generation {
                    return;
                }
                match res {
                    Ok(BotPanelResponse::Music(MusicResponse::PlaylistItems { items, .. })) => {
                        let rows = ui.with_thumbs(app, rows::playlist_item_rows(&items));
                        sync(&ui.items, rows);
                        ui.local.borrow_mut().items = items;
                    }
                    Ok(_) => ui.show_error("The bot gave an unexpected answer."),
                    Err(e) => ui.show_error(&e),
                }
            },
        );
    }

    fn show_error(&self, message: &str) {
        let ms = self.state();
        ms.set_notice("".into());
        ms.set_error(message.into());
    }

    fn show_notice(&self, message: &str) {
        let ms = self.state();
        ms.set_error("".into());
        ms.set_notice(message.into());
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
        app: &Rc<App>,
        request: MusicRequest,
        after: impl FnOnce(&Rc<Self>, &Rc<App>) + 'static,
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
                        ui.show_notice(&m);
                    }
                    after(&ui, app);
                }
                Ok(BotPanelResponse::Failed { message }) => ui.show_error(&message),
                Ok(_) => after(&ui, app),
                Err(e) => ui.show_error(&e),
            }
        });
    }

    fn panel(&self, app: &App) -> Option<MusicPanel> {
        let bot = self.bot()?;
        let local = app.music.local.borrow();
        local.panel(bot).and_then(rows::music).cloned()
    }

    fn transport(self: &Rc<Self>, app: &Rc<App>, action: i32) {
        let Some(music) = self.panel(app) else {
            return;
        };
        let request = match action {
            0 if music.status == MusicStatus::Playing => MusicRequest::Pause,
            0 => MusicRequest::Resume,
            1 => MusicRequest::Stop,
            2 => MusicRequest::Next,
            3 => MusicRequest::Previous,
            4 => MusicRequest::Shuffle,
            5 => MusicRequest::SetRepeat(match music.repeat {
                MusicRepeat::Off => MusicRepeat::All,
                MusicRepeat::All => MusicRepeat::One,
                MusicRepeat::One => MusicRepeat::Off,
            }),
            6 => MusicRequest::ClearQueue,
            _ => return,
        };
        self.act(app, request, |_, _| {});
    }

    fn add(self: &Rc<Self>, app: &Rc<App>, placement: i32) {
        let ms = self.state();
        let text = ms.get_add_text().trim().to_string();
        if text.is_empty() {
            return;
        }
        let source = if looks_like_link(&text) {
            MusicSource::Link { url: text }
        } else {
            MusicSource::Search { query: text }
        };
        self.act(
            app,
            MusicRequest::Enqueue {
                source,
                placement: placement_of(placement),
            },
            |ui, _| ui.state().set_add_text("".into()),
        );
    }

    fn row_action(self: &Rc<Self>, app: &Rc<App>, list: i32, id: i32, action: i32) {
        let source = match list {
            0 => match u32::try_from(id) {
                Ok(index) => MusicSource::Queue { index },
                Err(_) => return,
            },
            1 => MusicSource::History {
                entry_id: i64::from(id),
            },
            2 => MusicSource::Library {
                track_id: i64::from(id),
            },
            3 => MusicSource::PlaylistItem {
                playlist_id: i64::from(self.state().get_playlist_id()),
                item_id: i64::from(id),
            },
            _ => return,
        };
        let index = u32::try_from(id).unwrap_or(0);
        let request = match (list, action) {
            (0, 0) => MusicRequest::PlayQueued { index },
            (0, 3) => MusicRequest::RemoveQueued { index },
            (0, 4) if index > 0 => MusicRequest::MoveQueued {
                from: index,
                to: index - 1,
            },
            (0, 5) => MusicRequest::MoveQueued {
                from: index,
                to: index + 1,
            },
            (3, 3) => MusicRequest::RemoveFromPlaylist {
                playlist_id: i64::from(self.state().get_playlist_id()),
                item_id: i64::from(id),
            },
            (_, 6) => {
                self.open_picker(app, source);
                return;
            }
            (_, 0..=2) => MusicRequest::Enqueue {
                source,
                placement: match action {
                    0 => MusicPlacement::Now,
                    2 => MusicPlacement::Next,
                    _ => MusicPlacement::End,
                },
            },
            _ => return,
        };
        let playlist_edit = list == 3 && action == 3;
        self.act(app, request, move |ui, app| {
            if playlist_edit {
                ui.load_playlists(app);
            }
        });
    }

    fn open_picker(self: &Rc<Self>, app: &Rc<App>, source: MusicSource) {
        let title = self.song_title(app, &source).unwrap_or_default();
        self.local.borrow_mut().picker_source = Some(source);
        let ms = self.state();
        ms.set_picker_song(title.into());
        ms.set_picker_open(true);
        if !self.local.borrow().loaded[2] {
            self.load_playlists(app);
        }
    }

    fn song_title(&self, app: &App, source: &MusicSource) -> Option<String> {
        let l = self.local.borrow();
        match source {
            MusicSource::Queue { index } => {
                let panel = self.panel(app)?;
                panel.queue.get(*index as usize).map(|t| t.title.clone())
            }
            MusicSource::History { entry_id } => l
                .history
                .iter()
                .find(|e| e.id == *entry_id)
                .map(|e| e.track.title.clone()),
            MusicSource::Library { track_id } => l
                .library
                .iter()
                .find(|e| e.id == *track_id)
                .map(|e| e.track.title.clone()),
            MusicSource::PlaylistItem { item_id, .. } => l
                .items
                .iter()
                .find(|i| i.id == *item_id)
                .map(|i| i.track.title.clone()),
            _ => None,
        }
    }

    fn pick_playlist(self: &Rc<Self>, app: &Rc<App>, id: i32) {
        let ms = self.state();
        ms.set_picker_open(false);
        let Some(source) = self.local.borrow_mut().picker_source.take() else {
            return;
        };
        if id < 0 {
            self.local.borrow_mut().add_after_create = Some(source);
            ms.set_prompt_text("".into());
            ms.set_prompt_kind(1);
            return;
        }
        self.act(
            app,
            MusicRequest::AddToPlaylist {
                playlist_id: i64::from(id),
                source,
            },
            |ui, app| ui.load_playlists(app),
        );
    }

    /// After "New playlist…" from the picker: add the song to the playlist just made.
    fn finish_add_after_create(self: &Rc<Self>, app: &Rc<App>) {
        let Some(source) = self.local.borrow_mut().add_after_create.take() else {
            return;
        };
        let wanted = self.state().get_prompt_text().trim().to_lowercase();
        let id = self
            .local
            .borrow()
            .playlists
            .iter()
            .find(|p| p.name.to_lowercase() == wanted)
            .map(|p| p.id);
        if let Some(playlist_id) = id {
            self.act(
                app,
                MusicRequest::AddToPlaylist {
                    playlist_id,
                    source,
                },
                |ui, app| ui.load_playlists(app),
            );
        }
    }

    fn playlist_action(self: &Rc<Self>, app: &Rc<App>, action: i32) {
        let ms = self.state();
        let id = i64::from(ms.get_playlist_id());
        match action {
            0 | 1 if id >= 0 => self.act(
                app,
                MusicRequest::Enqueue {
                    source: MusicSource::Playlist { playlist_id: id },
                    placement: if action == 1 {
                        MusicPlacement::Now
                    } else {
                        MusicPlacement::End
                    },
                },
                |_, _| {},
            ),
            2 if id >= 0 => {
                ms.set_prompt_text(ms.get_playlist_title());
                ms.set_prompt_kind(3);
            }
            3 if id >= 0 => {
                ms.set_confirm_text(
                    format!(
                        "Delete the playlist \"{}\"? Its songs stay in the library.",
                        ms.get_playlist_title()
                    )
                    .into(),
                );
                ms.set_confirm_open(true);
            }
            4 | 5 => {
                self.local.borrow_mut().add_after_create = None;
                ms.set_prompt_text("".into());
                ms.set_prompt_kind(if action == 4 { 1 } else { 2 });
            }
            _ => {}
        }
    }

    fn prompt_accept(self: &Rc<Self>, app: &Rc<App>) {
        let ms = self.state();
        let name = ms.get_prompt_text().trim().to_string();
        let kind = ms.get_prompt_kind();
        if name.is_empty() {
            return;
        }
        ms.set_prompt_kind(0);
        let request = match kind {
            1 | 2 => MusicRequest::CreatePlaylist {
                name,
                from_queue: kind == 2,
            },
            3 => MusicRequest::RenamePlaylist {
                playlist_id: i64::from(ms.get_playlist_id()),
                name,
            },
            _ => return,
        };
        if kind == 2 || kind == 1 {
            // A new playlist opens in the Playlists tab.
            ms.set_tab(TAB_PLAYLISTS);
            ms.set_playlist_id(-1);
        }
        let created = kind != 3;
        self.act(app, request, move |ui, app| {
            if created {
                ui.select_new_playlist_after_load(app);
            } else {
                ui.load_playlists(app);
            }
        });
    }

    /// Reload the playlists and open the one named in the prompt.
    fn select_new_playlist_after_load(self: &Rc<Self>, app: &Rc<App>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let wanted = self.state().get_prompt_text().trim().to_lowercase();
        let w = Rc::downgrade(self);
        super::send(app, bot, MusicRequest::Playlists, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            if let Ok(BotPanelResponse::Music(MusicResponse::Playlists(lists))) = res
                && let Some(p) = lists.iter().find(|p| p.name.to_lowercase() == wanted)
            {
                ui.state()
                    .set_playlist_id(i32::try_from(p.id).unwrap_or(-1));
            }
            ui.load_playlists(app);
        });
    }

    fn confirm_accept(self: &Rc<Self>, app: &Rc<App>) {
        let ms = self.state();
        ms.set_confirm_open(false);
        let id = i64::from(ms.get_playlist_id());
        if id < 0 {
            return;
        }
        self.act(
            app,
            MusicRequest::DeletePlaylist { playlist_id: id },
            |ui, app| {
                ui.state().set_playlist_id(-1);
                ui.load_playlists(app);
            },
        );
    }

    fn seek(self: &Rc<Self>, app: &Rc<App>, position: f32) {
        self.local.borrow_mut().seek_hold = Some(Instant::now());
        let position_ms = position.max(0.0) as u64;
        self.state()
            .set_position_text(rows::clock(position_ms).into());
        self.act(app, MusicRequest::Seek { position_ms }, |ui, _| {
            // Follow the bot again once its new position has arrived.
            ui.local.borrow_mut().seek_hold = Some(Instant::now() - SEEK_HOLD / 2);
        });
    }
}

/// Update `model` to `rows`, touching only rows that changed (keeps scroll and hover).
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    let old = model.row_count();
    for (i, row) in rows.iter().enumerate() {
        if i < old {
            if model.row_data(i).as_ref() != Some(row) {
                model.set_row_data(i, row.clone());
            }
        } else {
            model.push(row.clone());
        }
    }
    for i in (rows.len()..old).rev() {
        model.remove(i);
    }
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

fn wire(app: &Rc<App>, ui: &Rc<MusicWin>) {
    let ms = ui.state();
    macro_rules! on {
        ($setter:ident, |$ui:ident, $app:ident $(, $arg:ident)*| $body:expr) => {{
            let w = Rc::downgrade(ui);
            let a = Rc::downgrade(app);
            ms.$setter(move |$($arg),*| {
                if let (Some($ui), Some($app)) = (w.upgrade(), a.upgrade()) {
                    $body;
                }
            });
        }};
    }
    on!(on_select_bot, |ui, app, index| {
        let bot = usize::try_from(index)
            .ok()
            .and_then(|i| ui.local.borrow().bots.get(i).copied());
        if bot.is_some() {
            ui.set_bot(&app, bot);
            render(&app);
            super::update_timer(&app);
        }
    });
    on!(on_transport, |ui, app, action| ui.transport(&app, action));
    on!(on_seek, |ui, app, v| ui.seek(&app, v));
    on!(on_seek_preview, |ui, app, v| {
        let _ = &app;
        ui.local.borrow_mut().seek_hold = Some(Instant::now());
        ui.state()
            .set_position_text(rows::clock(v.max(0.0) as u64).into());
    });
    on!(on_set_volume, |ui, app, pct| {
        let pct = u8::try_from(pct.clamp(0, 100)).unwrap_or(100);
        ui.act(&app, MusicRequest::SetVolume { pct }, |_, _| {});
    });
    on!(on_add, |ui, app, placement| ui.add(&app, placement));
    on!(on_tab_changed, |ui, app| ui.load_tab_if_needed(&app));
    on!(on_row_action, |ui, app, list, id, action| ui
        .row_action(&app, list, id, action));
    on!(on_open_link, |ui, app, url| {
        let _ = &ui;
        crate::links::open(&app, &url);
    });
    on!(on_copy_link, |ui, app, url| {
        app.ui.invoke_copy_to_clipboard(url);
        ui.show_notice("Link copied.");
    });
    on!(on_want_thumb, |ui, app, key| {
        if let Some(bot) = ui.bot() {
            let _ = thumb(&app, bot, &key, ROW_PX);
        }
    });
    on!(on_load_more, |ui, app| match ui.state().get_tab() {
        TAB_HISTORY => ui.load_history(&app, true),
        TAB_LIBRARY => ui.load_library(&app, true),
        _ => {}
    });
    on!(on_library_changed, |ui, app| {
        let w = Rc::downgrade(&ui);
        let a = Rc::downgrade(&app);
        ui.search_timer
            .start(slint::TimerMode::SingleShot, SEARCH_DELAY, move || {
                if let (Some(ui), Some(app)) = (w.upgrade(), a.upgrade()) {
                    ui.load_library(&app, false);
                }
            });
    });
    on!(on_select_playlist, |ui, app, id| ui
        .select_playlist(&app, i64::from(id)));
    on!(on_playlist_action, |ui, app, action| ui
        .playlist_action(&app, action));
    on!(on_prompt_accept, |ui, app| ui.prompt_accept(&app));
    on!(on_confirm_accept, |ui, app| ui.confirm_accept(&app));
    on!(on_pick_playlist, |ui, app, id| ui.pick_playlist(&app, id));
    on!(on_refresh, |ui, app| {
        {
            let mut l = ui.local.borrow_mut();
            l.loaded = [false; 3];
        }
        super::reload(&app);
        ui.load_tab(&app);
    });
    on!(on_close_window, |ui, app| {
        let _ = &ui;
        close(&app);
        super::update_timer(&app);
    });

    let w = Rc::downgrade(ui);
    ms.on_drag_window(move || {
        if let Some(ui) = w.upgrade() {
            crate::window::start_move(&ui.win);
        }
    });
    let w = Rc::downgrade(ui);
    ms.on_start_resize(move |dir| {
        if let Some(ui) = w.upgrade() {
            crate::window::start_resize(&ui.win, dir);
        }
    });
    let w = Rc::downgrade(ui);
    ms.on_minimize(move || {
        if let Some(ui) = w.upgrade() {
            ui.win.window().set_minimized(true);
        }
    });
    let w = Rc::downgrade(ui);
    ms.on_toggle_maximize(move || {
        if let Some(ui) = w.upgrade() {
            let win = ui.win.window();
            let next = !win.is_maximized();
            win.set_maximized(next);
            ui.state().set_maximized(next);
        }
    });
    let w = Rc::downgrade(ui);
    ui.win.window().on_winit_window_event(move |window, event| {
        if let Some(ui) = w.upgrade() {
            let ms = ui.state();
            match event {
                WindowEvent::Focused(focused) => ms.set_focused(*focused),
                WindowEvent::Resized(_) => ms.set_maximized(window.is_maximized()),
                _ => {}
            }
        }
        EventResult::Propagate
    });
    let a = Rc::downgrade(app);
    ui.win.window().on_close_requested(move || {
        if let Some(app) = a.upgrade() {
            close(&app);
            super::update_timer(&app);
        }
        slint::CloseRequestResponse::HideWindow
    });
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
