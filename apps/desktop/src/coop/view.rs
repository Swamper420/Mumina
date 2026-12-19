//! `CoopView` -> `CoopState`: my chicken, the move offer, owned hats, the yard and the toasts
//! for news (hat drops, level-ups, challenges, errors).

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_client_core::chicken::{
    self, CHALLENGE_SECS, Challenge, Chicken, HatId, MAX_MOVES, MoveId, Rarity, element_of,
    features, hat_info, hat_name, move_info, nature, stats,
};
use mumina_client_core::controller::coop::NO_COOP;
use slint::SharedString;

use super::{art::Art, state, text, toast};
use crate::app::App;
use crate::pages;
use crate::ui_util::sync_model_prop;
use crate::{CoopChallengeRow, CoopHat, CoopMove, CoopPlayerRow, CoopStat};

/// News already shown, so each toast appears once.
#[derive(Default)]
pub struct Seen {
    /// `None` until the first view with my chicken.
    level: Option<Option<u8>>,
    hats: Option<usize>,
    error: Option<String>,
    challengers: Vec<u16>,
    offer_level: Option<u8>,
    /// My online seconds and when they were reported (progress runs on between updates).
    online: Option<(u64, Instant)>,
}

/// What a battle countdown was sent for: (battle id, turn, phase, ms left as sent).
pub type DeadlineKey = (u32, u16, u8, u32);

/// Local deadlines of the countdowns (the server sends milliseconds left).
#[derive(Default)]
pub struct Clock {
    challenges: Vec<(Challenge, Instant)>,
    /// The battle countdown's key, deadline and full length.
    pub battle: Option<(DeadlineKey, Instant, Duration)>,
}

impl Clock {
    fn challenge(&mut self, c: &Challenge, now: Instant) -> Instant {
        if let Some((_, at)) = self.challenges.iter().find(|(k, _)| k == c) {
            return *at;
        }
        let at = now + Duration::from_millis(u64::from(c.expires_in_ms));
        self.challenges.push((*c, at));
        at
    }
}

/// Text and bar fraction of a countdown to `at` that lasts `total`.
pub fn left(at: Instant, total: Duration, now: Instant) -> (SharedString, f32, bool) {
    let left = at.saturating_duration_since(now);
    let fraction = left.as_secs_f32() / total.as_secs_f32().max(1.0);
    (
        text::countdown(left.as_millis() as u64).into(),
        fraction,
        left < Duration::from_secs(10),
    )
}

fn sync_models_reset(st: &crate::CoopState<'_>) {
    st.set_challenge_count(0);
}

pub fn move_row(id: MoveId) -> CoopMove {
    let m = move_info(id);
    CoopMove {
        name: m.name.into(),
        type_name: m.element.name().into(),
        type_color: text::color(m.element.color()),
        category: text::category(m.category).into(),
        power: text::figure(m.power, "").into(),
        accuracy: text::figure(m.accuracy, "%").into(),
        pp: m.pp.to_string().into(),
        description: m.description.into(),
    }
}

/// One row per distinct hat with its count, rarest first.
pub fn hat_rows(art: &mut Art, hats: &[HatId]) -> Vec<CoopHat> {
    let mut ids: Vec<HatId> = hats.to_vec();
    ids.sort_unstable();
    ids.dedup();
    let rarity = |id: HatId| hat_info(id).map_or(Rarity::Common, |h| h.rarity);
    ids.sort_by_key(|&id| (std::cmp::Reverse(rarity(id) as u8), id));
    ids.into_iter()
        .map(|id| CoopHat {
            hat_id: id.into(),
            name: hat_name(id).into(),
            icon: art.hat(id),
            count: hats.iter().filter(|&&h| h == id).count() as i32,
            rarity: rarity(id).name().into(),
            rarity_color: text::color(rarity(id).color()),
        })
        .collect()
}

