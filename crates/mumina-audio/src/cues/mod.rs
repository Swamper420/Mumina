//! Bundled homemade UI, voice, presence, and game sound cues.
//!
//! Each [`SoundCue`] embeds one or more 48 kHz stereo Ogg Opus clips (`assets/sounds/*.opus`)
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

macro_rules! embed_one {
    ($stem:literal) => {
        &[include_bytes!(concat!(
            "../../assets/sounds/",
            $stem,
            ".opus"
        ))]
    };
}

macro_rules! embed_two {
    ($stem:literal) => {
        &[
            include_bytes!(concat!("../../assets/sounds/", $stem, "_0.opus")),
            include_bytes!(concat!("../../assets/sounds/", $stem, "_1.opus")),
        ]
    };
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
}

impl SoundCue {
    pub const COUNT: usize = 36;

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
    ];

    /// File stem used for bundled assets and optional user overrides (`<stem>.opus` / `<stem>.wav`).
    #[must_use]
    pub const fn file_stem(self) -> &'static str {
        match self {
            Self::JoinChannel => "join_channel",
            Self::LeaveChannel => "leave_channel",
            Self::PeerJoined => "peer_joined",
            Self::PeerLeft => "peer_left",
            Self::Mute => "mute",
            Self::Unmute => "unmute",
            Self::Deafen => "deafen",
            Self::Undeafen => "undeafen",
            Self::DrawStart => "draw_start",
            Self::DrawTimeLow => "draw_time_low",
            Self::DrawEnd => "draw_end",
            Self::ChatSend => "chat_send",
            Self::UiClick => "ui_click",
            Self::UiPrimary => "ui_primary",
            Self::UiDanger => "ui_danger",
            Self::UiToggleOn => "ui_toggle_on",
            Self::UiToggleOff => "ui_toggle_off",
            Self::UiSelect => "ui_select",
            Self::UiBack => "ui_back",
            Self::AppStartup => "app_startup",
            Self::AppClose => "app_close",
            Self::Connect => "connect",
            Self::Disconnect => "disconnect",
            Self::PeerJoinedServer => "peer_joined_server",
            Self::BotJoinedChannel => "bot_joined_channel",
            Self::PeerJoinedKalle => "peer_joined_kalle",
            Self::PeerJoinedLinuxinvuosi2026 => "peer_joined_linuxinvuosi2026",
            Self::PeerJoinedTappi => "peer_joined_tappi",
            Self::PeerJoinedTomu => "peer_joined_tomu",
            Self::Fail => "fail",
            Self::SaveSettings => "save_settings",
            Self::ChatImageSend => "chat_image_send",
            Self::ScreenShareStart => "screen_share_start",
            Self::WatchPartyStart => "watch_party_start",
            Self::DrawGameStarted => "draw_game_started",
            Self::DrawTimeCritical => "draw_time_critical",
        }
    }

    /// Number of bundled acoustic takes available for this cue (1 or 2).
    #[must_use]
    pub const fn variant_count(self) -> usize {
        self.embedded_opus_variants().len()
    }

    const fn embedded_opus_variants(self) -> &'static [&'static [u8]] {
        match self {
            Self::JoinChannel => embed_one!("join_channel"),
            Self::LeaveChannel | Self::PeerLeft => embed_one!("leave_channel"),
            Self::PeerJoined => embed_one!("peer_joined"),
            Self::Mute | Self::Deafen => embed_one!("mute"),
            Self::Unmute | Self::Undeafen => embed_one!("unmute"),
            Self::DrawStart => embed_one!("draw_start"),
            Self::DrawTimeLow => embed_two!("draw_time_low"),
            Self::DrawEnd => embed_one!("draw_end"),
            Self::ChatSend
            | Self::UiClick
            | Self::UiPrimary
            | Self::UiToggleOn
            | Self::UiToggleOff
            | Self::UiSelect => embed_one!("ui_click"),
            Self::UiDanger | Self::Fail => embed_two!("fail"),
            Self::UiBack => embed_one!("ui_back"),
            Self::AppStartup => embed_one!("app_startup"),
            Self::AppClose => embed_one!("app_close"),
            Self::Connect => embed_one!("connect"),
            Self::Disconnect => embed_one!("disconnect"),
            Self::PeerJoinedServer => embed_one!("peer_joined_server"),
            Self::BotJoinedChannel => embed_one!("bot_joined_channel"),
            Self::PeerJoinedKalle => embed_one!("peer_joined_kalle"),
            Self::PeerJoinedLinuxinvuosi2026 => embed_one!("peer_joined_linuxinvuosi2026"),
            Self::PeerJoinedTappi => embed_one!("peer_joined_tappi"),
            Self::PeerJoinedTomu => embed_one!("peer_joined_tomu"),
            Self::SaveSettings => embed_one!("save_settings"),
            Self::ChatImageSend => embed_one!("chat_image_send"),
            Self::ScreenShareStart => embed_one!("screen_share_start"),
            Self::WatchPartyStart => embed_one!("watch_party_start"),
            Self::DrawGameStarted => embed_one!("draw_game_started"),
            Self::DrawTimeCritical => embed_two!("draw_time_critical"),
        }
    }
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

