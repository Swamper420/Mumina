//! Procedural chicken sound effects for the coop mini-game.
//!
//! Every [`ChickenSfx`] is synthesised from scratch (oscillators, noise, filters and envelopes)
//! into 48 kHz mono `f32` PCM, the format `CuePlayer::play_pcm` and
//! `AudioCueHandle::play_pcm` expect. No audio files are bundled. Synthesis is pure and
//! deterministic: the same `(sfx, variant)` always renders the same samples, while different
//! variants nudge pitch, timing and noise so repeats don't sound identical.
//!
//! Synthesis allocates and takes a few milliseconds, so never call it from a `cpal` callback.

mod battle;
mod dsp;
mod music;
#[cfg(test)]
mod tests;
mod voices;

use dsp::Rng;

/// A chicken game sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChickenSfx {
    // Voices and body sounds.
    Cluck,
    CluckDouble,
    CluckCurious,
    Bagawk,
    Crow,
    Peep,
    Squawk,
    Trill,
    Purr,
    WingFlap,
    Nibble,
    Snore,
    // Battle impacts.
    Peck,
    BigHit,
    CriticalHit,
    Miss,
    SuperEffective,
    NotVeryEffective,
    Fizzle,
    // One per battle type.
    TypeNormal,
    TypeFire,
    TypeWater,
    TypeGrass,
    TypeElectric,
    TypeIce,
    TypeFighting,
    TypePoison,
    TypeGround,
    TypeFlying,
    TypePsychic,
    TypeBug,
    TypeRock,
    TypeGhost,
    TypeDragon,
    TypeDark,
    TypeSteel,
    TypeFairy,
    // Battle status and results.
    StatusAfflicted,
    StatUp,
    StatDown,
    Heal,
    Protect,
    Faint,
    Victory,
    Defeat,
    // Life events.
    LevelUp,
    Hatch,
    HatFound,
    Challenge,
    Dirge,
    // Roaming mess.
    Plop,
    Splat,
    Scrub,
    EggPop,
}

impl ChickenSfx {
    /// Every sound, in declaration order.
    pub const ALL: [ChickenSfx; 54] = {
        use ChickenSfx::*;
        [
            Cluck,
            CluckDouble,
            CluckCurious,
            Bagawk,
            Crow,
            Peep,
            Squawk,
            Trill,
            Purr,
            WingFlap,
            Nibble,
            Snore,
            Peck,
            BigHit,
            CriticalHit,
            Miss,
            SuperEffective,
            NotVeryEffective,
            Fizzle,
            TypeNormal,
            TypeFire,
            TypeWater,
            TypeGrass,
            TypeElectric,
            TypeIce,
            TypeFighting,
            TypePoison,
            TypeGround,
            TypeFlying,
            TypePsychic,
            TypeBug,
            TypeRock,
            TypeGhost,
            TypeDragon,
            TypeDark,
            TypeSteel,
            TypeFairy,
            StatusAfflicted,
            StatUp,
            StatDown,
            Heal,
            Protect,
            Faint,
            Victory,
            Defeat,
            LevelUp,
            Hatch,
            HatFound,
            Challenge,
            Dirge,
            Plop,
            Splat,
            Scrub,
            EggPop,
        ]
    };

    /// Upper bound on the rendered length: tunes and long calls get 3 s, the rest 1 s.
    #[must_use]
    pub fn max_secs(self) -> f32 {
        use ChickenSfx::*;
        match self {
            Crow | Bagawk | Faint | Hatch | TypeGhost | TypePsychic | Victory | Defeat
            | LevelUp | HatFound | Dirge => 3.0,
            _ => 1.0,
        }
    }

    /// Render this sound as 48 kHz mono PCM. `variant` slightly randomises pitch, timing and
    /// noise; the same variant always renders the same samples.
    #[must_use]
    pub fn synthesize(self, variant: u32) -> Vec<f32> {
        let mut ctx = Ctx::new(self, variant);
        let mut pcm = render(self, &mut ctx);
        finish(&mut pcm, self.max_secs());
        pcm
    }
}

