//! Bundled homemade UI, voice, presence, and game sound cues.
//!
//! Each [`SoundCue`] embeds one or more 48 kHz stereo Ogg Opus clips (`assets/sounds/`)
//! decoded once per process into 48 kHz interleaved stereo PCM. For cues with multiple takes
//! (such as the 10-second timer, 5-second timer, and error cues), [`CueMixer`] alternates/randomizes
//! takes without repeating back-to-back.
//!
//! Users can optionally override any cue by placing `<cue_name>.opus` / `<cue_name>.wav` (or
//! per-variant `<cue_name>_0.wav` ..) in `<config_dir>/sounds/` (registered via
//! [`set_custom_sound_dir`]).
//! Zero heap allocations during mixing or inside `cpal` real-time callbacks.

mod codec;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Maximum custom user sound file size (4 MiB) so malformed overrides cannot bloat memory.
const MAX_CUSTOM_SOUND_BYTES: u64 = 4 * 1024 * 1024;

mod assets;

/// Keep the pack with each queued voice, including tails still playing after a settings change.
#[derive(Debug, Clone, Copy)]
pub struct CueRequest {
    pub cue: SoundCue,
    pub classic: bool,
}

impl From<SoundCue> for CueRequest {
    fn from(cue: SoundCue) -> Self {
        Self {
            cue,
            classic: false,
        }
    }
}

/// Something the cue mixer can play: a bundled cue or an arbitrary mono 48 kHz PCM clip
/// (such as a decoded chicken cluck).
#[derive(Debug, Clone)]
pub enum CueSound {
    Cue(CueRequest),
    Pcm(Arc<[f32]>),
}

impl From<CueRequest> for CueSound {
    fn from(request: CueRequest) -> Self {
        Self::Cue(request)
    }
}

impl From<SoundCue> for CueSound {
    fn from(cue: SoundCue) -> Self {
        Self::Cue(cue.into())
    }
}

/// Simultaneous PCM clips; the oldest is replaced when all are busy.
const PCM_VOICES: usize = 4;

#[derive(Debug)]
struct PcmVoice {
    pcm: Arc<[f32]>,
    pos: usize,
}

/// Discrete UI, chat, presence, game, and voice audio feedback cues controlled by
/// `ClientSettings::sound_cues`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum SoundCue {
    /// Local user joined a voice channel (or switched channels).
    JoinChannel = 0,
    /// Local user left voice for the lobby.
    LeaveChannel = 1,
    /// Another user entered our current voice channel.
    PeerJoined = 2,
    /// Another user left our current voice channel.
    PeerLeft = 3,
    /// Local microphone (or a peer) muted.
    Mute = 4,
    /// Local microphone (or a peer) unmuted.
    Unmute = 5,
    /// Local audio deafened.
    Deafen = 6,
    /// Local audio undeafened.
    Undeafen = 7,
    /// Draw & Guess word selected / drawing opens.
    DrawStart = 8,
    /// Ten seconds remain in a drawing turn.
    DrawTimeLow = 9,
    /// The word and points are revealed / draw game results.
    DrawEnd = 10,
    /// Chat message sent (via Enter or Send button).
    ChatSend = 11,
    /// Standard tactile button press.
    UiClick = 12,
    /// Primary / confirmation button press.
    UiPrimary = 13,
    /// Destructive / stop / danger button press.
    UiDanger = 14,
    /// Checkbox or toggle switched on.
    UiToggleOn = 15,
    /// Checkbox or toggle switched off.
    UiToggleOff = 16,
    /// Light selection (tab, channel, dropdown item, segmented button, link).
    UiSelect = 17,
    /// Back, cancel, or dialog dismiss.
    UiBack = 18,
    /// Desktop application started up.
    AppStartup = 19,
    /// Desktop application closing.
    AppClose = 20,
    /// Connected to a Mumina server.
    Connect = 21,
    /// Disconnected from a Mumina server.
    Disconnect = 22,
    /// Another user connected to the server.
    PeerJoinedServer = 23,
    /// A bot joined our current voice channel.
    BotJoinedChannel = 24,
    /// User "Kalle" joined our current voice channel.
    PeerJoinedKalle = 25,
    /// User "Linuxinvuosi2026" joined our current voice channel.
    PeerJoinedLinuxinvuosi2026 = 26,
    /// User "Tappi" joined our current voice channel.
    PeerJoinedTappi = 27,
    /// User "tomu" joined our current voice channel.
    PeerJoinedTomu = 28,
    /// An action or request failed.
    Fail = 29,
    /// Settings were saved.
    SaveSettings = 30,
    /// A picture or media attachment was sent to chat.
    ChatImageSend = 31,
    /// Screen sharing started in the current voice channel.
    ScreenShareStart = 32,
    /// A watch party started in the current voice channel.
    WatchPartyStart = 33,
    /// Someone started a Draw & Guess game.
    DrawGameStarted = 34,
    /// Five seconds remain in a drawing turn.
    DrawTimeCritical = 35,
    /// Someone guessed the word in Draw & Guess.
    DrawCorrect = 36,
    /// Guesser's guess was close in Draw & Guess.
    DrawClose = 37,
}

