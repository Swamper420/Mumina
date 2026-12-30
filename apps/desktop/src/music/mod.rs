//! Music bots' players: the now-playing bar in the sidebar and the Music window.
//!
//! All player logic lives in the bot. The core relays its published panel and our requests
//! (`ClientController::bot_panels` / `bot_panel_request`); this maps them onto the `MusicBar`
//! and `MusicState` globals.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::{BotPanelView, BotPanelsStatus, ClientSnapshot};
use mumina_protocol::{
    BotPanelRequest, BotPanelResponse, MusicPanel, MusicRequest, MusicResponse, MusicStatus,
};
use slint::ComponentHandle;

use crate::app::MusicPresenter;
use crate::thumbs::Thumbs;
use crate::{MusicBar, pixels};

mod cards;
mod download;
mod find;
mod queue;
mod rows;
mod selection;
#[cfg(test)]
pub(crate) mod testing;
mod volume;
mod window;

/// Cover art size for the big now-playing picture.
const ART_PX: u16 = 512;
/// Cover art size for a card in a grid.
const CARD_PX: u16 = 256;
/// Cover art size for list rows, mosaics and the sidebar bar.
const ROW_PX: u16 = 128;
/// Progress refresh while something plays.
const TICK: Duration = Duration::from_millis(500);

/// UI-thread state of the music players (lives in `MusicPresenter`).
#[derive(Default)]
pub struct MusicUi {
    local: RefCell<Local>,
    timer: slint::Timer,
    win: RefCell<Option<Rc<window::MusicWin>>>,
    downloads: RefCell<download::Downloads>,
    /// Tests answer for the bot.
    #[cfg(test)]
    pub(crate) bot: testing::FakeBot,
}

#[derive(Default)]
struct Local {
    /// Session whose panels these are.
    session: Option<u16>,
    status: Option<BotPanelsStatus>,
    panels: Vec<BotPanelView>,
    /// When `panels` was read (each panel's `age` was true then).
    read_at: Option<Instant>,
    loading: bool,
    load_again: bool,
    bar_bot: Option<u16>,
    thumbs: Thumbs,
    way: window::way::Way,
}

impl Local {
    fn panel(&self, bot: u16) -> Option<&BotPanelView> {
        self.panels.iter().find(|p| p.bot_session_id == bot)
    }

    /// A panel's playback position now.
    fn position(&self, view: &BotPanelView) -> u64 {
        let since = self.read_at.map_or(Duration::ZERO, |t| t.elapsed());
        rows::music(view).map_or(0, |m| m.position_after(view.age + since))
    }
}

fn thumb_id(bot: u16, px: u16, key: &str) -> String {
    format!("{bot}|{px}|{key}")
}

pub(super) fn parse_thumb_id(id: &str) -> Option<(u16, u16, &str)> {
    let mut parts = id.splitn(3, '|');
    Some((
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?,
    ))
}

/// Show the player on the bot the bar is about.
pub fn open(app: &Rc<MusicPresenter>) {
    let bot = app.model.local.borrow().bar_bot;
    window::open_for(app, bot);
}

pub fn install(app: &Rc<MusicPresenter>) {
    let bar = app.ui.global::<MusicBar>();
    let a = Rc::downgrade(app);
    bar.on_open(move || {
        if let Some(app) = a.upgrade() {
            open(&app);
        }
    });
    let a = Rc::downgrade(app);
    bar.on_play_pause(move || {
        if let Some(app) = a.upgrade() {
            bar_request(&app, |m| {
                if m.status == MusicStatus::Playing {
                    MusicRequest::Pause
                } else {
                    MusicRequest::Resume
                }
            });
        }
    });
    let a = Rc::downgrade(app);
    bar.on_next(move || {
        if let Some(app) = a.upgrade() {
            bar_request(&app, |_| MusicRequest::Next);
        }
    });
    let a = Rc::downgrade(app);
    bar.on_previous(move || {
        if let Some(app) = a.upgrade() {
            bar_request(&app, |_| MusicRequest::Previous);
        }
    });
}

