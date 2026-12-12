//! Maps the core's `DrawGameState` onto the `DrawState` view model: word bar, ranked players,
//! turn reveal, lobby settings and words, and the countdown.

use std::collections::HashMap;

use mumina_protocol::{
    DRAW_LOW_TIME_MS, DrawGamePhase, DrawGameSettings, DrawGameState, DrawTurnEndReason,
};
use slint::{ModelRc, SharedString, VecModel};
use unicode_segmentation::UnicodeSegmentation;

use super::DrawUi;
use crate::{DrawPlayerRow, DrawScoreRow, DrawState, DrawWordRow};

/// Lobby setting choices (the server sanitizes whatever is sent).
const ROUNDS: [u16; 8] = [1, 2, 3, 4, 5, 6, 8, 10];
const DRAW_TIMES: [u16; 10] = [30, 45, 60, 80, 100, 120, 150, 180, 240, 300];
const WORD_CHOICES: [u16; 5] = [1, 2, 3, 4, 5];
const HINTS: [u16; 7] = [0, 1, 2, 3, 4, 5, 6];

/// Fill the lobby combo boxes once per window.
pub fn set_options(ds: &DrawState) {
    let opts = |values: &[u16], suffix: &str| {
        strings(values.iter().map(|v| format!("{v}{suffix}")).collect())
    };
    ds.set_rounds_options(opts(&ROUNDS, ""));
    ds.set_draw_time_options(opts(&DRAW_TIMES, " s"));
    ds.set_word_choices_options(opts(&WORD_CHOICES, ""));
    ds.set_hints_options(opts(&HINTS, ""));
}

/// The settings currently picked in the lobby combo boxes.
pub fn settings_from(ds: &DrawState, word_list_id: Option<u32>) -> DrawGameSettings {
    let pick = |values: &[u16], index: i32| {
        let i = usize::try_from(index).unwrap_or(0).min(values.len() - 1);
        values[i]
    };
    let byte = |v: u16| u8::try_from(v).unwrap_or(u8::MAX);
    DrawGameSettings {
        rounds: byte(pick(&ROUNDS, ds.get_rounds_index())),
        draw_time_secs: pick(&DRAW_TIMES, ds.get_draw_time_index()),
        word_choices: byte(pick(&WORD_CHOICES, ds.get_word_choices_index())),
        max_hints: byte(pick(&HINTS, ds.get_hints_index())),
        custom_words_only: ds.get_custom_only(),
        word_list_id,
    }
    .sanitized()
}

/// Index of the choice closest to `value`.
fn index_of(values: &[u16], value: u16) -> i32 {
    let best = values
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| v.abs_diff(value))
        .map_or(0, |(i, _)| i);
    i32::try_from(best).unwrap_or(0)
}

/// Split a word or hint into display cells: one per character (`_` = blank, upper-cased), with a
/// `" "` cell between words, plus the letter counts per word ("5 3").
pub fn hint_cells(text: &str) -> (Vec<String>, String) {
    let mut cells = Vec::new();
    let mut lens = Vec::new();
    for (i, word) in text.split(' ').filter(|w| !w.is_empty()).enumerate() {
        if i > 0 {
            cells.push(" ".to_string());
        }
        cells.extend(word.graphemes(true).map(str::to_uppercase));
        lens.push(
            word.graphemes(true)
                .filter(|cell| !matches!(*cell, "-" | "'"))
                .count()
                .to_string(),
        );
    }
    (cells, lens.join(" "))
}

/// Letter counts per word of a guess, counted like the hint's ("4 4" for "lava lamp"), so
/// guessers can compare a guess with the word's length.
pub fn letter_count(guess: &str) -> String {
    hint_cells(&guess.split_whitespace().collect::<Vec<_>>().join(" ")).1
}

/// Seconds as `S` below a minute, else `M:SS`.
pub fn format_seconds(ms: u32) -> String {
    let s = ms.div_ceil(1000);
    if s >= 60 {
        format!("{}:{:02}", s / 60, s % 60)
    } else {
        s.to_string()
    }
}

