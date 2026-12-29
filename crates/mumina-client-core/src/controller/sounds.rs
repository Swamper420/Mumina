//! The user's own sounds: recording, importing, resetting and switching cues, and sound packs.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use mumina_audio::cues::custom_sound_files;
use mumina_audio::{CueSound, SOUND_GROUPS, SoundClip, SoundCue, SoundOrigin};
use mumina_video::{DecodedPixelFormat, MediaDecoder, MediaDecoderConfig, MediaItem};

use super::ClientController;
use super::cues::CueRouter;
use super::mic::MicTake;
use crate::ClientError;
use crate::chat::unique_destination_path;
use crate::settings::{MAX_SOUND_VOLUME_PCT, SoundPref, write_user_private};
use crate::sound_pack::{InstalledPack, PackFolder, SOUND_PACK_EXTENSION, SoundPack};

/// The longest recorded sound; recording stops there on its own.
pub const SOUND_MAX: Duration = Duration::from_secs(5);
/// The largest audio file that is imported. Ten seconds are kept of it at most.
const MAX_IMPORT_BYTES: u64 = 64 * 1024 * 1024;
/// Decoded this far beyond the longest sound, to see that something was cut (48 kHz stereo).
const MAX_IMPORT_SAMPLES: usize = 15 * 48_000 * 2;
/// Name of the pack that keeps the sounds a "replace" import takes away.
const SAVED_PACK_NAME: &str = "My earlier sounds";

/// One cue as the settings show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundView {
    pub cue: SoundCue,
    pub enabled: bool,
    pub volume_pct: u16,
    pub origin: SoundOrigin,
}

/// Everything about sounds the settings show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundsView {
    /// In the order of [`SOUND_GROUPS`].
    pub sounds: Vec<SoundView>,
    pub packs: Vec<InstalledPack>,
    pub active_pack: Option<String>,
}

/// What installing a pack did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSounds {
    /// The user's own sounds were moved into a new pack with this name.
    pub moved_to: Option<String>,
}

/// A custom sound being recorded. Dropping it cancels.
pub struct SoundRecording(MicTake);

impl SoundRecording {
    /// Live input level in dBFS (−100 before the microphone is open).
    #[must_use]
    pub fn level_db(&self) -> f32 {
        self.0.level_db()
    }

    /// Audio recorded so far; stops growing at [`SOUND_MAX`].
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }

    /// Why the microphone could not be opened, if it failed.
    #[must_use]
    pub fn error(&self) -> Option<String> {
        self.0.error()
    }

    /// Stop, cut off the silence and level the take. Not for the UI thread.
    pub fn finish(self) -> Result<SoundClip, ClientError> {
        let pcm = self.0.finish().map_err(ClientError::Sound)?;
        SoundClip::from_mono(&pcm).ok_or_else(|| {
            ClientError::Sound("Nothing was heard. Try again a little louder.".into())
        })
    }
}

impl ClientController {
    /// Every cue with its settings, and the installed packs.
    pub async fn sounds(&self) -> SoundsView {
        let (settings, dir) = self.sound_settings().await;
        let router = Arc::clone(&self.cue_router);
        blocking(move || {
            let cues = SOUND_GROUPS.iter().flat_map(|g| g.cues);
            Ok(SoundsView {
                sounds: cues
                    .map(|&cue| {
                        let pref = settings.sound_pref(cue);
                        SoundView {
                            cue,
                            enabled: pref.enabled,
                            volume_pct: pref.volume_pct,
                            origin: router.bank().origin(cue),
                        }
                    })
                    .collect(),
                packs: PackFolder::new(&dir).list(),
                active_pack: settings.sound_pack,
            })
        })
        .await
        .unwrap_or_else(|_| SoundsView {
            sounds: Vec::new(),
            packs: Vec::new(),
            active_pack: None,
        })
    }

    async fn sound_settings(&self) -> (crate::ClientSettings, PathBuf) {
        let guard = self.state.read().await;
        (
            guard.engine.settings().clone(),
            guard.engine.config_dir().join("sounds"),
        )
    }

    async fn edit_sound(
        &self,
        cue: SoundCue,
        edit: impl FnOnce(&mut SoundPref),
    ) -> Result<(), ClientError> {
        self.edit_settings(|s| {
            let mut pref = s.sound_pref(cue);
            edit(&mut pref);
            s.set_sound_pref(cue, pref);
        })
        .await
        .map(drop)
    }

    pub async fn set_sound_enabled(&self, cue: SoundCue, on: bool) -> Result<(), ClientError> {
        self.edit_sound(cue, |p| p.enabled = on).await
    }

    pub async fn set_sound_volume(&self, cue: SoundCue, pct: u16) -> Result<(), ClientError> {
        self.edit_sound(cue, |p| p.volume_pct = pct.min(MAX_SOUND_VOLUME_PCT))
            .await
    }

