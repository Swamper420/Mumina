//! Draw & Guess wire types: one server-authoritative drawing/guessing game per channel.
//!
//! The server owns the game (players, turns, the secret word, timers, scores). Only the current
//! drawer may send [`DrawOp`]s; the server validates them against its own [`DrawCanvas`] and
//! forwards the accepted ops to every other player. Every client applies exactly the same ops
//! to the same [`DrawCanvas`] model, so undo/redo and late-join canvas snapshots stay identical
//! everywhere (the clients' rasterizer is deterministic too).
//!
//! Points are fixed-point: canvas pixel coordinates and brush diameters times
//! [`DRAW_SUBPIXEL`], packed as flat `[x, y, diameter, x, y, diameter, ...]` triples.

use serde::{Deserialize, Serialize};

use crate::{ChannelId, SessionId};

/// Logical canvas width in pixels (every client rasterizes at exactly this size).
pub const DRAW_CANVAS_WIDTH: u16 = 1200;
/// Logical canvas height in pixels.
pub const DRAW_CANVAS_HEIGHT: u16 = 900;
/// Sub-pixel steps per canvas pixel for point coordinates and brush diameters.
pub const DRAW_SUBPIXEL: u16 = 4;
/// Largest brush diameter, in canvas pixels.
pub const MAX_BRUSH_DIAMETER_PX: u16 = 100;
/// Most points (stroke vertices) one turn's canvas may hold, counting the redo stack. Keeps the
/// late-join canvas snapshot well below `MAX_FRAME_BYTES`.
pub const MAX_CANVAS_POINTS: usize = 60_000;
/// Most ops in one `DrawGameRequest::Draw` batch.
pub const MAX_DRAW_OPS_PER_BATCH: usize = 64;
/// Most points in one `Stroke`/`Extend` op.
pub const MAX_POINTS_PER_OP: usize = 1024;
/// Most vertices in a `Paste` lasso polygon.
pub const MAX_LASSO_POINTS: usize = 512;
/// Longest accepted word (characters).
pub const MAX_DRAW_WORD_CHARS: usize = 32;
/// Longest accepted guess / game chat line (characters).
pub const MAX_DRAW_GUESS_CHARS: usize = 120;
/// Most custom words one player may have in a game.
pub const MAX_CUSTOM_WORDS_PER_PLAYER: usize = 200;
/// The drawing countdown's low-time threshold.
pub const DRAW_LOW_TIME_MS: u32 = 10_000;
/// Most words in [`DrawGameState::saveable_words`].
pub const MAX_SAVEABLE_WORDS: usize = 1_000;

/// Host-adjustable game rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawGameSettings {
    /// Rounds; every player draws once per round.
    pub rounds: u8,
    /// Seconds the drawer has per turn.
    pub draw_time_secs: u16,
    /// Words offered to the drawer to choose from.
    pub word_choices: u8,
    /// Most letters revealed as hints during a turn.
    pub max_hints: u8,
    /// Offer only words submitted by players (falls back to the saved list, or the built-in
    /// words, when none are left).
    pub custom_words_only: bool,
    /// A saved list replaces the built-in words when selected. Words players submit are still
    /// offered first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_list_id: Option<u32>,
}

impl Default for DrawGameSettings {
    fn default() -> Self {
        Self {
            rounds: 3,
            draw_time_secs: 80,
            word_choices: 3,
            max_hints: 3,
            custom_words_only: false,
            word_list_id: None,
        }
    }
}

impl DrawGameSettings {
    /// Clamp every field into its supported range.
    #[must_use]
    pub fn sanitized(self) -> Self {
        Self {
            rounds: self.rounds.clamp(1, 10),
            draw_time_secs: self.draw_time_secs.clamp(30, 300),
            word_choices: self.word_choices.clamp(1, 5),
            max_hints: self.max_hints.min(6),
            custom_words_only: self.custom_words_only,
            word_list_id: self.word_list_id,
        }
    }
}

