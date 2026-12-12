use std::time::{Duration, Instant};

use mumina_protocol::{DrawChatKind, DrawGamePhase, DrawGameSettings, DrawOp, DrawTurnEndReason};

use super::{DrawGame, GameEffect};

const ANN: u16 = 1;
const BO: u16 = 2;
const CY: u16 = 3;

fn game_with(players: &[(u16, &str)]) -> DrawGame {
    let (host, nick) = players[0];
    let mut g = DrawGame::new(9, 4, host, nick.to_string(), 42);
    for &(id, nick) in &players[1..] {
        g.add_player(id, nick.to_string()).expect("join");
    }
    g
}

fn chats(fx: &[GameEffect]) -> Vec<(Vec<u16>, DrawChatKind, String)> {
    fx.iter()
        .filter_map(|e| match e {
            GameEffect::Chat { to, entry } => Some((to.clone(), entry.kind, entry.text.clone())),
            _ => None,
        })
        .collect()
}

fn phase(g: &DrawGame, viewer: u16, now: Instant) -> DrawGamePhase {
    g.state_for(viewer, now).phase
}

/// Start the game and have the first drawer pick choice 0; returns (drawer, word).
fn start_and_choose(g: &mut DrawGame, now: Instant) -> (u16, String) {
    g.start(ANN, now, Vec::new()).expect("start");
    let DrawGamePhase::Choosing { drawer, .. } = phase(g, ANN, now) else {
        panic!("expected choosing");
    };
    g.choose_word(drawer, 0, now).expect("choose");
    let DrawGamePhase::Drawing {
        word: Some(word), ..
    } = phase(g, drawer, now)
    else {
        panic!("drawer sees the word");
    };
    (drawer, word)
}

#[test]
fn start_needs_host_and_two_players() {
    let now = Instant::now();
    let mut solo = game_with(&[(ANN, "Ann")]);
    assert!(solo.start(ANN, now, Vec::new()).is_err());
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    assert!(g.start(BO, now, Vec::new()).is_err());
    assert!(g.configure(BO, DrawGameSettings::default()).is_err());
    assert!(g.start(ANN, now, Vec::new()).is_ok());
    assert!(g.configure(ANN, DrawGameSettings::default()).is_err());
}

#[test]
fn word_is_secret_until_guessed_and_scores_add_up() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo"), (CY, "Cy")]);
    let (drawer, word) = start_and_choose(&mut g, now);
    assert_eq!(drawer, ANN, "players draw in join order");

    let DrawGamePhase::Drawing {
        word: seen, hint, ..
    } = phase(&g, BO, now)
    else {
        panic!("drawing");
    };
    assert_eq!(seen, None);
    assert!(hint.contains('_') && hint.chars().count() == word.chars().count());

    // A wrong guess is public; the correct one is not echoed as text.
    let fx = g.guess(BO, "definitely not it", now).unwrap();
    assert_eq!(chats(&fx)[0].1, DrawChatKind::Guess);
    let later = now + Duration::from_secs(8);
    let fx = g.guess(BO, &word.to_uppercase(), later).unwrap();
    let c = chats(&fx);
    assert_eq!(c[0].1, DrawChatKind::Correct);
    assert!(!c[0].2.contains(&word));
    let DrawGamePhase::Drawing { word: seen, .. } = phase(&g, BO, later) else {
        panic!("still drawing while Cy guesses");
    };
    assert_eq!(seen.as_deref(), Some(word.as_str()));

    // Bo now chats only with insiders (drawer + guessed).
    let fx = g.guess(BO, "nice drawing", later).unwrap();
    let c = chats(&fx);
    assert_eq!(c[0].1, DrawChatKind::Insider);
    let mut to = c[0].0.clone();
    to.sort_unstable();
    assert_eq!(to, vec![ANN, BO]);

    // Cy guesses last: the turn ends and the drawer receives credit for both solves.
    let fx = g.guess(CY, &word, later).unwrap();
    assert!(
        chats(&fx)
            .iter()
            .any(|(_, k, t)| *k == DrawChatKind::System && t.contains(&word))
    );
    let DrawGamePhase::Reveal { reason, scores, .. } = phase(&g, CY, later) else {
        panic!("reveal");
    };
    assert_eq!(reason, DrawTurnEndReason::AllGuessed);
    assert_eq!(scores[0].session_id, ANN);
    let state = g.state_for(ANN, later);
    let score = |id| {
        state
            .players
            .iter()
            .find(|p| p.session_id == id)
            .unwrap()
            .score
    };
    assert!(score(BO) > score(CY), "first guesser earns more");
    assert_eq!(score(ANN), 100 + 3 * (score(BO) + score(CY)) / 20);

    // After the reveal the next player draws.
    let next = later + Duration::from_secs(7);
    g.tick(next);
    let DrawGamePhase::Choosing {
        drawer, choices, ..
    } = phase(&g, BO, next)
    else {
        panic!("next turn");
    };
    assert_eq!(drawer, BO);
    assert_eq!(choices.len(), 3);
    assert!(
        matches!(phase(&g, ANN, next), DrawGamePhase::Choosing { choices, .. } if choices.is_empty())
    );
}

