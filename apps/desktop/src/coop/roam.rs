//! Desktop roaming chicken overlay controller: 30 FPS interpolation, cursor forwarding,
//! yard item sprites, right-click menu wiring, and settings persistence.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::chicken::{
    Chicken, CoopRequest, ROAM_SCALE, RoamAction, RoamEmote, RoamItemKind, RoamPose, RoamSnapshot,
};
use slint::{Color, ComponentHandle, ModelRc};

use super::roam_art::RoamArt;
use super::roam_stains::StainTracker;
use super::{ensure, play_session_cluck, send, state};
use crate::app::App;
use crate::{ConnectState, MenuState, RoamChickenRow, RoamItemRow, RoamStainRow, SettingsState};

const INTERP_INTERVAL: Duration = Duration::from_millis(33);
const SERVER_TICK_SECS: f32 = 0.2;
const CURSOR_THROTTLE: Duration = Duration::from_millis(200);
const CURSOR_MIN_MOVE: i32 = 150;
const TITLEBAR_PX: f32 = 30.0;

#[derive(Default)]
pub struct RoamUi {
    inner: RefCell<Inner>,
    timer: slint::Timer,
}

struct Inner {
    enabled: bool,
    started_at: Instant,
    last_tick: u32,
    snap_at: Option<Instant>,
    prev_chickens: HashMap<u16, (f32, f32)>,
    prev_items: HashMap<u32, (f32, f32)>,
    target: RoamSnapshot,
    art: RoamArt,
    stains: StainTracker,
    last_cursor_sent: Option<Instant>,
    last_cursor_pos: Option<(u16, u16)>,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            enabled: true,
            started_at: Instant::now(),
            last_tick: 0,
            snap_at: None,
            prev_chickens: HashMap::new(),
            prev_items: HashMap::new(),
            target: RoamSnapshot::default(),
            art: RoamArt::default(),
            stains: StainTracker::default(),
            last_cursor_sent: None,
            last_cursor_pos: None,
        }
    }
}

pub fn install(app: &Rc<App>) {
    let st = state(app);
    st.set_roam_enabled(true);
    let weak = Rc::downgrade(app);
    st.on_roam_place(move |kind, x, y| {
        if let Some(app) = weak.upgrade() {
            let item = match kind {
                0 => RoamItemKind::Seeds,
                1 => RoamItemKind::Treat,
                2 => RoamItemKind::Water,
                _ => RoamItemKind::Toy,
            };
            send(
                &app,
                CoopRequest::RoamAct(RoamAction::Place {
                    kind: item,
                    x: to_u16(x),
                    y: to_u16(y),
                }),
            );
        }
    });
    let weak = Rc::downgrade(app);
    st.on_roam_call(move |x, y| {
        if let Some(app) = weak.upgrade() {
            send(
                &app,
                CoopRequest::RoamAct(RoamAction::Call {
                    x: to_u16(x),
                    y: to_u16(y),
                }),
            );
        }
    });
    let weak = Rc::downgrade(app);
    st.on_roam_scatter(move |x, y| {
        if let Some(app) = weak.upgrade() {
            send(
                &app,
                CoopRequest::RoamAct(RoamAction::Scatter {
                    x: to_u16(x),
                    y: to_u16(y),
                }),
            );
        }
    });
    let weak = Rc::downgrade(app);
    st.on_roam_pet(move |session| {
        if let Some(app) = weak.upgrade()
            && send(
                &app,
                CoopRequest::RoamAct(RoamAction::Pet {
                    target: session as u16,
                }),
            )
            && session_has_cluck(&app, session)
        {
            play_session_cluck(&app, session);
        }
    });
    let weak = Rc::downgrade(app);
    st.on_roam_clear(move || {
        if let Some(app) = weak.upgrade() {
            send(&app, CoopRequest::RoamAct(RoamAction::ClearItems));
        }
    });
    let weak = Rc::downgrade(app);
    st.on_roam_open_menu(move |session, lx, ly| {
        if let Some(app) = weak.upgrade() {
            open_context_menu(&app, session, lx, ly);
        }
    });
    let weak = Rc::downgrade(app);
    st.on_set_roam_enabled(move |enabled| {
        if let Some(app) = weak.upgrade() {
            set_enabled(&app, enabled, true);
        }
    });
}

