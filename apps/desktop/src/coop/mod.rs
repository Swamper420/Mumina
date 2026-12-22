//! Pet chickens page (`Store.page == 4`): mirrors the core's `CoopView` into `CoopState` and
//! forwards the page's intents as `CoopRequest`s.
//!
//! The coop stream opens the first time the page is shown and stays open while the session
//! lasts, so challenges and hat drops arrive with the page closed too. Updates are driven by
//! `Coop::changed`; the only timers run while a countdown, the page's progress or a
//! cluck recording is on screen.

mod arena;
mod art;
mod battle;
mod battle_art;
mod battle_playback;
mod battle_view;
mod obituary;
pub mod roam;
mod roam_ledge;
mod style;
mod text;
mod view;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mumina_client_core::chicken::{BattleAction, CoopRequest, Encounter};
use mumina_client_core::{ClientSnapshot, Coop, CoopView};
use mumina_protocol::PublicKeyBytes;
use slint::ComponentHandle;

use crate::CoopState;
use crate::app::App;
use crate::pages;

/// How long a toast stays up.
const TOAST_FOR: Duration = Duration::from_secs(6);

/// UI-thread state of the chickens page (lives in `App`).
#[derive(Default)]
pub struct CoopUi {
    local: RefCell<Local>,
    /// Countdowns (challenges, turns, hat claim), once a second while one is shown.
    tick: slint::Timer,
    /// Hatching progress and the daily bonus while the page is shown.
    slow: slint::Timer,
    /// The level meter while a cluck is being recorded.
    meter: slint::Timer,
    toast: slint::Timer,
    pub roam: roam::RoamUi,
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

fn state(app: &App) -> CoopState<'_> {
    app.ui.global::<CoopState>()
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

pub fn install(app: &Rc<App>) {
    let st = state(app);
    st.set_swatches(slint::ModelRc::new(slint::VecModel::from(
        text::SWATCHES
            .iter()
            .map(|&c| text::color(c))
            .collect::<Vec<_>>(),
    )));
    st.set_pattern_palette(slint::ModelRc::new(slint::VecModel::from(
        mumina_client_core::chicken::PATTERN_PALETTE
            .iter()
            .map(|&c| text::color(c))
            .collect::<Vec<_>>(),
    )));
    st.set_name_max(mumina_client_core::chicken::MAX_CHICKEN_NAME_CHARS as i32);
    on!(app, on_open, |app| {
        // Defer past the current pointer dispatch (e.g. context menu `clicked`) before tearing
        // down the menu and constructing `CoopView`.
        let weak = Rc::downgrade(&app);
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(app) = weak.upgrade() {
                open(&app);
            }
        });
    });
    on!(app, on_back, |app| back(&app));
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
        let coop = app.coop.local.borrow().coop.clone();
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
        app.coop.toast.stop();
        state(&app).set_toast("".into());
    });
    style::install(app);
    roam::install(app);
    obituary::install(app);
}

/// Show the page and make sure the stream is open.
fn open(app: &Rc<App>) {
    pages::show(app, pages::COOP);
    ensure(app, true);
    view::apply(app);
    view::progress(app);
    // Someone is waiting for an answer: show it whatever tab was open last.
    if state(app).get_challenge_count() > 0 {
        state(app).set_tab(0);
    }
    let weak = Rc::downgrade(app);
    app.coop.slow.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(30),
        move || {
            if let Some(app) = weak.upgrade() {
                view::progress(&app);
            }
        },
    );
}

/// Leaving the page (Back, Esc, or another page): stop recording and the page-only timer.
pub fn back(app: &Rc<App>) {
    app.coop.slow.stop();
    battle::skip(app);
    style::cancel_recording(app);
    pages::hide(app, pages::COOP);
}

