//! Settings persistence, schema migrations, and atomic user-private file writes.

use std::fs;
use std::path::Path;

use mumina_protocol::MAX_DEVICE_LABEL_CHARS;
use serde::Deserialize;

use super::{ClientSettings, OpusFrameDurationMs, SETTINGS_SCHEMA_VERSION};
use crate::ClientError;
use crate::share::{Quality, Resolution};

impl ClientSettings {
    pub fn load_or_default(path: &Path) -> Result<Self, ClientError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)?;
        let mut settings: Self = toml::from_str(&raw)?;
        if settings.schema_version < 8 {
            settings.set_screen_share_quality(quality_before_v8(&raw));
        }
        // Protocol v10 prioritizes robustness: migrate untouched v5/v6 10 ms + tight jitter
        // defaults once to 20 ms frames and 35–240 ms adaptive jitter limits.
        if settings.schema_version < 7 {
            if settings.opus_frame_duration == OpusFrameDurationMs::Ms10 {
                settings.opus_frame_duration = OpusFrameDurationMs::Ms20;
            }
            if settings.jitter_min_ms == 20 && settings.jitter_max_ms == 160 {
                settings.jitter_min_ms = 40;
                settings.jitter_max_ms = 240;
            }
        }
        settings.schema_version = SETTINGS_SCHEMA_VERSION;
        settings.sanitize();
        Ok(settings)
    }

    pub fn save(&self, path: &Path) -> Result<(), ClientError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let rendered = toml::to_string_pretty(self)?;
        write_user_private(path, rendered.as_bytes())?;
        Ok(())
    }
}

/// The quality in a settings file from before schema 8, which had free sizes and frame rates (and
/// bitrates and codecs that no longer exist). Anything but a pair of today's table is dropped.
fn quality_before_v8(raw: &str) -> Quality {
    #[derive(Deserialize)]
    #[serde(default)]
    struct Old {
        screen_share_max_width: u16,
        screen_share_max_height: u16,
        screen_share_fps: u8,
    }
    impl Default for Old {
        fn default() -> Self {
            Self {
                screen_share_max_width: 1920,
                screen_share_max_height: 1080,
                screen_share_fps: 60,
            }
        }
    }
    let old: Old = toml::from_str(raw).unwrap_or_default();
    Resolution::from_size(old.screen_share_max_width, old.screen_share_max_height)
        .map(|resolution| Quality::new(resolution, old.screen_share_fps))
        .filter(|quality| quality.video_bps().is_some())
        .unwrap_or(Quality::new(Resolution::P1080, 60))
}

pub(super) fn clean_device_label(raw: &str) -> String {
    let label: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_DEVICE_LABEL_CHARS)
        .collect();
    label.trim().to_string()
}

/// The system's name, cut to what a label may hold.
pub(super) fn default_device_label() -> String {
    clean_device_label(&crate::device_label::default_device_label())
}

/// Publish a complete file in one rename. A failed autosave must leave the
/// previous settings intact.
pub(crate) fn write_user_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let (temp, mut file) = loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_extension(format!("{}.{}.tmp", std::process::id(), id));
        match options.open(&temp) {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let written = file.write_all(bytes);
    drop(file);
    let result = written.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