fn strings(items: Vec<String>) -> ModelRc<SharedString> {
    let v: Vec<SharedString> = items.into_iter().map(SharedString::from).collect();
    ModelRc::new(VecModel::from(v))
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

/// Players by score (ties share a rank), with this turn's points during the reveal.
fn ranked_players(s: &DrawGameState, own: Option<u16>, drawer: Option<u16>) -> Vec<DrawPlayerRow> {
    let gains: HashMap<u16, u32> = match &s.phase {
        DrawGamePhase::Reveal { scores, .. } => {
            scores.iter().map(|sc| (sc.session_id, sc.points)).collect()
        }
        _ => HashMap::new(),
    };
    let mut players: Vec<_> = s.players.iter().collect();
    players.sort_by_key(|p| std::cmp::Reverse(p.score));
    let mut rank = 0;
    let mut prev = None;
    players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if prev != Some(p.score) {
                rank = i32::try_from(i).unwrap_or(0) + 1;
                prev = Some(p.score);
            }
            DrawPlayerRow {
                session_id: i32::from(p.session_id),
                nickname: p.nickname.clone().into(),
                score: i32::try_from(p.score).unwrap_or(i32::MAX),
                rank,
                gain: gains
                    .get(&p.session_id)
                    .map_or(0, |g| i32::try_from(*g).unwrap_or(0)),
                guessed: p.guessed,
                drawing: drawer == Some(p.session_id),
                host: p.session_id == s.host_session_id,
                is_self: Some(p.session_id) == own,
                words: i32::from(p.words_submitted),
            }
        })
        .collect()
}