pub fn enabled(app: &App) -> bool {
    app.coop.roam.inner.borrow().enabled
}

/// Apply the persisted `roaming_chickens` setting when snapshots arrive.
pub fn on_settings(app: &Rc<App>, roam_enabled: bool) {
    let changed = {
        let inner = app.coop.roam.inner.borrow();
        inner.enabled != roam_enabled
    };
    if changed {
        set_enabled(app, roam_enabled, false);
    }
}

/// Called when a coop stream successfully opens.
pub fn on_stream_opened(app: &Rc<App>) {
    #[cfg(not(target_os = "android"))]
    if enabled(app) {
        let coop = app.coop.local.borrow().coop.clone();
        if let Some(coop) = coop {
            let _ = coop.send(CoopRequest::SetRoaming { enabled: true });
        }
    }
    #[cfg(target_os = "android")]
    let _ = app;
}

/// Clear roaming UI and stop the interpolation timer.
pub fn reset(app: &App) {
    app.coop.roam.timer.stop();
    let enabled = app.coop.roam.inner.borrow().enabled;
    *app.coop.roam.inner.borrow_mut() = Inner {
        enabled,
        ..Inner::default()
    };
    let st = state(app);
    st.set_roam_chickens(ModelRc::default());
    st.set_roam_items(ModelRc::default());
    st.set_roam_stains(ModelRc::default());
}

/// Ingest the latest `RoamSnapshot` from `CoopView` and ensure the interpolation timer matches
/// whether roaming is currently visible.
pub fn on_view(app: &Rc<App>, snap: &RoamSnapshot) {
    let now = Instant::now();
    let visible = is_visible(app);
    let (needs_update, stains_changed) = {
        let mut inner = app.coop.roam.inner.borrow_mut();
        let stains_changed = if visible {
            inner.stains.on_snapshot(snap, now)
        } else {
            false
        };
        if snap.tick == inner.last_tick
            && snap.chickens == inner.target.chickens
            && snap.items == inner.target.items
        {
            (false, stains_changed)
        } else {
            let alpha = alpha_of(&inner, now);
            let mut next_prev_chickens = HashMap::new();
            for c in &inner.target.chickens {
                let (px, py) = inner
                    .prev_chickens
                    .get(&c.session_id)
                    .copied()
                    .unwrap_or((f32::from(c.x), f32::from(c.y)));
                let ix = px + (f32::from(c.x) - px) * alpha;
                let iy = py + (f32::from(c.y) - py) * alpha;
                next_prev_chickens.insert(c.session_id, (ix, iy));
            }
            let mut next_prev_items = HashMap::new();
            for it in &inner.target.items {
                let (px, py) = inner
                    .prev_items
                    .get(&it.id)
                    .copied()
                    .unwrap_or((f32::from(it.x), f32::from(it.y)));
                let ix = px + (f32::from(it.x) - px) * alpha;
                let iy = py + (f32::from(it.y) - py) * alpha;
                next_prev_items.insert(it.id, (ix, iy));
            }
            inner.prev_chickens = next_prev_chickens;
            inner.prev_items = next_prev_items;
            inner.target = snap.clone();
            inner.last_tick = snap.tick;
            inner.snap_at = Some(now);
            (true, stains_changed)
        }
    };
    if stains_changed {
        sync_stains(app);
    }
    if needs_update && visible {
        render_frame(app, now);
    }
    sync_timer(app);
}

fn is_visible(app: &App) -> bool {
    let store = app.store();
    enabled(app) && store.get_connected() && store.get_page() == 0 && !store.get_share_fullscreen()
}

