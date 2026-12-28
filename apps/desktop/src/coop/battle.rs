//! The battle overlay: follows the battle's views, plays each turn step by step and shows the
//! moves, the hat claim or the result once the turn has played.
//!
//! The only timer is the pause between two playback steps.

use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_chicken::{
    BattleAction, BattlePhase, BattleView, CLAIM_SECS, CoopRequest, Opponent, TURN_SECS, element_of,
};
use mumina_games_client::{battle_event_sfx, battle_result_sfx};
use mumina_games_ui::{CoopBeat, CoopReward};
use slint::{Model, ModelRc, SharedString, VecModel};

use super::battle_art::{self, Place};
use super::battle_playback::{Playback, Standing, Take};
use super::{battle_view, state, view};
use crate::app::ArcadeMenu;
use crate::ui_util::sync_model_prop;

#[derive(Default)]
pub struct Local {
    playback: Playback,
    /// Waits out the step on screen.
    timer: slint::Timer,
    /// The log shown: an introduction, then `CoopView.battle_log` as far as it has played.
    log: Rc<VecModel<SharedString>>,
    log_tick: i32,
    beat_tick: i32,
    /// The result screen of this battle has been heard.
    result_heard: bool,
    /// The slot I picked: (battle id, turn, slot).
    pub chosen: Option<(u32, u16, i32)>,
}

/// Map the battle (or its absence) onto `CoopState`.
pub fn show(app: &Rc<ArcadeMenu>, l: &mut super::Local) {
    let st = state(app);
    let view = std::sync::Arc::clone(&l.view);
    let Some(b) = &view.battle else {
        st.set_battle_phase(-1);
        if l.battle.playback.battle().is_some() {
            closed(app);
        }
        l.battle = Local::default();
        l.clock.battle = None;
        return;
    };
    deadline(l, b);
    if l.battle.playback.battle() != Some(b.battle_id) {
        open(app, l, b);
    }
    let window_shown = super::shown(app);
    let lines = view.battle_log.len();
    match l.battle.playback.take(b, lines, window_shown) {
        Take::Keep => {}
        Take::Settle => settle(app, l),
        Take::Play { events } => {
            st.set_battle_playing(true);
            st.set_battle_phase(0);
            st.set_battle_turn(battle_view::turn(b).into());
            if !matches!(b.phase, BattlePhase::Choose { .. }) {
                st.set_confirm_forfeit(false);
            }
            fill_log(app, l, lines - events);
            advance(app, l);
        }
    }
}

/// The battle left the screen: clear it and give the keyboard back to the window.
fn closed(app: &Rc<ArcadeMenu>) {
    let st = state(app);
    st.set_battle_playing(false);
    st.set_confirm_forfeit(false);
    st.set_battle_beat(CoopBeat::default());
    st.set_reward(CoopReward::default());
    if !super::shown(app) {
        return;
    }
    // Keys go to the focused item, and the overlay that had the focus is gone. Deferred:
    // this runs while the coop's state is borrowed.
    let weak = Rc::downgrade(app);
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(app) = weak.upgrade() {
            super::window(&app).invoke_focus_window();
        }
    });
}

/// A new battle: its scene, who I face and a fresh log.
fn open(app: &Rc<ArcadeMenu>, l: &mut super::Local, b: &BattleView) {
    let st = state(app);
    l.battle.timer.stop();
    l.battle.result_heard = false;
    let foe = &b.fighters[1 - battle_view::mine(b)];
    let tint = element_of(foe.chicken.color).color();
    let (place, trainer) = match b.opponent {
        Opponent::League { trainer } => (Place::Arena, trainer.into()),
        _ => (Place::Meadow, -1),
    };
    st.set_battle_scene(battle_art::scene(place, tint));
    st.set_battle_pad(battle_art::pad(place, tint));
    st.set_battle_kind(battle_view::kind(b));
    st.set_battle_trainer(trainer);
    st.set_battle_title(battle_view::trainer(b).map_or("", |t| t.title).into());
    let xp = l.view.me.as_ref().is_some_and(|c| c.career.is_some());
    st.set_forfeit_text(battle_view::forfeit_text(b, xp).into());
    st.set_confirm_forfeit(false);
    st.set_battle_phase(0);
    st.set_battle_beat(CoopBeat::default());
    st.set_reward(CoopReward::default());
    l.battle.log = Rc::new(VecModel::from(vec![battle_view::intro(b).into()]));
    st.set_battle_log(ModelRc::from(Rc::clone(&l.battle.log)));
}

/// Show the first `lines` lines of the battle's log (after the introduction).
fn fill_log(app: &Rc<ArcadeMenu>, l: &mut super::Local, lines: usize) {
    let log = &l.battle.log;
    let lines = &l.view.battle_log[..lines.min(l.view.battle_log.len())];
    while log.row_count() > 1 + lines.len() {
        log.remove(log.row_count() - 1);
    }
    let shown = log.row_count().saturating_sub(1);
    if shown == lines.len() {
        return;
    }
    for line in &lines[shown..] {
        log.push(line.into());
    }
    l.battle.log_tick += 1;
    state(app).set_battle_log_tick(l.battle.log_tick);
}