    /// Let the user hear `cue` as it is set, even when it is switched off. Never blocks.
    pub fn preview_sound(&self, cue: SoundCue) {
        self.cue_router.preview(cue);
    }

    /// Let the user hear a sound they haven't kept yet. Never blocks.
    pub fn preview_clip(&self, clip: &SoundClip) {
        self.cue_router
            .play_sound(CueSound::stereo(clip.pcm(), 1.0));
    }

    /// Start recording a sound (at most [`SOUND_MAX`]) from the configured input device.
    /// Returns at once. Nothing the microphone hears goes into a call meanwhile.
    pub fn record_sound(&self) -> Result<SoundRecording, ClientError> {
        self.record_mic(SOUND_MAX).map(SoundRecording)
    }

    /// Turn an audio file into a sound to preview and keep.
    pub async fn import_sound(&self, path: PathBuf) -> Result<SoundClip, ClientError> {
        blocking(move || import(&path)).await
    }

    /// Use `clip` for `cue` from now on.
    pub async fn set_custom_sound(
        &self,
        cue: SoundCue,
        clip: SoundClip,
    ) -> Result<(), ClientError> {
        let (_, dir) = self.sound_settings().await;
        let router = Arc::clone(&self.cue_router);
        blocking(move || {
            let encoded = clip.encode().map_err(|e| ClientError::Audio(e.into()))?;
            std::fs::create_dir_all(&dir)?;
            let path = dir.join(format!("{}.opus", cue.file_stem()));
            write_user_private(&path, &encoded)?;
            // Other files for this cue would be found first.
            let removed = remove_files(&dir, cue, Some(&path));
            router.bank().reload(cue);
            removed
        })
        .await
    }

    /// Put `cue` back to the bundled sound. Its switch and volume stay.
    pub async fn reset_sound(&self, cue: SoundCue) -> Result<(), ClientError> {
        let (_, dir) = self.sound_settings().await;
        let router = Arc::clone(&self.cue_router);
        blocking(move || {
            let removed = remove_files(&dir, cue, None);
            router.bank().reload(cue);
            removed
        })
        .await?;
        if self.cue_router.pack_has(cue) {
            self.edit_sound(cue, |p| p.bundled = true).await?;
        }
        Ok(())
    }

    /// Put every cue back to how Mumina came: no own sounds, no pack, everything at its normal
    /// volume. Installed packs are kept.
    pub async fn reset_all_sounds(&self) -> Result<(), ClientError> {
        let (_, dir) = self.sound_settings().await;
        let router = Arc::clone(&self.cue_router);
        blocking(move || remove_own(&dir, &router)).await?;
        self.edit_settings(|s| {
            s.sounds.clear();
            s.sound_pack = None;
        })
        .await?;
        self.cue_router.set_pack(Vec::new());
        Ok(())
    }

    /// Write every custom sound that is in use now into one file in the downloads folder.
    pub async fn export_sounds(
        &self,
        name: String,
        author: String,
    ) -> Result<PathBuf, ClientError> {
        let downloads = self.state.read().await.transfers.downloads_dir.clone();
        let router = Arc::clone(&self.cue_router);
        blocking(move || {
            let pack = pack_custom(&router, &name, &author)?;
            std::fs::create_dir_all(&downloads)?;
            let file = format!("{}.{SOUND_PACK_EXTENSION}", pack.name);
            let path = unique_destination_path(&downloads, &file);
            pack.save(&path)?;
            Ok(path)
        })
        .await
    }

    /// Read and check a pack file, to show what is in it before [`Self::install_sound_pack`].
    pub async fn open_sound_pack(&self, path: PathBuf) -> Result<SoundPack, ClientError> {
        blocking(move || SoundPack::open(&path)).await
    }

    /// Keep `pack` and play its sounds.
    ///
    /// The user's own sounds stay on top of it, or with `replace` move out of the way into a
    /// pack of their own.
    pub async fn install_sound_pack(
        &self,
        pack: SoundPack,
        replace: bool,
    ) -> Result<SavedSounds, ClientError> {
        let (_, dir) = self.sound_settings().await;
        let router = Arc::clone(&self.cue_router);
        let (id, saved) = blocking(move || {
            let folder = PackFolder::new(&dir);
            let id = folder.install(&pack)?;
            let mut moved_to = None;
            if replace {
                let own: Vec<_> = SoundCue::ALL
                    .into_iter()
                    .filter(|c| router.bank().origin(*c) == SoundOrigin::Own)
                    .collect();
                if !own.is_empty() {
                    let mut clips = Vec::new();
                    for cue in own {
                        clips.extend(
                            router
                                .bank()
                                .custom_clips(cue)
                                .map_err(|e| ClientError::Audio(e.into()))?,
                        );
                    }
                    folder.install(&SoundPack::build(SAVED_PACK_NAME, "", clips)?)?;
                    moved_to = Some(SAVED_PACK_NAME.to_string());
                }
                remove_own(&dir, &router)?;
            }
            Ok((id, SavedSounds { moved_to }))
        })
        .await?;
        self.select_sound_pack(Some(id)).await?;
        Ok(saved)
    }

