//! The Battle tab: wild chickens, the Coop League and the other players, and starting a solo
//! battle against one of them.

use std::cmp::Reverse;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mumina_chicken::{
    BattlePhase, BattleView, Career, Category, Challenge, Chicken, CoopPlayer, CoopRequest, Effect,
    Element, Encounter, MoveId, Opponent, TRAINERS, effectiveness, element_of, foe_for, league_foe,
    league_unlocked, move_info, wild_foes, xp_preview,
};

use mumina_games_ui::{CoopFoeCard, CoopPlayerRow, CoopTrainerRow};

use super::{art::Art, state, text};
use crate::app::ArcadeMenu;
use crate::ui_util::sync_model_prop;

/// A second click on Fight within this time is a double click, not another battle.
const DOUBLE_CLICK: Duration = Duration::from_secs(1);
/// `effectiveness` of a plain hit.
const NEUTRAL: u8 = 4;

/// What the solo foes and their matchups depend on. `Me` arrives every minute; the cards are
/// only rebuilt when one of these changed.
#[derive(Clone, PartialEq, Eq)]
struct SoloKey {
    level: Option<u8>,
    color: u32,
    moves: Vec<MoveId>,
    solo_battles: u32,
    badges: u32,
}

#[derive(Default)]
pub struct Local {
    solo: Option<SoloKey>,
    /// When I last asked for a battle.
    asked: Option<Instant>,
}

/// Days since the Unix epoch (UTC), as in `Career::bonus_day`.
fn today() -> u32 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    (secs / 86_400) as u32
}

/// Whether the next win is the first of `day`.
fn daily_ready(career: &Career, day: u32) -> bool {
    career.bonus_day != day
}

/// A battle that still needs moves (a finished one only shows its result).
fn fighting(battle: Option<&BattleView>) -> bool {
    battle.is_some_and(|b| !matches!(b.phase, BattlePhase::Over { .. }))
}

/// Why a solo battle can't start, "" when it can. `online` is my online time by now.
fn fight_hint(me: &Chicken, online: u64, fighting: bool) -> String {
    if me.career.is_none() {
        "This server needs an update for solo battles".into()
    } else if me.level().is_none() {
        match me.hatch_secs().saturating_sub(online) {
            0 => "Your egg is about to hatch".into(),
            left => format!("Your egg hatches in {}", text::duration(left)),
        }
    } else if fighting {
        "You are in a battle".into()
    } else {
        String::new()
    }
}

/// The type my best attack against `foe` hits it with, and how well.
fn best_hit(me: &Chicken, foe: Element) -> Option<(Element, u8)> {
    let own = element_of(me.color);
    me.moves
        .iter()
        .map(|&id| move_info(id))
        .filter(|m| m.category != Category::Status)
        .map(|m| {
            // Fixed damage and surprise types are never super effective.
            let hit = match effectiveness(m.element, foe) {
                e if e > 0 && (m.fixed_damage() || m.effect == Effect::RandomElement) => NEUTRAL,
                e => e,
            };
            (m, hit)
        })
        .max_by_key(|(m, hit)| {
            let stab = if m.element == own { 3 } else { 2 };
            u32::from(m.power) * u32::from(*hit) * stab
        })
        .map(|(m, hit)| (m.element, hit))
}

/// How the types meet, in words, and whether that is good (1), bad (-1) or neither (0) for me.
fn matchup(me: &Chicken, foe: &Chicken) -> (String, i32) {
    let theirs = element_of(foe.color);
    let hit = best_hit(me, theirs);
    let taken = effectiveness(theirs, element_of(me.color));
    let strong = hit.filter(|&(_, e)| e > NEUTRAL);
    let weak = hit.is_some_and(|(_, e)| e < NEUTRAL);
    match strong {
        Some(_) if taken > NEUTRAL => ("You both hit hard".into(), 0),
        Some((element, _)) => (format!("Your {} moves hit hard", element.name()), 1),
        None if taken > NEUTRAL => (format!("Weak to its {} moves", theirs.name()), -1),
        None if weak => ("Your moves barely hurt it".into(), -1),
        None if taken < NEUTRAL => (format!("You resist its {} moves", theirs.name()), 1),
        None => ("Even matchup".into(), 0),
    }
}

