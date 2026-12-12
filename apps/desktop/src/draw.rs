//! Draw & Guess game window: mirrors the core's game view into `DrawState`, rasterizes the
//! canvas with the deterministic surface port, and sends the drawer's ops in ordered batches.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::{DrawGameEnvelope, DrawGameEvent, DrawGameRequest, DrawGameView};
use mumina_protocol::{
    DrawChatEntry, DrawChatKind, DrawGamePhase, DrawGameState, DrawOp, MAX_CANVAS_POINTS,
};
use slint::{Color, ComponentHandle, ModelRc, SharedPixelBuffer, SharedString, VecModel};

use crate::app::App;
use crate::draw_input::{Action, Input, OpQueue, Tool, Tools, preview_path};
use crate::draw_select::{PixelRect, SelectTool};
use crate::draw_surface::{DrawingSurface, H, MAX_DIAMETER_PX, W, sanitize_op};
use crate::{DrawChatRow, DrawState, DrawWindow};

mod view;
mod window;
mod word_lists;
pub use window::{back, on_snapshot, open_game};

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
    select: SelectTool,
    /// Source rectangle the floating copy's preview image was cut from.
    float_image_for: Option<PixelRect>,
    queue: OpQueue,
    in_flight: bool,
    flush_timer: Option<slint::Timer>,
    paint_timer: Option<slint::Timer>,
    own: Option<u16>,
    /// Game whose chat invite was posted (the lobby shows "Invite Posted").
    invite_sent_for: Option<u32>,
    /// Turn whose start already focused the guess box.
    focus_turn: u32,
}

pub struct DrawUi {
    host: crate::pages::Host<DrawWindow>,
    local: RefCell<Local>,
    word_lists: RefCell<word_lists::WordLists>,
    _ticker: slint::Timer,
}

impl DrawUi {
    pub fn close(&self) {
        if let Some(own) = self.host.window() {
            let _ = own.hide();
        }
    }

    /// `DrawState` in the window that shows the game.
    fn state(&self) -> DrawState<'_> {
        self.host.state::<DrawState>()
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
            DrawGameEvent::State(state) => {
                let old_list = self
                    .local
                    .borrow()
                    .state
                    .as_ref()
                    .and_then(|s| s.settings.word_list_id);
                let list_changed = state.settings.word_list_id != old_list;
                let needs_refresh = list_changed
                    && state
                        .settings
                        .word_list_id
                        .is_some_and(|id| !self.has_word_list(id));
                self.apply_state(Some(state));
                if needs_refresh {
                    self.refresh_word_lists(app);
                }
            }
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
            l.select.reset();
            l.queue.clear();
        }
        self.render_selection();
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
                    l.select.reset();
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
        self.render_selection();
        self.schedule_paint();
    }

    fn render_chat(&self) {
        let ds = self.state();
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
                text: if c.kind == DrawChatKind::Guess {
                    format!("{}  ({})", c.text, view::letter_count(&c.text))
                } else {
                    c.text.clone()
                }
                .into(),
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
        let ds = self.state();
        let mut l = self.local.borrow_mut();
        l.paint_timer = None;
        let (can_undo, can_redo) = (l.surface.can_undo(), l.surface.can_redo());
        #[allow(clippy::cast_precision_loss)] // Display only.
        let fullness = l.surface.point_count() as f32 / MAX_CANVAS_POINTS as f32;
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
        ds.set_can_clear(can_undo);
        ds.set_fullness(fullness);
    }

    fn tools(&self) -> Tools {
        let ds = self.state();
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
        if tools.tool == Tool::Select && !alt {
            let dropped = {
                let mut l = self.local.borrow_mut();
                match kind {
                    0 => l.select.down(x, y),
                    1 => {
                        l.select.moved(x, y);
                        None
                    }
                    _ => {
                        l.select.up(x, y);
                        None
                    }
                }
            };
            if let Some(op) = dropped {
                self.emit(app, op);
            }
            self.render_selection();
            return;
        }
        if kind == 0 {
            // Another tool: drop a floating copy where it is and forget the selection.
            let dropped = {
                let mut l = self.local.borrow_mut();
                let op = l.select.commit();
                l.select.cancel();
                op
            };
            if let Some(op) = dropped {
                self.emit(app, op);
            }
            self.render_selection();
        }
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
                let ds = self.state();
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
        self.state().set_preview(preview.into());
    }

    /// Ctrl+C: remember the selected rectangle.
    fn copy_selection(&self) {
        self.local.borrow_mut().select.copy();
        self.render_selection();
    }

    /// Ctrl+V: float a copy of the remembered rectangle (dropping an earlier copy).
    fn paste_selection(self: &Rc<Self>, app: &Rc<App>) {
        if !self.can_draw() {
            return;
        }
        let dropped = self.local.borrow_mut().select.paste();
        if let Some(op) = dropped {
            self.emit(app, op);
        }
        self.render_selection();
    }

    /// Enter: drop the floating copy where it is.
    fn commit_selection(self: &Rc<Self>, app: &Rc<App>) {
        let dropped = self.local.borrow_mut().select.commit();
        if let Some(op) = dropped
            && self.can_draw()
        {
            self.emit(app, op);
        }
        self.render_selection();
    }

    /// Esc (and undo/redo/clear): forget the floating copy, else the selection.
    fn cancel_selection(&self) {
        self.local.borrow_mut().select.cancel();
        self.render_selection();
    }

    /// Mirror the select tool into `DrawState` (the preview image only when its source changes).
    fn render_selection(&self) {
        let ds = self.state();
        let mut l = self.local.borrow_mut();
        let sel = l.select.selection;
        ds.set_has_selection(sel.is_some());
        if let Some(r) = sel {
            ds.set_sel_x(f32::from(r.x));
            ds.set_sel_y(f32::from(r.y));
            ds.set_sel_w(f32::from(r.w));
            ds.set_sel_h(f32::from(r.h));
        }
        ds.set_has_clipboard(l.select.clipboard.is_some());
        let floating = l.select.floating;
        ds.set_floating(floating.is_some());
        let Some(f) = floating else {
            if l.float_image_for.take().is_some() {
                ds.set_float_image(slint::Image::default());
            }
            return;
        };
        #[allow(clippy::cast_possible_truncation)] // Canvas coordinates.
        {
            ds.set_float_x(f.x as f32);
            ds.set_float_y(f.y as f32);
        }
        ds.set_float_w(f32::from(f.src.w));
        ds.set_float_h(f32::from(f.src.h));
        if l.float_image_for != Some(f.src) {
            l.float_image_for = Some(f.src);
            let (px, w, h) = l.surface.crop(
                usize::from(f.src.x),
                usize::from(f.src.y),
                usize::from(f.src.w),
                usize::from(f.src.h),
            );
            drop(l);
            #[allow(clippy::cast_possible_truncation)] // At most 1200x900.
            let buf =
                SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, w as u32, h as u32);
            ds.set_float_image(slint::Image::from_rgba8(buf));
        }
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
                    me.state().set_error(e.to_string().into());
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
                let ds = me.state();
                match res {
                    Ok(()) => ds.set_error(SharedString::new()),
                    Err(e) => ds.set_error(e.to_string().into()),
                }
            },
        );
    }
}