    /// Play the sounds of this installed pack, or of none.
    pub async fn select_sound_pack(&self, id: Option<String>) -> Result<(), ClientError> {
        let (_, dir) = self.sound_settings().await;
        let wanted = id.clone();
        let clips = blocking(move || match wanted {
            None => Ok(Vec::new()),
            Some(id) => PackFolder::new(&dir)
                .load(&id)
                .map(|p| p.clips)
                .ok_or_else(|| ClientError::Sound("This sound pack is gone or broken.".into())),
        })
        .await?;
        self.edit_settings(|s| {
            s.sound_pack = id;
            // Sounds put back to normal were about the last pack.
            for pref in s.sounds.values_mut() {
                pref.bundled = false;
            }
        })
        .await?;
        self.cue_router.set_pack(clips);
        Ok(())
    }

    /// Delete an installed pack.
    pub async fn remove_sound_pack(&self, id: String) -> Result<(), ClientError> {
        let (settings, dir) = self.sound_settings().await;
        if settings.sound_pack.as_ref() == Some(&id) {
            self.select_sound_pack(None).await?;
        }
        blocking(move || PackFolder::new(&dir).remove(&id)).await
    }
}

fn pack_custom(router: &CueRouter, name: &str, author: &str) -> Result<SoundPack, ClientError> {
    let mut clips = Vec::new();
    for cue in SoundCue::ALL {
        clips.extend(
            router
                .bank()
                .custom_clips(cue)
                .map_err(|e| ClientError::Audio(e.into()))?,
        );
    }
    SoundPack::build(name, author, clips)
}

/// Delete the user's own files for `cue`, except `keep`.
fn remove_files(dir: &Path, cue: SoundCue, keep: Option<&Path>) -> Result<(), ClientError> {
    for take in 0..cue.variant_count() {
        for path in custom_sound_files(dir, cue, take) {
            if keep == Some(path.as_path()) {
                continue;
            }
            match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
    }
    Ok(())
}

fn remove_own(dir: &Path, router: &CueRouter) -> Result<(), ClientError> {
    let result = SoundCue::ALL
        .into_iter()
        .try_for_each(|cue| remove_files(dir, cue, None));
    router.bank().reload_all();
    result
}

fn import(path: &Path) -> Result<SoundClip, ClientError> {
    if std::fs::metadata(path)?.len() > MAX_IMPORT_BYTES {
        return Err(ClientError::Sound(
            "This file is too large. Pick one below 64 MB.".into(),
        ));
    }
    let bytes = std::fs::read(path)?;
    // WAV and Ogg Opus work everywhere; the rest needs the media libraries.
    let pcm = match SoundClip::decode_file(&bytes) {
        Ok(pcm) => pcm,
        Err(own) => decode_media(bytes).map_err(|e| {
            tracing::info!("could not import a sound: {own}; {e}");
            ClientError::Sound("Mumina can't read audio from this file.".into())
        })?,
    };
    SoundClip::from_stereo(pcm).ok_or_else(|| ClientError::Sound("This file is silent.".into()))
}

/// The first seconds of any audio or video file FFmpeg reads.
fn decode_media(bytes: Vec<u8>) -> Result<Vec<f32>, String> {
    let config = MediaDecoderConfig {
        prefer_hardware: false,
        allow_gpu: false,
        max_width: 16,
        max_height: 16,
        format: DecodedPixelFormat::I420,
        audio_rate: Some(mumina_audio::INTERNAL_SAMPLE_RATE_HZ),
    };
    let (mut decoder, info) = MediaDecoder::open(bytes, &config).map_err(|e| e.to_string())?;
    if !info.has_audio {
        return Err("no audio track".into());
    }
    let mut pcm = Vec::new();
    while pcm.len() < MAX_IMPORT_SAMPLES {
        match decoder.next_item().map_err(|e| e.to_string())? {
            MediaItem::Audio { samples, .. } => pcm.extend_from_slice(samples),
            MediaItem::Video { .. } => {}
            MediaItem::End => break,
        }
    }
    Ok(pcm)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ClientError> + Send + 'static,
) -> Result<T, ClientError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| ClientError::Sound(format!("Sound work stopped: {e}")))?
}

#[cfg(test)]
#[path = "sounds_tests.rs"]
mod tests;
