//! Which audio each cue plays: the user's own file, else the active sound pack, else the
//! bundled set.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock, RwLockWriteGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use super::assets::Bundled;
use super::clip::MAX_SOUND_FRAMES;
use super::{CueSound, MAX_SOUND_BYTES, SoundClip, SoundCue, codec, notes};
use crate::AudioError;

/// Maximum custom user sound file size (4 MiB) so malformed overrides cannot bloat memory.
const MAX_CUSTOM_SOUND_BYTES: u64 = 4 * 1024 * 1024;
/// Files the user put into the folder by hand may be longer than recorded sounds.
const MAX_CUSTOM_FRAMES: usize = 30 * 48_000;
/// The loudest a [`CueSynth`] sound gets, in line with the other bundled sounds.
const SYNTH_PEAK: f32 = 0.45;

/// Renders the bundled sound of a cue the app synthesises itself (the chickens) as 48 kHz mono
/// PCM, so this crate needs no game code.
pub type CueSynth = fn(SoundCue) -> Vec<f32>;

/// One sound of a sound pack, still encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackClip {
    pub cue: SoundCue,
    /// Which take of a cue with several; `None` stands in for every take without its own clip.
    pub take: Option<u8>,
    pub ogg_opus: Arc<[u8]>,
}

/// Where a cue's sound comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoundOrigin {
    Bundled,
    Pack,
    /// A file in the user's sound folder.
    Own,
}

#[derive(Default)]
struct Sources {
    dir: Option<PathBuf>,
    pack: Vec<PackClip>,
    synth: Option<CueSynth>,
}

/// One decoded take: the same audio in both bundled sets when it is a custom one.
struct Take {
    origin: SoundOrigin,
    dial_up: Arc<[f32]>,
    classic: Arc<[f32]>,
    encoded: Encoded,
}

/// The Ogg Opus bytes audio came from, when a sound pack can hold them.
type Encoded = Option<Arc<[u8]>>;

type Slot = Arc<[Take]>;

/// Decodes sounds when they are first needed and hands out shared PCM. Changing a sound swaps
/// its slot; whatever is playing keeps the audio it started with.
pub struct SoundBank {
    sources: RwLock<Sources>,
    slots: [RwLock<Option<Slot>>; SoundCue::COUNT],
    rng: AtomicU64,
    last: [AtomicU64; SoundCue::COUNT],
}

