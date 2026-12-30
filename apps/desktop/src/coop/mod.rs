//! Pet chickens (`CoopWindow`): mirrors the core's `CoopView` into `CoopState` and forwards the
//! window's intents as `CoopRequest`s.
//!
//! The coop stream opens the first time the window is shown, so nobody gets a chicken without
//! asking. From then on it stays open while connected: challenges reach the Arcade button with
//! the window closed too. Updates are driven by `Coop::changed`; the only timers run while a
//! countdown, the window's progress or a cluck recording is on screen.

mod arena;
mod art;
mod battle;
mod battle_art;
mod battle_playback;
mod battle_view;
mod obituary;
mod style;
mod text;
mod view;

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_chicken::{BattleAction, CoopRequest, Encounter};
use mumina_client_core::ClientSnapshot;
use mumina_games_client::{Coop, CoopView};
use mumina_games_ui::{CoopState, CoopWindow};
use mumina_protocol::PublicKeyBytes;
use slint::ComponentHandle;

use crate::app::ArcadeMenu;
use crate::arcade;

/// How long a toast stays up.
const TOAST_FOR: Duration = Duration::from_secs(6);

/// UI-thread state of the chickens (lives in `Arcade`).
#[derive(Default)]
pub struct CoopUi {
    /// Made when Chickens is first opened, then kept (hidden when closed).
    window: OnceCell<CoopWindow>,
    shown: Cell<bool>,
    local: RefCell<Local>,
    /// Countdowns (challenges, turns, hat claim), once a second while one is shown.
    tick: slint::Timer,
    /// Hatching progress and the daily bonus while the window is shown.
    slow: slint::Timer,
    /// The level meter while a cluck is being recorded.
    meter: slint::Timer,
    toast: slint::Timer,
}

impl CoopUi {
    pub fn close(&self) {
        if let Some(window) = self.window.get() {
            let _ = window.hide();
        }
    }
}

#[derive(Default)]
struct Local {
    coop: Option<Coop>,
    /// Dropping it stops the stream's update pump.
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    /// Session the stream belongs to.
    session: Option<u16>,
    opening: bool,
    /// The last attempt to open the stream failed.
    failed: bool,
    /// Bumped whenever the stream is replaced, so stale completions are ignored.
    generation: u64,
    view: Arc<CoopView>,
    /// Whether `view` has been applied to `CoopState` at least once for this stream.
    applied_once: bool,
    seen: view::Seen,
    clock: view::Clock,
    art: art::Art,
    arena: arena::Local,
    draft: style::Draft,
    cluck: style::Cluck,
    battle: battle::Local,
    /// A cluck to play as soon as it has been fetched.
    pending_cluck: Option<PublicKeyBytes>,
}

/// The window. Everything here but `show_window`, `on_snapshot` and `challenges` runs after it
/// was made.
fn window(app: &ArcadeMenu) -> &CoopWindow {
    app.model.coop.window.get().expect("made by `show_window`")
}

fn state(app: &ArcadeMenu) -> CoopState<'_> {
    window(app).global::<CoopState>()
}

fn shown(app: &ArcadeMenu) -> bool {
    app.model.coop.shown.get()
}

/// Players waiting for my answer to their challenge.
pub fn challenges(app: &ArcadeMenu) -> i32 {
    match app.model.coop.window.get() {
        Some(window) => window.global::<CoopState>().get_challenge_count(),
        None => 0,
    }
}

/// Show how many challenge me, here and on the Arcade button.
fn set_challenges(app: &ArcadeMenu, count: i32) {
    let st = state(app);
    if st.get_challenge_count() != count {
        st.set_challenge_count(count);
        arcade::show_waiting(app);
    }
}

macro_rules! on {
    ($app:expr, $setter:ident, |$a:ident $(, $arg:ident)*| $body:expr) => {{
        let weak = Rc::downgrade($app);
        state($app).$setter(move |$($arg),*| {
            if let Some($a) = weak.upgrade() {
                $body;
            }
        });
    }};
}