/// Start or stop the 33 ms interpolation timer based on visibility and non-empty state.
pub fn sync_timer(app: &Rc<App>) {
    let should_run = {
        let store = app.store();
        let inner = app.coop.roam.inner.borrow();
        inner.enabled
            && store.get_connected()
            && store.get_page() == 0
            && !store.get_share_fullscreen()
            && !inner.target.chickens.is_empty()
    };
    if should_run {
        if !app.coop.roam.timer.running() {
            let weak = Rc::downgrade(app);
            app.coop
                .roam
                .timer
                .start(slint::TimerMode::Repeated, INTERP_INTERVAL, move || {
                    if let Some(app) = weak.upgrade() {
                        if !enabled(&app)
                            || !app.store().get_connected()
                            || app.store().get_page() != 0
                            || app.store().get_share_fullscreen()
                        {
                            app.coop.roam.timer.stop();
                            return;
                        }
                        render_frame(&app, Instant::now());
                    }
                });
        }
    } else {
        app.coop.roam.timer.stop();
    }
}

/// Handle cursor movement in logical window coordinates: scrub chicken stains immediately
/// on every move event, and forward the cursor position to the server throttled to ≤ 5 Hz.
pub fn on_cursor(app: &Rc<App>, logical_pos: Option<(f32, f32)>) {
    if !is_visible(app) {
        app.coop.roam.inner.borrow_mut().stains.clear_swipe_cursor();
        return;
    }
    // Scrub local stains on every unthrottled move event so swiping feels responsive.
    let ui_blocked = app.ui.global::<MenuState>().get_kind() != 0
        || app.ui.global::<SettingsState>().get_open()
        || app.ui.global::<ConnectState>().get_open();
    let stains_changed = if ui_blocked {
        app.coop.roam.inner.borrow_mut().stains.clear_swipe_cursor();
        false
    } else {
        let (layer_w, layer_h) = layer_size(app);
        let layer_pos = logical_pos
            .filter(|&(_, ly)| ly >= TITLEBAR_PX)
            .map(|(lx, ly)| (lx, ly - TITLEBAR_PX));
        app.coop
            .roam
            .inner
            .borrow_mut()
            .stains
            .on_swipe(layer_pos, layer_w, layer_h)
    };
    if stains_changed {
        sync_stains(app);
    }

    let norm = logical_pos.and_then(|(lx, ly)| normalize_pos(app, lx, ly));
    let now = Instant::now();
    let should_send = {
        let mut inner = app.coop.roam.inner.borrow_mut();
        let transition = norm.is_none() != inner.last_cursor_pos.is_none();
        if !transition
            && inner
                .last_cursor_sent
                .is_some_and(|t| now.saturating_duration_since(t) < CURSOR_THROTTLE)
        {
            false
        } else {
            let moved_enough = match (norm, inner.last_cursor_pos) {
                (Some((x1, y1)), Some((x2, y2))) => {
                    (i32::from(x1) - i32::from(x2)).abs() + (i32::from(y1) - i32::from(y2)).abs()
                        >= CURSOR_MIN_MOVE
                }
                (a, b) => a != b,
            };
            if moved_enough {
                inner.last_cursor_sent = Some(now);
                inner.last_cursor_pos = norm;
                true
            } else {
                false
            }
        }
    };
    if should_send {
        let coop = app.coop.local.borrow().coop.clone();
        if let Some(coop) = coop {
            let _ = coop.send(CoopRequest::RoamCursor { pos: norm });
        }
    }
}