/// One drawing operation. `Stroke`, `Fill` and `Clear` are undoable actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DrawOp {
    /// Start a new opaque freehand stroke (`0xRRGGBB`) with its first points.
    Stroke {
        color: u32,
        points: Vec<u16>,
    },
    /// Append points to the stroke started last (ignored when no stroke is open).
    Extend {
        points: Vec<u16>,
    },
    /// Flood-fill the region around the whole-pixel `(x, y)`.
    Fill {
        x: u16,
        y: u16,
        color: u32,
    },
    /// Wipe the canvas to white.
    Clear,
    Undo,
    Redo,
    /// Copy the whole-pixel rectangle `(x, y, width, height)` of the current canvas to
    /// `(to_x, to_y)` (clipped to the canvas). Only sent while [`DrawGameState::paste_enabled`]:
    /// clients older than [`CLIENT_FEATURE_DRAW_PASTE`](crate::CLIENT_FEATURE_DRAW_PASTE) cannot
    /// decode it.
    ///
    /// Two masks narrow what is copied (see the desktop rasterizer). A non-empty `lasso`, a
    /// flat `[x, y, ...]` polygon in whole canvas pixels, keeps only pixels whose centre lies
    /// inside it (even-odd). With `transparent`, the white background is left out too: white
    /// pixels connected to the edge of the copied area keep the destination, and the
    /// anti-aliased pixels touching them are blended as if drawn over it. Both are only sent
    /// while [`DrawGameState::paste_mask_enabled`]; older clients ignore them and paste the
    /// whole rectangle. Lasso vertices count towards [`MAX_CANVAS_POINTS`].
    Paste {
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        to_x: u16,
        to_y: u16,
        #[serde(default, skip_serializing_if = "is_false")]
        transparent: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        lasso: Vec<u16>,
    },
}

// serde's `skip_serializing_if` passes a reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !*b
}

/// Clamp a flat point list in place: whole triples, coordinates inside the canvas, diameters in
/// `[1, MAX_BRUSH_DIAMETER_PX]` pixels, at most [`MAX_POINTS_PER_OP`] points.
fn sanitize_points(points: &mut Vec<u16>) {
    let max_x = DRAW_CANVAS_WIDTH * DRAW_SUBPIXEL;
    let max_y = DRAW_CANVAS_HEIGHT * DRAW_SUBPIXEL;
    let max_d = MAX_BRUSH_DIAMETER_PX * DRAW_SUBPIXEL;
    let keep = (points.len() / 3).min(MAX_POINTS_PER_OP) * 3;
    points.truncate(keep);
    for triple in points.as_chunks_mut::<3>().0 {
        triple[0] = triple[0].min(max_x);
        triple[1] = triple[1].min(max_y);
        triple[2] = triple[2].clamp(DRAW_SUBPIXEL, max_d);
    }
}

impl DrawOp {
    /// The op with every field clamped into range, or `None` when nothing valid remains.
    #[must_use]
    pub fn sanitized(self) -> Option<Self> {
        match self {
            Self::Stroke { color, mut points } => {
                sanitize_points(&mut points);
                (!points.is_empty()).then_some(Self::Stroke {
                    color: color & 0x00FF_FFFF,
                    points,
                })
            }
            Self::Extend { mut points } => {
                sanitize_points(&mut points);
                (!points.is_empty()).then_some(Self::Extend { points })
            }
            Self::Fill { x, y, color } => Some(Self::Fill {
                x: x.min(DRAW_CANVAS_WIDTH - 1),
                y: y.min(DRAW_CANVAS_HEIGHT - 1),
                color: color & 0x00FF_FFFF,
            }),
            Self::Paste {
                x,
                y,
                width,
                height,
                to_x,
                to_y,
                transparent,
                mut lasso,
            } => {
                lasso.truncate((lasso.len() / 2).min(MAX_LASSO_POINTS) * 2);
                for xy in lasso.as_chunks_mut::<2>().0 {
                    xy[0] = xy[0].min(DRAW_CANVAS_WIDTH);
                    xy[1] = xy[1].min(DRAW_CANVAS_HEIGHT);
                }
                if (1..3).contains(&(lasso.len() / 2)) {
                    return None;
                }
                let x = x.min(DRAW_CANVAS_WIDTH - 1);
                let y = y.min(DRAW_CANVAS_HEIGHT - 1);
                let width = width.min(DRAW_CANVAS_WIDTH - x);
                let height = height.min(DRAW_CANVAS_HEIGHT - y);
                let to_x = to_x.min(DRAW_CANVAS_WIDTH - 1);
                let to_y = to_y.min(DRAW_CANVAS_HEIGHT - 1);
                (width > 0 && height > 0 && (x, y) != (to_x, to_y)).then_some(Self::Paste {
                    x,
                    y,
                    width,
                    height,
                    to_x,
                    to_y,
                    transparent,
                    lasso,
                })
            }
            other => Some(other),
        }
    }

