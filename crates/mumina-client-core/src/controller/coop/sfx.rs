//! Coop sound effects: a pure mapping from server events to [`ChickenSfx`], plus playback
//! that renders (and caches) the procedural PCM off the caller's thread.
//!
//! These are game sounds, so they follow `ClientSettings::sound_cues` and stay silent while
//! deafened, like other cues. Coop events are only heard while the Chickens page is open; the
//! rest of the app makes no chicken sound I didn't click for, except when I am challenged. The
//! big moments are cues ([`cue_of`]), which the user can replace, turn down or switch off.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;

use mumina_audio::{CueSound, SoundCue, SoundOrigin};
use mumina_chicken::{Element, move_info};
use mumina_protocol::coop::{
    BattleEvent, BattlePhase, BattleReward, BattleView, Chicken, CoopEvent, Status, level_for_xp,
};
use tokio::sync::RwLock;

pub use mumina_audio::ChickenSfx;

use super::view::CoopView;
use crate::controller::cues::CueRouter;
use crate::controller::{ClientController, ControllerState};

/// Gap between the starts of queued sounds, beyond which they overlap.
const SOUND_SPACING: f32 = 0.38;
/// Loudness of the sound a click on a chicken makes outside the Chickens page.
const CLICK_GAIN: f32 = 0.4;
/// Renders per sound kept in the cache; playback cycles through them.
const VARIANTS: u32 = 3;
const SAMPLE_RATE: f32 = 48_000.0;

/// What `event` should sound like, given the view before it is applied.
pub(super) fn sounds_for(old: &CoopView, event: &CoopEvent) -> Vec<ChickenSfx> {
    match event {
        // A level won in battle is announced by the result screen, after the last turn.
        CoopEvent::Me(_) if old.battle.is_some() => Vec::new(),
        CoopEvent::Me(me) => old
            .me
            .as_ref()
            .map_or_else(Vec::new, |was| me_sounds(was, me)),
        CoopEvent::Challenges(challenges) => {
            let incoming = challenges.iter().any(|c| {
                !old.challenges.contains(c) && old.players.iter().any(|p| p.session_id == c.from)
            });
            if incoming {
                vec![ChickenSfx::Challenge]
            } else {
                Vec::new()
            }
        }
        // A fresh battle: the rooster calls it. Turns and results sound as the UI plays them.
        CoopEvent::Battle(view)
            if view.log.is_empty()
                && old.battle.as_ref().map(|b| b.battle_id) != Some(view.battle_id) =>
        {
            vec![ChickenSfx::Crow]
        }
        CoopEvent::HatFound { .. } => vec![ChickenSfx::HatFound],
        CoopEvent::Obituary(_) => vec![ChickenSfx::Dirge],
        _ => Vec::new(),
    }
}

fn me_sounds(was: &Chicken, now: &Chicken) -> Vec<ChickenSfx> {
    if was.pubkey != now.pubkey {
        return Vec::new();
    }
    match (was.level(), now.level()) {
        (None, Some(_)) => vec![ChickenSfx::Hatch],
        (Some(a), Some(b)) if b > a => vec![ChickenSfx::LevelUp],
        _ if now.moves.len() > was.moves.len() => vec![ChickenSfx::StatUp],
        _ => Vec::new(),
    }
}

/// The sound of one battle event. The UI plays it with the event's step of the turn, so a turn
/// is never heard before it is seen.
#[must_use]
pub fn battle_event_sfx(view: &BattleView, event: &BattleEvent) -> Option<ChickenSfx> {
    use ChickenSfx as S;
    Some(match *event {
        BattleEvent::Used { mv, .. } => element_sfx(move_info(mv).element),
        BattleEvent::Fainted { .. } => S::Faint,
        BattleEvent::Damage {
            side,
            amount,
            effectiveness,
            critical,
        } => {
            let max_hp = view.fighters[usize::from(side.min(1))].max_hp.max(1);
            if critical {
                S::CriticalHit
            } else if effectiveness > 4 {
                S::SuperEffective
            } else if effectiveness < 4 {
                S::NotVeryEffective
            } else if u32::from(amount) * 100 >= u32::from(max_hp) * 35 {
                S::BigHit
            } else {
                S::Peck
            }
        }
        BattleEvent::Missed { .. } => S::Miss,
        BattleEvent::Protected { .. } => S::Protect,
        BattleEvent::Failed { .. } => S::Fizzle,
        BattleEvent::Healed { .. } => S::Heal,
        BattleEvent::Afflicted { status, .. } if status != Status::None => S::StatusAfflicted,
        BattleEvent::HatClaimed { side, .. } if side == view.you => S::HatFound,
        BattleEvent::HatClaimed { .. } => S::Squawk,
        BattleEvent::StatChange { delta, .. } if delta > 0 => S::StatUp,
        BattleEvent::StatChange { delta, .. } if delta < 0 => S::StatDown,
        BattleEvent::Recoil { .. } => S::Peck,
        BattleEvent::Hurt { .. } => S::StatusAfflicted,
        BattleEvent::CantMove {
            status: Status::Sleep,
            ..
        } => S::Snore,
        BattleEvent::CantMove { .. } => S::StatusAfflicted,
        BattleEvent::Woke { .. } => S::Peep,
        BattleEvent::Flinched { .. } => S::Squawk,
        BattleEvent::Thawed { .. } => S::TypeIce,
        BattleEvent::OneHitKo { .. } => S::CriticalHit,
        BattleEvent::Charging { .. } => S::WingFlap,
        BattleEvent::Cured { .. } => S::Heal,
        BattleEvent::ElementRolled { element, .. } => mumina_chicken::ELEMENTS
            .get(usize::from(element))
            .map_or(S::TypeNormal, |e| element_sfx(*e)),
        _ => return None,
    })
}