impl SoundBank {
    /// `dir` holds the user's own `<stem>.opus` / `<stem>.wav` files (`<stem>_0.opus`, ... for a
    /// single take of a cue with several).
    #[must_use]
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            sources: RwLock::new(Sources {
                dir,
                pack: Vec::new(),
                synth: None,
            }),
            slots: [const { RwLock::new(None) }; SoundCue::COUNT],
            rng: AtomicU64::new(seed()),
            last: [const { AtomicU64::new(u64::MAX) }; SoundCue::COUNT],
        }
    }

    /// Render the cues without a sound in this crate with `synth`. Until then they are silent
    /// unless the user or a sound pack has a sound for them.
    #[must_use]
    pub fn with_synth(self, synth: CueSynth) -> Self {
        write(&self.sources).synth = Some(synth);
        self
    }

    /// Use the clips of this sound pack under the user's own files (none: no pack).
    pub fn set_pack(&self, clips: Vec<PackClip>) {
        write(&self.sources).pack = clips;
        self.reload_all();
    }

    /// Read `cue`'s sound again: its file was written or removed.
    pub fn reload(&self, cue: SoundCue) {
        // Taking the slot first makes a loader that read the old file finish before this.
        *write(&self.slots[cue as usize]) = None;
    }

    pub fn reload_all(&self) {
        SoundCue::ALL.into_iter().for_each(|cue| self.reload(cue));
    }

    /// A take of `cue`: a random one, never the same twice in a row, at slightly varying
    /// loudness.
    ///
    /// The first use after a change decodes (a millisecond or a few); later ones only clone an
    /// `Arc`. Not for a `cpal` callback.
    #[must_use]
    pub fn sound(&self, cue: SoundCue, classic: bool) -> CueSound {
        let takes = self.takes(cue);
        let last = &self.last[cue as usize];
        let next = pick(
            self.random(),
            last.load(Ordering::Relaxed),
            takes.len() as u64,
        );
        last.store(next, Ordering::Relaxed);
        let take = &takes[usize::try_from(next).unwrap_or(0)];
        let pcm = if classic {
            &take.classic
        } else {
            &take.dial_up
        };
        // Tiny organic touch-dynamics spread (±4%, ~±0.35 dB).
        #[allow(clippy::cast_precision_loss)]
        let unit = (self.random() >> 40) as f32 / (1_u32 << 24) as f32;
        CueSound::stereo(Arc::clone(pcm), 0.96 + 0.08 * unit)
    }

    /// Where `cue`'s sound comes from: the most personal of its takes.
    #[must_use]
    pub fn origin(&self, cue: SoundCue) -> SoundOrigin {
        // Don't decode every bundled sound just to list them.
        let touched = {
            let sources = self.sources.read().unwrap_or_else(PoisonError::into_inner);
            sources.pack.iter().any(|c| c.cue == cue)
                || sources.dir.as_deref().is_some_and(|dir| {
                    (0..cue.variant_count())
                        .any(|t| custom_sound_files(dir, cue, t).iter().any(|p| p.exists()))
                })
        };
        if !touched {
            return SoundOrigin::Bundled;
        }
        let takes = self.takes(cue);
        takes
            .iter()
            .map(|t| t.origin)
            .max()
            .unwrap_or(SoundOrigin::Bundled)
    }

    /// Whether [`Self::sound`] can answer without reading or decoding anything.
    #[must_use]
    pub fn is_loaded(&self, cue: SoundCue) -> bool {
        self.slots[cue as usize]
            .try_read()
            .is_ok_and(|s| s.is_some())
    }

    /// The custom takes of `cue` as a sound pack stores them: one clip without a number when
    /// every take is the same sound. Clips that are already encoded are passed on as they are.
    pub fn custom_clips(&self, cue: SoundCue) -> Result<Vec<PackClip>, AudioError> {
        if self.origin(cue) == SoundOrigin::Bundled {
            return Ok(Vec::new());
        }
        let takes = self.takes(cue);
        let clip = |take: &Take, number| {
            let ogg_opus = match &take.encoded {
                Some(bytes) => Arc::clone(bytes),
                None => SoundClip::exact(&take.dial_up).encode()?.into(),
            };
            Ok(PackClip {
                cue,
                take: number,
                ogg_opus,
            })
        };
        if takes
            .iter()
            .all(|t| t.origin != SoundOrigin::Bundled && t.dial_up == takes[0].dial_up)
        {
            return Ok(vec![clip(&takes[0], None)?]);
        }
        (0..)
            .zip(takes.iter())
            .filter(|(_, t)| t.origin != SoundOrigin::Bundled)
            .map(|(i, t)| clip(t, Some(i)))
            .collect()
    }

    fn takes(&self, cue: SoundCue) -> Slot {
        let slot = &self.slots[cue as usize];
        if let Some(takes) = &*slot.read().unwrap_or_else(PoisonError::into_inner) {
            return Arc::clone(takes);
        }
        let mut slot = write(slot);
        Arc::clone(slot.get_or_insert_with(|| {
            let sources = self.sources.read().unwrap_or_else(PoisonError::into_inner);
            (0..cue.variant_count())
                .map(|take| load(&sources, cue, take))
                .collect()
        }))
    }

    fn random(&self) -> u64 {
        // Weyl sequence through splitmix64: one atomic step, no lock.
        let x = self.rng.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
        splitmix64(x)
    }
}

