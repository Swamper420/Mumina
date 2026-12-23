//! Local mirror of the Draw & Guess game we play in: latest personalised state, the current
//! turn's canvas (same `DrawCanvas` rules as the server) and recent game chat, so a game window
//! that opens (or reloads) late can rebuild everything from one [`DrawGameView`].

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use mumina_audio::SoundCue;
use mumina_protocol::{
    ChannelId, DRAW_LOW_TIME_MS, DrawCanvas, DrawChatEntry, DrawGameEvent, DrawGamePhase,
    DrawGameState, DrawOp,
};
use serde::{Deserialize, Serialize};

/// Game chat lines kept for late-opening windows.
const CHAT_HISTORY: usize = 200;

/// Remaining-time threshold (5 s) for the urgent countdown cue in Draw & Guess.
pub const DRAW_CRITICAL_TIME_MS: u32 = 5_000;

/// When the current phase ends on this machine's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawClock {
    pub ends_at: Instant,
    /// Length of the whole phase in milliseconds, for a progress bar.
    pub total_ms: u32,
}

impl DrawClock {
    /// Milliseconds left at `now`.
    #[must_use]
    pub fn left_ms(&self, now: Instant) -> u32 {
        u32::try_from(self.ends_at.saturating_duration_since(now).as_millis()).unwrap_or(u32::MAX)
    }
}

/// Everything a game window needs to draw itself from scratch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawGameView {
    /// Our game, with remaining times valid now; `None` when we are not in a game.
    pub state: Option<DrawGameState>,
    /// Turn the canvas belongs to.
    pub turn_id: u32,
    /// Ops that rebuild the canvas.
    pub canvas_ops: Vec<DrawOp>,
    pub chat: Vec<DrawChatEntry>,
    /// Sequence number of the last event this view includes (events with a sequence number at
    /// or below it are already part of the view).
    pub seq: u64,
    #[serde(skip)]
    pub clock: Option<DrawClock>,
}

/// A game event as forwarded to the UI: `seq` increases by one per event, so a window can drop
/// what its view already holds and refetch the view when it sees a gap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawGameEnvelope {
    pub seq: u64,
    pub event: DrawGameEvent,
    /// Countdown of the phase after this event.
    #[serde(skip)]
    pub clock: Option<DrawClock>,
}

/// What changed after [`LocalDrawGame::apply`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrawGameChange {
    /// We joined, switched or left a game (the roster snapshot must be rebuilt).
    pub membership: bool,
}

#[derive(Debug, Default)]
pub struct LocalDrawGame {
    state: Option<DrawGameState>,
    /// The countdown and the phase it belongs to.
    clock: Option<(PhaseKey, DrawClock)>,
    canvas: DrawCanvas,
    canvas_turn: u32,
    chat: VecDeque<DrawChatEntry>,
    seq: u64,
    warned_turn: Option<(u32, u32)>,
    warned_critical_turn: Option<(u32, u32)>,
}

/// Game, turn and kind of phase: together they name one countdown.
type PhaseKey = (u32, u32, std::mem::Discriminant<DrawGamePhase>);

fn phase_key(state: &DrawGameState) -> PhaseKey {
    (
        state.game_id,
        state.turn_id,
        std::mem::discriminant(&state.phase),
    )
}

fn remaining_mut(phase: &mut DrawGamePhase) -> Option<&mut u32> {
    match phase {
        DrawGamePhase::Choosing { remaining_ms, .. }
        | DrawGamePhase::Drawing { remaining_ms, .. }
        | DrawGamePhase::Reveal { remaining_ms, .. } => Some(remaining_ms),
        DrawGamePhase::Lobby | DrawGamePhase::GameOver => None,
    }
}