fn bar_request(app: &Rc<MusicPresenter>, make: impl FnOnce(&MusicPanel) -> MusicRequest) {
    let request = {
        let local = app.model.local.borrow();
        local
            .bar_bot
            .and_then(|bot| local.panel(bot).map(|v| (bot, v)))
            .and_then(|(bot, v)| rows::music(v).map(|m| (bot, make(m))))
    };
    if let Some((bot, request)) = request {
        send(app, bot, request, |app, res| {
            if let Err(e) = res {
                app.error(e);
            }
        });
    }
}

/// Send `request` to a music bot; `done` gets its answer on the UI thread.
pub(crate) fn send(
    app: &Rc<MusicPresenter>,
    bot: u16,
    request: MusicRequest,
    done: impl FnOnce(&Rc<MusicPresenter>, Result<BotPanelResponse, String>) + 'static,
) {
    #[cfg(test)]
    if app.model.bot.takes(bot, &request) {
        app.model.bot.asked(request, Box::new(done));
        return;
    }
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            ctrl.bot_panel_request(bot, BotPanelRequest::Music(request))
                .await
                .map_err(|e| e.to_string())
        },
        done,
    );
}

/// Connection or channels changed.
pub fn on_snapshot(app: &Rc<MusicPresenter>, snap: &ClientSnapshot) {
    let connected = crate::view::is_connected(snap);
    let session = snap.session_id.filter(|_| connected);
    let changed = {
        let mut local = app.model.local.borrow_mut();
        if local.session == session {
            false
        } else {
            *local = Local {
                session,
                ..Local::default()
            };
            true
        }
    };
    if changed && session.is_some() {
        reload(app);
    }
    render(app);
}

/// A bot panel was published, changed or removed.
pub fn on_changed(app: &Rc<MusicPresenter>) {
    reload(app);
}

pub fn close(app: &MusicPresenter) {
    app.model.timer.stop();
    window::close(app);
}

/// Leave the player page (Back, Esc, mouse back, or another page opening).
pub fn back(app: &Rc<MusicPresenter>) {
    crate::pages::left(app, crate::PageId::Music);
    window::close(app);
    update_timer(app);
}

fn reload(app: &Rc<MusicPresenter>) {
    {
        let mut local = app.model.local.borrow_mut();
        if local.session.is_none() {
            return;
        }
        if local.loading {
            local.load_again = true;
            return;
        }
        local.loading = true;
    }
    let ctrl = app.ctrl();
    app.spawn(async move { ctrl.bot_panels().await }, |app, res| {
        let again = {
            let mut local = app.model.local.borrow_mut();
            local.loading = false;
            match res {
                Ok(view) => {
                    local.status = Some(view.status);
                    local.panels = view.panels;
                    local.read_at = Some(Instant::now());
                }
                Err(e) => {
                    tracing::debug!("could not read bot panels: {e}");
                    local.panels.clear();
                }
            }
            std::mem::take(&mut local.load_again)
        };
        render(app);
        if again {
            reload(app);
        }
    });
}

/// Redraw the bar and the window from the current panels.
fn render(app: &Rc<MusicPresenter>) {
    render_bar(app);
    window::render(app);
    update_timer(app);
}

fn render_bar(app: &Rc<MusicPresenter>) {
    let bar = app.ui.global::<MusicBar>();
    let (voice, chat) = {
        (
            app.current().and_then(|s| s.current_channel_id),
            u16::try_from(app.store().get_selected_channel()).ok(),
        )
    };
    let shown = {
        let mut local = app.model.local.borrow_mut();
        local.bar_bot = rows::pick_bar_bot(&local.panels, voice, chat);
        local.bar_bot.and_then(|bot| {
            let view = local.panel(bot)?;
            let music = rows::music(view)?.clone();
            Some((bot, view.bot_nickname.clone(), music))
        })
    };
    let Some((bot, nickname, music)) = shown else {
        bar.set_visible(false);
        return;
    };
    bar.set_visible(true);
    bar.set_bot_name(nickname.into());
    bar.set_status(rows::status_code(music.status));
    bar.set_queue_count(i32::try_from(music.queue_total).unwrap_or(i32::MAX));
    let current = music
        .current
        .as_ref()
        .filter(|_| music.status != MusicStatus::Stopped);
    bar.set_title(current.map(|t| t.title.clone()).unwrap_or_default().into());
    bar.set_artist(
        current
            .and_then(|t| t.artist.clone())
            .unwrap_or_default()
            .into(),
    );
    let art = current
        .filter(|t| t.has_thumbnail)
        .and_then(|t| thumb(app, bot, &t.key, ROW_PX));
    bar.set_has_art(art.is_some());
    bar.set_art(art.unwrap_or_default());
    tick_bar(app);
}