/// Show the next playback step, or the settled view after the last one.
fn advance(app: &Rc<ArcadeMenu>, l: &mut super::Local) {
    let view = std::sync::Arc::clone(&l.view);
    let (Some(b), Some(step)) = (&view.battle, l.battle.playback.next()) else {
        settle(app, l);
        return;
    };
    // One log line per event.
    let shown = l.battle.log.row_count().saturating_sub(1);
    fill_log(app, l, shown + 1);
    l.battle.beat_tick += 1;
    battle_view::step(&state(app), &mut l.art, b, &step, l.battle.beat_tick);
    let sound = step.event.and_then(|e| battle_event_sfx(b, &e));
    app.games().play_battle_sfx(sound.into_iter().collect());
    let weak = Rc::downgrade(app);
    l.battle.timer.start(
        slint::TimerMode::SingleShot,
        Duration::from_millis(step.ms.into()),
        move || {
            if let Some(app) = weak.upgrade() {
                advance(&app, &mut app.model.coop.local.borrow_mut());
            }
        },
    );
}

/// End a running playback at once (a click on the field, or the window closing).
pub fn skip(app: &Rc<ArcadeMenu>) {
    let mut l = app.model.coop.local.borrow_mut();
    if l.battle.playback.playing() {
        settle(app, &mut l);
    }
}

/// Show the newest view as it is: the truth, whatever has played before.
fn settle(app: &Rc<ArcadeMenu>, l: &mut super::Local) {
    l.battle.timer.stop();
    l.battle.playback.stop();
    let st = state(app);
    st.set_battle_playing(false);
    let view = std::sync::Arc::clone(&l.view);
    let Some(b) = &view.battle else {
        return;
    };
    fill_log(app, l, view.battle_log.len());
    let you = battle_view::mine(b);
    let (mine, foe) = (&b.fighters[you], &b.fighters[1 - you]);
    let sides = b.fighters.each_ref().map(Standing::of);
    battle_view::fighters(&st, &mut l.art, b, &sides, battle_view::fallen(b));
    st.set_battle_turn(battle_view::turn(b).into());
    let moves = battle_view::moves(mine, foe);
    st.set_struggle(moves.iter().all(|m| m.pp == 0));
    sync_model_prop(st.get_battle_moves(), |m| st.set_battle_moves(m), moves);
    let phase = match b.phase {
        BattlePhase::Choose { chosen, .. } => {
            let slot = match l.battle.chosen {
                Some((id, turn, slot)) if id == b.battle_id && turn == b.turn => slot,
                _ => -1,
            };
            st.set_chosen(chosen[you] || slot >= 0);
            st.set_chosen_slot(slot);
            let waiting = match b.opponent {
                Opponent::Player => format!("Waiting for {}…", foe.nickname),
                _ => format!("{} is making its move…", foe.chicken.name),
            };
            st.set_waiting_text(waiting.into());
            0
        }
        BattlePhase::Claim { winner, .. } => {
            st.set_confirm_forfeit(false);
            let winner = usize::from(winner.min(1));
            st.set_claim_mine(winner == you);
            let loser = &b.fighters[1 - winner];
            let claim_hats = view::hat_rows(&mut l.art, &loser.chicken.hats);
            sync_model_prop(st.get_claim_hats(), |m| st.set_claim_hats(m), claim_hats);
            let who = &b.fighters[winner].nickname;
            st.set_claim_text(format!("{who} is choosing one of your hats…").into());
            1
        }
        BattlePhase::Over { winner } => {
            st.set_confirm_forfeit(false);
            let (title, kind, detail) = battle_view::result(b, winner);
            st.set_result_title(title.into());
            st.set_result_kind(kind);
            st.set_result_detail(detail.into());
            st.set_reward(battle_view::reward(&mut l.art, b.reward.as_ref()));
            if !std::mem::replace(&mut l.battle.result_heard, true) {
                app.games().play_battle_sfx(battle_result_sfx(b));
            }
            2
        }
    };
    st.set_battle_phase(phase);
}

/// Keep the local deadline of the turn or the hat claim.
fn deadline(l: &mut super::Local, b: &BattleView) {
    let (phase, ms, total) = match b.phase {
        BattlePhase::Choose { deadline_ms, .. } => (0, deadline_ms, TURN_SECS),
        BattlePhase::Claim { deadline_ms, .. } => (1, deadline_ms, CLAIM_SECS),
        BattlePhase::Over { .. } => {
            l.clock.battle = None;
            return;
        }
    };
    let key = (b.battle_id, b.turn, phase, ms);
    if l.clock.battle.is_none_or(|(k, ..)| k != key) {
        l.clock.battle = Some((
            key,
            Instant::now() + Duration::from_millis(ms.into()),
            Duration::from_secs(total.into()),
        ));
    }
}

/// Use the move in `slot`.
pub fn act(app: &Rc<ArcadeMenu>, slot: i32) {
    let Ok(index) = u8::try_from(slot) else {
        return;
    };
    let current = {
        let l = app.model.coop.local.borrow();
        if l.battle.playback.playing() {
            return;
        }
        l.view.battle.as_ref().map(|b| (b.battle_id, b.turn))
    };
    if super::send(app, CoopRequest::Act(BattleAction::Move(index)))
        && let Some((id, turn)) = current
    {
        app.model.coop.local.borrow_mut().battle.chosen = Some((id, turn, slot));
        // Shown as chosen until the turn resolves (the server refuses a second pick anyway).
        let st = state(app);
        st.set_chosen(true);
        st.set_chosen_slot(slot);
    }
}