impl LocalDrawGame {
    /// Pick one local cue for a new phase or the first low-time update of a turn.
    pub(crate) fn cue_for(&mut self, next: &DrawGameState) -> Option<SoundCue> {
        let previous = self.state.as_ref()?;
        let turn = (next.game_id, next.turn_id);
        if (previous.game_id, previous.turn_id) != turn {
            return None;
        }
        match (&previous.phase, &next.phase) {
            (DrawGamePhase::Drawing { .. }, DrawGamePhase::Drawing { remaining_ms, .. })
                if *remaining_ms <= DRAW_CRITICAL_TIME_MS
                    && self.warned_critical_turn != Some(turn) =>
            {
                self.warned_critical_turn = Some(turn);
                Some(SoundCue::DrawTimeCritical)
            }
            (DrawGamePhase::Drawing { .. }, DrawGamePhase::Drawing { remaining_ms, .. })
                if *remaining_ms <= DRAW_LOW_TIME_MS && self.warned_turn != Some(turn) =>
            {
                self.warned_turn = Some(turn);
                Some(SoundCue::DrawTimeLow)
            }
            (DrawGamePhase::Choosing { .. }, DrawGamePhase::Drawing { .. }) => {
                Some(SoundCue::DrawStart)
            }
            (DrawGamePhase::Drawing { .. }, DrawGamePhase::Reveal { .. }) => {
                Some(SoundCue::DrawEnd)
            }
            _ => None,
        }
    }

    /// Channel of the game we are in.
    #[must_use]
    pub fn channel_id(&self) -> Option<ChannelId> {
        self.state.as_ref().map(|s| s.channel_id)
    }

    fn game_id(&self) -> Option<u32> {
        self.state.as_ref().map(|s| s.game_id)
    }

    /// Countdown of the current phase, if it has one.
    #[must_use]
    pub fn clock(&self) -> Option<DrawClock> {
        self.clock.map(|(_, clock)| clock)
    }

    /// Follow the server's countdown. A phase never gets longer, but a message can only be
    /// late, which makes the end look further away than it is. So the earliest end reported
    /// for a phase is the right one.
    fn set_clock(&mut self, state: &DrawGameState, at: Instant) {
        let key = phase_key(state);
        let mut phase = state.phase.clone();
        self.clock = remaining_mut(&mut phase).copied().map(|remaining_ms| {
            let ends_at = at + Duration::from_millis(remaining_ms.into());
            let before = self.clock.filter(|(k, _)| *k == key).map(|(_, c)| c);
            let total_ms = match (&state.phase, before) {
                (DrawGamePhase::Drawing { total_ms, .. }, _) => *total_ms,
                (_, Some(before)) => before.total_ms,
                _ => remaining_ms,
            };
            let clock = DrawClock {
                ends_at: before.map_or(ends_at, |b| b.ends_at.min(ends_at)),
                total_ms,
            };
            (key, clock)
        });
    }

    /// Forget the game (we left, or the session ended).
    pub fn reset(&mut self) -> bool {
        let was_in = self.state.is_some();
        // Keep counting: windows compare sequence numbers across resets.
        *self = Self {
            seq: self.seq,
            ..Self::default()
        };
        was_in
    }

    fn set_canvas(&mut self, turn_id: u32, ops: Vec<DrawOp>) {
        self.canvas = DrawCanvas::new();
        self.canvas_turn = turn_id;
        for op in ops {
            let _ = self.canvas.apply(op);
        }
    }

    /// Apply ops we draw ourselves, exactly as the server will.
    pub fn apply_own_ops(&mut self, ops: &[DrawOp]) {
        for op in ops {
            if let Some(op) = op.clone().sanitized() {
                let _ = self.canvas.apply(op);
            }
        }
    }

    /// Sequence number of the last applied event.
    #[must_use]
    pub const fn seq(&self) -> u64 {
        self.seq
    }

