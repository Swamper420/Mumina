//! The battle overlay: fighters, my moves with PP, the log, the hat claim and the result.

use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::chicken::{
    BattleAction, BattleEvent, BattlePhase, BattleView, CLAIM_SECS, CoopRequest, Fighter,
    TURN_SECS, describe, element_of, move_info,
};
use slint::{Model, ModelRc, SharedString, VecModel};

use super::{art::Art, state, text, view};
use crate::app::App;
use crate::ui_util::sync_model_prop;
use crate::{CoopBattleMove, CoopFighter};

#[derive(Default)]
pub struct Local {
    /// The log model of the battle shown, appended to as lines arrive.
    log: Option<(u32, Rc<VecModel<SharedString>>)>,
    tick: i32,
    /// The slot I picked: (battle id, turn, slot).
    pub chosen: Option<(u32, u16, i32)>,
}

fn fighter(art: &mut Art, f: &Fighter, left: bool) -> CoopFighter {
    let element = element_of(f.chicken.color);
    let (status, status_color) = text::status(f.status);
    CoopFighter {
        session_id: f.session_id.into(),
        nickname: f.nickname.as_str().into(),
        name: f.chicken.name.as_str().into(),
        sprite: art.at_level(&f.chicken, f.level, left),
        level: format!("Lv {}", f.level).into(),
        type_name: element.name().into(),
        type_color: text::color(element.color()),
        hp: f.hp.into(),
        max_hp: f.max_hp.into(),
        status: status.into(),
        status_color: text::color(status_color),
        stages: text::stages(&f.stages).into(),
        has_cluck: f.chicken.has_cluck,
    }
}

fn moves(f: &Fighter) -> Vec<CoopBattleMove> {
    f.chicken
        .moves
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            let m = move_info(id);
            CoopBattleMove {
                name: m.name.into(),
                type_name: m.element.name().into(),
                type_color: text::color(m.element.color()),
                category: text::category(m.category).into(),
                power: text::figure(m.power, "").into(),
                accuracy: text::figure(m.accuracy, "%").into(),
                description: m.description.into(),
                pp: f.pp.get(i).copied().unwrap_or(0).into(),
                max_pp: m.pp.into(),
            }
        })
        .collect()
}

/// Map the battle (or its absence) onto `CoopState`.
pub fn show(app: &Rc<App>, l: &mut super::Local) {
    let st = state(app);
    let view = std::sync::Arc::clone(&l.view);
    let Some(b) = &view.battle else {
        st.set_battle_phase(-1);
        st.set_confirm_forfeit(false);
        l.battle = Local::default();
        l.clock.battle = None;
        return;
    };
    let you = usize::from(b.you.min(1));
    let (mine, foe) = (&b.fighters[you], &b.fighters[1 - you]);
    st.set_mine(fighter(&mut l.art, mine, false));
    st.set_foe(fighter(&mut l.art, foe, true));
    st.set_battle_turn(format!("Turn {}", b.turn.max(1)).into());
    let battle_moves = moves(mine);
    st.set_struggle(battle_moves.iter().all(|m| m.pp == 0));
    sync_model_prop(
        st.get_battle_moves(),
        |m| st.set_battle_moves(m),
        battle_moves,
    );
    show_log(app, &mut l.battle, b.battle_id, &view.battle_log);

    let now = Instant::now();
    let (phase, deadline, total) = match b.phase {
        BattlePhase::Choose {
            deadline_ms,
            chosen,
        } => {
            let slot = match l.battle.chosen {
                Some((id, turn, slot)) if id == b.battle_id && turn == b.turn => slot,
                _ => -1,
            };
            st.set_chosen(chosen[you] || slot >= 0);
            st.set_chosen_slot(slot);
            st.set_waiting_text(format!("Waiting for {}…", foe.nickname).into());
            (0, Some(deadline_ms), TURN_SECS)
        }
        BattlePhase::Claim {
            winner,
            deadline_ms,
        } => {
            st.set_confirm_forfeit(false);
            let winner = usize::from(winner.min(1));
            st.set_claim_mine(winner == you);
            let loser = &b.fighters[1 - winner];
            let claim_hats = view::hat_rows(&mut l.art, &loser.chicken.hats);
            sync_model_prop(st.get_claim_hats(), |m| st.set_claim_hats(m), claim_hats);
            st.set_claim_text(
                format!(
                    "{} is choosing one of your hats…",
                    b.fighters[winner].chicken.name
                )
                .into(),
            );
            (1, Some(deadline_ms), CLAIM_SECS)
        }
        BattlePhase::Over { winner } => {
            st.set_confirm_forfeit(false);
            let (title, kind) = match winner {
                None => ("Draw", 0),
                Some(w) if usize::from(w) == you => ("You won!", 1),
                Some(_) => ("You lost", -1),
            };
            st.set_result_title(title.into());
            st.set_result_kind(kind);
            st.set_result_detail(result_detail(b).into());
            (2, None, 0)
        }
    };
    st.set_battle_phase(phase);
    l.clock.battle = deadline.map(|ms| {
        let key = (b.battle_id, b.turn, phase as u8, ms);
        match l.clock.battle {
            Some((k, at, total)) if k == key => (k, at, total),
            _ => (
                key,
                now + Duration::from_millis(u64::from(ms)),
                Duration::from_secs(u64::from(total)),
            ),
        }
    });
}

/// "Nugget claimed the Top Hat!" when a hat changed hands at the end.
fn result_detail(b: &BattleView) -> String {
    let names = [
        b.fighters[0].chicken.name.as_str(),
        b.fighters[1].chicken.name.as_str(),
    ];
    b.log
        .iter()
        .rev()
        .find(|e| matches!(e, BattleEvent::HatClaimed { .. }))
        .map_or_else(String::new, |e| describe(e, names))
}

/// Append new log lines to the shown model (a new battle starts a new one).
fn show_log(app: &Rc<App>, local: &mut Local, battle_id: u32, lines: &[String]) {
    let st = state(app);
    let fresh = match &local.log {
        Some((id, model)) => *id != battle_id || model.row_count() > lines.len(),
        None => true,
    };
    if fresh {
        let model = Rc::new(VecModel::from(
            lines.iter().map(SharedString::from).collect::<Vec<_>>(),
        ));
        st.set_battle_log(ModelRc::from(Rc::clone(&model)));
        local.log = Some((battle_id, model));
    } else if let Some((_, model)) = &local.log {
        let shown = model.row_count();
        if shown == lines.len() {
            return;
        }
        for line in &lines[shown..] {
            model.push(line.into());
        }
    }
    local.tick += 1;
    st.set_battle_log_tick(local.tick);
}

/// Use the move in `slot`.
pub fn act(app: &Rc<App>, slot: i32) {
    let Ok(index) = u8::try_from(slot) else {
        return;
    };
    let current = {
        let l = app.coop.local.borrow();
        l.view.battle.as_ref().map(|b| (b.battle_id, b.turn))
    };
    if super::send(app, CoopRequest::Act(BattleAction::Move(index)))
        && let Some((id, turn)) = current
    {
        app.coop.local.borrow_mut().battle.chosen = Some((id, turn, slot));
        // Shown as chosen until the turn resolves (the server refuses a second pick anyway).
        let st = state(app);
        st.set_chosen(true);
        st.set_chosen_slot(slot);
    }
}
