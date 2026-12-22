//! The chickens on the sidebar ledge: a small, quiet decoration above the voice dock.
//!
//! Maps the channel's `RoamSnapshot` onto `CoopState.roam-chickens` through [`Ledge`], which
//! decides how little of it is shown. `RoamLedge` (Slint) reports the room it has, zero while
//! it is hidden. The only timer is a single shot for the next visible change, so a ledge where
//! everyone stands costs nothing.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use mumina_client_core::chicken::{
    Chicken, CoopRequest, ROAM_SCALE, RoamAction, RoamItemKind, RoamPose, RoamSnapshot,
};
use mumina_client_core::{ChickenSfx, CoopView};
use slint::ComponentHandle;

use super::roam_ledge::{Ledge, Seen};
use super::{ensure, play_session_cluck, send, state};
use crate::app::App;
use crate::{MenuState, RoamChickenRow};

#[derive(Default)]
pub struct RoamUi {
    inner: RefCell<Inner>,
    /// Fires when the ledge next looks different.
    timer: slint::Timer,
}

struct Inner {
    enabled: bool,
    /// Width of the ledge in logical pixels, 0 while it is hidden.
    room: f32,
    target: RoamSnapshot,
    ledge: Ledge,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            enabled: true,
            room: 0.0,
            target: RoamSnapshot::default(),
            ledge: Ledge::default(),
        }
    }
}

pub fn install(app: &Rc<App>) {
    let st = state(app);
    let weak = Rc::downgrade(app);
    st.on_roam_room(move |room| {
        if let Some(app) = weak.upgrade() {
            app.coop.roam.inner.borrow_mut().room = room;
            refresh(&app);
        }
    });
    let weak = Rc::downgrade(app);
    st.on_roam_pet(move |session| {
        if let Some(app) = weak.upgrade() {
            pet(&app, session);
        }
    });
    let weak = Rc::downgrade(app);
    st.on_roam_feed(move |session| {
        if let Some(app) = weak.upgrade() {
            feed(&app, session);
        }
    });
    let weak = Rc::downgrade(app);
    st.on_roam_open_menu(move |session, x, y| {
        if let Some(app) = weak.upgrade() {
            open_menu(&app, session, x, y);
        }
    });
    let weak = Rc::downgrade(app);
    st.on_roam_hide(move || {
        if let Some(app) = weak.upgrade() {
            set_enabled(&app, false);
            persist(&app, false);
        }
    });
}

pub fn enabled(app: &App) -> bool {
    app.coop.roam.inner.borrow().enabled
}

/// Apply the persisted `roaming_chickens` setting when snapshots arrive.
pub fn on_settings(app: &Rc<App>, roam_enabled: bool) {
    if enabled(app) != roam_enabled {
        set_enabled(app, roam_enabled);
    }
}

/// Called when a coop stream successfully opens.
pub fn on_stream_opened(app: &Rc<App>) {
    if cfg!(not(target_os = "android")) && enabled(app) {
        tell_server(app, true);
    }
}

/// Forget the room's chickens (roaming turned off or the session ended).
pub fn reset(app: &Rc<App>) {
    {
        let mut inner = app.coop.roam.inner.borrow_mut();
        inner.target = RoamSnapshot::default();
        inner.ledge = Ledge::default();
    }
    refresh(app);
}

/// The coop view changed: take over its roaming snapshot and the chickens' looks.
pub fn on_view(app: &Rc<App>, snap: &RoamSnapshot) {
    if !enabled(app) {
        return;
    }
    app.coop.roam.inner.borrow_mut().target = snap.clone();
    refresh(app);
}

/// Petting: a little hop, a heart and one sound (its cluck if it has one).
fn pet(app: &Rc<App>, session: i32) {
    let id = session as u16;
    app.coop
        .roam
        .inner
        .borrow_mut()
        .ledge
        .pet(id, Instant::now());
    refresh(app);
    send(app, CoopRequest::RoamAct(RoamAction::Pet { target: id }));
    let has_cluck = chicken_of(&app.coop.local.borrow().view, app.session_id(), id)
        .is_some_and(|(c, _)| c.has_cluck);
    if has_cluck {
        play_session_cluck(app, session);
    } else {
        app.ctrl.play_chicken_sfx(ChickenSfx::Cluck);
    }
}

