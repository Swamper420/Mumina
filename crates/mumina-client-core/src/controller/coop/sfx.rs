//! Coop sound effects: a pure mapping from server events to [`ChickenSfx`], plus playback
//! that renders (and caches) the procedural PCM off the caller's thread.
//!
//! These are game sounds, so they follow `ClientSettings::sound_cues` and stay silent while
//! deafened, like other cues.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use mumina_chicken::{Element, move_info};
use mumina_protocol::coop::{
    BattleEvent, BattlePhase, BattleView, Chicken, CoopEvent, RoamEmote, RoamSnapshot, Status,
};
use tokio::sync::RwLock;

pub use mumina_audio::ChickenSfx;

use super::view::CoopView;
use crate::controller::cues::CueRouter;
use crate::controller::{ClientController, ControllerState};

/// At most this many sounds per battle update (a turn can log a dozen events).
const MAX_TURN_SOUNDS: usize = 5;
/// Gap between the starts of queued sounds, beyond which they overlap.
const SOUND_SPACING: f32 = 0.38;
/// Roaming chickens chatter at most this often.
const AMBIENT_GAP: Duration = Duration::from_millis(2500);
/// Renders per sound kept in the cache; playback cycles through them.
const VARIANTS: u32 = 3;
const SAMPLE_RATE: f32 = 48_000.0;

/// Sounds for one server event.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Batch {
    pub(super) sounds: Vec<ChickenSfx>,
    /// Background chatter (roaming): throttled and cut to one sound.
    pub(super) ambient: bool,
}

