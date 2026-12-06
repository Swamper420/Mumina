//! Linux Push-to-Talk hotkey backend via non-blocking `/dev/input/event*` (evdev)
//! with explicit fallback to window-focus PTT when permissions or portals are unavailable.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::hotkeys::{HotkeyBackend, HotkeyBackendStatus, ManualHotkeyBackend, normalize_keybind};
use crate::settings::LinuxHotkeyMode;

const EV_KEY: u16 = 0x01;
const O_NONBLOCK_LINUX: i32 = 0o4000;
const INPUT_EVENT_SIZE: usize = std::mem::size_of::<isize>() * 2 + 8;

pub struct EvdevHotkeyBackend {
    target_code: Arc<AtomicU16>,
    pressed: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    device_count: usize,
    thread: Option<JoinHandle<()>>,
}

impl EvdevHotkeyBackend {
    fn try_start(keybind: &str, pressed: Arc<AtomicBool>) -> Result<Self, String> {
        let canonical =
            normalize_keybind(keybind).ok_or_else(|| format!("unsupported keybind: {keybind}"))?;
        let code = keybind_to_linux_evdev(&canonical)
            .ok_or_else(|| format!("unmapped Linux keycode for {canonical}"))?;

        let files = open_readable_input_devices();
        if files.is_empty() {
            return Err(
                "No readable /dev/input/event* devices (add user to 'input' group for global Wayland/X11 PTT); using window-focus PTT."
                    .to_string(),
            );
        }

        let device_count = files.len();
        let target_code = Arc::new(AtomicU16::new(code));
        let stop = Arc::new(AtomicBool::new(false));

        let thread_code = Arc::clone(&target_code);
        let thread_pressed = Arc::clone(&pressed);
        let thread_stop = Arc::clone(&stop);

        let thread = thread::Builder::new()
            .name("mumina-evdev-ptt".to_string())
            .spawn(move || {
                run_evdev_loop(files, thread_code, thread_pressed, thread_stop);
            })
            .map_err(|e| format!("failed to spawn evdev thread: {e}"))?;

        Ok(Self {
            target_code,
            pressed,
            stop,
            device_count,
            thread: Some(thread),
        })
    }
}

impl HotkeyBackend for EvdevHotkeyBackend {
    fn status(&self) -> HotkeyBackendStatus {
        HotkeyBackendStatus::Active {
            backend: format!("Linux evdev ({} devices)", self.device_count),
        }
    }

    fn set_keybind(&mut self, key: &str) -> Result<(), String> {
        let canonical =
            normalize_keybind(key).ok_or_else(|| format!("unsupported PTT keybind: {key}"))?;
        let code = keybind_to_linux_evdev(&canonical)
            .ok_or_else(|| format!("unmapped Linux keycode for {canonical}"))?;
        self.target_code.store(code, Ordering::Relaxed);
        self.pressed.store(false, Ordering::Relaxed);
        Ok(())
    }

    fn is_pressed(&self) -> bool {
        self.pressed.load(Ordering::Relaxed)
    }
}

impl Drop for EvdevHotkeyBackend {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

pub fn create_linux_backend(
    mode: LinuxHotkeyMode,
    keybind: &str,
    pressed_flag: Arc<AtomicBool>,
) -> Box<dyn HotkeyBackend> {
    match mode {
        LinuxHotkeyMode::WaylandPortal => Box::new(ManualHotkeyBackend::new(
            keybind,
            pressed_flag,
            HotkeyBackendStatus::FallbackWindowFocus {
                reason: "xdg-desktop-portal GlobalShortcuts is not yet wired; select Evdev or use window-focus PTT."
                    .to_string(),
            },
        )),
        LinuxHotkeyMode::X11 => Box::new(ManualHotkeyBackend::new(
            keybind,
            pressed_flag,
            HotkeyBackendStatus::FallbackWindowFocus {
                reason: "X11 XInput2 backend is not enabled in this build; select Auto/Evdev or use window-focus PTT."
                    .to_string(),
            },
        )),
        LinuxHotkeyMode::Auto | LinuxHotkeyMode::Evdev => {
            match EvdevHotkeyBackend::try_start(keybind, Arc::clone(&pressed_flag)) {
                Ok(evdev) => Box::new(evdev),
                Err(reason) => Box::new(ManualHotkeyBackend::new(
                    keybind,
                    pressed_flag,
                    HotkeyBackendStatus::FallbackWindowFocus { reason },
                )),
            }
        }
    }
}

fn open_readable_input_devices() -> Vec<File> {
    let mut devices = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/input") else {
        return devices;
    };

    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.starts_with("event") {
            continue;
        }
        let cap_path = entry.path().join("device/capabilities/key");
        let Ok(caps) = fs::read_to_string(&cap_path) else {
            continue;
        };
        if caps.trim().chars().all(|c| c == '0' || c == ' ') {
            continue;
        }
        paths.push(PathBuf::from("/dev/input").join(name_str.as_ref()));
    }
    paths.sort();

    for path in paths {
        if let Ok(file) = OpenOptions::new()
            .read(true)
            .custom_flags(O_NONBLOCK_LINUX)
            .open(&path)
        {
            devices.push(file);
        }
    }
    devices
}