/// The sounds of a finished battle's result screen (none while it still runs).
#[must_use]
pub fn battle_result_sfx(view: &BattleView) -> Vec<ChickenSfx> {
    let BattlePhase::Over { winner } = view.phase else {
        return Vec::new();
    };
    let mut sounds = vec![match winner {
        Some(w) if w == view.you => ChickenSfx::Victory,
        Some(_) => ChickenSfx::Defeat,
        None => ChickenSfx::Squawk,
    }];
    let levelled = |r: BattleReward| {
        level_for_xp(r.xp_before.saturating_add(r.xp)) > level_for_xp(r.xp_before)
    };
    if view.reward.is_some_and(levelled) {
        sounds.push(ChickenSfx::LevelUp);
    }
    sounds
}

/// The signature sound of a battle type.
#[must_use]
pub fn element_sfx(element: Element) -> ChickenSfx {
    use ChickenSfx as S;
    match element {
        Element::Normal => S::TypeNormal,
        Element::Fire => S::TypeFire,
        Element::Water => S::TypeWater,
        Element::Grass => S::TypeGrass,
        Element::Electric => S::TypeElectric,
        Element::Ice => S::TypeIce,
        Element::Fighting => S::TypeFighting,
        Element::Poison => S::TypePoison,
        Element::Ground => S::TypeGround,
        Element::Flying => S::TypeFlying,
        Element::Psychic => S::TypePsychic,
        Element::Bug => S::TypeBug,
        Element::Rock => S::TypeRock,
        Element::Ghost => S::TypeGhost,
        Element::Dragon => S::TypeDragon,
        Element::Dark => S::TypeDark,
        Element::Steel => S::TypeSteel,
        Element::Fairy => S::TypeFairy,
    }
}

/// Plays one stream's event sounds.
pub(super) struct CoopSfx {
    router: Arc<CueRouter>,
    state: Arc<RwLock<ControllerState>>,
}

impl CoopSfx {
    pub(super) fn new(controller: &ClientController) -> Self {
        Self {
            router: Arc::clone(&controller.cue_router),
            state: Arc::clone(&controller.state),
        }
    }

    pub(super) fn play(&self, mut sounds: Vec<ChickenSfx>) {
        let mut allowed: fn(&CueRouter) -> bool = CueRouter::coop_events_enabled;
        if !allowed(&self.router) {
            // Somebody is waiting for my answer.
            sounds.retain(|s| *s == ChickenSfx::Challenge);
            allowed = |_| true;
        }
        if !sounds.is_empty() {
            play_sounds(&self.router, &self.state, sounds, 1.0, allowed);
        }
    }
}

impl ClientController {
    /// Softly play a chicken sound as the answer to my own click (petting, tossing seeds).
    ///
    /// Never blocks: rendering runs on a short-lived thread. Respects
    /// `ClientSettings::sound_cues`, stays silent while deafened and while the window is
    /// unfocused (see [`Self::set_window_focused`]).
    pub fn play_chicken_sfx(&self, sfx: ChickenSfx) {
        if self.cue_router.sfx_enabled() {
            play_sounds(
                &self.cue_router,
                &self.state,
                vec![sfx],
                CLICK_GAIN,
                CueRouter::sfx_enabled,
            );
        }
    }

    /// Play battle sounds one after another ([`battle_event_sfx`], [`battle_result_sfx`]), only
    /// while the Chickens page is open.
    pub fn play_battle_sfx(&self, sounds: Vec<ChickenSfx>) {
        if !sounds.is_empty() && self.cue_router.coop_events_enabled() {
            play_sounds(
                &self.cue_router,
                &self.state,
                sounds,
                1.0,
                CueRouter::sfx_enabled,
            );
        }
    }