    /// Apply one server event that arrived at `now` (bumps [`Self::seq`]).
    pub fn apply(&mut self, event: &DrawGameEvent, now: Instant) -> DrawGameChange {
        self.seq += 1;
        match event {
            DrawGameEvent::Listed(_) => DrawGameChange { membership: false },
            DrawGameEvent::Closed { game_id, .. } => {
                let ours = self.game_id() == Some(*game_id);
                if ours {
                    self.reset();
                }
                DrawGameChange { membership: ours }
            }
            DrawGameEvent::State(state) => {
                let switched = self.game_id() != Some(state.game_id);
                if switched {
                    self.chat.clear();
                }
                if switched || state.turn_id != self.canvas_turn {
                    self.set_canvas(state.turn_id, Vec::new());
                }
                self.set_clock(state, now);
                self.state = Some(state.clone());
                DrawGameChange {
                    membership: switched,
                }
            }
            DrawGameEvent::Draw { turn_id, ops } => {
                if *turn_id == self.canvas_turn {
                    for op in ops {
                        let _ = self.canvas.apply(op.clone());
                    }
                }
                DrawGameChange { membership: false }
            }
            DrawGameEvent::Canvas { turn_id, ops } => {
                self.set_canvas(*turn_id, ops.clone());
                DrawGameChange { membership: false }
            }
            DrawGameEvent::Chat(entry) => {
                if self.chat.len() == CHAT_HISTORY {
                    self.chat.pop_front();
                }
                self.chat.push_back(entry.clone());
                DrawGameChange { membership: false }
            }
        }
    }

    /// Our game as of `now`.
    #[must_use]
    pub fn view(&self, now: Instant) -> DrawGameView {
        let state = self.state.clone().map(|mut state| {
            if let (Some(left), Some(clock)) = (remaining_mut(&mut state.phase), self.clock()) {
                *left = clock.left_ms(now);
            }
            state
        });
        DrawGameView {
            state,
            turn_id: self.canvas_turn,
            canvas_ops: self.canvas.replay_ops(),
            chat: self.chat.iter().cloned().collect(),
            seq: self.seq,
            clock: self.clock(),
        }
    }
}

#[cfg(test)]
mod tests {
    use mumina_protocol::{DrawChatKind, DrawGameSettings};

    use super::*;

    fn state(game_id: u32, turn_id: u32, remaining_ms: u32) -> DrawGameState {
        DrawGameState {
            game_id,
            channel_id: 3,
            host_session_id: 1,
            settings: DrawGameSettings::default(),
            players: Vec::new(),
            phase: DrawGamePhase::Drawing {
                drawer: 1,
                remaining_ms,
                total_ms: 80_000,
                hint: "___".into(),
                word: None,
            },
            round: 1,
            turn_id,
            my_words: Vec::new(),
            custom_words_left: 0,
            saveable_words: Vec::new(),
        }
    }

    fn stroke() -> DrawOp {
        DrawOp::Stroke {
            color: 0,
            points: vec![4, 4, 8],
        }
    }

    #[test]
    fn low_time_cue_does_not_repeat_when_state_refreshes() {
        let now = Instant::now();
        let mut game = LocalDrawGame::default();
        let drawing = state(7, 2, 30_000);
        let mut choosing = drawing.clone();
        choosing.phase = DrawGamePhase::Choosing {
            drawer: 1,
            remaining_ms: 15_000,
            choices: Vec::new(),
        };
        game.apply(&DrawGameEvent::State(choosing), now);
        assert_eq!(game.cue_for(&drawing), Some(SoundCue::DrawStart));
        game.apply(&DrawGameEvent::State(drawing), now);
        let warning = state(7, 2, 10_000);
        assert_eq!(game.cue_for(&warning), Some(SoundCue::DrawTimeLow));
        game.apply(&DrawGameEvent::State(warning), now);
        let low = state(7, 2, 9_000);
        assert_eq!(game.cue_for(&low), None);
        let critical = state(7, 2, 5_000);
        assert_eq!(game.cue_for(&critical), Some(SoundCue::DrawTimeCritical));
        game.apply(&DrawGameEvent::State(critical), now);
        let critical_repeat = state(7, 2, 4_000);
        assert_eq!(game.cue_for(&critical_repeat), None);
        let mut reveal = critical_repeat;
        reveal.phase = DrawGamePhase::Reveal {
            drawer: 1,
            word: "cat".into(),
            remaining_ms: 6000,
            reason: mumina_protocol::DrawTurnEndReason::TimeUp,
            scores: Vec::new(),
        };
        assert_eq!(game.cue_for(&reveal), Some(SoundCue::DrawEnd));
    }