/// Toss some seeds in front of a chicken.
fn feed(app: &Rc<App>, session: i32) {
    let id = session as u16;
    let at = {
        let mut inner = app.coop.roam.inner.borrow_mut();
        inner.ledge.feed(id, Instant::now());
        inner
            .target
            .chickens
            .iter()
            .find(|c| c.session_id == id)
            .map(|c| (c.x, c.y))
    };
    refresh(app);
    if let Some((x, y)) = at {
        send(
            app,
            CoopRequest::RoamAct(RoamAction::Place {
                kind: RoamItemKind::Seeds,
                x,
                y,
            }),
        );
    }
    app.ctrl.play_chicken_sfx(ChickenSfx::Nibble);
}

/// Open the context menu of a chicken (`MenuState.kind == 4`).
fn open_menu(app: &Rc<App>, session: i32, x: f32, y: f32) {
    let view = Arc::clone(&app.coop.local.borrow().view);
    let mine = app.session_id();
    let id = session as u16;
    let Some((chicken, owner)) = chicken_of(&view, mine, id) else {
        return;
    };
    let hatched = |c: &Chicken| c.level().is_some();
    let can_challenge = mine != Some(id)
        && view.me.as_ref().is_some_and(hatched)
        && hatched(chicken)
        && view.players.iter().any(|p| p.session_id == id && !p.busy);
    let m = app.ui.global::<MenuState>();
    m.set_title(format!("{} ({owner})", chicken.name).into());
    m.set_x(x);
    m.set_y(y);
    m.set_roam_session(session);
    m.set_roam_can_cluck(chicken.has_cluck);
    m.set_roam_can_challenge(can_challenge);
    m.set_kind(4);
}

fn set_enabled(app: &Rc<App>, on: bool) {
    app.coop.roam.inner.borrow_mut().enabled = on;
    if on {
        ensure(app, true);
    }
    tell_server(app, on);
    reset(app);
}

fn tell_server(app: &App, enabled: bool) {
    if let Some(coop) = &app.coop.local.borrow().coop {
        let _ = coop.send(CoopRequest::SetRoaming { enabled });
    }
}

fn persist(app: &Rc<App>, on: bool) {
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let mut s = ctrl.settings().await;
            if s.roaming_chickens != on {
                s.roaming_chickens = on;
                let _ = ctrl.update_settings(s).await;
            }
        },
        |_, _| {},
    );
}

/// A session's chicken and its owner's name ("You" for mine), once their details arrived.
fn chicken_of(view: &CoopView, mine: Option<u16>, session: u16) -> Option<(&Chicken, &str)> {
    if mine == Some(session) {
        return Some((view.me.as_ref()?, "You"));
    }
    view.players
        .iter()
        .find(|p| p.session_id == session)
        .map(|p| (&p.chicken, p.nickname.as_str()))
}

/// Redraw the ledge and wake up again when it next changes on its own.
fn refresh(app: &Rc<App>) {
    let now = Instant::now();
    let mine = app.session_id();
    let (rows, next) = {
        let inner = &mut *app.coop.roam.inner.borrow_mut();
        let local = &mut *app.coop.local.borrow_mut();
        let view = Arc::clone(&local.view);
        let mut seen: Vec<Seen> = inner
            .target
            .chickens
            .iter()
            .filter_map(|c| {
                let (chicken, _) = chicken_of(&view, mine, c.session_id)?;
                Some(Seen {
                    session: c.session_id,
                    x: f32::from(c.x) / f32::from(ROAM_SCALE),
                    facing_left: c.facing_left,
                    asleep: c.pose == RoamPose::Sleep,
                    egg: chicken.level().is_none(),
                })
            })
            .collect();
        // Mine first; the rest keep the server's order.
        seen.sort_by_key(|s| mine != Some(s.session));
        let next = inner.ledge.update(&seen, inner.room, now);
        let mut rows = Vec::new();
        for spot in inner.ledge.spots(now) {
            let Some((chicken, owner)) = chicken_of(&view, mine, spot.session) else {
                continue;
            };
            rows.push(RoamChickenRow {
                session_id: i32::from(spot.session),
                name: chicken.name.as_str().into(),
                owner: owner.into(),
                x: spot.x,
                bob: spot.bob,
                sprite: local.art.chicken(chicken, spot.facing_left),
                facing_left: spot.facing_left,
                heart: spot.heart,
                eating: spot.eating,
                dozing: spot.dozing,
            });
        }
        (rows, next)
    };
    let st = state(app);
    crate::ui_util::sync_model_prop(st.get_roam_chickens(), |m| st.set_roam_chickens(m), rows);
    let timer = &app.coop.roam.timer;
    match next {
        Some(wait) => {
            let weak = Rc::downgrade(app);
            timer.start(slint::TimerMode::SingleShot, wait, move || {
                if let Some(app) = weak.upgrade() {
                    refresh(&app);
                }
            });
        }
        None => timer.stop(),
    }
}
