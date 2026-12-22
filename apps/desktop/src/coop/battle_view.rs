//! Battle views, playback steps and rewards mapped onto the Slint structs of `CoopState`.

use mumina_client_core::chicken::{
    BattleEvent, BattlePhase, BattleReward, BattleView, Category, Effect, Fighter, MAX_LEVEL,
    Opponent, TRAINERS, Trainer, describe, effectiveness, element_of, hat_name, level_for_xp,
    move_info, xp_at_level, xp_to_next,
};
use slint::{ModelRc, SharedString, VecModel};

use super::art::Art;
use super::battle_playback::{Standing, Step, Tone};
use super::text;
use crate::{CoopBattleMove, CoopBeat, CoopFighter, CoopReward, CoopState};

/// My side's index in `fighters`.
pub fn mine(b: &BattleView) -> usize {
    usize::from(b.you.min(1))
}

pub fn trainer(b: &BattleView) -> Option<&'static Trainer> {
    match b.opponent {
        Opponent::League { trainer } => TRAINERS.get(usize::from(trainer)),
        _ => None,
    }
}

fn fighter(art: &mut Art, f: &Fighter, s: &Standing, left: bool, down: bool) -> CoopFighter {
    let element = element_of(f.chicken.color);
    let (status, status_color) = text::status(s.status);
    CoopFighter {
        session_id: f.session_id.into(),
        nickname: f.nickname.as_str().into(),
        name: f.chicken.name.as_str().into(),
        sprite: art.at_level(&f.chicken, f.level, left),
        level: format!("Lv {}", f.level).into(),
        type_name: element.name().into(),
        type_color: text::color(element.color()),
        hp: s.hp.into(),
        max_hp: f.max_hp.into(),
        status: status.into(),
        status_color: text::color(status_color),
        stages: text::stages(&s.stages).into(),
        has_cluck: f.chicken.has_cluck,
        down,
    }
}

/// Both fighters as they stand at `sides`; `down` sides have fainted.
pub fn fighters(
    st: &CoopState<'_>,
    art: &mut Art,
    b: &BattleView,
    sides: &[Standing; 2],
    down: [bool; 2],
) {
    let you = mine(b);
    let foe = 1 - you;
    st.set_mine(fighter(
        art,
        &b.fighters[you],
        &sides[you],
        false,
        down[you],
    ));
    st.set_foe(fighter(art, &b.fighters[foe], &sides[foe], true, down[foe]));
}

/// Who lies on the ground in a settled view: at 0 HP, or gone after a forfeit.
pub fn fallen(b: &BattleView) -> [bool; 2] {
    let quit = |side: usize| {
        b.log
            .iter()
            .any(|e| matches!(e, BattleEvent::Forfeited { side: s } if usize::from(*s) == side))
    };
    [0, 1].map(|side| b.fighters[side].hp == 0 || quit(side))
}

/// Show one playback step: fighters and the one-shot animation (`tick` starts it).
pub fn step(st: &CoopState<'_>, art: &mut Art, b: &BattleView, s: &Step, tick: i32) {
    fighters(st, art, b, &s.sides, s.down);
    let you = mine(b);
    // 0 mine, 1 the foe's, -1 nobody.
    let seat = |side: Option<usize>| side.map_or(-1, |side| i32::from(side != you));
    st.set_battle_beat(CoopBeat {
        tick,
        ms: s.ms as i32,
        lunge: seat(s.lunge),
        hit: seat(s.hit),
        float_side: seat(s.float.as_ref().map(|f| f.side)),
        text: s
            .float
            .as_ref()
            .map_or_else(SharedString::new, |f| f.text.as_str().into()),
        tone: s.float.as_ref().map_or(0, |f| tone(f.tone)),
    });
}

/// `CoopBeat.tone`.
fn tone(t: Tone) -> i32 {
    match t {
        Tone::Note => 0,
        Tone::Hit => 1,
        Tone::Weak => 2,
        Tone::Super => 3,
        Tone::Crit => 4,
        Tone::Heal => 5,
        Tone::Bad => 6,
        Tone::Good => 7,
    }
}

/// How a move does against the foe's type: hint and tone (`CoopBattleMove.effect-tone`).
fn matchup(id: u8, foe_color: u32) -> (&'static str, i32) {
    let m = move_info(id);
    if m.category == Category::Status {
        return ("", 0);
    }
    if m.effect == Effect::RandomElement {
        return ("Random type", 0);
    }
    match effectiveness(m.element, element_of(foe_color)) {
        0 => ("No effect", -2),
        _ if m.fixed_damage() => ("Fixed damage", 0),
        8.. => ("Super effective", 1),
        1..4 => ("Not very effective", -1),
        _ => ("Normal damage", 0),
    }
}