    #[test]
    fn late_messages_never_add_time_to_the_clock() {
        let t0 = Instant::now();
        let after = |ms| t0 + Duration::from_millis(ms);
        let mut game = LocalDrawGame::default();
        // Three seconds late: until something better arrives this is the best guess.
        game.apply(&DrawGameEvent::State(state(7, 2, 80_000)), after(3_000));
        assert_eq!(game.clock().unwrap().left_ms(after(3_000)), 80_000);
        // On time: 30 s in, 50 s left. The clock corrects itself.
        game.apply(&DrawGameEvent::State(state(7, 2, 50_000)), after(30_000));
        assert_eq!(game.clock().unwrap().left_ms(after(30_000)), 50_000);
        // Late again (sent at 40 s): no jump back up.
        game.apply(&DrawGameEvent::State(state(7, 2, 40_000)), after(42_500));
        assert_eq!(game.clock().unwrap().left_ms(after(42_500)), 37_500);
        let DrawGamePhase::Drawing { remaining_ms, .. } =
            game.view(after(42_500)).state.unwrap().phase
        else {
            panic!("still drawing");
        };
        assert_eq!(remaining_ms, 37_500);
        // The next turn starts over, with a full bar again.
        game.apply(&DrawGameEvent::State(state(7, 3, 80_000)), after(60_000));
        let clock = game.clock().unwrap();
        assert_eq!(
            (clock.left_ms(after(60_000)), clock.total_ms),
            (80_000, 80_000)
        );
        assert_eq!(clock.left_ms(after(200_000)), 0);
    }

    #[test]
    fn a_new_choice_gets_a_full_bar_after_joining_midway() {
        let t0 = Instant::now();
        let choosing = |turn_id, remaining_ms| {
            let mut s = state(7, turn_id, 0);
            s.phase = DrawGamePhase::Choosing {
                drawer: 1,
                remaining_ms,
                choices: Vec::new(),
            };
            DrawGameEvent::State(s)
        };
        let mut game = LocalDrawGame::default();
        game.apply(&choosing(2, 3_000), t0);
        // That drawer left, so the next one chooses.
        game.apply(&choosing(3, 15_000), t0);
        assert_eq!(game.clock().unwrap().total_ms, 15_000);
        let mut lobby = state(7, 3, 0);
        lobby.phase = DrawGamePhase::Lobby;
        game.apply(&DrawGameEvent::State(lobby), t0);
        assert_eq!(game.clock(), None);
    }

    #[test]
    fn canvas_follows_turns_and_view_ages_timers() {
        let t0 = Instant::now();
        let mut g = LocalDrawGame::default();
        assert!(
            g.apply(&DrawGameEvent::State(state(7, 2, 10_000)), t0)
                .membership
        );
        g.apply(
            &DrawGameEvent::Draw {
                turn_id: 2,
                ops: vec![stroke()],
            },
            t0,
        );
        g.apply(
            &DrawGameEvent::Draw {
                turn_id: 1,
                ops: vec![stroke()],
            },
            t0,
        );
        g.apply_own_ops(&[DrawOp::Extend {
            points: vec![8, 8, 8],
        }]);
        let view = g.view(t0 + Duration::from_millis(2_500));
        assert_eq!(view.canvas_ops.len(), 1, "stale turn ignored");
        assert!(matches!(
            view.state.unwrap().phase,
            DrawGamePhase::Drawing {
                remaining_ms: 7_500,
                ..
            }
        ));
        // Next turn clears the canvas; same game keeps chat.
        g.apply(
            &DrawGameEvent::Chat(DrawChatEntry {
                kind: DrawChatKind::System,
                session_id: None,
                nickname: String::new(),
                text: "hi".into(),
            }),
            t0,
        );
        assert!(
            !g.apply(&DrawGameEvent::State(state(7, 3, 1)), t0)
                .membership
        );
        assert!(g.view(t0).canvas_ops.is_empty());
        assert_eq!(g.view(t0).chat.len(), 1);
        // Closing another game does nothing; closing ours resets.
        let other = DrawGameEvent::Closed {
            channel_id: 9,
            game_id: 8,
        };
        assert!(!g.apply(&other, t0).membership);
        let ours = DrawGameEvent::Closed {
            channel_id: 3,
            game_id: 7,
        };
        assert!(g.apply(&ours, t0).membership);
        assert_eq!(g.channel_id(), None);
        assert_eq!(g.view(t0).seq, 7, "every event counts, across resets");
    }
}