/// What `event` should sound like, given the view before it is applied.
pub(super) fn sounds_for(old: &CoopView, event: &CoopEvent) -> Batch {
    let sounds = match event {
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
        CoopEvent::Battle(view) => battle_sounds(old.battle.as_ref(), view),
        CoopEvent::HatFound { .. } => vec![ChickenSfx::HatFound],
        CoopEvent::Obituary(_) => vec![ChickenSfx::Dirge],
        CoopEvent::Roam(roam) => {
            return Batch {
                sounds: roam_sounds(&old.roam, roam),
                ambient: true,
            };
        }
        _ => Vec::new(),
    };
    Batch {
        sounds,
        ambient: false,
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

fn battle_sounds(old: Option<&BattleView>, view: &BattleView) -> Vec<ChickenSfx> {
    let same = old.filter(|b| b.battle_id == view.battle_id);
    let mut sounds = Vec::new();
    if same.is_none() && view.log.is_empty() {
        // A fresh battle: the rooster calls it.
        sounds.push(ChickenSfx::Crow);
    }
    sounds.extend(turn_sounds(view, &view.log));
    sounds.truncate(MAX_TURN_SOUNDS);
    let was_over = same.is_some_and(|b| matches!(b.phase, BattlePhase::Over { .. }));
    if let BattlePhase::Over { winner } = view.phase
        && !was_over
    {
        sounds.push(match winner {
            Some(w) if w == view.you => ChickenSfx::Victory,
            Some(_) => ChickenSfx::Defeat,
            None => ChickenSfx::Squawk,
        });
    }
    sounds
}

/// One turn's log: each move's type sound followed by its most notable outcome.
pub(super) fn turn_sounds(view: &BattleView, log: &[BattleEvent]) -> Vec<ChickenSfx> {
    let mut sounds = Vec::new();
    let mut best: Option<(u8, ChickenSfx)> = None;
    let flush = |sounds: &mut Vec<ChickenSfx>, best: &mut Option<(u8, ChickenSfx)>| {
        if let Some((_, sfx)) = best.take() {
            sounds.push(sfx);
        }
    };
    for event in log {
        match *event {
            BattleEvent::Used { mv, .. } => {
                flush(&mut sounds, &mut best);
                sounds.push(element_sfx(move_info(mv).element));
            }
            BattleEvent::Fainted { .. } => {
                flush(&mut sounds, &mut best);
                sounds.push(ChickenSfx::Faint);
            }
            ref other => {
                if let Some((prio, sfx)) = outcome(view, other)
                    && best.is_none_or(|(p, _)| prio > p)
                {
                    best = Some((prio, sfx));
                }
            }
        }
    }
    flush(&mut sounds, &mut best);
    sounds
}

/// A non-move event's sound and how much it matters (higher wins within one move).
fn outcome(view: &BattleView, event: &BattleEvent) -> Option<(u8, ChickenSfx)> {
    use ChickenSfx as S;
    Some(match *event {
        BattleEvent::Damage {
            side,
            amount,
            effectiveness,
            critical,
        } => {
            let max_hp = view.fighters[usize::from(side.min(1))].max_hp.max(1);
            if critical {
                (5, S::CriticalHit)
            } else if effectiveness > 4 {
                (4, S::SuperEffective)
            } else if effectiveness < 4 {
                (3, S::NotVeryEffective)
            } else if u32::from(amount) * 100 >= u32::from(max_hp) * 35 {
                (2, S::BigHit)
            } else {
                (2, S::Peck)
            }
        }
        BattleEvent::Missed { .. } => (3, S::Miss),
        BattleEvent::Protected { .. } => (3, S::Protect),
        BattleEvent::Failed { .. } => (3, S::Fizzle),
        BattleEvent::Healed { .. } => (2, S::Heal),
        BattleEvent::Afflicted { status, .. } if status != Status::None => (2, S::StatusAfflicted),
        BattleEvent::HatClaimed { side, .. } if side == view.you => (4, S::HatFound),
        BattleEvent::HatClaimed { .. } => (4, S::Squawk),
        BattleEvent::StatChange { delta, .. } if delta > 0 => (1, S::StatUp),
        BattleEvent::StatChange { delta, .. } if delta < 0 => (1, S::StatDown),
        BattleEvent::Recoil { .. } => (1, S::Peck),
        BattleEvent::Hurt { .. } => (1, S::StatusAfflicted),
        BattleEvent::CantMove {
            status: Status::Sleep,
            ..
        } => (1, S::Snore),
        BattleEvent::CantMove { .. } => (1, S::StatusAfflicted),
        BattleEvent::Woke { .. } => (1, S::Peep),
        BattleEvent::Flinched { .. } => (1, S::Squawk),
        BattleEvent::Thawed { .. } => (1, S::TypeIce),
        BattleEvent::OneHitKo { .. } => (5, S::CriticalHit),
        BattleEvent::Charging { .. } => (2, S::WingFlap),
        BattleEvent::Cured { .. } => (2, S::Heal),
        BattleEvent::ElementRolled { element, .. } => (
            1,
            mumina_chicken::ELEMENTS
                .get(usize::from(element))
                .map_or(S::TypeNormal, |e| element_sfx(*e)),
        ),
        _ => return None,
    })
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

/// Roaming chickens react audibly when their emote changes.
fn roam_sounds(old: &RoamSnapshot, new: &RoamSnapshot) -> Vec<ChickenSfx> {
    new.chickens
        .iter()
        .filter_map(|c| {
            let before = old
                .chickens
                .iter()
                .find(|o| o.session_id == c.session_id)
                .map(|o| o.emote);
            if before == Some(c.emote) {
                return None;
            }
            Some(match c.emote {
                RoamEmote::Heart => ChickenSfx::Purr,
                RoamEmote::Music => ChickenSfx::Trill,
                RoamEmote::Crumb => ChickenSfx::Nibble,
                RoamEmote::Exclaim => ChickenSfx::Cluck,
                RoamEmote::Question => ChickenSfx::CluckCurious,
                RoamEmote::Zzz => ChickenSfx::Snore,
                RoamEmote::None => return None,
            })
        })
        .collect()
}

/// Plays coop batches for one stream; remembers when roaming chatter last played.
pub(super) struct CoopSfx {
    router: Arc<CueRouter>,
    state: Arc<RwLock<ControllerState>>,
    last_ambient: Mutex<Option<Instant>>,
}

impl CoopSfx {
    pub(super) fn new(controller: &ClientController) -> Self {
        Self {
            router: Arc::clone(&controller.cue_router),
            state: Arc::clone(&controller.state),
            last_ambient: Mutex::new(None),
        }
    }

    pub(super) fn play(&self, batch: Batch) {
        let mut sounds = batch.sounds;
        if sounds.is_empty() || !self.router.sfx_enabled() {
            return;
        }
        if batch.ambient {
            let mut last = self
                .last_ambient
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let now = Instant::now();
            if last.is_some_and(|t| now.duration_since(t) < AMBIENT_GAP) {
                return;
            }
            *last = Some(now);
            sounds.truncate(1);
        }
        play_sounds(&self.router, &self.state, sounds);
    }
}

impl ClientController {
    /// Play a chicken sound effect (e.g. a dropping's `Plop` from the roaming overlay).
    ///
    /// Never blocks: rendering runs on a short-lived thread. Respects
    /// `ClientSettings::sound_cues`, stays silent while deafened and while the window is
    /// unfocused (see [`Self::set_window_focused`]).
    pub fn play_chicken_sfx(&self, sfx: ChickenSfx) {
        if self.cue_router.sfx_enabled() {
            play_sounds(&self.cue_router, &self.state, vec![sfx]);
        }
    }

    /// Tell the client whether the app window has focus. Chicken sound effects only play
    /// while it does (they default to playing until the UI says otherwise).
    pub fn set_window_focused(&self, focused: bool) {
        self.cue_router.set_window_focused(focused);
    }
}

/// Render `sounds` one after another (staggered) into one buffer and play it.
fn play_sounds(
    router: &Arc<CueRouter>,
    state: &Arc<RwLock<ControllerState>>,
    sounds: Vec<ChickenSfx>,
) {
    let router = Arc::clone(router);
    let state = Arc::clone(state);
    let spawned = thread::Builder::new()
        .name("mumina-chicken-sfx".to_string())
        .spawn(move || {
            if state.blocking_read().self_deafened {
                return;
            }
            let pcm = sequence(&sounds);
            if !pcm.is_empty() {
                router.play_sfx_pcm(pcm.into());
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("could not start chicken sound: {e}");
    }
}

/// Mix the sounds into one buffer, each starting [`SOUND_SPACING`] (or less, for short
/// sounds) after the previous one.
pub(super) fn sequence(sounds: &[ChickenSfx]) -> Vec<f32> {
    let mut out: Vec<f32> = Vec::new();
    let mut at = 0usize;
    for &sfx in sounds {
        let pcm = rendered(sfx);
        if out.len() < at + pcm.len() {
            out.resize(at + pcm.len(), 0.0);
        }
        for (o, s) in out[at..].iter_mut().zip(pcm.iter()) {
            *o += s;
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
