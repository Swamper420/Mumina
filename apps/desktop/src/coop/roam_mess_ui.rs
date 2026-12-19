//! Slint glue for the roaming overlay's mess (droppings, feathers, eggs, flies): feeds roam
//! snapshots and cursor swipes into the pure `MessBoard`/`MessSpawner`, mirrors the board onto
//! `RoamMessState`, and runs an animation timer only while something actually moves.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::ChickenSfx;
use mumina_client_core::chicken::{Chicken, RoamSnapshot};
use slint::{ComponentHandle, ModelRc};

use super::roam;
use super::roam_mess::{Fly, MessBoard, MessEvent, MessKind, Schedule};
use super::roam_mess_art::MessArt;
use super::roam_mess_spawn::{Look, MessSpawner};
use crate::app::App;
use crate::{RoamFlyRow, RoamMessRow, RoamMessState};

/// Redraw interval while something falls, settles or cracks.
const FAST: Duration = Duration::from_millis(33);
/// Redraw interval while only flies buzz.
const SLOW: Duration = Duration::from_millis(66);

#[derive(Default)]
pub struct MessUi {
    inner: RefCell<Inner>,
    /// Repeating redraw while animating (`FAST` or `SLOW`).
    anim: slint::Timer,
    /// One-shot wake-up when the next dropping grows flies.
    wake: slint::Timer,
}

#[derive(Default)]
struct Inner {
    board: MessBoard,
    spawner: MessSpawner,
    art: MessArt,
    /// Reused per frame to avoid reallocating.
    flies: Vec<Fly>,
}

fn ui(app: &App) -> &MessUi {
    &app.coop.roam.mess
}

pub fn install(app: &Rc<App>) {
    let st = app.ui.global::<RoamMessState>();
    let weak = Rc::downgrade(app);
    st.on_pop_egg(move |id| {
        if let Some(app) = weak.upgrade() {
            let now = Instant::now();
            if ui(&app).inner.borrow_mut().board.pop_egg(id as u32, now) {
                refresh(&app, now);
            }
        }
    });
    let weak = Rc::downgrade(app);
    st.on_hose(move || {
        if let Some(app) = weak.upgrade() {
            let now = Instant::now();
            if ui(&app).inner.borrow_mut().board.hose(now) {
                refresh(&app, now);
            }
        }
    });
}

/// Observe a roam snapshot: chickens may drop, shed or lay something.
pub fn on_snapshot(app: &Rc<App>, snap: &RoamSnapshot, visible: bool) {
    if !visible {
        return;
    }
    let now = Instant::now();
    let looks = looks(app);
    let mess = ui(app);
    let added = {
        let inner = &mut *mess.inner.borrow_mut();
        inner.spawner.observe(snap, &looks, now, &mut inner.board)
    };
    // Also catch up after the overlay was hidden while something was mid-animation.
    let stalled = !mess.anim.running()
        && !mess.wake.running()
        && mess.inner.borrow().board.schedule(now) != Schedule::Idle;
    if added || stalled {
        refresh(app, now);
    }
}

/// Feed a cursor position in layer pixels (`None` = outside the layer).
pub fn on_swipe(app: &Rc<App>, pos: Option<(f32, f32)>, layer: (f32, f32)) {
    let now = Instant::now();
    let changed = ui(app).inner.borrow_mut().board.on_swipe(pos, layer, now);
    if changed {
        refresh(app, now);
    }
}

pub fn clear_swipe_cursor(app: &App) {
    ui(app).inner.borrow_mut().board.clear_swipe_cursor();
}

/// Wipe all mess (roaming turned off or the session ended).
pub fn reset(app: &App) {
    let mess = ui(app);
    mess.anim.stop();
    mess.wake.stop();
    *mess.inner.borrow_mut() = Inner::default();
    let st = app.ui.global::<RoamMessState>();
    st.set_mess(ModelRc::default());
    st.set_flies(ModelRc::default());
    st.set_cleanable(0);
}

fn looks(app: &App) -> HashMap<u16, Look> {
    fn look(c: &Chicken) -> Look {
        Look {
            hatched: c.level().is_some(),
            color: c.color,
            egg_style: c.egg_style,
        }
    }
    let l = app.coop.local.borrow();
    let mut map: HashMap<u16, Look> = l
        .view
        .players
        .iter()
        .map(|p| (p.session_id, look(&p.chicken)))
        .collect();
    if let (Some(sid), Some(me)) = (app.session_id(), l.view.me.as_ref()) {
        map.insert(sid, look(me));
    }
    map
}