/// Map the whole view onto `CoopState` and show any news.
pub fn apply(app: &Rc<App>) {
    let st = state(app);
    let coop = app.coop.local.borrow().coop.clone();
    let Some(coop) = coop else {
        let opening = app.coop.local.borrow().opening;
        st.set_ready(false);
        st.set_battle_phase(-1);
        sync_models_reset(&st);
        st.set_status_text(
            if opening {
                "Connecting to the coop…"
            } else if app.session_id().is_none() {
                "Not connected to a server."
            } else {
                "Opening the coop…"
            }
            .into(),
        );
        return;
    };
    let view = coop.view();
    let me_session = app.session_id();
    let page_shown = app.store().get_page() == pages::COOP;
    let mut news: Vec<(String, i32)> = Vec::new();
    let mut notices: Vec<String> = Vec::new();
    let coop_changed = {
        let mut guard = app.coop.local.borrow_mut();
        let l = &mut *guard;
        let changed = !l.applied_once
            || l.view.me != view.me
            || l.view.players != view.players
            || l.view.challenges != view.challenges
            || l.view.battle != view.battle
            || l.view.battle_log != view.battle_log
            || l.view.found_hats != view.found_hats
            || l.view.error != view.error
            || l.view.closed != view.closed;
        l.view = Arc::clone(&view);
        l.applied_once = true;
        if !changed {
            false
        } else {
            if let Some(e) = &view.error
                && l.seen.error.as_ref() != Some(e)
            {
                l.seen.error = Some(e.clone());
                // A refused move pick shows the moves again.
                l.battle.chosen = None;
                if !view.closed {
                    news.push((e.clone(), 2));
                }
            }
            let ready = view.me.is_some() && !view.closed;
            st.set_ready(ready);
            if !ready {
                st.set_challenge_count(0);
            }
            if view.closed {
                st.set_status_text(
                    match view.error.as_deref() {
                        Some(NO_COOP) => NO_COOP.to_string(),
                        Some(e) => {
                            format!("The coop closed: {e} Open the page again to reconnect.")
                        }
                        None => "The coop closed. Open the page again to reconnect.".into(),
                    }
                    .into(),
                );
            } else if view.me.is_none() {
                st.set_status_text("Waiting for your chicken…".into());
            }
            if let Some(me) = &view.me {
                show_me(app, l, me, &mut news);
                super::style::sync(l, me);
                super::style::show(app, l);
            }
            let found = view.found_hats.len();
            let seen = *l.seen.hats.get_or_insert(found);
            for &hat in view.found_hats.iter().skip(seen) {
                st.set_toast_icon(l.art.hat(hat));
                news.push((format!("You found a {}!", hat_name(hat)), 1));
            }
            l.seen.hats = Some(found);
            show_yard(app, l, me_session, page_shown, &mut notices);
            super::battle::show(app, l);
            true
        }
    };
    if coop_changed {
        for (text, kind) in news {
            toast(app, &text, kind);
        }
        for text in notices {
            app.notice(text);
        }
        countdowns(app);
    }
    super::roam::on_view(app, &view.roam);
    let pending = app.coop.local.borrow().pending_cluck;
    if let Some(pubkey) = pending
        && view.has_cluck(&pubkey) == Some(true)
    {
        super::play_cluck(app, pubkey);
    }
}