impl SoundCue {
    pub const COUNT: usize = 38;

    pub const ALL: [Self; Self::COUNT] = [
        Self::JoinChannel,
        Self::LeaveChannel,
        Self::PeerJoined,
        Self::PeerLeft,
        Self::Mute,
        Self::Unmute,
        Self::Deafen,
        Self::Undeafen,
        Self::DrawStart,
        Self::DrawTimeLow,
        Self::DrawEnd,
        Self::ChatSend,
        Self::UiClick,
        Self::UiPrimary,
        Self::UiDanger,
        Self::UiToggleOn,
        Self::UiToggleOff,
        Self::UiSelect,
        Self::UiBack,
        Self::AppStartup,
        Self::AppClose,
        Self::Connect,
        Self::Disconnect,
        Self::PeerJoinedServer,
        Self::BotJoinedChannel,
        Self::PeerJoinedKalle,
        Self::PeerJoinedLinuxinvuosi2026,
        Self::PeerJoinedTappi,
        Self::PeerJoinedTomu,
        Self::Fail,
        Self::SaveSettings,
        Self::ChatImageSend,
        Self::ScreenShareStart,
        Self::WatchPartyStart,
        Self::DrawGameStarted,
        Self::DrawTimeCritical,
        Self::DrawCorrect,
        Self::DrawClose,
    ];
}

static CUSTOM_SOUND_DIR: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Configure an optional directory where user-supplied `<cue_name>.wav` or `<cue_name>.opus`
/// (or per-variant `<cue_name>_0.wav` ..) files override the bundled audio cues.
/// Call once at startup before playing cues.
pub fn set_custom_sound_dir(dir: Option<PathBuf>) {
    if let Ok(mut guard) = CUSTOM_SOUND_DIR.write() {
        *guard = dir;
    }
}

fn try_decode_file(path: &std::path::Path, is_wav: bool) -> Option<Vec<f32>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_CUSTOM_SOUND_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let decoded = if is_wav {
        codec::decode_wav_stereo(&bytes)
    } else {
        codec::decode_ogg_opus_stereo(&bytes)
    };
    match decoded {
        Ok(pcm) if pcm.len() >= 2 => Some(pcm),
        _ => None,
    }
}

fn try_load_custom(cue: SoundCue, variant: usize) -> Option<Vec<f32>> {
    let dir = CUSTOM_SOUND_DIR.read().ok()?.clone()?;
    if !dir.is_dir() {
        return None;
    }
    let stem = cue.file_stem();
    // Prefer an explicit per-variant override if present, then fall back to a single-file override.
    for candidate in [format!("{stem}_{variant}"), stem.to_string()] {
        for (ext, is_wav) in [("wav", true), ("opus", false)] {
            let path = dir.join(format!("{candidate}.{ext}"));
            if let Some(pcm) = try_decode_file(&path, is_wav) {
                return Some(pcm);
            }
        }
    }
    None
}

enum Take {
    Custom(Vec<f32>),
    Bundled {
        dial_up: Vec<f32>,
        classic: Vec<f32>,
    },
}

impl Take {
    fn samples(&self, classic: bool) -> &[f32] {
        match self {
            Self::Custom(pcm) => pcm,
            Self::Bundled { classic: pcm, .. } if classic => pcm,
            Self::Bundled { dial_up, .. } => dial_up,
        }
    }
}

type ClipBank = Arc<[Vec<Take>; SoundCue::COUNT]>;