    /// What the op costs of [`MAX_CANVAS_POINTS`]: stroke points and lasso vertices.
    #[must_use]
    pub fn point_count(&self) -> usize {
        match self {
            Self::Stroke { points, .. } | Self::Extend { points } => points.len() / 3,
            Self::Paste { lasso, .. } => lasso.len() / 2,
            _ => 0,
        }
    }
}

/// Why [`DrawCanvas::apply`] refused an op.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasReject {
    /// The canvas reached [`MAX_CANVAS_POINTS`].
    Full,
    /// `Extend` without an open stroke, or an undo/redo/clear with nothing to act on.
    NoEffect,
}

/// The ordered action list of one turn's drawing, with its redo stack.
///
/// Every client keeps an identical copy: the TypeScript mirror in the desktop UI implements
/// exactly these rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrawCanvas {
    actions: Vec<DrawOp>,
    redo: Vec<DrawOp>,
    stroke_open: bool,
    points: usize,
}

impl DrawCanvas {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Points held by the actions and the redo stack.
    #[must_use]
    pub const fn point_count(&self) -> usize {
        self.points
    }

    #[must_use]
    pub fn actions(&self) -> &[DrawOp] {
        &self.actions
    }

    fn clear_redo(&mut self) {
        let dropped: usize = self.redo.iter().map(DrawOp::point_count).sum();
        self.points -= dropped;
        self.redo.clear();
    }

    /// Apply one (already sanitized) op.
    ///
    /// # Errors
    /// [`CanvasReject`] when the op must be dropped (by every peer alike).
    pub fn apply(&mut self, op: DrawOp) -> Result<(), CanvasReject> {
        match op {
            DrawOp::Stroke { .. } | DrawOp::Fill { .. } | DrawOp::Paste { .. } => {
                let is_stroke = matches!(op, DrawOp::Stroke { .. });
                let redo_points: usize = self.redo.iter().map(DrawOp::point_count).sum();
                if self.points - redo_points + op.point_count() > MAX_CANVAS_POINTS {
                    // A refused stroke must not let its extensions grow the previous one.
                    self.stroke_open = false;
                    return Err(CanvasReject::Full);
                }
                self.clear_redo();
                self.points += op.point_count();
                self.actions.push(op);
                self.stroke_open = is_stroke;
            }
            DrawOp::Extend { points } => {
                if !self.stroke_open {
                    return Err(CanvasReject::NoEffect);
                }
                let added = points.len() / 3;
                if self.points + added > MAX_CANVAS_POINTS {
                    return Err(CanvasReject::Full);
                }
                let Some(DrawOp::Stroke {
                    points: existing, ..
                }) = self.actions.last_mut()
                else {
                    return Err(CanvasReject::NoEffect);
                };
                existing.extend_from_slice(&points);
                self.points += added;
            }
            DrawOp::Clear => {
                if matches!(self.actions.last(), None | Some(DrawOp::Clear)) {
                    return Err(CanvasReject::NoEffect);
                }
                self.clear_redo();
                self.actions.push(DrawOp::Clear);
                self.stroke_open = false;
            }
            DrawOp::Undo => {
                let action = self.actions.pop().ok_or(CanvasReject::NoEffect)?;
                self.redo.push(action);
                self.stroke_open = false;
            }
            DrawOp::Redo => {
                let action = self.redo.pop().ok_or(CanvasReject::NoEffect)?;
                self.actions.push(action);
                self.stroke_open = false;
            }
        }
        Ok(())
    }

    /// Ops that rebuild this exact canvas (actions *and* redo stack) on an empty one.
    #[must_use]
    pub fn replay_ops(&self) -> Vec<DrawOp> {
        let mut ops = Vec::with_capacity(self.actions.len() + self.redo.len() * 2);
        ops.extend(self.actions.iter().cloned());
        // Pushing the redo stack top-last-first then undoing it restores it in order.
        ops.extend(self.redo.iter().rev().cloned());
        ops.extend(std::iter::repeat_n(DrawOp::Undo, self.redo.len()));
        ops
    }
}

/// A player as everyone sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawPlayerInfo {
    pub session_id: SessionId,
    pub nickname: String,
    pub score: u32,
    /// Guessed the current word.
    pub guessed: bool,
    /// Custom words this player submitted that are still unused.
    pub words_submitted: u16,
}