fn run_evdev_loop(
    mut files: Vec<File>,
    target_code: Arc<AtomicU16>,
    pressed: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) {
    let mut buf = [0u8; INPUT_EVENT_SIZE];
    let tail_offset = INPUT_EVENT_SIZE - 8;

    while !stop.load(Ordering::Acquire) {
        let mut any_read = false;
        let wanted = target_code.load(Ordering::Relaxed);

        for file in &mut files {
            loop {
                match file.read_exact(&mut buf) {
                    Ok(()) => {
                        any_read = true;
                        let ev_type = u16::from_ne_bytes([buf[tail_offset], buf[tail_offset + 1]]);
                        let ev_code =
                            u16::from_ne_bytes([buf[tail_offset + 2], buf[tail_offset + 3]]);
                        let ev_value = i32::from_ne_bytes([
                            buf[tail_offset + 4],
                            buf[tail_offset + 5],
                            buf[tail_offset + 6],
                            buf[tail_offset + 7],
                        ]);
                        if ev_type == EV_KEY && ev_code == wanted {
                            if ev_value == 1 {
                                pressed.store(true, Ordering::Relaxed);
                            } else if ev_value == 0 {
                                pressed.store(false, Ordering::Relaxed);
                            }
                        }
                    }
                    Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
                    Err(_) => break,
                }
            }
        }

        if !any_read {
            thread::sleep(Duration::from_millis(8));
        }
    }
}

fn keybind_to_linux_evdev(canonical: &str) -> Option<u16> {
    let code = match canonical {
        "ControlLeft" => 29,
        "ControlRight" => 97,
        "AltLeft" => 56,
        "AltRight" => 100,
        "ShiftLeft" => 42,
        "ShiftRight" => 54,
        "Space" => 57,
        "CapsLock" => 58,
        "Backquote" => 41,
        "Digit1" => 2,
        "Digit2" => 3,
        "Digit3" => 4,
        "Digit4" => 5,
        "Digit5" => 6,
        "Digit6" => 7,
        "Digit7" => 8,
        "Digit8" => 9,
        "Digit9" => 10,
        "Digit0" => 11,
        "KeyQ" => 16,
        "KeyW" => 17,
        "KeyE" => 18,
        "KeyR" => 19,
        "KeyT" => 20,
        "KeyY" => 21,
        "KeyU" => 22,
        "KeyI" => 23,
        "KeyO" => 24,
        "KeyP" => 25,
        "KeyA" => 30,
        "KeyS" => 31,
        "KeyD" => 32,
        "KeyF" => 33,
        "KeyG" => 34,
        "KeyH" => 35,
        "KeyJ" => 36,
        "KeyK" => 37,
        "KeyL" => 38,
        "KeyZ" => 44,
        "KeyX" => 45,
        "KeyC" => 46,
        "KeyV" => 47,
        "KeyB" => 48,
        "KeyN" => 49,
        "KeyM" => 50,
        "F1" => 59,
        "F2" => 60,
        "F3" => 61,
        "F4" => 62,
        "F5" => 63,
        "F6" => 64,
        "F7" => 65,
        "F8" => 66,
        "F9" => 67,
        "F10" => 68,
        "F11" => 87,
        "F12" => 88,
        "Mouse4" => 0x113,
        "Mouse5" => 0x114,
        _ => return None,
    };
    Some(code)
}
