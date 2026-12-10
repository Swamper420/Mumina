//! Draw & Guess game window: mirrors the core's game view into `DrawState`, rasterizes the
//! canvas with the deterministic surface port, and sends the drawer's ops in ordered batches.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::{DrawGameEnvelope, DrawGameEvent, DrawGameRequest, DrawGameView};
use mumina_protocol::{
    DrawChatEntry, DrawChatKind, DrawGamePhase, DrawGameState, DrawOp, DrawTurnEndReason,
};
use slint::{Color, ComponentHandle, ModelRc, SharedPixelBuffer, SharedString, VecModel};

use crate::app::App;
use crate::draw_input::{Action, Input, OpQueue, Tool, Tools, preview_path};
use crate::draw_surface::{DrawingSurface, H, MAX_DIAMETER_PX, W, sanitize_op};
use crate::{DrawChatRow, DrawPlayerRow, DrawState, DrawWindow};

mod window;
pub use window::{on_snapshot, open_game};

/// Batching interval for outgoing drawing ops (about 30 updates per second for viewers).
const FLUSH_MS: u64 = 30;
/// Canvas repaint interval while ops arrive.
const PAINT_MS: u64 = 16;
const MAX_CHAT: usize = 300;

const PALETTE: [u32; 26] = [
    0xffffff, 0xc1c1c1, 0xef130b, 0xff7100, 0xffe400, 0x00cc00, 0x00ff91, 0x00b2ff, 0x231fd3,
    0xa300ba, 0xdf69a7, 0xffac8e, 0xa0522d, 0x000000, 0x505050, 0x740b07, 0xc23800, 0xe8a200,
    0x005510, 0x00785d, 0x00569e, 0x0e0865, 0x550069, 0x873554, 0xcc774d, 0x63300d,
];

struct Local {
    surface: DrawingSurface,
    turn_id: u32,
    seq: u64,
    state: Option<DrawGameState>,
    /// When `state`'s remaining times were valid.
    state_at: Instant,
    /// Remaining time of the current phase when it began (for the timer bar).
    phase_total_ms: u32,
    chat: Vec<DrawChatEntry>,
    input: Input,
    queue: OpQueue,
    in_flight: bool,
    flush_timer: Option<slint::Timer>,
    paint_timer: Option<slint::Timer>,
    own: Option<u16>,
}

pub struct DrawUi {
    win: DrawWindow,
    local: RefCell<Local>,
    _ticker: slint::Timer,
}

impl DrawUi {
    pub fn close(&self) {
        let _ = self.win.hide();
    }

    pub fn on_event(self: &Rc<Self>, app: &Rc<App>, env: DrawGameEnvelope) {
        {
            let mut l = self.local.borrow_mut();
            if env.seq <= l.seq {
                return;
            }
            l.seq = env.seq;
        }
        match env.event {
            DrawGameEvent::Listed(_) | DrawGameEvent::Closed { .. } => {}
            DrawGameEvent::State(state) => self.apply_state(Some(state)),
            DrawGameEvent::Draw { turn_id, ops } => {
                let mut l = self.local.borrow_mut();
                if turn_id == l.turn_id {
                    for op in ops.into_iter().filter_map(sanitize_op) {
                        l.surface.apply(op);
                    }
                    drop(l);
                    self.schedule_paint();
                }
            }
            DrawGameEvent::Canvas { turn_id, ops } => {
                {
                    let mut l = self.local.borrow_mut();
                    if turn_id < l.turn_id {
                        return;
                    }
                    l.turn_id = turn_id;
                    l.surface.load(&ops);
                }
                self.schedule_paint();
            }
            DrawGameEvent::Chat(entry) => {
                {
                    let mut l = self.local.borrow_mut();
                    l.chat.push(entry);
                    let excess = l.chat.len().saturating_sub(MAX_CHAT);
                    l.chat.drain(..excess);
                }
                self.render_chat();
            }
        }
        let _ = app;
    }

    /// Reload everything from the core's view (after a lag or on open).
    pub fn resync(self: &Rc<Self>, app: &Rc<App>) {
        let ctrl = app.ctrl();
        let me = Rc::clone(self);
        app.spawn(
            async move { ctrl.draw_game_view().await },
            move |_, view| {
                me.load_view(view);
            },
        );
    }

    fn load_view(self: &Rc<Self>, view: DrawGameView) {
        {
            let mut l = self.local.borrow_mut();
            l.seq = view.seq;
            l.turn_id = view.turn_id;
            l.surface.load(&view.canvas_ops);
            l.chat = view.chat;
            l.input.reset();
            l.queue.clear();
        }
        self.apply_state(view.state);
        self.render_chat();
        self.schedule_paint();
    }

