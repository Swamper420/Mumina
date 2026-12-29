//! Native playback of chat video/audio attachments.
//!
//! Decoding goes through the FFmpeg libraries Mumina bundles (`mumina_video::MediaDecoder`), not
//! the WebView's media stack, so attachments play even when the OS lacks GStreamer/Media
//! Foundation codecs. Each player owns one dedicated OS decode thread (never a Tokio worker)
//! that:
//! - feeds audio to a separate RT-safe `cpal` output (`mumina_audio::MediaAudioOutput`), whose
//!   played-frame counter is the master clock (wall clock when there is no usable audio);
//! - keeps a short queue of converted pictures that the UI pulls one at a time, paced to the
//!   clock (`pull`), over the `mumvid://` binary protocol.

mod session;

use std::collections::HashMap;
use std::io::{Read, Seek};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mumina_audio::DeviceChoice;
use mumina_video::{DecodedPixelFormat, MediaDecoderConfig};
use serde::{Deserialize, Serialize};

use crate::ClientError;
use session::PlayerShared;

/// Players open at once; opening another closes the least recently used one.
pub const MAX_MEDIA_PLAYERS: usize = 4;

/// How to open one player.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaPlayerOptions {
    pub prefer_hardware: bool,
    pub max_width: u16,
    pub max_height: u16,
    pub format: DecodedPixelFormat,
    /// Play the audio track (false: video only, e.g. headless tests).
    pub audio: bool,
    pub output_device: Option<DeviceChoice>,
    pub audio_buffer_ms: u16,
    pub volume: f32,
    pub autoplay: bool,
}

impl Default for MediaPlayerOptions {
    fn default() -> Self {
        Self {
            prefer_hardware: true,
            max_width: 1280,
            max_height: 720,
            format: DecodedPixelFormat::I420,
            audio: true,
            output_device: None,
            audio_buffer_ms: 20,
            volume: 1.0,
            autoplay: true,
        }
    }
}

/// What was opened; returned to the UI once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaPlayerInfo {
    pub player_id: u32,
    pub duration_ms: Option<u64>,
    pub has_video: bool,
    pub has_audio: bool,
    pub width: u16,
    pub height: u16,
    pub hardware_decoder: Option<String>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    /// Output device the audio track plays on.
    pub audio_device: Option<String>,
    /// Why the audio track is silent (no device, device error), when it is.
    pub audio_error: Option<String>,
}

pub use mumina_session::watch_party::{MediaPlayerCommand, MediaPlayerStatus};

/// One converted picture handed to the UI.
#[derive(Debug, Clone)]
pub struct MediaFrame {
    pub counter: u64,
    pub pts_ms: u64,
    pub width: u16,
    pub height: u16,
    pub format: DecodedPixelFormat,
    pub surface: Option<mumina_video::GpuSurface>,
    pub data: Vec<u8>,
}

/// Result of `MediaPlayerHub::pull`.
#[derive(Debug, Clone)]
pub enum MediaFramePull {
    Frame(MediaFrame),
    /// Nothing due before the timeout.
    Empty,
    /// Unknown or closed player.
    Gone,
}

struct PlayerEntry {
    shared: Arc<PlayerShared>,
    opened_seq: u64,
}

/// Registry of open players, shared by the controller and the `mumvid://` handler.
#[derive(Default)]
pub struct MediaPlayerHub {
    players: Mutex<HashMap<u32, PlayerEntry>>,
    next_id: AtomicU32,
}

impl MediaPlayerHub {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Probe `bytes` and start a player thread. Blocking (probing parses the container): call it
    /// from `spawn_blocking`.
    pub fn open(
        &self,
        bytes: Vec<u8>,
        options: &MediaPlayerOptions,
    ) -> Result<MediaPlayerInfo, ClientError> {
        self.register_player(options, |player_id, config, opts| {
            session::spawn_bytes(player_id, bytes, config, opts)
        })
    }