impl DrawUi {
    pub(super) fn render_state(&self) {
        let ds = self.state();
        let mut l = self.local.borrow_mut();
        let Some(s) = l.state.as_ref() else {
            ds.set_phase(-1);
            ds.set_round_text(SharedString::new());
            ds.set_timer(SharedString::new());
            ds.set_word_label(SharedString::new());
            ds.set_hint_chars(ModelRc::default());
            ds.set_shaped_word(SharedString::new());
            ds.set_word_note(SharedString::new());
            ds.set_choices(ModelRc::default());
            ds.set_players(ModelRc::default());
            ds.set_is_drawer(false);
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
        let my_guessed = s
            .players
            .iter()
            .any(|p| Some(p.session_id) == own && p.guessed);
        ds.set_is_host(own == Some(s.host_session_id));
        ds.set_is_drawer(is_drawer);
        ds.set_my_guessed(my_guessed);
        ds.set_host_name(name(s.host_session_id).into());
        ds.set_drawer_name(drawer.map(name).unwrap_or_default().into());
        ds.set_round_text(
            if drawer.is_some() {
                format!("Round {}/{}", s.round, s.settings.rounds)
            } else {
                String::new()
            }
            .into(),
        );

        // Word bar
        let (phase, label, word, note) = match &s.phase {
            DrawGamePhase::Lobby => (
                0,
                "",
                None,
                "Lobby: add words and wait for the host to start",
            ),
            DrawGamePhase::Choosing { .. } => (1, "", None, "Picking a word..."),
            DrawGamePhase::Drawing { hint, word, .. } => match word {
                Some(w) => (
                    2,
                    if is_drawer {
                        "Draw this:"
                    } else {
                        "You guessed:"
                    },
                    Some(w.as_str()),
                    "",
                ),
                None => (2, "", Some(hint.as_str()), ""),
            },
            DrawGamePhase::Reveal { word, .. } => (3, "", Some(word.as_str()), ""),
            DrawGamePhase::GameOver => (4, "", None, "Game over"),
        };
        let (mut cells, lens) = word.map(hint_cells).unwrap_or_default();
        // Let Slint shape complex scripts and apply bidirectional layout as one text run.
        // Long prompts also need a flexible text width at the minimum window size.
        let shaped = word.filter(|w| !w.is_ascii() || cells.len() > 19);
        if shaped.is_some() {
            cells.clear();
        }
        ds.set_phase(phase);
        ds.set_word_label(label.into());
        ds.set_hint_chars(strings(cells));
        ds.set_shaped_word(shaped.unwrap_or_default().into());
        ds.set_hint_len(lens.into());
        ds.set_word_note(note.into());

        // Phase panels
        let choices = match &s.phase {
            DrawGamePhase::Choosing { choices, .. } if is_drawer => choices.clone(),
            _ => Vec::new(),
        };
        ds.set_choices(strings(choices));
        if let DrawGamePhase::Reveal {
            word,
            reason,
            scores,
            drawer,
            ..
        } = &s.phase
        {
            ds.set_reveal_reason(
                match reason {
                    DrawTurnEndReason::AllGuessed => "Everyone guessed it!",
                    DrawTurnEndReason::TimeUp => "Time's up!",
                    DrawTurnEndReason::DrawerLeft => "The drawer left.",
                    DrawTurnEndReason::Skipped => "The turn was skipped.",
                }
                .into(),
            );
            ds.set_reveal_word(word.clone().into());
            ds.set_reveal_scores(model(
                scores
                    .iter()
                    .map(|sc| DrawScoreRow {
                        name: name(sc.session_id).into(),
                        points: i32::try_from(sc.points).unwrap_or(i32::MAX),
                        drew: sc.session_id == *drawer,
                    })
                    .collect(),
            ));
        }
        ds.set_players(model(ranked_players(s, own, drawer)));

        // Lobby
        ds.set_rounds_index(index_of(&ROUNDS, u16::from(s.settings.rounds)));
        ds.set_draw_time_index(index_of(&DRAW_TIMES, s.settings.draw_time_secs));
        ds.set_word_choices_index(index_of(&WORD_CHOICES, u16::from(s.settings.word_choices)));
        ds.set_hints_index(index_of(&HINTS, u16::from(s.settings.max_hints)));
        ds.set_custom_only(s.settings.custom_words_only);
        ds.set_paste_enabled(s.paste_enabled);
        ds.set_paste_mask_enabled(s.paste_mask_enabled);
        let tool = ds.get_tool();
        if (!s.paste_enabled && tool == 7) || (!s.paste_mask_enabled && tool == 8) {
            ds.set_tool(0);
        }
        ds.set_can_save_words(!s.saveable_words.is_empty());
        self.render_word_list_selection(s.settings.word_list_id);
        let unused = s.my_words.iter().filter(|w| !w.used).count();
        let others = usize::from(s.custom_words_left).saturating_sub(unused);
        ds.set_others_words(i32::try_from(others).unwrap_or(i32::MAX));
        ds.set_my_words(model(
            s.my_words
                .iter()
                .map(|w| DrawWordRow {
                    text: w.text.clone().into(),
                    used: w.used,
                })
                .collect(),
        ));
        ds.set_invite_sent(l.invite_sent_for == Some(s.game_id));

        // Guessers get the keyboard as soon as a drawing starts.
        let turn = s.turn_id;
        if phase == 2 && !is_drawer && l.focus_turn != turn {
            l.focus_turn = turn;
            ds.set_focus_guess(ds.get_focus_guess().wrapping_add(1));
        }
        drop(l);
        self.tick();
    }

    /// Countdown text and bar.
    pub(super) fn tick(&self) {
        let ds = self.state();
        let l = self.local.borrow();
        let remaining = l.state.as_ref().and_then(|s| match &s.phase {
            DrawGamePhase::Choosing { remaining_ms, .. }
            | DrawGamePhase::Drawing { remaining_ms, .. }
            | DrawGamePhase::Reveal { remaining_ms, .. } => Some(*remaining_ms),
            _ => None,
        });
        let drawing = l
            .state
            .as_ref()
            .is_some_and(|s| matches!(s.phase, DrawGamePhase::Drawing { .. }));
        match remaining {
            Some(ms) => {
                let elapsed = u32::try_from(l.state_at.elapsed().as_millis()).unwrap_or(u32::MAX);
                let left = ms.saturating_sub(elapsed);
                ds.set_timer(format_seconds(left).into());
                ds.set_timer_low(drawing && left <= DRAW_LOW_TIME_MS);
                #[allow(clippy::cast_precision_loss)] // Display only.
                let frac = if l.phase_total_ms > 0 {
                    left as f32 / l.phase_total_ms as f32
                } else {
                    0.0
                };
                ds.set_timer_fraction(frac);
            }
            None => {
                ds.set_timer(SharedString::new());
                ds.set_timer_low(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_cells_split_words_and_count_letters() {
        let (cells, lens) = hint_cells("l_va lamp");
        assert_eq!(cells, ["L", "_", "V", "A", " ", "L", "A", "M", "P"]);
        assert_eq!(lens, "4 4");
        let (_, lens) = hint_cells("jack-o'-lantern");
        assert_eq!(lens, "12");
        assert_eq!(letter_count("  lava\tlamp "), "4 4");
        assert_eq!(letter_count("rocket"), "6");
    }

    #[test]
    fn seconds_format() {
        assert_eq!(format_seconds(9_001), "10");
        assert_eq!(format_seconds(59_000), "59");
        assert_eq!(format_seconds(80_000), "1:20");
        assert_eq!(format_seconds(0), "0");
    }

    #[test]
    fn settings_index_snaps_to_nearest() {
        assert_eq!(index_of(&DRAW_TIMES, 80), 3);
        assert_eq!(index_of(&DRAW_TIMES, 85), 3);
        assert_eq!(index_of(&ROUNDS, 7), 5);
        assert_eq!(index_of(&HINTS, 0), 0);
    }
}