fn pays(xp: u32) -> String {
    format!("+{xp} XP")
}

fn wild_rows(art: &mut Art, me: &Chicken) -> Vec<CoopFoeCard> {
    const TIERS: [&str; 3] = ["Easy", "Even", "Hard"];
    let level = me.level().unwrap_or(1);
    wild_foes(me)
        .iter()
        .zip(TIERS)
        .zip(0..)
        .map(|((foe, tier), slot)| {
            let element = element_of(foe.chicken.color);
            let (hint, tone) = matchup(me, &foe.chicken);
            CoopFoeCard {
                slot,
                name: foe.chicken.name.as_str().into(),
                sprite: art.portrait(&foe.chicken, true),
                level: text::level_label(Some(foe.level)).into(),
                type_name: element.name().into(),
                type_color: text::color(element.color()),
                tier: tier.into(),
                tier_index: slot,
                xp: pays(xp_preview(level, foe.level, Opponent::Wild, false)).into(),
                matchup: hint.into(),
                matchup_tone: tone,
            }
        })
        .collect()
}

fn league_rows(art: &mut Art, me: &Chicken) -> Vec<CoopTrainerRow> {
    let level = me.level().unwrap_or(1);
    let badges = me.career.map_or(0, |c| c.badges);
    (0..)
        .zip(TRAINERS)
        .filter_map(|(id, t)| {
            let foe = league_foe(id)?;
            let element = element_of(foe.chicken.color);
            let (hint, tone) = matchup(me, &foe.chicken);
            let beaten = badges & (1 << id) != 0;
            let unlocked = league_unlocked(me, id);
            let opponent = Opponent::League { trainer: id };
            Some(CoopTrainerRow {
                id: id.into(),
                name: t.name.into(),
                title: t.title.into(),
                quote: t.quote.into(),
                chicken_name: t.chicken.into(),
                sprite: art.portrait(&foe.chicken, true),
                level: text::level_label(Some(foe.level)).into(),
                type_name: element.name().into(),
                type_color: text::color(element.color()),
                badge: t.badge.into(),
                beaten,
                unlocked,
                next: unlocked && !beaten,
                xp: pays(xp_preview(level, foe.level, opponent, !beaten)).into(),
                matchup: hint.into(),
                matchup_tone: tone,
            })
        })
        .collect()
}

/// My records and the solo foes.
pub fn show(app: &Rc<ArcadeMenu>, l: &mut super::Local, me: &Chicken) {
    let st = state(app);
    st.set_solo_ready(me.career.is_some());
    let Some(career) = me.career else {
        l.arena.solo = None;
        return;
    };
    st.set_xp_text(text::xp(career.xp).into());
    st.set_streak(career.streak.into());
    st.set_best_streak(career.best_streak.into());
    st.set_solo_record(text::record(career.solo_wins, career.solo_losses).into());
    let key = SoloKey {
        level: me.level(),
        color: me.color,
        moves: me.moves.clone(),
        solo_battles: career.solo_battles,
        badges: career.badges,
    };
    if l.arena.solo.as_ref() == Some(&key) {
        return;
    }
    let wild = wild_rows(&mut l.art, me);
    sync_model_prop(st.get_wild(), |m| st.set_wild(m), wild);
    let league = league_rows(&mut l.art, me);
    let next = league.iter().position(|t| t.next);
    st.set_badge_count(league.iter().filter(|t| t.beaten).count() as i32);
    sync_model_prop(st.get_league(), |m| st.set_league(m), league);
    st.set_next_trainer(next.map_or(-1, |i| i as i32));
    l.arena.solo = Some(key);
}

/// The parts that also change with time: the egg's countdown and the day's first win.
pub fn on_time(app: &Rc<ArcadeMenu>, l: &super::Local, online: u64) {
    let Some(me) = &l.view.me else {
        return;
    };
    let st = state(app);
    let hint = fight_hint(me, online, fighting(l.view.battle.as_ref()));
    st.set_can_fight(hint.is_empty());
    st.set_fight_hint(hint.into());
    st.set_daily_ready(me.career.is_some_and(|c| daily_ready(&c, today())));
}