/// Set up a new window.
fn install(app: &Rc<ArcadeMenu>) {
    let st = state(app);
    st.set_swatches(slint::ModelRc::new(slint::VecModel::from(
        text::SWATCHES
            .iter()
            .map(|&c| text::color(c))
            .collect::<Vec<_>>(),
    )));
    st.set_pattern_palette(slint::ModelRc::new(slint::VecModel::from(
        mumina_chicken::PATTERN_PALETTE
            .iter()
            .map(|&c| text::color(c))
            .collect::<Vec<_>>(),
    )));
    st.set_name_max(mumina_chicken::MAX_CHICKEN_NAME_CHARS as i32);
    on!(app, on_learn, |app, pick, replace| view::learn(
        &app, pick, replace
    ));
    on!(app, on_challenge, |app, session| send(
        &app,
        CoopRequest::Challenge {
            session_id: session as u16
        }
    ));
    on!(app, on_answer, |app, session, accept| send(
        &app,
        CoopRequest::Answer {
            from: session as u16,
            accept
        }
    ));
    on!(app, on_withdraw, |app| send(&app, CoopRequest::Withdraw));
    on!(app, on_fight_wild, |app, slot| arena::fight(
        &app,
        Encounter::Wild { slot: slot as u8 }
    ));
    on!(app, on_fight_trainer, |app, id| arena::fight(
        &app,
        Encounter::League { trainer: id as u8 }
    ));
    on!(app, on_act, |app, slot| battle::act(&app, slot));
    on!(app, on_skip_playback, |app| battle::skip(&app));
    on!(app, on_forfeit, |app| send(
        &app,
        CoopRequest::Act(BattleAction::Forfeit)
    ));
    on!(app, on_claim, |app, hat| send(
        &app,
        CoopRequest::Claim { hat: hat as u8 }
    ));
    on!(app, on_close_battle, |app| {
        let coop = app.model.coop.local.borrow().coop.clone();
        if let Some(coop) = coop {
            coop.dismiss_battle();
        }
    });
    on!(
        app,
        on_play_player_cluck,
        |app, session| play_session_cluck(&app, session)
    );
    on!(app, on_dismiss_toast, |app| {
        app.model.coop.toast.stop();
        state(&app).set_toast("".into());
    });
    on!(app, on_close_window, |app| {
        app.model.coop.close();
        closed(&app);
    });
    on!(app, on_drag_window, |app| crate::window::start_move(
        window(&app)
    ));
    on!(app, on_start_resize, |app, dir| {
        crate::window::start_resize(window(&app), dir);
    });
    on!(app, on_minimize, |app| crate::window::minimize(window(
        &app
    )));
    on!(app, on_toggle_maximize, |app| {
        let next = crate::window::toggle_maximize(window(&app));
        state(&app).set_maximized(next);
    });
    style::install(app);
    obituary::install(app);
    let (a, b, c) = (Rc::downgrade(app), Rc::downgrade(app), Rc::downgrade(app));
    crate::window::wire_detached_window(
        window(app),
        move |focused| {
            if let Some(app) = a.upgrade() {
                state(&app).set_focused(focused);
                app.model.coop_focus(focused);
            }
        },
        move |maximized| {
            if let Some(app) = b.upgrade() {
                state(&app).set_maximized(maximized);
            }
        },
        move || {
            if let Some(app) = c.upgrade() {
                closed(&app);
            }
        },
        |_| {},
        |_| {},
    );
}

/// Show the window and make sure the stream is open.
pub fn show_window(app: &Rc<ArcadeMenu>) {
    let coop = &app.model.coop;
    if coop.window.get().is_none() {
        let window = match CoopWindow::new() {
            Ok(window) => window,
            Err(e) => {
                app.error(format!("Cannot open the Chickens window: {e}"));
                return;
            }
        };
        arcade::dress(app, &window);
        let _ = coop.window.set(window);
        install(app);
        state(app).set_connected(app.session_id().is_some());
    }
    coop.shown.set(true);
    app.games().set_coop_page_open(true);
    arcade::present(window(app));
    ensure(app, true);
    view::apply(app);
    view::progress(app);
    // Someone is waiting for an answer: show it whatever tab was open last.
    if state(app).get_challenge_count() > 0 {
        state(app).set_tab(0);
    }
    let weak = Rc::downgrade(app);
    app.model.coop.slow.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(30),
        move || {
            if let Some(app) = weak.upgrade() {
                view::progress(&app);
            }
        },
    );
}

/// The window closed: stop recording and the timer only it needs.
fn closed(app: &Rc<ArcadeMenu>) {
    app.model.coop.shown.set(false);
    app.model.coop_focus(false);
    app.games().set_coop_page_open(false);
    app.model.coop.slow.stop();
    battle::skip(app);
    style::cancel_recording(app);
}

/// Follow the connection: a new or lost session drops the stream, and the next one opens it
/// again. Before Chickens was first opened there is nothing to follow.
pub fn on_snapshot(app: &Rc<ArcadeMenu>, snap: &ClientSnapshot) {
    if app.model.coop.window.get().is_none() {
        return;
    }
    let session = if crate::view::is_connected(snap) {
        snap.session_id
    } else {
        None
    };
    let stale = {
        let l = app.model.coop.local.borrow();
        (l.coop.is_some() || l.opening) && l.session != session
    };
    if stale {
        reset(app);
        view::apply(app);
        obituary::apply(app);
    }
    if session.is_some() {
        ensure(app, false);
    }
    state(app).set_connected(session.is_some());
}

/// Drop the stream and everything learned from it.
fn reset(app: &Rc<ArcadeMenu>) {
    let generation = app.model.coop.local.borrow().generation + 1;
    *app.model.coop.local.borrow_mut() = Local {
        generation,
        ..Local::default()
    };
    app.model.coop.tick.stop();
    app.model.coop.meter.stop();
}