/// Advance animations, mirror the board onto `RoamMessState`, and reschedule the timers.
fn refresh(app: &Rc<App>, now: Instant) {
    let mess = ui(app);
    let (rows, fly_rows, cleanable, schedule, events) = {
        let inner = &mut *mess.inner.borrow_mut();
        inner.board.advance(now);
        let art = &mut inner.art;
        let rows: Vec<RoamMessRow> = inner
            .board
            .items()
            .iter()
            .map(|m| {
                let v = m.visual(now);
                let size = m.kind.size_px();
                RoamMessRow {
                    id: m.id as i32,
                    x: m.x,
                    y: m.y,
                    dx: v.dx,
                    dy: v.dy,
                    w: size * v.sx,
                    h: size * v.sy,
                    angle: v.angle,
                    opacity: v.opacity,
                    sprite: art.sprite(m.kind, m.variant, m.tint, v.frame),
                    egg: m.kind == MessKind::Egg && m.popped_at.is_none(),
                }
            })
            .collect();
        inner.board.flies(now, &mut inner.flies);
        let fly_rows: Vec<RoamFlyRow> = inner
            .flies
            .iter()
            .map(|f| RoamFlyRow {
                x: f.x,
                y: f.y,
                dx: f.dx,
                dy: f.dy,
                sprite: art.fly(f.frame),
            })
            .collect();
        (
            rows,
            fly_rows,
            inner.board.cleanable(),
            inner.board.schedule(now),
            inner.board.drain_events(),
        )
    };
    let st = app.ui.global::<RoamMessState>();
    crate::ui_util::sync_model_prop(st.get_mess(), |m| st.set_mess(m), rows);
    crate::ui_util::sync_model_prop(st.get_flies(), |m| st.set_flies(m), fly_rows);
    st.set_cleanable(i32::try_from(cleanable).unwrap_or(i32::MAX));
    on_events(app, &events);
    reschedule(app, schedule, now);
}

/// Mess sound effects: at most one sound per batch, the most notable event wins.
/// Droppings and scrubs are throttled so a messy screen doesn't turn into a drum solo.
fn on_events(app: &Rc<App>, events: &[MessEvent]) {
    thread_local! {
        static LAST: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    }
    let Some((throttled, sfx)) = events.iter().filter_map(mess_sfx).max_by_key(|(t, _)| !*t) else {
        return;
    };
    let now = Instant::now();
    if throttled
        && LAST.with(|l| {
            l.get()
                .is_some_and(|t| now.duration_since(t) < MESS_SFX_GAP)
        })
    {
        return;
    }
    LAST.with(|l| l.set(Some(now)));
    app.ctrl.play_chicken_sfx(sfx);
}

/// Minimum gap between throttled mess sounds (droppings landing, scrubs).
const MESS_SFX_GAP: Duration = Duration::from_millis(1500);

/// The sound for a mess event and whether it is throttled; `None` stays silent.
fn mess_sfx(event: &MessEvent) -> Option<(bool, ChickenSfx)> {
    Some(match event {
        MessEvent::Dropped {
            kind: MessKind::Feather | MessKind::Egg,
        } => return None,
        MessEvent::Dropped {
            kind: MessKind::Plop | MessKind::Dot,
        } => (true, ChickenSfx::Plop),
        MessEvent::Dropped { .. } => (true, ChickenSfx::Splat),
        MessEvent::Cleared { .. } => (true, ChickenSfx::Scrub),
        MessEvent::EggLaid => (false, ChickenSfx::CluckDouble),
        MessEvent::EggPopped => (false, ChickenSfx::EggPop),
        MessEvent::Hosed { .. } => (false, ChickenSfx::Scrub),
    })
}

fn reschedule(app: &Rc<App>, schedule: Schedule, now: Instant) {
    let mess = ui(app);
    let interval = match schedule {
        Schedule::Fast => Some(FAST),
        Schedule::Slow => Some(SLOW),
        Schedule::WakeAt(_) | Schedule::Idle => None,
    };
    match interval {
        Some(iv) if mess.anim.running() => {
            if mess.anim.interval() != iv {
                mess.anim.set_interval(iv);
            }
        }
        Some(iv) => {
            let weak = Rc::downgrade(app);
            mess.anim.start(slint::TimerMode::Repeated, iv, move || {
                if let Some(app) = weak.upgrade() {
                    tick(&app);
                }
            });
        }
        None => mess.anim.stop(),
    }
    if let Schedule::WakeAt(at) = schedule {
        let weak = Rc::downgrade(app);
        let delay = at.saturating_duration_since(now) + Duration::from_millis(5);
        mess.wake
            .start(slint::TimerMode::SingleShot, delay, move || {
                if let Some(app) = weak.upgrade() {
                    tick(&app);
                }
            });
    } else {
        mess.wake.stop();
    }
}

fn tick(app: &Rc<App>) {
    if !roam::is_visible(app) {
        // `on_snapshot` restarts the animation once the overlay is visible again.
        ui(app).anim.stop();
        ui(app).wake.stop();
        return;
    }
    refresh(app, Instant::now());
}
