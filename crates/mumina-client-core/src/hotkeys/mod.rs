//! Cross-platform Push-to-Talk (PTT) hotkey abstraction.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::voice_shortcut;
#[cfg(target_os = "windows")]
mod windows;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::settings::LinuxHotkeyMode;

/// Explicit runtime availability of the active PTT hotkey backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HotkeyBackendStatus {
    Active { backend: String },
    FallbackWindowFocus { reason: String },
    Unavailable { reason: String },
}

/// Platform-agnostic Push-to-Talk hotkey listener contract.
pub trait HotkeyBackend: Send + Sync {
    fn status(&self) -> HotkeyBackendStatus;
    fn set_keybind(&mut self, key: &str) -> Result<(), String>;
    fn is_pressed(&self) -> bool;
}

/// Always-available fallback backend driven by UI window focus or headless tests.
pub struct ManualHotkeyBackend {
    keybind: String,
    pressed: Arc<AtomicBool>,
    status: HotkeyBackendStatus,
}

impl ManualHotkeyBackend {
    #[must_use]
    pub fn new(keybind: &str, pressed: Arc<AtomicBool>, status: HotkeyBackendStatus) -> Self {
        Self {
            keybind: normalize_keybind(keybind).unwrap_or_else(|| "ControlLeft".to_string()),
            pressed,
            status,
        }
    }
}

impl HotkeyBackend for ManualHotkeyBackend {
    fn status(&self) -> HotkeyBackendStatus {
        self.status.clone()
    }

    fn set_keybind(&mut self, key: &str) -> Result<(), String> {
        let normalized =
            normalize_keybind(key).ok_or_else(|| format!("unsupported PTT keybind: {key}"))?;
        self.keybind = normalized;
        self.pressed.store(false, Ordering::Relaxed);
        Ok(())
    }

    fn is_pressed(&self) -> bool {
        self.pressed.load(Ordering::Relaxed)
    }
}

/// Normalize UI/TOML keybind strings (`ControlLeft`, `Space`, `KeyV`, `F1`..`F12`, `Mouse4`, `Mouse5`).
#[must_use]
pub fn normalize_keybind(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let canonical = match lower.as_str() {
        "controlleft" | "lctrl" | "leftctrl" | "ctrl" => "ControlLeft",
        "controlright" | "rctrl" | "rightctrl" => "ControlRight",
        "altleft" | "lalt" | "leftalt" | "alt" => "AltLeft",
        "altright" | "ralt" | "rightalt" => "AltRight",
        "shiftleft" | "lshift" | "leftshift" | "shift" => "ShiftLeft",
        "shiftright" | "rshift" | "rightshift" => "ShiftRight",
        "space" | "spacebar" => "Space",
        "capslock" => "CapsLock",
        "backquote" | "grave" | "`" | "~" => "Backquote",
        "mouse4" | "xbutton1" => "Mouse4",
        "mouse5" | "xbutton2" => "Mouse5",
        _ => {
            if lower.len() == 4
                && lower.starts_with("key")
                && let Some(ch) = lower.chars().nth(3)
                && ch.is_ascii_alphabetic()
            {
                return Some(format!("Key{}", ch.to_ascii_uppercase()));
            }
            if lower.len() == 1
                && let Some(ch) = lower.chars().next()
            {
                if ch.is_ascii_alphabetic() {
                    return Some(format!("Key{}", ch.to_ascii_uppercase()));
                }
                if ch.is_ascii_digit() {
                    return Some(format!("Digit{ch}"));
                }
            }
            if lower.len() == 6
                && lower.starts_with("digit")
                && let Some(ch) = lower.chars().nth(5)
                && ch.is_ascii_digit()
            {
                return Some(format!("Digit{ch}"));
            }
            if let Some(num_str) = lower.strip_prefix('f')
                && let Ok(num) = num_str.parse::<u8>()
                && (1..=12).contains(&num)
            {
                return Some(format!("F{num}"));
            }
            return None;
        }
    };
    Some(canonical.to_string())
}

/// Construct the best available `HotkeyBackend` for the host OS and user settings.
#[must_use]
pub fn create_hotkey_backend(
    mode: LinuxHotkeyMode,
    keybind: &str,
    pressed_flag: Arc<AtomicBool>,
) -> Box<dyn HotkeyBackend> {
    #[cfg(target_os = "linux")]
    {
        linux::create_linux_backend(mode, keybind, pressed_flag)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = mode;
        windows::create_windows_backend(keybind, pressed_flag)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = mode;
        Box::new(ManualHotkeyBackend::new(
            keybind,
            pressed_flag,
            HotkeyBackendStatus::FallbackWindowFocus {
                reason: "Global hotkeys are only supported on Linux and Windows".to_string(),
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_common_keybinds() {
        assert_eq!(normalize_keybind("ctrl").as_deref(), Some("ControlLeft"));
        assert_eq!(normalize_keybind("v").as_deref(), Some("KeyV"));
        assert_eq!(normalize_keybind("KeyV").as_deref(), Some("KeyV"));
        assert_eq!(normalize_keybind("digit5").as_deref(), Some("Digit5"));
        assert_eq!(normalize_keybind("f12").as_deref(), Some("F12"));
        assert_eq!(normalize_keybind("mouse4").as_deref(), Some("Mouse4"));
        assert_eq!(normalize_keybind("xbutton2").as_deref(), Some("Mouse5"));
        assert!(normalize_keybind("unknown_key_xyz").is_none());
    }

    #[test]
    fn manual_backend_tracks_pressed_and_validates_keybind() {
        let flag = Arc::new(AtomicBool::new(false));
        let mut backend = ManualHotkeyBackend::new(
            "ControlLeft",
            Arc::clone(&flag),
            HotkeyBackendStatus::Active {
                backend: "manual".to_string(),
            },
        );
        assert!(!backend.is_pressed());
        flag.store(true, Ordering::Relaxed);
        assert!(backend.is_pressed());
        assert!(backend.set_keybind("Space").is_ok());
        assert!(!backend.is_pressed());
        assert!(backend.set_keybind("bad_key_name").is_err());
    }
}