/// Follow the connection: a new or lost session drops the stream; the page reopens it.
pub fn on_snapshot(app: &Rc<App>, snap: &ClientSnapshot) {
    let session = if crate::view::is_connected(snap) {
        snap.session_id
    } else {
        None
    };
    let stale = {
        let l = app.coop.local.borrow();
        (l.coop.is_some() || l.opening) && l.session != session
    };
    if stale {
        reset(app);
        view::apply(app);
        obituary::apply(app);
    }
    roam::on_settings(app, snap.settings.roaming_chickens);
    #[cfg(not(target_os = "android"))]
    let auto_open = session.is_some() && roam::enabled(app);
    #[cfg(target_os = "android")]
    let auto_open = false;
    if (app.store().get_page() == pages::COOP || auto_open) && session.is_some() {
        ensure(app, false);
    }
    state(app).set_connected(session.is_some());
}

/// Drop the stream and everything learned from it.
fn reset(app: &Rc<App>) {
    let generation = app.coop.local.borrow().generation + 1;
    *app.coop.local.borrow_mut() = Local {
        generation,
        ..Local::default()
    };
    app.coop.tick.stop();
    app.coop.meter.stop();
    roam::reset(app);
}

/// Open the stream unless it is open, opening, or the server has no chickens. A stream that
/// closed or failed to open is only retried with `retry` (the page being opened again), so a
/// broken server can't cause a reconnect loop.
fn ensure(app: &Rc<App>, retry: bool) {
    let session = app
        .snapshot()
        .filter(crate::view::is_connected)
        .and_then(|s| s.session_id);
    let Some(session) = session else {
        return;
    };
    let generation = {
        let mut l = app.coop.local.borrow_mut();
        let no_coop =
            l.view.error.as_deref() == Some(mumina_client_core::controller::coop::NO_COOP);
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
    let ctrl = app.ctrl();
    app.spawn(async move { ctrl.open_coop().await }, move |app, res| {
        if app.coop.local.borrow().generation != generation {
            return;
        }
        app.coop.local.borrow_mut().opening = false;
        match res {
            Ok(coop) => {
                let (stop, stopped) = tokio::sync::oneshot::channel();
                {
                    let mut l = app.coop.local.borrow_mut();
                    l.coop = Some(coop.clone());
                    l.stop = Some(stop);
                }
                pump(app, coop, stopped, generation);
                roam::on_stream_opened(app);
                view::apply(app);
                obituary::apply(app);
            }
            Err(e) => {
                app.coop.local.borrow_mut().failed = true;
                state(app).set_status_text(format!("Couldn't open the coop: {e}").into());
            }
        }
    });
}

/// Apply every change of the stream until it closes or is replaced.
fn pump(
    app: &Rc<App>,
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
            if app.coop.local.borrow().generation != generation {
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
fn send(app: &Rc<App>, request: CoopRequest) -> bool {
    let coop = app.coop.local.borrow().coop.clone();
    let sent = coop.is_some_and(|c| c.send(request));
    if !sent {
        toast(app, "The coop isn't reachable right now.", 2);
    }
    sent
}

/// Show a toast (0 info, 1 hat drop, 2 error) for a few seconds.
fn toast(app: &Rc<App>, text: &str, kind: i32) {
    let st = state(app);
    st.set_toast(text.into());
    st.set_toast_kind(kind);
    let weak = Rc::downgrade(app);
    app.coop
        .toast
        .start(slint::TimerMode::SingleShot, TOAST_FOR, move || {
            if let Some(app) = weak.upgrade() {
                state(&app).set_toast("".into());
            }
        });
}

/// Play the cluck of whoever has `session` (me, another player or a fighter).
fn play_session_cluck(app: &Rc<App>, session: i32) {
    let pubkey = {
        let l = app.coop.local.borrow();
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
fn play_cluck(app: &Rc<App>, pubkey: PublicKeyBytes) {
    let coop = app.coop.local.borrow().coop.clone();
    let Some(coop) = coop else {
        return;
    };
    match coop.cluck(pubkey) {
        Some(data) => {
            app.coop.local.borrow_mut().pending_cluck = None;
            app.ctrl.play_cluck(&data);
        }
        None => app.coop.local.borrow_mut().pending_cluck = Some(pubkey),
    }
}