fn shared_clip_bank() -> ClipBank {
    static BANK: OnceLock<ClipBank> = OnceLock::new();
    Arc::clone(BANK.get_or_init(|| {
        Arc::new(std::array::from_fn(|i| {
            let cue = SoundCue::ALL[i];
            (0..cue.variant_count())
                .map(|v| match try_load_custom(cue, v) {
                    Some(pcm) => Take::Custom(pcm),
                    None => Take::Bundled {
                        dial_up: decode(cue.dial_up_variants()[v]),
                        classic: decode(cue.classic_variants()[v]),
                    },
                })
                .collect()
        }))
    }))
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn seed_rng() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(d.as_secs()));
    let mixed = splitmix64(nanos ^ seq.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    if mixed == 0 {
        0xA5A5_5A5A_1234_5678
    } else {
        mixed
    }
}

fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0xA5A5_5A5A_1234_5678;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn pick_non_repeating_variant(rng: u64, prev: u8, count: usize) -> usize {
    if count <= 1 {
        return 0;
    }
    let prev = usize::from(prev);
    if prev < count {
        let step = usize::try_from(rng % ((count - 1) as u64)).unwrap_or(0);
        (prev + 1 + step) % count
    } else {
        usize::try_from(rng % (count as u64)).unwrap_or(0)
    }
}

/// Decode a specific variant (`0..cue.variant_count()`) of `cue` into a 48 kHz interleaved stereo
/// (`[L, R, L, R, ...]`) PCM buffer, checking custom overrides before falling back to embedded Opus.
#[must_use]
pub fn load_cue_variant_stereo(cue: SoundCue, variant: usize) -> Vec<f32> {
    let variants = cue.dial_up_variants();
    let v = variant % variants.len();
    if let Some(custom) = try_load_custom(cue, v) {
        return custom;
    }
    decode(variants[v])
}

fn decode(bytes: &[u8]) -> Vec<f32> {
    codec::decode_ogg_opus_stereo(bytes)
        .expect("bundled Ogg Opus sound cue variant must decode cleanly")
}

/// Decode the primary variant of `cue` into a 48 kHz interleaved stereo (`[L, R, L, R, ...]`) PCM
/// buffer, checking any configured custom sound-pack directory first.
#[must_use]
pub fn load_cue_stereo(cue: SoundCue) -> Vec<f32> {
    load_cue_variant_stereo(cue, 0)
}

/// Return a randomly selected, non-repeating variant of `cue` as 48 kHz interleaved stereo PCM.
#[must_use]
pub fn load_cue_random_stereo(request: impl Into<CueRequest>) -> Vec<f32> {
    let CueRequest { cue, classic } = request.into();
    static RNG: AtomicU64 = AtomicU64::new(0);
    static LAST: [AtomicU8; SoundCue::COUNT] = [const { AtomicU8::new(u8::MAX) }; SoundCue::COUNT];

    let mut state = RNG.load(Ordering::Relaxed);
    if state == 0 {
        state = seed_rng();
    }
    let r = xorshift64(&mut state);
    RNG.store(state, Ordering::Relaxed);

    let idx = cue as usize;
    let count = cue.variant_count();
    let prev = LAST[idx].load(Ordering::Relaxed);
    let variant = pick_non_repeating_variant(r, prev, count);
    #[allow(clippy::cast_possible_truncation)]
    LAST[idx].store(variant as u8, Ordering::Relaxed);

    shared_clip_bank()[idx][variant].samples(classic).to_vec()
}

/// Alias for [`load_cue_stereo`] returning 48 kHz interleaved stereo PCM.
#[must_use]
pub fn synthesize_cue_stereo(cue: SoundCue) -> Vec<f32> {
    load_cue_stereo(cue)
}

/// Decode `cue` into a 48 kHz mono PCM buffer (summed from the native stereo audio file).
#[must_use]
pub fn synthesize_cue(cue: SoundCue) -> Vec<f32> {
    let stereo = load_cue_stereo(cue);
    let (pairs, _) = stereo.as_chunks::<2>();
    pairs.iter().map(|p| 0.5 * (p[0] + p[1])).collect()
}

#[derive(Debug, Clone, Copy)]
struct ActiveVoice {
    request: CueRequest,
    variant: usize,
    frame_pos: usize,
    gain_scale: f32,
}

/// Polyphonic (8-voice), zero-allocation (post-init) stereo cue mixer running on the playback thread.
///
/// For cues with multiple bundled takes, selects a random variant without repeating back-to-back.
pub struct CueMixer {
    clips: ClipBank,
    active: [Option<ActiveVoice>; 8],
    pcm_active: [Option<PcmVoice>; PCM_VOICES],
    rng_state: u64,
    last_variant: [u8; SoundCue::COUNT],
}