fn tick_bar(app: &Rc<MusicPresenter>) {
    let bar = app.ui.global::<MusicBar>();
    let local = app.model.local.borrow();
    let Some(view) = local.bar_bot.and_then(|bot| local.panel(bot)) else {
        return;
    };
    let Some(music) = rows::music(view) else {
        return;
    };
    let duration = music.current.as_ref().and_then(|t| t.duration_ms);
    let active = matches!(music.status, MusicStatus::Playing | MusicStatus::Paused);
    let position = local.position(view);
    let (progress, text) = match (active, duration) {
        (true, Some(d)) if d > 0 => (
            position as f32 / d as f32,
            format!("{} / {}", rows::clock(position), rows::clock(d)),
        ),
        (true, _) => (0.0, rows::clock(position)),
        (false, _) => (0.0, String::new()),
    };
    bar.set_progress(progress);
    bar.set_time_text(text.into());
}

/// Run the progress timer only while something visible is playing.
fn update_timer(app: &Rc<MusicPresenter>) {
    let needed = {
        let local = app.model.local.borrow();
        let bar_playing = local
            .bar_bot
            .and_then(|b| local.panel(b))
            .and_then(rows::music)
            .is_some_and(|m| m.status == MusicStatus::Playing);
        bar_playing || window::needs_tick(app)
    };
    if !needed {
        app.model.timer.stop();
        return;
    }
    if app.model.timer.running() {
        return;
    }
    let a = Rc::downgrade(app);
    app.model
        .timer
        .start(slint::TimerMode::Repeated, TICK, move || {
            if let Some(app) = a.upgrade() {
                tick_bar(&app);
                window::tick(&app);
            }
        });
}

/// A cover image if it is cached; otherwise queue its download and return `None`.
fn thumb(app: &Rc<MusicPresenter>, bot: u16, key: &str, px: u16) -> Option<slint::Image> {
    let id = thumb_id(bot, px, key);
    let ready = app.model.local.borrow().thumbs.get(&id);
    if ready.is_none() {
        app.model.local.borrow_mut().thumbs.want(&id);
        pump_thumbs(app);
    }
    ready
}

fn pump_thumbs(app: &Rc<MusicPresenter>) {
    loop {
        let Some(id) = app.model.local.borrow_mut().thumbs.next() else {
            return;
        };
        let Some((bot, px, key)) = parse_thumb_id(&id) else {
            app.model.local.borrow_mut().thumbs.done(&id, None);
            continue;
        };
        let key = key.to_string();
        let arrived = move |app: &Rc<MusicPresenter>, res: Result<_, String>| {
            let image = res.ok().map(slint::Image::from_rgba8);
            app.model.local.borrow_mut().thumbs.done(&id, image);
            render_bar(app);
            window::on_thumb(app);
            pump_thumbs(app);
        };
        let request = MusicRequest::Thumbnail { key, max_px: px };
        send(app, bot, request, move |app, res| {
            let jpeg = match res {
                Ok(BotPanelResponse::Music(MusicResponse::Thumbnail { jpeg, .. })) => jpeg,
                Ok(_) => return arrived(app, Err("unexpected answer".to_string())),
                Err(e) => return arrived(app, Err(e)),
            };
            let px = u32::from(px);
            let decode = move || pixels::decode_image(&jpeg, px, px);
            #[cfg(test)]
            if app.model.bot.is_on() {
                return arrived(app, decode());
            }
            let decoded = async move {
                tokio::task::spawn_blocking(decode)
                    .await
                    .map_err(|e| e.to_string())?
            };
            app.spawn(decoded, arrived);
        });
    }
}