#[test]
fn faster_guesser_wins_a_duel() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    g.configure(
        ANN,
        DrawGameSettings {
            rounds: 1,
            draw_time_secs: 30,
            ..DrawGameSettings::default()
        },
    )
    .unwrap();
    let (_, word) = start_and_choose(&mut g, now);
    let first_solve = now + Duration::from_secs(3);
    g.guess(BO, &word, first_solve).unwrap();
    let DrawGamePhase::Reveal { scores, .. } = phase(&g, BO, first_solve) else {
        panic!("first solve should reveal the word");
    };
    assert!(scores[1].points > scores[0].points);

    let second_turn = first_solve + super::REVEAL_TIME;
    g.tick(second_turn);
    g.choose_word(BO, 0, second_turn).unwrap();
    let DrawGamePhase::Drawing {
        word: Some(word), ..
    } = phase(&g, BO, second_turn)
    else {
        panic!("Bo should draw next");
    };
    let second_solve = second_turn + Duration::from_secs(20);
    g.guess(ANN, &word, second_solve).unwrap();
    let finish = second_solve + super::REVEAL_TIME;
    g.tick(finish);
    let state = g.state_for(ANN, finish);
    assert_eq!(state.phase, DrawGamePhase::GameOver);
    assert!(state.players[1].score > state.players[0].score, "{state:?}");
}

#[test]
fn low_time_update_is_sent_once_and_late_guesses_score_zero() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    g.configure(
        ANN,
        DrawGameSettings {
            draw_time_secs: 30,
            max_hints: 0,
            ..DrawGameSettings::default()
        },
    )
    .unwrap();
    let (_, word) = start_and_choose(&mut g, now);
    assert!(g.tick(now + Duration::from_secs(19)).is_empty());
    assert_eq!(
        g.tick(now + Duration::from_secs(20)),
        vec![GameEffect::State]
    );
    assert!(g.tick(now + Duration::from_secs(21)).is_empty());
    let deadline = now + Duration::from_secs(30);
    g.guess(BO, &word, deadline).unwrap();
    let DrawGamePhase::Reveal { scores, reason, .. } = phase(&g, BO, deadline) else {
        panic!("the deadline should end the drawing");
    };
    assert_eq!(reason, DrawTurnEndReason::TimeUp);
    assert!(scores.iter().all(|score| score.points == 0));
}

#[test]
fn close_guesses_get_a_private_hint() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    g.submit_words(BO, &["elephant".to_string()]).unwrap();
    g.configure(
        ANN,
        DrawGameSettings {
            custom_words_only: true,
            ..DrawGameSettings::default()
        },
    )
    .unwrap();
    let (_, word) = start_and_choose(&mut g, now);
    assert_eq!(word, "elephant");
    let c = chats(&g.guess(BO, "elephent", now).unwrap());
    assert_eq!(c.len(), 2);
    assert_eq!((c[1].0.clone(), c[1].1), (vec![BO], DrawChatKind::Close));
}

#[test]
fn custom_words_go_to_other_players_only() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    g.configure(
        ANN,
        DrawGameSettings {
            custom_words_only: true,
            word_choices: 5,
            ..DrawGameSettings::default()
        },
    )
    .unwrap();
    let fx = g
        .submit_words(
            ANN,
            &["Rubber Duck".into(), "rubber-duck".into(), "x".into()],
        )
        .unwrap();
    let note = &chats(&fx)[0];
    assert_eq!(note.0, vec![ANN]);
    assert!(
        note.2.contains("Added 1 word")
            && note.2.contains("1 already")
            && note.2.contains("1 invalid")
    );
    g.submit_words(BO, &["Lava Lamp".into(), "Moon Boot".into()])
        .unwrap();

    let ann_view = g.state_for(ANN, now);
    assert_eq!(ann_view.my_words.len(), 1);
    assert_eq!(ann_view.custom_words_left, 3);
    assert_eq!(ann_view.players[1].words_submitted, 2);

    // Ann draws first and is offered only Bo's words.
    g.start(ANN, now, Vec::new()).unwrap();
    let DrawGamePhase::Choosing { choices, .. } = phase(&g, ANN, now) else {
        panic!("choosing");
    };
    let mut sorted = choices.clone();
    sorted.sort();
    assert_eq!(sorted, vec!["Lava Lamp", "Moon Boot"]);
    g.choose_word(ANN, 0, now).unwrap();
    assert_eq!(g.state_for(BO, now).custom_words_left, 2);
    assert!(g.remove_word(BO, &choices[0]).is_err(), "used words stay");
    assert!(g.remove_word(BO, &choices[1]).is_ok());

    // Bo draws next and gets Ann's word.
    g.skip_turn(ANN, now).unwrap();
    g.tick(now + Duration::from_secs(7));
    let DrawGamePhase::Choosing {
        drawer, choices, ..
    } = phase(&g, BO, now)
    else {
        panic!("choosing");
    };
    assert_eq!((drawer, choices), (BO, vec!["Rubber Duck".to_string()]));
}