/// My moves, rated against the foe.
pub fn moves(me: &Fighter, foe: &Fighter) -> Vec<CoopBattleMove> {
    me.chicken
        .moves
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            let m = move_info(id);
            let (effect, effect_tone) = matchup(id, foe.chicken.color);
            CoopBattleMove {
                name: m.name.into(),
                type_name: m.element.name().into(),
                type_color: text::color(m.element.color()),
                category: text::category(m.category).into(),
                power: text::figure(m.power, "").into(),
                accuracy: text::figure(m.accuracy, "%").into(),
                description: m.description.into(),
                pp: me.pp.get(i).copied().unwrap_or(0).into(),
                max_pp: m.pp.into(),
                effect: effect.into(),
                effect_tone,
            }
        })
        .collect()
}

/// The first log line: who I am up against.
pub fn intro(b: &BattleView) -> String {
    let foe = &b.fighters[1 - mine(b)];
    let name = &foe.chicken.name;
    match (b.opponent, trainer(b)) {
        (_, Some(t)) => format!("{}: “{}”", t.name, t.quote),
        (Opponent::Wild, _) => format!("A wild {name} struts up to you!"),
        _ => format!("{} sends out {name}!", foe.nickname),
    }
}

/// `CoopState.battle-kind`.
pub fn kind(b: &BattleView) -> i32 {
    match b.opponent {
        Opponent::Player => 0,
        Opponent::Wild => 1,
        Opponent::League { .. } => 2,
    }
}

/// What forfeiting costs, for the confirmation (`xp`: this server has battle XP).
pub fn forfeit_text(b: &BattleView, xp: bool) -> String {
    if b.opponent != Opponent::Player {
        return "It counts as a loss: you earn no XP and your win streak ends. \
                No hats are at stake."
            .into();
    }
    let (me, foe) = (&b.fighters[mine(b)], &b.fighters[1 - mine(b)]);
    let mut text = String::from(if xp {
        "It counts as a loss: you earn no XP and your win streak ends."
    } else {
        "It counts as a loss."
    });
    if !me.chicken.hats.is_empty() {
        text += &format!(" {} may take one of your hats.", foe.nickname);
    }
    text
}

/// Title, kind (1 win, -1 loss, 0 draw) and a line about how it ended.
pub fn result(b: &BattleView, winner: Option<u8>) -> (&'static str, i32, String) {
    let you = mine(b);
    let names = [0, 1].map(|i: usize| b.fighters[i].chicken.name.as_str());
    let (me, foe) = (names[you], names[1 - you]);
    let (title, kind) = match winner {
        None => ("Draw", 0),
        Some(w) if usize::from(w) == you => ("You won!", 1),
        Some(_) => ("You lost", -1),
    };
    let told = b.log.iter().rev().find(|e| {
        matches!(
            e,
            BattleEvent::HatClaimed { .. } | BattleEvent::Forfeited { .. }
        )
    });
    let detail = match (told, kind) {
        (Some(BattleEvent::Forfeited { .. }), -1) => format!("You called {me} back."),
        (Some(BattleEvent::Forfeited { .. }), _) => {
            format!("{} gave up.", b.fighters[1 - you].nickname)
        }
        (Some(e), _) => describe(e, names),
        (None, 1) => match trainer(b) {
            Some(t) => format!("{me} beat {}'s {foe}!", t.name),
            None => format!("{me} beat {foe}!"),
        },
        (None, 0) => format!("{me} and {foe} wore each other out."),
        (None, _) if b.reward.is_some_and(|r| r.xp > 0) => {
            format!("{foe} was tougher this time, but {me} learned from it.")
        }
        (None, _) => format!("{foe} was tougher this time."),
    };
    (title, kind, detail)
}

/// Level, share of it done, and what is left, at `xp` in total.
fn level_at(xp: u32) -> (u8, f32, String) {
    let level = level_for_xp(xp);
    if level >= MAX_LEVEL {
        return (level, 1.0, "Highest level reached".into());
    }
    let need = xp_to_next(level);
    let into = xp.saturating_sub(xp_at_level(level)).min(need);
    let left = format!("{} XP to level {}", need - into, level + 1);
    (level, into as f32 / need as f32, left)
}

/// What the battle earned, for the result screen; hidden for servers without XP.
pub fn reward(art: &mut Art, r: Option<&BattleReward>) -> CoopReward {
    let Some(r) = r else {
        return CoopReward::default();
    };
    let (before, from, _) = level_at(r.xp_before);
    let (after, to, next) = level_at(r.xp_before.saturating_add(r.xp));
    let mut bonuses: Vec<SharedString> = Vec::new();
    if r.daily_xp > 0 {
        bonuses.push(format!("First win of the day +{}", r.daily_xp).into());
    }
    if r.streak_xp > 0 {
        bonuses.push(format!("{}-win streak +{}", r.streak, r.streak_xp).into());
    }
    let badge = r.badge.and_then(|b| TRAINERS.get(usize::from(b)));
    CoopReward {
        shown: true,
        xp: match r.xp {
            0 if before >= MAX_LEVEL => "Max level".into(),
            0 => "No XP".into(),
            xp => format!("+{xp} XP").into(),
        },
        bonuses: ModelRc::new(VecModel::from(bonuses)),
        from,
        to,
        level_up: after > before,
        level_before: format!("Lv {before}").into(),
        level: format!("Lv {after}").into(),
        next: next.into(),
        hat: r.hat.map_or_else(SharedString::new, |h| hat_name(h).into()),
        hat_icon: r.hat.map_or_else(Default::default, |h| art.hat(h)),
        badge: badge.map_or_else(SharedString::new, |t| t.badge.into()),
    }
}