/// Points one player earned in the turn that just ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawTurnScore {
    pub session_id: SessionId,
    pub points: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawTurnEndReason {
    AllGuessed,
    TimeUp,
    DrawerLeft,
    Skipped,
}

/// Where the game is. Remaining times are valid when the server wrote the message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum DrawGamePhase {
    Lobby,
    /// `drawer` picks a word; `choices` is only filled in for the drawer.
    Choosing {
        drawer: SessionId,
        remaining_ms: u32,
        choices: Vec<String>,
    },
    /// `hint` masks unrevealed letters as `_`; `word` is only sent to the drawer and to players
    /// who already guessed it.
    Drawing {
        drawer: SessionId,
        remaining_ms: u32,
        total_ms: u32,
        hint: String,
        word: Option<String>,
    },
    /// The turn ended: the word is revealed to everyone.
    Reveal {
        drawer: SessionId,
        word: String,
        remaining_ms: u32,
        reason: DrawTurnEndReason,
        scores: Vec<DrawTurnScore>,
    },
    GameOver,
}

/// A custom word as its submitter sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawCustomWord {
    pub text: String,
    pub used: bool,
}

/// The game as one player sees it (secret parts personalised by the server).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawGameState {
    pub game_id: u32,
    pub channel_id: ChannelId,
    pub host_session_id: SessionId,
    pub settings: DrawGameSettings,
    pub players: Vec<DrawPlayerInfo>,
    pub phase: DrawGamePhase,
    /// 1-based current round (0 before the first start).
    pub round: u8,
    /// Increases every turn; `Draw`/`Canvas` events carry it so stale ops are ignored.
    pub turn_id: u32,
    /// Custom words the recipient submitted.
    pub my_words: Vec<DrawCustomWord>,
    /// Unused custom words from all players.
    pub custom_words_left: u16,
    /// Every player can decode [`DrawOp::Paste`], so the drawer may send it.
    #[serde(default)]
    pub paste_enabled: bool,
    /// Every player also honours the masks of `DrawOp::Paste` (`transparent`, `lasso`), so the
    /// drawer may set them.
    #[serde(default)]
    pub paste_mask_enabled: bool,
    /// Words of this game the recipient may save as a word list: the ones already drawn (so
    /// revealed) and the recipient's own. Never another player's unused secret words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saveable_words: Vec<String>,
}

/// Public listing of a channel's game (drives chat invite cards).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawGameSummary {
    pub game_id: u32,
    pub channel_id: ChannelId,
    pub host_nickname: String,
    pub player_count: u8,
    pub in_progress: bool,
    pub round: u8,
    pub rounds: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawChatKind {
    /// Lobby / between-turn chat.
    Chat,
    /// A wrong guess, visible to everyone.
    Guess,
    /// Private note to a guesser: the guess was close.
    Close,
    /// Someone guessed the word.
    Correct,
    /// Chat among the drawer and players who already guessed (hidden from the rest).
    Insider,
    /// Game announcement.
    System,
    /// A request of the recipient was refused.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawChatEntry {
    pub kind: DrawChatKind,
    pub session_id: Option<SessionId>,
    pub nickname: String,
    pub text: String,
}

/// Client -> server game request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DrawGameRequest {
    /// Open a game in `channel_id` (joins it if one is already running there).
    Create {
        channel_id: ChannelId,
    },
    /// Join the game of `channel_id` (leaving any other game).
    Join {
        channel_id: ChannelId,
    },
    Leave,
    /// Host only, in the lobby or after a game.
    Configure {
        settings: DrawGameSettings,
    },
    /// Host only: start (or restart) the game.
    Start,
    /// Host only, after a game: back to the lobby.
    ReturnToLobby,
    /// Drawer only: pick one of the offered words.
    ChooseWord {
        index: u8,
    },
    /// Drawer only, while drawing.
    Draw {
        ops: Vec<DrawOp>,
    },
    /// A guess while someone draws, otherwise game chat.
    Guess {
        text: String,
    },
    SubmitWords {
        words: Vec<String>,
    },
    RemoveWord {
        word: String,
    },
    /// The drawer gives up the turn, or the host skips it.
    SkipTurn,
}