/// Per-render state: the variant's random stream and its pitch/tempo nudges.
struct Ctx {
    rng: Rng,
    /// Pitch multiplier (about 0.94..1.06).
    pitch: f32,
    /// Duration multiplier (about 0.95..1.05).
    tempo: f32,
}

impl Ctx {
    fn new(sfx: ChickenSfx, variant: u32) -> Self {
        let mut rng = Rng::new((sfx as u64) << 32 | u64::from(variant));
        let pitch = 1.0 + rng.range(-0.06, 0.06);
        let tempo = 1.0 + rng.range(-0.05, 0.05);
        Self { rng, pitch, tempo }
    }
}

fn render(sfx: ChickenSfx, c: &mut Ctx) -> Vec<f32> {
    use ChickenSfx::*;
    match sfx {
        Cluck => voices::cluck(c),
        CluckDouble => voices::cluck_double(c),
        CluckCurious => voices::cluck_curious(c),
        Bagawk => voices::bagawk(c),
        Crow => voices::crow(c),
        Peep => voices::peep(c),
        Squawk => voices::squawk(c),
        Trill => voices::trill(c),
        Purr => voices::purr(c),
        WingFlap => voices::wing_flap(c),
        Nibble => voices::nibble(c),
        Snore => voices::snore(c),
        Peck => battle::peck(c),
        BigHit => battle::big_hit(c),
        CriticalHit => battle::critical_hit(c),
        Miss => battle::miss(c),
        SuperEffective => battle::super_effective(c),
        NotVeryEffective => battle::not_very_effective(c),
        Fizzle => battle::fizzle(c),
        TypeNormal => battle::normal(c),
        TypeFire => battle::fire(c),
        TypeWater => battle::water(c),
        TypeGrass => battle::grass(c),
        TypeElectric => battle::electric(c),
        TypeIce => battle::ice(c),
        TypeFighting => battle::fighting(c),
        TypePoison => battle::poison(c),
        TypeGround => battle::ground(c),
        TypeFlying => battle::flying(c),
        TypePsychic => battle::psychic(c),
        TypeBug => battle::bug(c),
        TypeRock => battle::rock(c),
        TypeGhost => battle::ghost(c),
        TypeDragon => battle::dragon(c),
        TypeDark => battle::dark(c),
        TypeSteel => battle::steel(c),
        TypeFairy => battle::fairy(c),
        StatusAfflicted => music::status(c),
        StatUp => music::stat_up(c),
        StatDown => music::stat_down(c),
        Heal => music::heal(c),
        Protect => music::protect(c),
        Faint => voices::faint(c),
        Victory => music::victory(c),
        Defeat => music::defeat(c),
        LevelUp => music::level_up(c),
        Hatch => voices::hatch(c),
        HatFound => music::hat_found(c),
        Challenge => music::challenge(c),
        Dirge => music::dirge(c),
        Plop => music::plop(c),
        Splat => music::splat(c),
        Scrub => music::scrub(c),
        EggPop => voices::egg_pop(c),
    }
}

/// Loudness target (RMS) so short clicks and long drones sit at a similar level.
const TARGET_RMS: f32 = 0.14;
/// Hard ceiling on any sample.
const PEAK_CAP: f32 = 0.89;
/// Tail level below which trailing samples are trimmed.
const SILENCE: f32 = 1e-4;

/// Clean up a raw render: remove DC, trim silence and over-length, normalise loudness,
/// and fade both ends so it starts and stops without clicks.
fn finish(pcm: &mut Vec<f32>, max_secs: f32) {
    for x in pcm.iter_mut() {
        if !x.is_finite() {
            *x = 0.0;
        }
    }
    dsp::highpass(pcm, 25.0);
    let end = pcm
        .iter()
        .rposition(|x| x.abs() > SILENCE)
        .map_or(0, |i| i + 1);
    pcm.truncate(end.min(dsp::len(max_secs)));
    if pcm.is_empty() {
        return;
    }
    let rms = (pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len() as f32).sqrt();
    let peak = pcm.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if rms > 0.0 && peak > 0.0 {
        let gain = (TARGET_RMS / rms).min(PEAK_CAP / peak);
        for x in pcm.iter_mut() {
            *x *= gain;
        }
    }
    dsp::fade(pcm, 0.002, 0.008);
}
