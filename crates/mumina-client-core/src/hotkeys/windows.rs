//! Windows Push-to-Talk hotkey backend via Win32 `GetAsyncKeyState`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::hotkeys::{HotkeyBackend, HotkeyBackendStatus, ManualHotkeyBackend, normalize_keybind};

// Justification: Win32 `GetAsyncKeyState` is the minimal FFI primitive for polling
// global keyboard and Mouse4/Mouse5 PTT keys without adding external Win32 crates.
#[allow(unsafe_code)]
unsafe extern "system" {
    fn GetAsyncKeyState(v_key: i32) -> i16;
}

pub struct Win32HotkeyBackend {
    vk_code: Arc<AtomicI32>,
    pressed: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Win32HotkeyBackend {
    fn start(keybind: &str, pressed: Arc<AtomicBool>) -> Result<Self, String> {
        let canonical =
            normalize_keybind(keybind).ok_or_else(|| format!("unsupported keybind: {keybind}"))?;
        let vk = keybind_to_vk(&canonical)
            .ok_or_else(|| format!("unmapped Win32 VK code for {canonical}"))?;

        let vk_code = Arc::new(AtomicI32::new(vk));
        let stop = Arc::new(AtomicBool::new(false));
        let t_vk = Arc::clone(&vk_code);
        let t_pressed = Arc::clone(&pressed);
        let t_stop = Arc::clone(&stop);

        let thread = thread::Builder::new()
            .name("mumina-win32-ptt".to_string())
            .spawn(move || {
                while !t_stop.load(Ordering::Acquire) {
                    let vk = t_vk.load(Ordering::Relaxed);
                    // Justification: `GetAsyncKeyState` is thread-safe for polling global key state.
                    #[allow(unsafe_code)]
                    let state = unsafe { GetAsyncKeyState(vk) };
                    t_pressed.store((state as u16 & 0x8000) != 0, Ordering::Relaxed);
                    thread::sleep(Duration::from_millis(10));
                }
            })
            .map_err(|e| format!("failed to spawn Win32 hotkey thread: {e}"))?;

        Ok(Self {
            vk_code,
            pressed,
            stop,
            thread: Some(thread),
        })
    }
}

impl HotkeyBackend for Win32HotkeyBackend {
    fn status(&self) -> HotkeyBackendStatus {
        HotkeyBackendStatus::Active {
            backend: "Win32 GetAsyncKeyState".to_string(),
        }
    }

    fn set_keybind(&mut self, key: &str) -> Result<(), String> {
        let canonical =
            normalize_keybind(key).ok_or_else(|| format!("unsupported PTT keybind: {key}"))?;
        let vk = keybind_to_vk(&canonical)
            .ok_or_else(|| format!("unmapped Win32 VK code for {canonical}"))?;
        self.vk_code.store(vk, Ordering::Relaxed);
        self.pressed.store(false, Ordering::Relaxed);
        Ok(())
    }

    fn is_pressed(&self) -> bool {
        self.pressed.load(Ordering::Relaxed)
    }
}

impl Drop for Win32HotkeyBackend {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

pub fn create_windows_backend(
    keybind: &str,
    pressed_flag: Arc<AtomicBool>,
) -> Box<dyn HotkeyBackend> {
    match Win32HotkeyBackend::start(keybind, Arc::clone(&pressed_flag)) {
        Ok(b) => Box::new(b),
        Err(reason) => Box::new(ManualHotkeyBackend::new(
            keybind,
            pressed_flag,
            HotkeyBackendStatus::FallbackWindowFocus { reason },
        )),
    }
}

fn keybind_to_vk(canonical: &str) -> Option<i32> {
    let vk = match canonical {
        "ControlLeft" => 0xA2,
        "ControlRight" => 0xA3,
        "AltLeft" => 0xA4,
        "AltRight" => 0xA5,
        "ShiftLeft" => 0xA0,
        "ShiftRight" => 0xA1,
        "Space" => 0x20,
        "CapsLock" => 0x14,
        "Backquote" => 0xC0,
        "Mouse4" => 0x05,
        "Mouse5" => 0x06,
        other => {
            if let Some(ch) = other.strip_prefix("Key").and_then(|s| s.chars().next())
                && ch.is_ascii_uppercase()
            {
                return Some(i32::from(ch as u8));
            }
            if let Some(ch) = other.strip_prefix("Digit").and_then(|s| s.chars().next())
                && ch.is_ascii_digit()
            {
                return Some(i32::from(ch as u8));
            }
            if let Some(num) = other.strip_prefix('F').and_then(|s| s.parse::<i32>().ok())
                && (1..=12).contains(&num)
            {
                return Some(0x6F + num);
            }
            return None;
        }
    };
    Some(vk)
}