    /// Tell the client whether the app window has focus. Chicken sound effects only play
    /// while it does (they default to playing until the UI says otherwise).
    pub fn set_window_focused(&self, focused: bool) {
        self.cue_router.set_window_focused(focused);
    }

    /// Tell the client whether the Chickens page is open. Coop events (battles, hatching,
    /// level-ups, challenges...) are only heard while it is; the default is closed.
    pub fn set_coop_page_open(&self, open: bool) {
        self.cue_router.set_coop_page_open(open);
    }
}

/// The cue a sound stands for, if it is one.
fn cue_of(sfx: ChickenSfx) -> Option<SoundCue> {
    Some(match sfx {
        ChickenSfx::Challenge => SoundCue::ChickenChallenge,
        ChickenSfx::Crow => SoundCue::ChickenBattleStart,
        ChickenSfx::Victory => SoundCue::ChickenVictory,
        ChickenSfx::Defeat => SoundCue::ChickenDefeat,
        ChickenSfx::LevelUp => SoundCue::ChickenLevelUp,
        ChickenSfx::Hatch => SoundCue::ChickenHatch,
        ChickenSfx::HatFound => SoundCue::ChickenHat,
        ChickenSfx::Dirge => SoundCue::ChickenDied,
        _ => return None,
    })
}

/// Mono audio and how loud it is.
type Part = (Arc<[f32]>, f32);

/// `sfx` as the user wants to hear it, or `None` when they don't.
fn part(router: &CueRouter, sfx: ChickenSfx) -> Option<Part> {
    let Some(cue) = cue_of(sfx) else {
        return Some((rendered(sfx), 1.0));
    };
    let level = router.level(cue)?;
    if router.bank().origin(cue) == SoundOrigin::Bundled {
        return Some((rendered(sfx), level));
    }
    let custom = router.bank().sound(cue, false);
    let frames = custom.pcm.as_chunks::<2>().0;
    let mono = frames.iter().map(|f| 0.5 * (f[0] + f[1])).collect();
    Some((mono, level))
}

/// Render `sounds` one after another (staggered) into one buffer and play it if `allowed` still
/// says so by then.
fn play_sounds(
    router: &Arc<CueRouter>,
    state: &Arc<RwLock<ControllerState>>,
    sounds: Vec<ChickenSfx>,
    gain: f32,
    allowed: fn(&CueRouter) -> bool,
) {
    let router = Arc::clone(router);
    let state = Arc::clone(state);
    let spawned = thread::Builder::new()
        .name("mumina-chicken-sfx".to_string())
        .spawn(move || {
            if state.blocking_read().self_deafened {
                return;
            }
            let parts: Vec<Part> = sounds.iter().filter_map(|s| part(&router, *s)).collect();
            let mut pcm = sequence(&parts);
            for x in &mut pcm {
                *x *= gain;
            }
            if !pcm.is_empty() && allowed(&router) {
                router.play_sound(CueSound::mono(pcm.into()));
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("could not start chicken sound: {e}");
    }
}

/// Mix the sounds into one buffer, each starting [`SOUND_SPACING`] (or less, for short
/// sounds) after the previous one.
fn sequence(parts: &[Part]) -> Vec<f32> {
    let mut out: Vec<f32> = Vec::new();
    let mut at = 0usize;
    for (pcm, level) in parts {
        if out.len() < at + pcm.len() {
            out.resize(at + pcm.len(), 0.0);
        }
        for (o, s) in out[at..].iter_mut().zip(pcm.iter()) {
            *o += s * level;
        }
        let step = (pcm.len() as f32).min(SOUND_SPACING * SAMPLE_RATE) + 0.06 * SAMPLE_RATE;
        at += step as usize;
    }
    let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if peak > 1.0 {
        for x in &mut out {
            *x /= peak;
        }
    }
    out
}

/// Rendered PCM by `(sound, variant)`.
type SfxCache = HashMap<(ChickenSfx, u32), Arc<[f32]>>;

/// A cached render of `sfx`, cycling through a few variants so repeats differ.
fn rendered(sfx: ChickenSfx) -> Arc<[f32]> {
    static CACHE: OnceLock<Mutex<SfxCache>> = OnceLock::new();
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let variant = NEXT.fetch_add(1, Ordering::Relaxed) % VARIANTS;
    let cache = CACHE.get_or_init(Mutex::default);
    let key = (sfx, variant);
    if let Some(pcm) = cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
    {
        return Arc::clone(pcm);
    }
    let pcm: Arc<[f32]> = sfx.synthesize(variant).into();
    cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key, Arc::clone(&pcm));
    pcm
}

#[cfg(test)]
#[path = "sfx_tests.rs"]
mod tests;