/// Open the roaming chickens context menu (`MenuState.kind == 4`).
pub fn open_context_menu(app: &Rc<App>, target_session: i32, lx: f32, ly: f32) {
    let (nx, ny) = normalize_pos(app, lx, ly).unwrap_or((ROAM_SCALE / 2, ROAM_SCALE / 2));
    let (title, chicken_name, can_cluck, can_challenge) = if target_session >= 0 {
        let l = app.coop.local.borrow();
        let my_sid = app.session_id();
        let is_me = my_sid == Some(target_session as u16);
        let me_hatched = l.view.me.as_ref().is_some_and(|c| c.level().is_some());
        if is_me {
            let c = l.view.me.as_ref();
            let name = c
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Chicken".into());
            let cluck = c.is_some_and(|c| c.has_cluck);
            (name.clone(), name, cluck, false)
        } else if let Some(p) = l
            .view
            .players
            .iter()
            .find(|p| i32::from(p.session_id) == target_session)
        {
            let name = p.chicken.name.clone();
            let cluck = p.chicken.has_cluck;
            let challenge = me_hatched && p.chicken.level().is_some() && !p.busy;
            (format!("{name} ({})", p.nickname), name, cluck, challenge)
        } else {
            ("Chickens".into(), String::new(), false, false)
        }
    } else {
        ("Chickens".into(), String::new(), false, false)
    };

    let m = app.ui.global::<MenuState>();
    m.set_title(title.into());
    m.set_x(lx);
    m.set_y(ly);
    m.set_roam_x(f32::from(nx) / f32::from(ROAM_SCALE));
    m.set_roam_y(f32::from(ny) / f32::from(ROAM_SCALE));
    m.set_roam_session(target_session);
    m.set_roam_chicken_name(chicken_name.into());
    m.set_roam_can_cluck(can_cluck);
    m.set_roam_can_challenge(can_challenge);
    m.set_kind(4);
}