    /// Probe a seekable `Read + Seek + Send` source of known `size` (such as a chunked remote
    /// stream or local file) and start a player thread without loading the whole file into memory.
    pub fn open_reader<R: Read + Seek + Send + 'static>(
        &self,
        reader: R,
        size: u64,
        cancel: Option<Arc<AtomicBool>>,
        options: &MediaPlayerOptions,
    ) -> Result<MediaPlayerInfo, ClientError> {
        self.register_player(options, |player_id, config, opts| {
            session::spawn_reader(player_id, reader, size, cancel, config, opts)
        })
    }

    fn register_player<F>(
        &self,
        options: &MediaPlayerOptions,
        spawner: F,
    ) -> Result<MediaPlayerInfo, ClientError>
    where
        F: FnOnce(
            u32,
            MediaDecoderConfig,
            &MediaPlayerOptions,
        ) -> Result<(Arc<PlayerShared>, MediaPlayerInfo), ClientError>,
    {
        let config = MediaDecoderConfig {
            max_width: options.max_width.clamp(16, 7680),
            max_height: options.max_height.clamp(16, 4320),
            format: options.format,
            prefer_hardware: options.prefer_hardware,
            allow_gpu: false,
            // Set by the session to the output device's rate once it is open.
            audio_rate: None,
        };
        let player_id = self.next_id.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let (shared, info) = spawner(player_id, config, options)?;
        let mut players = self.players.lock().map_err(|_| poisoned())?;
        players.retain(|_, entry| !entry.shared.is_closed());
        while players.len() >= MAX_MEDIA_PLAYERS {
            let oldest = players
                .iter()
                .min_by_key(|(_, e)| e.opened_seq)
                .map(|(id, _)| *id);
            match oldest.and_then(|id| players.remove(&id)) {
                Some(entry) => entry.shared.close(),
                None => break,
            }
        }
        players.insert(
            player_id,
            PlayerEntry {
                shared,
                opened_seq: u64::from(player_id),
            },
        );
        Ok(info)
    }

    fn get(&self, player_id: u32) -> Option<Arc<PlayerShared>> {
        let players = self.players.lock().ok()?;
        players.get(&player_id).map(|e| Arc::clone(&e.shared))
    }

    pub(crate) fn change_output(&self, device: Option<&DeviceChoice>, buffer_ms: u16) {
        if let Ok(players) = self.players.lock() {
            for entry in players.values() {
                entry.shared.change_output(device.cloned(), buffer_ms);
            }
        }
    }

    pub fn control(
        &self,
        player_id: u32,
        command: MediaPlayerCommand,
    ) -> Result<MediaPlayerStatus, ClientError> {
        let shared = self.get(player_id).ok_or_else(|| unknown(player_id))?;
        shared.command(command);
        Ok(shared.status())
    }

    pub fn status(&self, player_id: u32) -> Result<MediaPlayerStatus, ClientError> {
        let shared = self.get(player_id).ok_or_else(|| unknown(player_id))?;
        Ok(shared.status())
    }

    /// Wait up to `timeout` for the next due picture newer than `after`. Blocking.
    pub fn pull(&self, player_id: u32, after: u64, timeout: Duration) -> MediaFramePull {
        match self.get(player_id) {
            Some(shared) => shared.pull(after, timeout),
            None => MediaFramePull::Gone,
        }
    }

    pub fn set_target(&self, player_id: u32, target: mumina_video::DecodeTarget) {
        if let Some(player) = self.get(player_id) {
            player.set_target(target);
        }
    }

    pub fn close(&self, player_id: u32) {
        if let Ok(mut players) = self.players.lock()
            && let Some(entry) = players.remove(&player_id)
        {
            entry.shared.close();
        }
    }

    pub fn close_all(&self) {
        if let Ok(mut players) = self.players.lock() {
            for (_, entry) in players.drain() {
                entry.shared.close();
            }
        }
    }

    /// Number of live players (for diagnostics/tests).
    #[must_use]
    pub fn open_count(&self) -> usize {
        self.players
            .lock()
            .map(|p| p.values().filter(|e| !e.shared.is_closed()).count())
            .unwrap_or(0)
    }
}

impl Drop for MediaPlayerHub {
    fn drop(&mut self) {
        self.close_all();
    }
}

fn unknown(player_id: u32) -> ClientError {
    ClientError::MediaError(format!("media player {player_id} is closed"))
}

fn poisoned() -> ClientError {
    ClientError::MediaError("media player registry poisoned".into())
}

impl MediaFrame {
    /// Repaint the last picture after a GPU import or renderer fails, including
    /// while paused when the decoder won't supply another picture.
    pub fn rgba(&self) -> Result<std::borrow::Cow<'_, [u8]>, mumina_video::VideoError> {
        use std::borrow::Cow;
        if let Some(surface) = &self.surface {
            let mut pixels = Vec::new();
            surface.read_bgra(&mut pixels)?;
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            return Ok(Cow::Owned(pixels));
        }
        let (w, h) = (usize::from(self.width), usize::from(self.height));
        if self.data.len() != self.format.buffer_len(self.width, self.height)
            || w % 2 != 0
            || h % 2 != 0
            || w == 0
            || h == 0
        {
            return Err(mumina_video::VideoError::InvalidFrame(
                "invalid media frame".into(),
            ));
        }
        if self.format == DecodedPixelFormat::Rgba {
            return Ok(Cow::Borrowed(&self.data));
        }
        let (y, c) = self.data.split_at(w * h);
        let mut pixels = Vec::with_capacity(w * h * 4);
        let channel = |v: i32| u8::try_from(((v + 128) >> 8).clamp(0, 255)).unwrap_or_default();
        for (i, &sample) in y.iter().enumerate() {
            let j = (i / w / 2) * (w / 2) + (i % w / 2);
            let (u, v) = if self.format == DecodedPixelFormat::Nv12 {
                (c[2 * j], c[2 * j + 1])
            } else {
                (c[j], c[w * h / 4 + j])
            };
            let (u, v) = (i32::from(u) - 128, i32::from(v) - 128);
            let l = 298 * (i32::from(sample) - 16);
            pixels.extend_from_slice(&[
                channel(l + 459 * v),
                channel(l - 55 * u - 136 * v),
                channel(l + 541 * u),
                255,
            ]);
        }
        Ok(Cow::Owned(pixels))
    }
}

#[cfg(test)]
mod tests;