#[test]
fn only_the_drawer_draws_and_ops_reach_everyone_else() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo"), (CY, "Cy")]);
    start_and_choose(&mut g, now);
    let stroke = DrawOp::Stroke {
        color: 0xFF_0000,
        points: vec![100, 100, 20],
    };
    assert!(g.draw(BO, vec![stroke.clone()]).is_empty());
    let fx = g.draw(
        ANN,
        vec![stroke, DrawOp::Extend { points: vec![1, 2] }, DrawOp::Undo],
    );
    let [GameEffect::Draw { to, ops, .. }] = fx.as_slice() else {
        panic!("one draw effect");
    };
    assert_eq!(to, &vec![BO, CY]);
    assert_eq!(ops.len(), 2, "the malformed extend is dropped");
    assert_eq!(g.canvas_ops().len(), 2, "undone stroke kept for redo");
}

#[test]
fn timers_reveal_hints_auto_pick_and_end_the_game() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    g.configure(
        ANN,
        DrawGameSettings {
            rounds: 1,
            draw_time_secs: 30,
            ..DrawGameSettings::default()
        },
    )
    .unwrap();
    g.start(ANN, now, Vec::new()).unwrap();
    let mut t = now + Duration::from_secs(16);
    g.tick(t);
    let DrawGamePhase::Drawing { hint, .. } = phase(&g, BO, t) else {
        panic!("auto-picked");
    };
    let hidden = hint.matches('_').count();
    t += Duration::from_secs(29);
    g.tick(t);
    if let DrawGamePhase::Drawing { hint, .. } = phase(&g, BO, t) {
        assert!(hint.matches('_').count() <= hidden);
    }
    t += Duration::from_secs(2);
    g.tick(t);
    assert!(matches!(
        phase(&g, BO, t),
        DrawGamePhase::Reveal {
            reason: DrawTurnEndReason::TimeUp,
            ..
        }
    ));
    // Bo's turn, then the single round is over.
    for _ in 0..4 {
        t += Duration::from_secs(40);
        g.tick(t);
    }
    assert_eq!(phase(&g, ANN, t), DrawGamePhase::GameOver);
    assert!(!g.summary().in_progress);
    g.return_to_lobby(ANN).unwrap();
    assert_eq!(phase(&g, ANN, t), DrawGamePhase::Lobby);
}

#[test]
fn hints_never_reveal_more_than_half() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    g.configure(
        ANN,
        DrawGameSettings {
            max_hints: 6,
            ..DrawGameSettings::default()
        },
    )
    .unwrap();
    let (_, word) = start_and_choose(&mut g, now);
    g.tick(now + Duration::from_secs(79));
    let DrawGamePhase::Drawing { hint, .. } = phase(&g, BO, now + Duration::from_secs(79)) else {
        panic!("drawing");
    };
    let letters = word.chars().filter(|c| c.is_alphanumeric()).count();
    let shown = letters - hint.matches('_').count();
    assert!(shown * 2 <= letters, "{hint} for {word}");
}

#[test]
fn leaving_hands_over_host_and_ends_the_drawers_turn() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo"), (CY, "Cy")]);
    start_and_choose(&mut g, now);
    g.remove_player(ANN, now);
    let state = g.state_for(BO, now);
    assert_eq!(state.host_session_id, BO);
    assert!(matches!(
        state.phase,
        DrawGamePhase::Reveal {
            reason: DrawTurnEndReason::DrawerLeft,
            ..
        }
    ));
    g.remove_player(CY, now);
    assert_eq!(phase(&g, BO, now), DrawGamePhase::Lobby);
    g.remove_player(BO, now);
    assert!(g.is_empty());
}