/// The user's file for take `take` of `cue`: one for just that take, else one for the whole cue.
#[must_use]
pub fn custom_sound_files(dir: &Path, cue: SoundCue, take: usize) -> [PathBuf; 4] {
    let stem = cue.file_stem();
    let path = |name: String| dir.join(name);
    [
        path(format!("{stem}_{take}.wav")),
        path(format!("{stem}_{take}.opus")),
        path(format!("{stem}.wav")),
        path(format!("{stem}.opus")),
    ]
}

fn load(sources: &Sources, cue: SoundCue, take: usize) -> Take {
    let custom = |origin, pcm: Arc<[f32]>, encoded| Take {
        origin,
        dial_up: Arc::clone(&pcm),
        classic: pcm,
        encoded,
    };
    if let Some(dir) = &sources.dir
        && let Some((pcm, encoded)) = custom_sound_files(dir, cue, take)
            .iter()
            .find_map(|path| decode_file(path))
    {
        return custom(SoundOrigin::Own, pcm.into(), encoded);
    }
    let packed = |wanted: Option<u8>| {
        sources
            .pack
            .iter()
            .filter(|c| c.cue == cue && c.take == wanted)
            .find_map(|c| Some((SoundClip::from_encoded(&c.ogg_opus).ok()?, &c.ogg_opus)))
    };
    if let Some((clip, encoded)) = u8::try_from(take)
        .ok()
        .and_then(|t| packed(Some(t)))
        .or_else(|| packed(None))
    {
        return custom(SoundOrigin::Pack, clip.pcm(), Some(Arc::clone(encoded)));
    }
    Take {
        origin: SoundOrigin::Bundled,
        dial_up: bundled(cue, take, false, sources.synth).into(),
        classic: bundled(cue, take, true, sources.synth).into(),
        encoded: None,
    }
}

pub(super) fn bundled(
    cue: SoundCue,
    take: usize,
    classic: bool,
    synth: Option<CueSynth>,
) -> Vec<f32> {
    match cue.bundled(classic) {
        Bundled::Clips(takes) => {
            debug_assert!(takes[take].len() <= MAX_SOUND_BYTES);
            codec::decode_ogg_opus_stereo(takes[take], MAX_CUSTOM_FRAMES)
                .expect("bundled Ogg Opus sounds decode")
                .pcm
        }
        Bundled::Notes(hz) => notes::render(hz),
        Bundled::Synth => {
            let mono = synth.map_or_else(Vec::new, |render| render(cue));
            let peak = mono.iter().fold(1e-6_f32, |m, s| m.max(s.abs()));
            let gain = (SYNTH_PEAK / peak).min(1.0);
            mono.iter().flat_map(|s| [s * gain; 2]).collect()
        }
    }
}

/// The audio of a sound file, and its bytes if they can go into a sound pack unchanged.
fn decode_file(path: &Path) -> Option<(Vec<f32>, Encoded)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_CUSTOM_SOUND_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let wav = path.extension().is_some_and(|e| e == "wav");
    let decoded = if wav {
        codec::decode_wav_stereo(&bytes, MAX_CUSTOM_FRAMES)
    } else {
        codec::decode_ogg_opus_stereo(&bytes, MAX_CUSTOM_FRAMES)
    };
    let pcm = decoded.ok()?.pcm;
    let packable = !wav && bytes.len() <= MAX_SOUND_BYTES && pcm.len() / 2 <= MAX_SOUND_FRAMES;
    (pcm.len() >= 2).then(|| (pcm, packable.then(|| bytes.into())))
}

fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}

const fn splitmix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    #[allow(clippy::cast_possible_truncation)]
    let nanos = nanos as u64;
    splitmix64(nanos)
}

/// A take below `count` other than `last` (when there is another).
const fn pick(random: u64, last: u64, count: u64) -> u64 {
    if last >= count {
        random % count
    } else if count == 1 {
        0
    } else {
        (last + 1 + random % (count - 1)) % count
    }
}