/// Server -> client game event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum DrawGameEvent {
    /// A game opened or its listing changed (sent to everyone on the server).
    Listed(DrawGameSummary),
    /// The game of `channel_id` closed (sent to everyone on the server).
    Closed {
        channel_id: ChannelId,
        game_id: u32,
    },
    /// The recipient's personalised game state (sent to players).
    State(DrawGameState),
    /// Ops the drawer just drew (sent to the other players).
    Draw {
        turn_id: u32,
        ops: Vec<DrawOp>,
    },
    /// Full canvas of the current turn, for players who just joined.
    Canvas {
        turn_id: u32,
        ops: Vec<DrawOp>,
    },
    Chat(DrawChatEntry),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(n: usize) -> DrawOp {
        DrawOp::Stroke {
            color: 0x12_3456,
            points: vec![40; n * 3],
        }
    }

    fn rebuilt(canvas: &DrawCanvas) -> DrawCanvas {
        let mut copy = DrawCanvas::new();
        for op in canvas.replay_ops() {
            copy.apply(op).expect("replay op applies");
        }
        copy
    }

    #[test]
    fn sanitize_clamps_points_colors_and_drops_empty_ops() {
        let op = DrawOp::Stroke {
            color: 0xFF12_3456,
            points: vec![60_000, 60_000, 0, 1, 2, 9_999, 7],
        }
        .sanitized()
        .expect("valid stroke");
        assert_eq!(
            op,
            DrawOp::Stroke {
                color: 0x12_3456,
                points: vec![4_800, 3_600, 4, 1, 2, 400],
            }
        );
        assert_eq!(DrawOp::Extend { points: vec![1, 2] }.sanitized(), None);
        assert_eq!(
            DrawOp::Fill {
                x: 5_000,
                y: 5_000,
                color: 0xFFFF_FFFF
            }
            .sanitized(),
            Some(DrawOp::Fill {
                x: 1_199,
                y: 899,
                color: 0xFF_FFFF
            })
        );
    }

    #[test]
    fn extend_needs_an_open_stroke_and_undo_redo_round_trip() {
        let mut c = DrawCanvas::new();
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![1; 3] }),
            Err(CanvasReject::NoEffect)
        );
        c.apply(stroke(2)).unwrap();
        c.apply(DrawOp::Extend { points: vec![1; 6] }).unwrap();
        assert_eq!(c.point_count(), 4);
        c.apply(DrawOp::Fill {
            x: 1,
            y: 1,
            color: 0,
        })
        .unwrap();
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![1; 3] }),
            Err(CanvasReject::NoEffect)
        );
        c.apply(DrawOp::Undo).unwrap();
        c.apply(DrawOp::Undo).unwrap();
        assert_eq!(c.apply(DrawOp::Undo), Err(CanvasReject::NoEffect));
        c.apply(DrawOp::Redo).unwrap();
        assert_eq!(c.actions().len(), 1);
        assert_eq!(c.point_count(), 4);
        // A new action drops the redo stack.
        c.apply(DrawOp::Clear).unwrap();
        assert_eq!(c.apply(DrawOp::Redo), Err(CanvasReject::NoEffect));
        assert_eq!(c.apply(DrawOp::Clear), Err(CanvasReject::NoEffect));
    }

    #[test]
    fn replay_ops_restore_actions_and_redo_stack() {
        let mut c = DrawCanvas::new();
        c.apply(stroke(1)).unwrap();
        c.apply(stroke(2)).unwrap();
        c.apply(DrawOp::Clear).unwrap();
        c.apply(stroke(3)).unwrap();
        c.apply(DrawOp::Undo).unwrap();
        c.apply(DrawOp::Undo).unwrap();
        let mut copy = rebuilt(&c);
        assert_eq!(copy, rebuilt(&copy));
        assert_eq!(copy.actions(), c.actions());
        assert_eq!(copy.point_count(), c.point_count());
        for canvas in [&mut c, &mut copy] {
            canvas.apply(DrawOp::Redo).unwrap();
            canvas.apply(DrawOp::Redo).unwrap();
        }
        assert_eq!(copy.actions(), c.actions());
        assert_eq!(copy.actions().len(), 4);
    }

    #[test]
    fn canvas_refuses_points_past_the_cap() {
        let mut c = DrawCanvas::new();
        c.apply(stroke(MAX_CANVAS_POINTS - 1)).unwrap();
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![1; 6] }),
            Err(CanvasReject::Full)
        );
        c.apply(DrawOp::Extend { points: vec![1; 3] }).unwrap();
        assert_eq!(c.apply(stroke(1)), Err(CanvasReject::Full));
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![] }),
            Err(CanvasReject::NoEffect),
            "the refused stroke closed the open one"
        );
        // Fills and clears cost no points; undoing frees nothing until the redo stack drops.
        c.apply(DrawOp::Undo).unwrap();
        c.apply(stroke(1)).unwrap();
        assert_eq!(c.point_count(), 1);
    }

    #[test]
    fn paste_is_clamped_undoable_and_point_free() {
        let op = DrawOp::Paste {
            x: 1_150,
            y: 10,
            width: 500,
            height: 0,
            to_x: 0,
            to_y: 0,
            transparent: false,
            lasso: Vec::new(),
        };
        assert_eq!(op.sanitized(), None, "empty rectangle");
        let op = DrawOp::Paste {
            x: 1_150,
            y: 880,
            width: 500,
            height: 500,
            to_x: 5_000,
            to_y: 3,
            transparent: true,
            lasso: vec![1_150, 880, 5_000, 880, 1_190, 9_999, 7, 7, 8],
        }
        .sanitized()
        .expect("valid paste");
        assert_eq!(
            op,
            DrawOp::Paste {
                x: 1_150,
                y: 880,
                width: 50,
                height: 20,
                to_x: 1_199,
                to_y: 3,
                transparent: true,
                lasso: vec![1_150, 880, 1_200, 880, 1_190, 900, 7, 7],
            }
        );
        let two_vertices = DrawOp::Paste {
            x: 1,
            y: 1,
            width: 5,
            height: 5,
            to_x: 9,
            to_y: 9,
            transparent: false,
            lasso: vec![1, 1, 5, 5],
        };
        assert_eq!(
            two_vertices.sanitized(),
            None,
            "a lasso needs three vertices"
        );
        let mut c = DrawCanvas::new();
        c.apply(stroke(2)).unwrap();
        c.apply(op).unwrap();
        assert_eq!(c.point_count(), 6, "lasso vertices count as points");
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![1; 3] }),
            Err(CanvasReject::NoEffect),
            "a paste closes the open stroke"
        );
        c.apply(DrawOp::Undo).unwrap();
        assert_eq!(c.actions().len(), 1);
        assert_eq!(rebuilt(&c).actions(), c.actions());
    }

    #[test]
    fn opaque_paste_keeps_the_v6_10_wire_shape() {
        #[derive(Serialize)]
        #[serde(tag = "op", rename_all = "snake_case")]
        enum OldOp {
            Paste {
                x: u16,
                y: u16,
                width: u16,
                height: u16,
                to_x: u16,
                to_y: u16,
            },
        }
        fn cbor<T: Serialize>(value: &T) -> Vec<u8> {
            let mut out = Vec::new();
            ciborium::into_writer(value, &mut out).unwrap();
            out
        }
        let old = cbor(&OldOp::Paste {
            x: 1,
            y: 2,
            width: 3,
            height: 4,
            to_x: 5,
            to_y: 6,
        });
        let paste = |transparent| DrawOp::Paste {
            x: 1,
            y: 2,
            width: 3,
            height: 4,
            to_x: 5,
            to_y: 6,
            transparent,
            lasso: Vec::new(),
        };
        assert_eq!(cbor(&paste(false)), old, "no new field on the wire");
        let decoded: DrawOp = ciborium::from_reader(old.as_slice()).unwrap();
        assert_eq!(decoded, paste(false));
        let bytes = cbor(&paste(true));
        let decoded: DrawOp = ciborium::from_reader(bytes.as_slice()).unwrap();
        assert_eq!(decoded, paste(true));
    }

    #[test]
    fn settings_are_clamped() {
        let s = DrawGameSettings {
            rounds: 0,
            draw_time_secs: 5,
            word_choices: 9,
            max_hints: 50,
            custom_words_only: true,
            word_list_id: None,
        }
        .sanitized();
        assert_eq!(
            (s.rounds, s.draw_time_secs, s.word_choices, s.max_hints),
            (1, 30, 5, 6)
        );
        let listed = DrawGameSettings {
            custom_words_only: true,
            word_list_id: Some(4),
            ..DrawGameSettings::default()
        };
        assert_eq!(
            listed.sanitized(),
            listed,
            "custom words also work with a saved list"
        );
    }
}