fn set_enabled(app: &Rc<App>, on: bool, persist: bool) {
    {
        let mut inner = app.coop.roam.inner.borrow_mut();
        inner.enabled = on;
        if !on {
            inner.last_cursor_pos = None;
        }
    }
    state(app).set_roam_enabled(on);
    if on {
        ensure(app, true);
        let coop = app.coop.local.borrow().coop.clone();
        if let Some(coop) = coop {
            let _ = coop.send(CoopRequest::SetRoaming { enabled: true });
        }
    } else {
        let coop = app.coop.local.borrow().coop.clone();
        if let Some(coop) = coop {
            let _ = coop.send(CoopRequest::SetRoaming { enabled: false });
        }
        reset(app);
    }
    sync_timer(app);
    if persist {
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
}

fn layer_size(app: &App) -> (f32, f32) {
    let win = app.ui.window();
    let sf = win.scale_factor().max(0.01);
    let size = win.size();
    let w = (size.width as f32 / sf).max(1.0);
    let h = (size.height as f32 / sf - TITLEBAR_PX).max(1.0);
    (w, h)
}

fn normalize_pos(app: &App, lx: f32, ly: f32) -> Option<(u16, u16)> {
    let (w, h) = layer_size(app);
    if ly < TITLEBAR_PX {
        return None;
    }
    let fx = (lx / w).clamp(0.0, 1.0);
    let fy = ((ly - TITLEBAR_PX) / h).clamp(0.0, 1.0);
    Some((
        (fx * f32::from(ROAM_SCALE)).round() as u16,
        (fy * f32::from(ROAM_SCALE)).round() as u16,
    ))
}

fn sync_stains(app: &App) {
    let rows: Vec<RoamStainRow> = {
        let mut inner = app.coop.roam.inner.borrow_mut();
        let inner = &mut *inner;
        inner
            .stains
            .stains()
            .iter()
            .map(|s| RoamStainRow {
                id: s.id as i32,
                x: s.x,
                y: s.y,
                sprite: inner.art.stain(s.variant),
                opacity: s.opacity,
            })
            .collect()
    };
    let st = state(app);
    crate::ui_util::sync_model_prop(st.get_roam_stains(), |m| st.set_roam_stains(m), rows);
}

fn to_u16(norm: f32) -> u16 {
    (norm.clamp(0.0, 1.0) * f32::from(ROAM_SCALE)).round() as u16
}

fn alpha_of(inner: &Inner, now: Instant) -> f32 {
    inner.snap_at.map_or(1.0, |at| {
        (now.saturating_duration_since(at).as_secs_f32() / SERVER_TICK_SECS).clamp(0.0, 1.0)
    })
}

fn session_has_cluck(app: &App, session: i32) -> bool {
    let l = app.coop.local.borrow();
    if app.session_id() == Some(session as u16) {
        return l.view.me.as_ref().is_some_and(|c| c.has_cluck);
    }
    l.view
        .players
        .iter()
        .find(|p| i32::from(p.session_id) == session)
        .is_some_and(|p| p.chicken.has_cluck)
}

fn render_frame(app: &Rc<App>, now: Instant) {
    let my_sid = app.session_id();
    let scale = f32::from(ROAM_SCALE);

    let mut roam_inner = app.coop.roam.inner.borrow_mut();
    let mut coop_local = app.coop.local.borrow_mut();
    let alpha = alpha_of(&roam_inner, now);
    let inner = &mut *roam_inner;
    let local = &mut *coop_local;
    let phase = now
        .saturating_duration_since(inner.started_at)
        .as_secs_f32()
        * 12.0;

    let items: Vec<RoamItemRow> = inner
        .target
        .items
        .iter()
        .map(|it| {
            let (px, py) = inner
                .prev_items
                .get(&it.id)
                .copied()
                .unwrap_or((f32::from(it.x), f32::from(it.y)));
            let x = (px + (f32::from(it.x) - px) * alpha) / scale;
            let y = (py + (f32::from(it.y) - py) * alpha) / scale;
            RoamItemRow {
                id: it.id as i32,
                x,
                y,
                sprite: inner.art.item(it.kind),
                charges: i32::from(it.charges),
            }
        })
        .collect();

    let chickens: Vec<RoamChickenRow> = inner
        .target
        .chickens
        .iter()
        .filter_map(|rc| {
            let (chicken, owner): (&Chicken, &str) = if my_sid == Some(rc.session_id) {
                (local.view.me.as_ref()?, "You")
            } else {
                let p = local
                    .view
                    .players
                    .iter()
                    .find(|p| p.session_id == rc.session_id)?;
                (&p.chicken, p.nickname.as_str())
            };
            let (px, py) = inner
                .prev_chickens
                .get(&rc.session_id)
                .copied()
                .unwrap_or((f32::from(rc.x), f32::from(rc.y)));
            let x = (px + (f32::from(rc.x) - px) * alpha) / scale;
            let y = (py + (f32::from(rc.y) - py) * alpha) / scale;
            let offset = f32::from(rc.session_id) * 1.7;
            let bob = match rc.pose {
                RoamPose::Idle => 0.0,
                RoamPose::Walk => -((phase * 0.7 + offset).sin().abs()) * 2.5,
                RoamPose::Run => -((phase * 1.2 + offset).sin().abs()) * 4.0,
                RoamPose::Peck => ((phase * 1.6 + offset).sin().max(0.0)) * 4.5,
                RoamPose::Hop => -((phase * 1.1 + offset).sin().abs()) * 11.0,
                RoamPose::Sleep => (phase * 0.25 + offset).sin() * 1.0,
            };
            let (emote, emote_color) = emote_badge(rc.emote);
            let sprite = local.art.chicken(chicken, rc.facing_left);
            Some(RoamChickenRow {
                session_id: i32::from(rc.session_id),
                name: chicken.name.clone().into(),
                owner: owner.into(),
                x,
                y,
                bob,
                sprite,
                emote: emote.into(),
                emote_color,
                sleeping: rc.pose == RoamPose::Sleep,
            })
        })
        .collect();

    drop(coop_local);
    drop(roam_inner);

    let st = state(app);
    crate::ui_util::sync_model_prop(st.get_roam_items(), |m| st.set_roam_items(m), items);
    crate::ui_util::sync_model_prop(
        st.get_roam_chickens(),
        |m| st.set_roam_chickens(m),
        chickens,
    );
}

fn emote_badge(emote: RoamEmote) -> (&'static str, Color) {
    match emote {
        RoamEmote::None => ("", Color::from_rgb_u8(255, 255, 255)),
        RoamEmote::Heart => ("♥", Color::from_rgb_u8(255, 110, 146)),
        RoamEmote::Exclaim => ("!", Color::from_rgb_u8(255, 214, 88)),
        RoamEmote::Question => ("?", Color::from_rgb_u8(140, 212, 255)),
        RoamEmote::Music => ("♪", Color::from_rgb_u8(148, 240, 178)),
        RoamEmote::Zzz => ("zZ", Color::from_rgb_u8(186, 200, 244)),
        RoamEmote::Crumb => ("✦", Color::from_rgb_u8(252, 224, 128)),
    }
}