/// Players by level (eggs last), then by name.
fn by_level(players: &[CoopPlayer]) -> Vec<&CoopPlayer> {
    let mut sorted: Vec<_> = players.iter().collect();
    sorted.sort_by_cached_key(|p| (Reverse(p.chicken.level()), p.nickname.to_lowercase()));
    sorted
}

fn player_row(
    art: &mut Art,
    p: &CoopPlayer,
    me: Option<&Chicken>,
    challenges: &[Challenge],
    me_session: Option<u16>,
) -> CoopPlayerRow {
    let level = p.chicken.level();
    let element = element_of(p.chicken.color);
    let mine = me.filter(|c| c.career.is_some()).and_then(Chicken::level);
    let between = |from: Option<u16>, to: Option<u16>| {
        challenges
            .iter()
            .any(|c| Some(c.from) == from && Some(c.to) == to)
    };
    let them = Some(p.session_id);
    CoopPlayerRow {
        session_id: p.session_id.into(),
        nickname: p.nickname.as_str().into(),
        chicken_name: p.chicken.name.as_str().into(),
        sprite: art.portrait(&p.chicken, false),
        level: text::level_label(level).into(),
        egg: level.is_none(),
        type_name: element.name().into(),
        type_color: text::color(element.color()),
        record: text::record(p.chicken.wins, p.chicken.losses).into(),
        busy: p.busy,
        challenged: between(me_session, them),
        challenging_me: between(them, me_session),
        has_cluck: p.chicken.has_cluck,
        badges: p.chicken.career.map_or(0, |c| c.badges.count_ones() as i32),
        xp: mine
            .zip(level)
            .map_or_else(String::new, |(mine, theirs)| {
                pays(xp_preview(mine, theirs, Opponent::Player, false))
            })
            .into(),
    }
}

/// The other players and whether I can challenge them.
pub fn show_players(app: &Rc<ArcadeMenu>, l: &mut super::Local, me_session: Option<u16>) {
    let st = state(app);
    let view = Arc::clone(&l.view);
    let me = view.me.as_ref();
    let rows = by_level(&view.players)
        .into_iter()
        .map(|p| player_row(&mut l.art, p, me, &view.challenges, me_session))
        .collect();
    sync_model_prop(st.get_players(), |m| st.set_players(m), rows);
    let hatched = me.is_some_and(|c| c.level().is_some() && !c.moves.is_empty());
    let outgoing = view.challenges.iter().any(|c| Some(c.from) == me_session);
    st.set_outgoing(outgoing);
    st.set_can_challenge(hatched && view.battle.is_none() && !outgoing);
    st.set_challenge_hint(
        if me.is_some_and(|c| c.level().is_none()) {
            "Your egg has to hatch before it can battle."
        } else if fighting(view.battle.as_ref()) {
            "You are in a battle."
        } else if outgoing {
            "Your challenge is still waiting for an answer."
        } else {
            ""
        }
        .into(),
    );
}

/// The request that starts `encounter`, unless I can't fight it. Servers without careers close
/// the stream on `Fight`, so it must never be sent to them.
fn fight_request(
    me: Option<&Chicken>,
    battle: Option<&BattleView>,
    encounter: Encounter,
) -> Option<CoopRequest> {
    let me = me.filter(|c| c.career.is_some())?;
    (!fighting(battle) && foe_for(me, encounter).is_some()).then_some(CoopRequest::Fight(encounter))
}

/// Start a solo battle.
pub fn fight(app: &Rc<ArcadeMenu>, encounter: Encounter) {
    let request = {
        let mut l = app.model.coop.local.borrow_mut();
        let asked = l.arena.asked.replace(Instant::now());
        if asked.is_some_and(|at| at.elapsed() < DOUBLE_CLICK) {
            return;
        }
        fight_request(l.view.me.as_ref(), l.view.battle.as_ref(), encounter)
    };
    if let Some(request) = request {
        super::send(app, request);
    }
}

#[cfg(test)]
#[path = "arena_tests.rs"]
mod tests;