    fn apply_state(self: &Rc<Self>, state: Option<DrawGameState>) {
        {
            let mut l = self.local.borrow_mut();
            if let Some(s) = &state {
                if s.turn_id != l.turn_id {
                    // New turn: fresh canvas, nothing stale left to send.
                    l.turn_id = s.turn_id;
                    l.surface.reset();
                    l.queue.clear();
                    l.input.reset();
                }
                let phase_changed = l.state.as_ref().is_none_or(|old| {
                    std::mem::discriminant(&old.phase) != std::mem::discriminant(&s.phase)
                });
                if phase_changed {
                    l.phase_total_ms = match &s.phase {
                        DrawGamePhase::Choosing { remaining_ms, .. }
                        | DrawGamePhase::Reveal { remaining_ms, .. } => *remaining_ms,
                        DrawGamePhase::Drawing { total_ms, .. } => *total_ms,
                        _ => 0,
                    };
                }
                if let DrawGamePhase::Drawing { total_ms, .. } = &s.phase {
                    l.phase_total_ms = *total_ms;
                }
            }
            l.state = state;
            l.state_at = Instant::now();
        }
        self.render_state();
        self.schedule_paint();
    }

    fn render_state(&self) {
        let ds = self.win.global::<DrawState>();
        let l = self.local.borrow();
        let Some(s) = l.state.as_ref() else {
            ds.set_phase(-1);
            ds.set_status("You are not in a game. Start or join one from a channel's chat.".into());
            ds.set_hint(SharedString::new());
            ds.set_timer(SharedString::new());
            ds.set_choices(ModelRc::default());
            ds.set_players(ModelRc::default());
            return;
        };
        let own = l.own;
        let name = |sid: u16| {
            s.players
                .iter()
                .find(|p| p.session_id == sid)
                .map_or_else(|| "Someone".to_string(), |p| p.nickname.clone())
        };
        let drawer = match &s.phase {
            DrawGamePhase::Choosing { drawer, .. }
            | DrawGamePhase::Drawing { drawer, .. }
            | DrawGamePhase::Reveal { drawer, .. } => Some(*drawer),
            _ => None,
        };
        let is_drawer = drawer.is_some() && drawer == own;
        ds.set_is_host(own == Some(s.host_session_id));
        ds.set_is_drawer(is_drawer);
        ds.set_title(
            if s.round > 0 {
                format!("Draw & Guess - Round {}/{}", s.round, s.settings.rounds)
            } else {
                "Draw & Guess".to_string()
            }
            .into(),
        );
        let (phase, status, hint, choices, reveal) = match &s.phase {
            DrawGamePhase::Lobby => (
                0,
                format!("Lobby - {} player(s)", s.players.len()),
                String::new(),
                Vec::new(),
                String::new(),
            ),
            DrawGamePhase::Choosing { choices, .. } => (
                1,
                if is_drawer {
                    "Choose a word to draw".to_string()
                } else {
                    format!(
                        "{} is choosing a word...",
                        drawer.map(name).unwrap_or_default()
                    )
                },
                String::new(),
                choices.clone(),
                String::new(),
            ),
            DrawGamePhase::Drawing { hint, word, .. } => (
                2,
                match (is_drawer, word) {
                    (true, _) => "Your turn: draw the word!".to_string(),
                    (false, Some(_)) => "You guessed it! Chat with the others who did.".to_string(),
                    (false, None) => format!(
                        "{} is drawing. Guess the word!",
                        drawer.map(name).unwrap_or_default()
                    ),
                },
                word.clone().unwrap_or_else(|| spaced(hint)),
                Vec::new(),
                String::new(),
            ),
            DrawGamePhase::Reveal {
                word,
                reason,
                scores,
                ..
            } => {
                let why = match reason {
                    DrawTurnEndReason::AllGuessed => "Everyone guessed it!",
                    DrawTurnEndReason::TimeUp => "Time is up.",
                    DrawTurnEndReason::DrawerLeft => "The drawer left.",
                    DrawTurnEndReason::Skipped => "The turn was skipped.",
                };
                let mut text = format!("The word was \"{word}\". {why}");
                for sc in scores.iter().filter(|sc| sc.points > 0) {
                    text.push_str(&format!("\n{} +{}", name(sc.session_id), sc.points));
                }
                (3, "Turn over".to_string(), word.clone(), Vec::new(), text)
            }
            DrawGamePhase::GameOver => {
                let mut ranked: Vec<_> = s.players.iter().collect();
                ranked.sort_by_key(|p| std::cmp::Reverse(p.score));
                let mut text = String::from("Final scores:");
                for (i, p) in ranked.iter().enumerate() {
                    text.push_str(&format!("\n{}. {} - {}", i + 1, p.nickname, p.score));
                }
                let winner = ranked
                    .first()
                    .map(|p| p.nickname.clone())
                    .unwrap_or_default();
                (
                    4,
                    format!("Game over - {winner} wins!"),
                    String::new(),
                    Vec::new(),
                    text,
                )
            }
        };
        ds.set_phase(phase);
        ds.set_status(status.into());
        ds.set_hint(hint.into());
        ds.set_choices(strings(choices));
        ds.set_reveal(reveal.into());
        let players: Vec<DrawPlayerRow> = s
            .players
            .iter()
            .map(|p| DrawPlayerRow {
                session_id: i32::from(p.session_id),
                nickname: p.nickname.clone().into(),
                score: i32::try_from(p.score).unwrap_or(i32::MAX),
                guessed: p.guessed,
                drawing: drawer == Some(p.session_id),
                host: p.session_id == s.host_session_id,
                is_self: Some(p.session_id) == own,
                words: i32::from(p.words_submitted),
            })
            .collect();
        ds.set_players(ModelRc::new(VecModel::from(players)));
        ds.set_rounds(f32::from(s.settings.rounds));
        ds.set_draw_time(f32::from(s.settings.draw_time_secs));
        ds.set_word_choices(f32::from(s.settings.word_choices));
        ds.set_max_hints(f32::from(s.settings.max_hints));
        ds.set_custom_only(s.settings.custom_words_only);
        ds.set_custom_words_left(i32::from(s.custom_words_left));
        ds.set_my_words(strings(
            s.my_words
                .iter()
                .filter(|w| !w.used)
                .map(|w| w.text.clone())
                .collect(),
        ));
        drop(l);
        self.tick();
    }