impl Default for CueMixer {
    fn default() -> Self {
        Self::new()
    }
}

impl CueMixer {
    #[must_use]
    pub fn new() -> Self {
        Self {
            clips: shared_clip_bank(),
            active: [None; 8],
            pcm_active: [const { None }; PCM_VOICES],
            rng_state: seed_rng(),
            last_variant: [u8::MAX; SoundCue::COUNT],
        }
    }

    fn next_voice(&mut self, request: CueRequest) -> ActiveVoice {
        let cue = request.cue;
        let idx = cue as usize;
        let count = cue.variant_count();
        let r1 = xorshift64(&mut self.rng_state);
        let variant = pick_non_repeating_variant(r1, self.last_variant[idx], count);
        #[allow(clippy::cast_possible_truncation)]
        {
            self.last_variant[idx] = variant as u8;
        }
        // Tiny organic touch-dynamics spread (±4%, ~±0.35 dB).
        let r2 = xorshift64(&mut self.rng_state);
        #[allow(clippy::cast_precision_loss)]
        let unit = ((r2 >> 40) as f32) / ((1_u32 << 24) as f32);
        let gain_scale = 0.96 + 0.08 * unit;
        ActiveVoice {
            request,
            variant,
            frame_pos: 0,
            gain_scale,
        }
    }

    /// Queue a cue for immediate stereo playback.
    /// If all 8 voices are busy, evicts the oldest slot.
    pub fn trigger(&mut self, cue: impl Into<CueRequest>) {
        let voice = self.next_voice(cue.into());
        if let Some(slot) = self.active.iter_mut().find(|s| s.is_none()) {
            *slot = Some(voice);
            return;
        }
        if let Some(slot) = self
            .active
            .iter_mut()
            .max_by_key(|s| s.map_or(usize::MAX, |v| v.frame_pos))
        {
            *slot = Some(voice);
        }
    }

    /// Queue a mono 48 kHz PCM clip for immediate playback (centred in both channels).
    /// If all PCM voices are busy, replaces the one that has played longest.
    pub fn trigger_pcm(&mut self, pcm: Arc<[f32]>) {
        if pcm.is_empty() {
            return;
        }
        let voice = PcmVoice { pcm, pos: 0 };
        if let Some(slot) = self.pcm_active.iter_mut().find(|s| s.is_none()) {
            *slot = Some(voice);
        } else if let Some(slot) = self
            .pcm_active
            .iter_mut()
            .max_by_key(|s| s.as_ref().map_or(usize::MAX, |v| v.pos))
        {
            *slot = Some(voice);
        }
    }

    /// Queue either kind of [`CueSound`].
    pub fn play(&mut self, sound: CueSound) {
        match sound {
            CueSound::Cue(request) => self.trigger(request),
            CueSound::Pcm(pcm) => self.trigger_pcm(pcm),
        }
    }