type ClipBank = Arc<[Vec<Vec<f32>>; SoundCue::COUNT]>;

fn shared_clip_bank() -> ClipBank {
    static BANK: OnceLock<ClipBank> = OnceLock::new();
    Arc::clone(BANK.get_or_init(|| {
        Arc::new(std::array::from_fn(|i| {
            let cue = SoundCue::ALL[i];
            (0..cue.variant_count())
                .map(|v| load_cue_variant_stereo(cue, v))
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
    let variants = cue.embedded_opus_variants();
    let v = variant % variants.len();
    if let Some(custom) = try_load_custom(cue, v) {
        return custom;
    }
    codec::decode_ogg_opus_stereo(variants[v])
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
pub fn load_cue_random_stereo(cue: SoundCue) -> Vec<f32> {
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

    shared_clip_bank()[idx][variant].clone()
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
    cue: SoundCue,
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
            rng_state: seed_rng(),
            last_variant: [u8::MAX; SoundCue::COUNT],
        }
    }

    fn next_voice(&mut self, cue: SoundCue) -> ActiveVoice {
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
            cue,
            variant,
            frame_pos: 0,
            gain_scale,
        }
    }

    /// Queue a cue for immediate stereo playback.
    /// If all 8 voices are busy, evicts the oldest slot.
    pub fn trigger(&mut self, cue: SoundCue) {
        let voice = self.next_voice(cue);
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

    /// Returns `true` if any cue is currently playing.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.iter().any(Option::is_some)
    }

    /// Mix all active stereo cues into an interleaved 48 kHz stereo buffer (`[L, R, L, R, ...]`).
    pub fn mix_into_stereo(&mut self, stereo: &mut [f32], gain: f32) {
        let base_gain = gain.clamp(0.0, 2.0);
        for slot in &mut self.active {
            let Some(voice) = slot else {
                continue;
            };
            let clip = &self.clips[voice.cue as usize][voice.variant];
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
            for variant in 0..cue.variant_count() {
                let stereo = load_cue_variant_stereo(cue, variant);
                assert_eq!(
                    stereo.len() % 2,
                    0,
                    "{cue:?}[{variant}] must have even stereo samples"
                );
                let frames = stereo.len() / 2;
                // Between 200 ms (9600 frames) and 4.0 s (192000 frames) at 48 kHz.
                assert!(
                    (9_600..=192_000).contains(&frames),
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
                    stereo[stereo.len() - 2].abs() < 0.01 && stereo[stereo.len() - 1].abs() < 0.01,
                    "{cue:?}[{variant}] end sample click"
                );
            }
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
            let voice = mixer.next_voice(cue);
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
}