    /// Countdown text and bar.
    fn tick(&self) {
        let ds = self.win.global::<DrawState>();
        let l = self.local.borrow();
        let remaining = l.state.as_ref().and_then(|s| match &s.phase {
            DrawGamePhase::Choosing { remaining_ms, .. }
            | DrawGamePhase::Drawing { remaining_ms, .. }
            | DrawGamePhase::Reveal { remaining_ms, .. } => Some(*remaining_ms),
            _ => None,
        });
        match remaining {
            Some(ms) => {
                let elapsed = u32::try_from(l.state_at.elapsed().as_millis()).unwrap_or(u32::MAX);
                let left = ms.saturating_sub(elapsed);
                ds.set_timer(format!("{}", left.div_ceil(1000)).into());
                #[allow(clippy::cast_precision_loss)] // Display only.
                let frac = if l.phase_total_ms > 0 {
                    left as f32 / l.phase_total_ms as f32
                } else {
                    0.0
                };
                ds.set_timer_fraction(frac);
            }
            None => ds.set_timer(SharedString::new()),
        }
    }

    fn render_chat(&self) {
        let ds = self.win.global::<DrawState>();
        let rows: Vec<DrawChatRow> = self
            .local
            .borrow()
            .chat
            .iter()
            .map(|c| DrawChatRow {
                kind: match c.kind {
                    DrawChatKind::Chat => 0,
                    DrawChatKind::Guess => 1,
                    DrawChatKind::Close => 2,
                    DrawChatKind::Correct => 3,
                    DrawChatKind::Insider => 4,
                    DrawChatKind::System => 5,
                    DrawChatKind::Error => 6,
                },
                nickname: c.nickname.clone().into(),
                text: c.text.clone().into(),
            })
            .collect();
        ds.set_chat(ModelRc::new(VecModel::from(rows)));
        ds.set_chat_tick(ds.get_chat_tick().wrapping_add(1));
    }