fn show_me(app: &Rc<App>, l: &mut super::Local, me: &Chicken, news: &mut Vec<(String, i32)>) {
    let st = state(app);
    let level = me.level();
    if let Some(prev) = l.seen.level
        && prev != level
    {
        match (prev, level) {
            (None, Some(_)) => news.push((format!("{} hatched!", me.name), 0)),
            (Some(a), Some(b)) if b > a => {
                news.push((format!("{} reached level {b}!", me.name), 0))
            }
            _ => {}
        }
    }
    l.seen.level = Some(level);
    if l.seen.online.is_none_or(|(secs, _)| secs != me.online_secs) {
        l.seen.online = Some((me.online_secs, Instant::now()));
    }
    let element = element_of(me.color);
    st.set_name(me.name.as_str().into());
    st.set_sprite(l.art.chicken(me, false));
    st.set_is_egg(level.is_none());
    st.set_level_text(
        level
            .map_or_else(|| "Egg".into(), |l| format!("Level {l}"))
            .into(),
    );
    st.set_subtitle(format!("{} · {}", me.name, text::level_label(level)).into());
    st.set_type_name(element.name().into());
    st.set_type_color(text::color(element.color()));
    st.set_wins(me.wins as i32);
    st.set_losses(me.losses as i32);
    st.set_hat_count(me.hats.len() as i32);
    st.set_has_cluck(me.has_cluck);
    let n = nature(&me.pubkey);
    st.set_nature(
        if level.is_some() {
            text::nature(&n)
        } else {
            String::new()
        }
        .into(),
    );
    let stat_rows = stats(me).map_or_else(Vec::new, |values| {
        values
            .iter()
            .zip(text::STAT_NAMES)
            .zip(text::STAT_OF)
            .map(|((&value, name), stat)| CoopStat {
                name: name.into(),
                value: value.into(),
                fraction: f32::from(value) / 255.0,
                nature: stat.map_or(0, |s| match n.percent(s) {
                    110 => 1,
                    90 => -1,
                    _ => 0,
                }),
            })
            .collect()
    });
    sync_model_prop(st.get_stats(), |m| st.set_stats(m), stat_rows);
    sync_model_prop(
        st.get_moves(),
        |m| st.set_moves(m),
        me.moves.iter().map(|&id| move_row(id)).collect(),
    );
    let lv = level.unwrap_or(0);
    sync_model_prop(
        st.get_features(),
        |m| st.set_features(m),
        features(lv).map(SharedString::from).collect::<Vec<_>>(),
    );
    st.set_next_feature(
        chicken::FEATURES
            .iter()
            .find(|(min, _)| *min > lv && level.is_some())
            .map_or_else(String::new, |(min, name)| {
                format!("Next: {} at level {min}", name.to_lowercase())
            })
            .into(),
    );
    let hats = hat_rows(&mut l.art, &me.hats);
    sync_model_prop(st.get_hats(), |m| st.set_hats(m), hats);
    // The move offer.
    let offer = chicken::offer(me);
    let offer_level = offer.as_ref().map(|o| o.level);
    if l.seen.offer_level != offer_level {
        l.seen.offer_level = offer_level;
        st.set_offer_pick(-1);
    }
    st.set_offer_open(offer.is_some());
    if let Some(offer) = offer {
        st.set_offer_title(format!("Level {}! {} can learn one move", offer.level, me.name).into());
        sync_model_prop(
            st.get_offer_moves(),
            |m| st.set_offer_moves(m),
            offer.moves.iter().map(|&id| move_row(id)).collect(),
        );
        st.set_offer_full(me.moves.len() >= MAX_MOVES);
        st.set_offer_queued(i32::from(level.unwrap_or(0).saturating_sub(offer.level)));
    }
    progress_with(app, l);
}

/// Refresh the online-time progress, running on from the last report while connected.
pub fn progress(app: &Rc<App>) {
    let mut l = app.coop.local.borrow_mut();
    progress_with(app, &mut l);
}

fn progress_with(app: &Rc<App>, l: &mut super::Local) {
    let Some((secs, at)) = l.seen.online else {
        return;
    };
    let now = if app.session_id().is_some() {
        secs + at.elapsed().as_secs()
    } else {
        secs
    };
    let (fraction, text) = text::progress(now);
    let st = state(app);
    st.set_progress(fraction);
    st.set_progress_text(text.into());
}

fn nickname(view: &mumina_client_core::CoopView, session: u16) -> String {
    view.players
        .iter()
        .find(|p| p.session_id == session)
        .map_or_else(|| "Someone".into(), |p| p.nickname.clone())
}

fn show_yard(
    app: &Rc<App>,
    l: &mut super::Local,
    me_session: Option<u16>,
    page_shown: bool,
    notices: &mut Vec<String>,
) {
    let st = state(app);
    let view = Arc::clone(&l.view);
    let mine = |c: &&Challenge| Some(c.from) == me_session;
    let incoming = |c: &&Challenge| Some(c.to) == me_session;
    let rows: Vec<CoopPlayerRow> = view
        .players
        .iter()
        .map(|p| {
            let level = p.chicken.level();
            let element = element_of(p.chicken.color);
            CoopPlayerRow {
                session_id: p.session_id.into(),
                nickname: p.nickname.as_str().into(),
                chicken_name: p.chicken.name.as_str().into(),
                sprite: l.art.chicken(&p.chicken, false),
                level: text::level_label(level).into(),
                egg: level.is_none(),
                type_name: element.name().into(),
                type_color: text::color(element.color()),
                record: text::record(p.chicken.wins, p.chicken.losses).into(),
                busy: p.busy,
                challenged: view
                    .challenges
                    .iter()
                    .filter(mine)
                    .any(|c| c.to == p.session_id),
                challenging_me: view
                    .challenges
                    .iter()
                    .filter(incoming)
                    .any(|c| c.from == p.session_id),
                has_cluck: p.chicken.has_cluck,
            }
        })
        .collect();
    sync_model_prop(st.get_players(), |m| st.set_players(m), rows);
    // Challenges from people I haven't been told about yet.
    let from: Vec<u16> = view
        .challenges
        .iter()
        .filter(incoming)
        .map(|c| c.from)
        .collect();
    for &s in from.iter().filter(|s| !l.seen.challengers.contains(s)) {
        let who = nickname(&view, s);
        if page_shown {
            continue;
        }
        notices.push(format!(
            "{who} challenges your chicken to a battle! Open Chickens to answer."
        ));
    }
    l.seen.challengers = from;
    let me = view.me.as_ref();
    let hatched = me.is_some_and(|c| c.level().is_some() && !c.moves.is_empty());
    let fighting = view.battle.is_some();
    let outgoing = view.challenges.iter().any(|c| mine(&c));
    st.set_outgoing(outgoing);
    st.set_can_challenge(hatched && !fighting && !outgoing);
    st.set_challenge_hint(
        if me.is_some_and(|c| c.level().is_none()) {
            "Your egg has to hatch before it can battle."
        } else if fighting {
            "You are in a battle."
        } else {
            ""
        }
        .into(),
    );
}