/// The turn being chosen or just resolved ("Turn 3").
pub fn turn(b: &BattleView) -> String {
    let choosing = matches!(b.phase, BattlePhase::Choose { .. });
    format!("Turn {}", b.turn.saturating_add(u16::from(choosing)).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_client_core::chicken::{Chicken, MOVES, Status};
    use slint::Model;

    fn fighting(opponent: Opponent, log: Vec<BattleEvent>) -> BattleView {
        let fighter = |nickname: &str, chicken: Chicken| Fighter {
            session_id: 1,
            nickname: nickname.into(),
            level: 4,
            hp: 20,
            max_hp: 20,
            status: Status::None,
            stages: [0; 7],
            pp: vec![3; chicken.moves.len()],
            chicken,
        };
        let me = Chicken {
            name: "Nugget".into(),
            hats: vec![1],
            ..Chicken::default()
        };
        let foe = Chicken {
            name: "Clementine".into(),
            ..Chicken::default()
        };
        BattleView {
            battle_id: 1,
            you: 1,
            turn: 2,
            fighters: [fighter("Greta", foe), fighter("Me", me)],
            phase: BattlePhase::Over { winner: Some(1) },
            log,
            opponent,
            reward: None,
        }
    }

    #[test]
    fn move_hints_match_the_type_chart() {
        let id = |name: &str| MOVES.iter().position(|m| m.name == name).unwrap() as u8;
        let (green, blue, white) = (0x4FA83D, 0x3A6FD8, 0xF4F1EA);
        assert_eq!(matchup(id("Cinder Peck"), green), ("Super effective", 1));
        assert_eq!(matchup(id("Cinder Peck"), blue), ("Not very effective", -1));
        assert_eq!(matchup(id("Cinder Peck"), white), ("Normal damage", 0));
        for m in 0..MOVES.len() as u8 {
            let status = move_info(m).category == Category::Status;
            assert_eq!(matchup(m, blue).0.is_empty(), status);
        }
    }

    #[test]
    fn rewards_fill_the_bar_and_name_the_loot() {
        let mut art = Art::default();
        assert!(!reward(&mut art, None).shown);
        let r = BattleReward {
            xp: 60,
            daily_xp: 28,
            streak_xp: 4,
            xp_before: 24,
            streak: 3,
            hat: Some(6),
            badge: Some(0),
        };
        let ui = reward(&mut art, Some(&r));
        assert!(ui.shown && ui.level_up);
        assert_eq!((ui.from, ui.xp.as_str()), (0.5, "+60 XP"));
        assert_eq!(
            (ui.level_before.as_str(), ui.level.as_str()),
            ("Lv 1", "Lv 2")
        );
        assert_eq!(ui.to, 36.0 / 56.0);
        assert_eq!(ui.next, "20 XP to level 3");
        assert_eq!(ui.hat, hat_name(6));
        assert_eq!(ui.badge, TRAINERS[0].badge);
        let lines: Vec<_> = ui.bonuses.iter().collect();
        assert_eq!(lines, ["First win of the day +28", "3-win streak +4"]);
        let none = reward(&mut art, Some(&BattleReward::default()));
        assert_eq!((none.xp.as_str(), none.level_up), ("No XP", false));
        let max = BattleReward {
            xp_before: xp_at_level(MAX_LEVEL),
            ..BattleReward::default()
        };
        let ui = reward(&mut art, Some(&max));
        assert_eq!((ui.xp.as_str(), ui.from, ui.to), ("Max level", 1.0, 1.0));
    }

    #[test]
    fn texts_fit_the_opponent() {
        let league = fighting(Opponent::League { trainer: 0 }, vec![]);
        assert!(intro(&league).starts_with(&format!("{}: “", TRAINERS[0].name)));
        assert!(forfeit_text(&league, true).contains("No hats"));
        assert_eq!(result(&league, Some(1)).1, 1);
        let wild = fighting(Opponent::Wild, vec![]);
        assert_eq!(intro(&wild), "A wild Clementine struts up to you!");
        let quit = vec![BattleEvent::Forfeited { side: 1 }];
        let player = fighting(Opponent::Player, quit);
        assert_eq!(intro(&player), "Greta sends out Clementine!");
        assert!(forfeit_text(&player, true).ends_with("Greta may take one of your hats."));
        assert!(!forfeit_text(&player, false).contains("XP"));
        assert_eq!(
            result(&player, Some(0)),
            ("You lost", -1, "You called Nugget back.".into())
        );
        assert_eq!(fallen(&player), [false, true]);
        assert_eq!(turn(&player), "Turn 2");
    }
}