/// Open the stream unless it is open, opening, or the server has no chickens. A stream that
/// closed or failed to open is only retried with `retry` (the window being opened again), so a
/// broken server can't cause a reconnect loop.
fn ensure(app: &Rc<ArcadeMenu>, retry: bool) {
    let session = app
        .snapshot()
        .filter(crate::view::is_connected)
        .and_then(|s| s.session_id);
    let Some(session) = session else {
        return;
    };
    let generation = {
        let mut l = app.model.coop.local.borrow_mut();
        let no_coop = l.view.error.as_deref() == Some(mumina_games_client::coop::NO_COOP);
        let open = l.coop.is_some() && !l.view.closed;
        let same = l.session == Some(session);
        let given_up = same && (l.failed || l.view.closed);
        if l.opening || open || (no_coop && same) || (given_up && !retry) {
            return;
        }
        l.failed = false;
        l.stop = None;
        l.coop = None;
        // A new stream starts its news (hat drops, errors) from scratch.
        l.view = Arc::default();
        l.applied_once = false;
        l.seen = view::Seen::default();
        l.opening = true;
        l.session = Some(session);
        l.generation += 1;
        l.generation
    };
    state(app).set_status_text("Connecting to the coop…".into());
    let games = app.games();
    app.spawn(async move { games.open_coop().await }, move |app, res| {
        if app.model.coop.local.borrow().generation != generation {
            return;
        }
        app.model.coop.local.borrow_mut().opening = false;
        match res {
            Ok(coop) => {
                let (stop, stopped) = tokio::sync::oneshot::channel();
                {
                    let mut l = app.model.coop.local.borrow_mut();
                    l.coop = Some(coop.clone());
                    l.stop = Some(stop);
                }
                pump(app, coop, stopped, generation);
                view::apply(app);
                obituary::apply(app);
            }
            Err(e) => {
                app.model.coop.local.borrow_mut().failed = true;
                state(app).set_status_text(format!("Couldn't open the coop: {e}").into());
            }
        }
    });
}

/// Apply every change of the stream until it closes or is replaced.
fn pump(
    app: &Rc<ArcadeMenu>,
    mut coop: Coop,
    mut stopped: tokio::sync::oneshot::Receiver<()>,
    generation: u64,
) {
    let weak = Rc::downgrade(app);
    let spawned = slint::spawn_local(async move {
        loop {
            let more = tokio::select! {
                biased;
                _ = &mut stopped => return,
                more = coop.changed() => more,
            };
            let Some(app) = weak.upgrade() else {
                return;
            };
            if app.model.coop.local.borrow().generation != generation {
                return;
            }
            view::apply(&app);
            obituary::apply(&app);
            if !more {
                return;
            }
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("could not start the coop pump: {e}");
    }
}

/// Queue a request; a closed or flooded stream shows why.
fn send(app: &Rc<ArcadeMenu>, request: CoopRequest) -> bool {
    let coop = app.model.coop.local.borrow().coop.clone();
    let sent = coop.is_some_and(|c| c.send(request));
    if !sent {
        toast(app, "The coop isn't reachable right now.", 2);
    }
    sent
}

/// Show a toast (0 info, 1 hat drop, 2 error) for a few seconds.
fn toast(app: &Rc<ArcadeMenu>, text: &str, kind: i32) {
    let st = state(app);
    st.set_toast(text.into());
    st.set_toast_kind(kind);
    let weak = Rc::downgrade(app);
    app.model
        .coop
        .toast
        .start(slint::TimerMode::SingleShot, TOAST_FOR, move || {
            if let Some(app) = weak.upgrade() {
                state(&app).set_toast("".into());
            }
        });
}

/// Play the cluck of whoever has `session` (me, another player or a fighter).
fn play_session_cluck(app: &Rc<ArcadeMenu>, session: i32) {
    let pubkey = {
        let l = app.model.coop.local.borrow();
        let v = &l.view;
        let me = (app.session_id() == Some(session as u16))
            .then(|| v.me.as_ref().map(|c| c.pubkey))
            .flatten();
        me.or_else(|| {
            v.players
                .iter()
                .find(|p| i32::from(p.session_id) == session)
                .map(|p| p.chicken.pubkey)
        })
        .or_else(|| {
            v.battle.as_ref().and_then(|b| {
                b.fighters
                    .iter()
                    .find(|f| i32::from(f.session_id) == session)
                    .map(|f| f.chicken.pubkey)
            })
        })
    };
    if let Some(pubkey) = pubkey {
        play_cluck(app, pubkey);
    }
}

/// Play a cached cluck now, or once it has been fetched.
fn play_cluck(app: &Rc<ArcadeMenu>, pubkey: PublicKeyBytes) {
    let coop = app.model.coop.local.borrow().coop.clone();
    let Some(coop) = coop else {
        return;
    };
    match coop.cluck(pubkey) {
        Some(data) => {
            app.model.coop.local.borrow_mut().pending_cluck = None;
            app.games().play_cluck(&data);
        }
        None => app.model.coop.local.borrow_mut().pending_cluck = Some(pubkey),
    }
}