/// Challenge rows, my outgoing challenge and the battle timer, against the local clock; the
/// once-a-second ticker runs only while one of them is shown.
pub fn countdowns(app: &Rc<App>) {
    let st = state(app);
    let now = Instant::now();
    let me_session = app.session_id();
    let total = Duration::from_secs(u64::from(CHALLENGE_SECS));
    let mut running = false;
    {
        let mut guard = app.coop.local.borrow_mut();
        let l = &mut *guard;
        let view = Arc::clone(&l.view);
        l.clock
            .challenges
            .retain(|(c, _)| view.challenges.contains(c));
        let mut rows = Vec::new();
        st.set_outgoing_text(SharedString::new());
        for c in &view.challenges {
            let at = l.clock.challenge(c, now);
            let (time, fraction, _) = left(at, total, now);
            running = true;
            if Some(c.from) == me_session {
                st.set_outgoing_text(
                    format!("Waiting for {} to accept…", nickname(&view, c.to)).into(),
                );
                st.set_outgoing_time(time);
                st.set_outgoing_fraction(fraction);
            } else if let Some(p) = view.players.iter().find(|p| p.session_id == c.from) {
                let element = element_of(p.chicken.color);
                rows.push(CoopChallengeRow {
                    session_id: c.from.into(),
                    nickname: p.nickname.as_str().into(),
                    chicken_name: p.chicken.name.as_str().into(),
                    sprite: l.art.chicken(&p.chicken, false),
                    level: text::level_label(p.chicken.level()).into(),
                    type_name: element.name().into(),
                    type_color: text::color(element.color()),
                    time,
                    fraction,
                });
            }
        }
        let count = rows.len() as i32;
        if st.get_challenge_count() != count {
            st.set_challenge_count(count);
        }
        sync_model_prop(st.get_challenges(), |m| st.set_challenges(m), rows);
        match l.clock.battle {
            Some((_, at, total)) if l.view.battle.is_some() => {
                let (time, fraction, low) = left(at, total, now);
                st.set_battle_timer(time);
                st.set_battle_timer_fraction(fraction);
                st.set_battle_timer_low(low);
                running = true;
            }
            _ => st.set_battle_timer(SharedString::new()),
        }
    }
    let ticking = app.coop.tick.running();
    if running && !ticking {
        let weak = Rc::downgrade(app);
        app.coop.tick.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(1),
            move || {
                if let Some(app) = weak.upgrade() {
                    countdowns(&app);
                }
            },
        );
    } else if !running && ticking {
        app.coop.tick.stop();
    }
}

/// Answer the pending move offer: `pick` -1 skips, `replace` -1 unless four moves are known.
pub fn learn(app: &Rc<App>, pick: i32, replace: i32) {
    let offer = {
        let l = app.coop.local.borrow();
        l.view.me.as_ref().and_then(chicken::offer)
    };
    let Some(offer) = offer else {
        return;
    };
    let index = |v: i32| u8::try_from(v).ok();
    super::send(
        app,
        chicken::CoopRequest::Learn {
            level: offer.level,
            pick: index(pick),
            replace: index(pick).and(index(replace)),
        },
    );
}