    /// Returns `true` if any cue is currently playing.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.iter().any(Option::is_some) || self.pcm_active.iter().any(Option::is_some)
    }

    /// Mix all active stereo cues into an interleaved 48 kHz stereo buffer (`[L, R, L, R, ...]`).
    pub fn mix_into_stereo(&mut self, stereo: &mut [f32], gain: f32) {
        let base_gain = gain.clamp(0.0, 2.0);
        for slot in &mut self.pcm_active {
            let Some(voice) = slot else {
                continue;
            };
            let (pairs, _) = stereo.as_chunks_mut::<2>();
            for (pair, &s) in pairs.iter_mut().zip(&voice.pcm[voice.pos..]) {
                let v = s * base_gain;
                pair[0] = (pair[0] + v).clamp(-1.0, 1.0);
                pair[1] = (pair[1] + v).clamp(-1.0, 1.0);
            }
            voice.pos = (voice.pos + pairs.len()).min(voice.pcm.len());
            if voice.pos >= voice.pcm.len() {
                // The Arc is released here on the mixer thread, never in a cpal callback.
                *slot = None;
            }
        }
        for slot in &mut self.active {
            let Some(voice) = slot else {
                continue;
            };
            let clip = self.clips[voice.request.cue as usize][voice.variant]
                .samples(voice.request.classic);
            let clip_frames = clip.len() / 2;
            let voice_gain = base_gain * voice.gain_scale;
            let (pairs, _) = stereo.as_chunks_mut::<2>();
            for pair in pairs {
                if voice.frame_pos >= clip_frames {
                    break;
                }
                let base = voice.frame_pos * 2;
                pair[0] = (pair[0] + clip[base] * voice_gain).clamp(-1.0, 1.0);
                pair[1] = (pair[1] + clip[base + 1] * voice_gain).clamp(-1.0, 1.0);
                voice.frame_pos += 1;
            }
            if voice.frame_pos >= clip_frames {
                *slot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm() {
        for cue in SoundCue::ALL {
            assert_eq!(cue.dial_up_variants().len(), cue.variant_count());
            for (clips, minimum) in [
                (cue.classic_variants(), 9600),
                (cue.dial_up_variants(), 7200),
            ] {
                for (variant, bytes) in clips.iter().enumerate() {
                    let stereo = decode(bytes);
                    assert_eq!(
                        stereo.len() % 2,
                        0,
                        "{cue:?}[{variant}] must have even stereo samples"
                    );
                    let frames = stereo.len() / 2;
                    assert!(
                        (minimum..=192_000).contains(&frames),
                        "{cue:?}[{variant}] unexpected frame length {frames}"
                    );

                    let mut peak = 0.0_f32;
                    let mut sum_sq = 0.0_f32;
                    let (pairs, _) = stereo.as_chunks::<2>();
                    for pair in pairs {
                        assert!(
                            pair[0].is_finite() && pair[1].is_finite(),
                            "{cue:?}[{variant}] produced non-finite sample"
                        );
                        peak = peak.max(pair[0].abs()).max(pair[1].abs());
                        sum_sq += pair[0] * pair[0] + pair[1] * pair[1];
                    }
                    assert!(
                        peak > 0.15 && peak <= 0.70,
                        "{cue:?}[{variant}] peak {peak} out of normalized range"
                    );
                    assert!(
                        sum_sq > 0.5,
                        "{cue:?}[{variant}] decoded audio is too quiet"
                    );
                    // Click-free endpoints.
                    assert!(
                        stereo[0].abs() < 0.01 && stereo[1].abs() < 0.01,
                        "{cue:?}[{variant}] start sample click"
                    );
                    assert!(
                        stereo[stereo.len() - 2].abs() < 0.01
                            && stereo[stereo.len() - 1].abs() < 0.01,
                        "{cue:?}[{variant}] end sample click"
                    );
                }
            }
        }
    }

    #[test]
    fn changing_pack_keeps_active_voices_on_their_original_clips() {
        let mut mixer = CueMixer::new();
        let cue = SoundCue::UiClick;
        mixer.trigger(cue);
        mixer.trigger(CueRequest { cue, classic: true });
        let first = mixer.active[0].unwrap();
        let second = mixer.active[1].unwrap();
        let mut buf = [0.0; 4800];
        mixer.mix_into_stereo(&mut buf, 0.5);
        let clips = &mixer.clips[cue as usize][0];
        for (i, sample) in buf.iter().enumerate() {
            let expected = 0.5
                * (clips.samples(false)[i] * first.gain_scale
                    + clips.samples(true)[i] * second.gain_scale);
            assert!((sample - expected).abs() < 1e-6);
        }
    }

    #[test]
    fn multi_variant_cues_are_distinct_from_each_other() {
        let mut checked = 0;
        for cue in SoundCue::ALL {
            let count = cue.variant_count();
            if count <= 1 {
                continue;
            }
            checked += 1;
            let variants: Vec<Vec<f32>> = (0..count)
                .map(|v| load_cue_variant_stereo(cue, v))
                .collect();
            for i in 0..count {
                for j in (i + 1)..count {
                    let a = &variants[i];
                    let b = &variants[j];
                    let common = a.len().min(b.len());
                    let diff_sq: f32 = a[..common]
                        .iter()
                        .zip(&b[..common])
                        .map(|(x, y)| (x - y) * (x - y))
                        .sum();
                    #[allow(clippy::cast_precision_loss)]
                    let rms_diff = (diff_sq / common.max(1) as f32).sqrt();
                    assert!(
                        rms_diff > 0.005,
                        "{cue:?} variants {i} and {j} are nearly identical (rms_diff={rms_diff})"
                    );
                }
            }
        }
        assert!(checked >= 3, "expected multi-variant cues to be tested");
    }

    #[test]
    fn cue_mixer_picks_non_repeating_variants_for_multi_take_cues() {
        let mut mixer = CueMixer::new();
        let cue = SoundCue::DrawTimeLow;
        let count = cue.variant_count();
        assert!(count >= 2);
        let mut seen = vec![false; count];
        let mut prev: Option<usize> = None;
        for _ in 0..24 {
            let voice = mixer.next_voice(cue.into());
            assert!(voice.variant < count);
            assert!(
                (0.95..=1.05).contains(&voice.gain_scale),
                "unexpected gain_scale {}",
                voice.gain_scale
            );
            if let Some(p) = prev {
                assert_ne!(
                    voice.variant, p,
                    "consecutive triggers should not repeat the exact same variant"
                );
            }
            seen[voice.variant] = true;
            prev = Some(voice.variant);
        }
        assert!(
            seen.iter().all(|&s| s),
            "expected all {count} variants to be selected: {seen:?}"
        );
    }

    #[test]
    fn wav_decoder_supports_16bit_mono_and_resamples_to_48k_stereo() {
        // Construct a minimal 24 kHz 16-bit mono WAV (480 samples = 20 ms -> 960 stereo frames at 48 kHz).
        let sr: u32 = 24_000;
        let samples = 480_usize;
        let data_bytes = (samples * 2) as u32;
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1_u16.to_le_bytes()); // mono
        wav.extend_from_slice(&sr.to_le_bytes());
        wav.extend_from_slice(&(sr * 2).to_le_bytes());
        wav.extend_from_slice(&2_u16.to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..samples {
            #[allow(clippy::cast_precision_loss)]
            let s = (std::f32::consts::TAU * 440.0 * (i as f32) / (sr as f32)).sin();
            #[allow(clippy::cast_possible_truncation)]
            let v = (s * 16_000.0) as i16;
            wav.extend_from_slice(&v.to_le_bytes());
        }

        let decoded = codec::decode_wav_stereo(&wav).expect("decode synthetic WAV");
        assert_eq!(decoded.len() % 2, 0);
        let frames = decoded.len() / 2;
        assert!(
            (940..=980).contains(&frames),
            "expected ~960 resampled stereo frames, got {frames}"
        );
        let peak = decoded.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
        assert!(peak > 0.3 && peak < 0.7, "unexpected peak {peak}");
    }

    #[test]
    fn cue_mixer_plays_polyphonically_and_finishes() {
        let mut mixer = CueMixer::new();
        assert!(!mixer.is_active());
        mixer.trigger(SoundCue::JoinChannel);
        mixer.trigger(SoundCue::ChatSend);
        mixer.trigger(SoundCue::UiClick);
        assert!(mixer.is_active());

        let mut buf = vec![0.0_f32; 960 * 2];
        let mut energy = 0.0_f32;
        for _ in 0..90 {
            buf.fill(0.0);
            mixer.mix_into_stereo(&mut buf, 1.0);
            energy += buf.iter().map(|s| s * s).sum::<f32>();
        }
        assert!(energy > 0.5, "expected audible cue energy");
        assert!(!mixer.is_active(), "cues should finish within 1.8 s");
    }

    #[test]
    fn cue_mixer_mixes_pcm_clip_and_finishes() {
        let mut mixer = CueMixer::new();
        // 0.3 s 440 Hz mono tone; not a multiple of the mix frame size.
        let pcm: Arc<[f32]> = (0..14_500)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f32 / 48_000.0;
                0.5 * (std::f32::consts::TAU * 440.0 * t).sin()
            })
            .collect();
        mixer.trigger_pcm(Arc::clone(&pcm));
        mixer.play(CueSound::Pcm(Arc::from(Vec::new()))); // empty clips are ignored
        assert!(mixer.is_active());

        let mut buf = vec![0.0_f32; 480 * 2];
        let mut energy = 0.0_f32;
        let mut frames = 0;
        while mixer.is_active() {
            buf.fill(0.0);
            mixer.mix_into_stereo(&mut buf, 1.0);
            assert!(buf.iter().all(|s| s.is_finite()));
            assert!(buf.as_chunks::<2>().0.iter().all(|p| p[0] == p[1]));
            energy += buf.iter().map(|s| s * s).sum::<f32>();
            frames += 1;
            assert!(frames <= 31, "PCM clip should finish after ~30 frames");
        }
        assert_eq!(frames, 31);
        assert!(energy > 100.0, "expected audible PCM energy, got {energy}");
        assert_eq!(
            Arc::strong_count(&pcm),
            1,
            "finished voice releases the clip"
        );
    }
}