    fn schedule_paint(self: &Rc<Self>) {
        let mut l = self.local.borrow_mut();
        if l.paint_timer.is_some() {
            return;
        }
        let timer = slint::Timer::default();
        let weak = Rc::downgrade(self);
        timer.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(PAINT_MS),
            move || {
                if let Some(me) = weak.upgrade() {
                    me.paint();
                }
            },
        );
        l.paint_timer = Some(timer);
    }

    fn paint(&self) {
        let ds = self.win.global::<DrawState>();
        let mut l = self.local.borrow_mut();
        l.paint_timer = None;
        let (can_undo, can_redo) = (l.surface.can_undo(), l.surface.can_redo());
        if l.surface.take_dirty() {
            #[allow(clippy::cast_possible_truncation)] // 1200x900.
            let buf = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                l.surface.pixels(),
                W as u32,
                H as u32,
            );
            drop(l);
            ds.set_canvas(slint::Image::from_rgba8(buf));
        }
        ds.set_can_undo(can_undo);
        ds.set_can_redo(can_redo);
    }

    fn tools(&self) -> Tools {
        let ds = self.win.global::<DrawState>();
        let c = ds.get_color();
        Tools {
            tool: Tool::from_index(ds.get_tool()),
            color: (u32::from(c.red()) << 16) | (u32::from(c.green()) << 8) | u32::from(c.blue()),
            size: f64::from(ds.get_size()).clamp(1.0, f64::from(MAX_DIAMETER_PX)),
            smoothing: usize::try_from(ds.get_smoothing()).unwrap_or(0).min(3),
        }
    }

    fn can_draw(&self) -> bool {
        let l = self.local.borrow();
        let own = l.own;
        l.state.as_ref().is_some_and(
            |s| matches!(&s.phase, DrawGamePhase::Drawing { drawer, .. } if Some(*drawer) == own),
        )
    }

    fn pointer(self: &Rc<Self>, app: &Rc<App>, kind: i32, x: f32, y: f32, shift: bool, alt: bool) {
        if !self.can_draw() {
            return;
        }
        let tools = self.tools();
        let (x, y) = (f64::from(x), f64::from(y));
        let action = {
            let mut l = self.local.borrow_mut();
            match kind {
                0 => l.input.down(&tools, x, y, shift, alt),
                1 => l.input.moved(&tools, x, y),
                _ => l.input.up(&tools, shift),
            }
        };
        match action {
            Action::Emit(op) => {
                let is_stroke = matches!(op, DrawOp::Stroke { .. } | DrawOp::Extend { .. });
                let ok = self.emit(app, op);
                if is_stroke {
                    self.local.borrow_mut().input.stroke_accepted(ok);
                }
            }
            Action::Pick(px, py) => {
                let c = self.local.borrow().surface.color_at(px, py);
                let ds = self.win.global::<DrawState>();
                ds.set_color(Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8));
                if ds.get_tool() == 3 {
                    ds.set_tool(0);
                }
            }
            Action::Preview | Action::None => {}
        }
        let preview = self
            .local
            .borrow()
            .input
            .shape()
            .map(|d| preview_path(&d, tools.size))
            .unwrap_or_default();
        self.win.global::<DrawState>().set_preview(preview.into());
    }

    /// Apply locally (the server does not echo the drawer's ops) and queue for sending.
    fn emit(self: &Rc<Self>, app: &Rc<App>, op: DrawOp) -> bool {
        let Some(op) = sanitize_op(op) else {
            return false;
        };
        let ok = self.local.borrow_mut().surface.apply(op.clone());
        if ok {
            self.local.borrow_mut().queue.push(op);
            self.schedule_flush(app);
        }
        self.schedule_paint();
        ok
    }

    fn schedule_flush(self: &Rc<Self>, app: &Rc<App>) {
        let mut l = self.local.borrow_mut();
        if l.flush_timer.is_some() || l.in_flight {
            return;
        }
        let timer = slint::Timer::default();
        let weak = Rc::downgrade(self);
        let app = Rc::downgrade(app);
        timer.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(FLUSH_MS),
            move || {
                if let (Some(me), Some(app)) = (weak.upgrade(), app.upgrade()) {
                    me.flush(&app);
                }
            },
        );
        l.flush_timer = Some(timer);
    }

    /// Send one batch; batches go out strictly one after another.
    fn flush(self: &Rc<Self>, app: &Rc<App>) {
        let batch = {
            let mut l = self.local.borrow_mut();
            l.flush_timer = None;
            if l.in_flight || l.queue.is_empty() {
                return;
            }
            l.in_flight = true;
            l.queue.take_batch()
        };
        let ctrl = app.ctrl();
        let me = Rc::clone(self);
        app.spawn(
            async move {
                ctrl.draw_game_request(DrawGameRequest::Draw { ops: batch })
                    .await
            },
            move |app, res| {
                me.local.borrow_mut().in_flight = false;
                if let Err(e) = res {
                    me.win.global::<DrawState>().set_error(e.to_string().into());
                }
                if !me.local.borrow().queue.is_empty() {
                    me.schedule_flush(app);
                }
            },
        );
    }

    fn request(self: &Rc<Self>, app: &Rc<App>, req: DrawGameRequest) {
        let ctrl = app.ctrl();
        let me = Rc::clone(self);
        app.spawn(
            async move { ctrl.draw_game_request(req).await },
            move |_, res| {
                let ds = me.win.global::<DrawState>();
                match res {
                    Ok(()) => ds.set_error(SharedString::new()),
                    Err(e) => ds.set_error(e.to_string().into()),
                }
            },
        );
    }
}

fn spaced(hint: &str) -> String {
    hint.chars()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn strings(items: Vec<String>) -> ModelRc<SharedString> {
    let v: Vec<SharedString> = items.into_iter().map(SharedString::from).collect();
    ModelRc::new(VecModel::from(v))
}

fn slider_u8(v: f32) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Clamped.
    let out = v.round().clamp(0.0, 255.0) as u8;
    out
}