#[test]
fn last_guesser_leaving_ends_the_turn() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo"), (CY, "Cy")]);
    let (_, word) = start_and_choose(&mut g, now);
    g.guess(BO, &word, now).unwrap();
    g.remove_player(CY, now);
    assert!(matches!(
        phase(&g, BO, now),
        DrawGamePhase::Reveal {
            reason: DrawTurnEndReason::AllGuessed,
            ..
        }
    ));
}

#[test]
fn custom_words_come_first_with_a_saved_list() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    let list = DrawGameSettings {
        word_list_id: Some(7),
        word_choices: 3,
        ..DrawGameSettings::default()
    };
    g.configure(ANN, list).unwrap();
    // Players can still add words while a list is selected; Ann draws first, so Bo's count.
    g.submit_words(BO, &["rubber duck".to_string()]).unwrap();
    g.start(
        ANN,
        now,
        vec!["kettle".into(), "lighthouse".into(), "anchor".into()],
    )
    .unwrap();
    let DrawGamePhase::Choosing { choices, .. } = phase(&g, ANN, now) else {
        panic!("choosing");
    };
    assert_eq!(choices.len(), 3);
    assert_eq!(choices[0], "rubber duck", "custom words are offered first");
    assert!(
        choices[1..]
            .iter()
            .all(|c| ["kettle", "lighthouse", "anchor"].contains(&c.as_str())),
        "the rest comes from the saved list, never built-in words: {choices:?}"
    );
}

#[test]
fn paste_needs_every_player_to_support_it() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    g.set_paste_support(ANN, true, true);
    assert!(!g.state_for(ANN, now).paste_enabled, "Bo's client is older");
    let (drawer, _) = start_and_choose(&mut g, now);
    let paste = DrawOp::Paste {
        x: 0,
        y: 0,
        width: 10,
        height: 10,
        to_x: 100,
        to_y: 100,
        transparent: false,
        lasso: Vec::new(),
    };
    let transparent = DrawOp::Paste {
        x: 0,
        y: 0,
        width: 10,
        height: 10,
        to_x: 200,
        to_y: 200,
        transparent: true,
        lasso: Vec::new(),
    };
    let lasso = DrawOp::Paste {
        x: 0,
        y: 0,
        width: 10,
        height: 10,
        to_x: 300,
        to_y: 300,
        transparent: false,
        lasso: vec![0, 0, 10, 0, 5, 10],
    };
    assert!(g.draw(drawer, vec![paste.clone()]).is_empty(), "refused");
    g.set_paste_support(BO, true, false);
    let state = g.state_for(BO, now);
    assert!(state.paste_enabled);
    assert!(!state.paste_mask_enabled, "Bo's client pastes opaque only");
    assert!(
        g.draw(drawer, vec![transparent.clone()]).is_empty(),
        "refused"
    );
    assert_eq!(g.draw(drawer, vec![paste.clone()]).len(), 1);
    g.set_paste_support(BO, true, true);
    assert!(g.state_for(BO, now).paste_mask_enabled);
    assert_eq!(
        g.draw(drawer, vec![transparent.clone(), lasso.clone()])
            .len(),
        1
    );
    assert_eq!(g.canvas_ops(), vec![paste, transparent, lasso]);
}

#[test]
fn saveable_words_never_leak_unused_secret_words() {
    let now = Instant::now();
    let mut g = game_with(&[(ANN, "Ann"), (BO, "Bo")]);
    g.submit_words(ANN, &["lava lamp".to_string()]).unwrap();
    g.submit_words(BO, &["moon boot".to_string(), "jetpack".to_string()])
        .unwrap();
    assert_eq!(g.state_for(ANN, now).saveable_words, ["lava lamp"]);
    let mut bo = g.state_for(BO, now).saveable_words;
    bo.sort();
    assert_eq!(bo, ["jetpack", "moon boot"]);
    // Ann draws one of Bo's words: hidden while drawing, then saveable for Ann after the game.
    let (drawer, word) = start_and_choose(&mut g, now);
    assert_eq!(drawer, ANN);
    assert!(
        g.state_for(ANN, now).saveable_words.is_empty(),
        "not mid-game"
    );
    g.skip_turn(ANN, now).unwrap();
    let mut after = now;
    for _ in 0..200 {
        if matches!(phase(&g, ANN, after), DrawGamePhase::GameOver) {
            break;
        }
        after += Duration::from_secs(5);
        let _ = g.tick(after);
        if let DrawGamePhase::Choosing { drawer, .. } = phase(&g, ANN, after) {
            let _ = g.skip_turn(drawer, after);
        }
    }
    assert!(matches!(phase(&g, ANN, after), DrawGamePhase::GameOver));
    let saveable = g.state_for(ANN, after).saveable_words;
    assert!(saveable.contains(&"lava lamp".to_string()));
    assert!(saveable.contains(&word), "the drawn word was revealed");
}
