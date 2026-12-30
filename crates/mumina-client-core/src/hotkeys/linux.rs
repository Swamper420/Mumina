//! Linux Push-to-Talk hotkey backend via non-blocking `/dev/input/event*` (evdev)
//! with explicit fallback to window-focus PTT when permissions or portals are unavailable.

mod portal;
pub(crate) fn voice_shortcut(key: &str, flag: Arc<AtomicBool>) -> Box<dyn HotkeyBackend> {
    portal::start_action(key, flag)
}
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering};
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
    device_count: Arc<AtomicUsize>,
    thread: Option<JoinHandle<()>>,
}

impl EvdevHotkeyBackend {
    fn try_start(keybind: &str, pressed: Arc<AtomicBool>) -> Result<Self, String> {
        let canonical =
            normalize_keybind(keybind).ok_or_else(|| format!("unsupported keybind: {keybind}"))?;
        let code = keybind_to_linux_evdev(&canonical)
            .ok_or_else(|| format!("unmapped Linux keycode for {canonical}"))?;

        let files = open_readable_input_devices(&[]);
        if files.is_empty() {
            return Err(
                "No readable /dev/input/event* devices (add user to 'input' group for global Wayland/X11 PTT); using window-focus PTT."
                    .to_string(),
            );
        }

        let device_count = Arc::new(AtomicUsize::new(files.len()));
        let count = device_count.clone();
        let target_code = Arc::new(AtomicU16::new(code));
        let stop = Arc::new(AtomicBool::new(false));

        let thread_code = Arc::clone(&target_code);
        let thread_pressed = Arc::clone(&pressed);
        let thread_stop = Arc::clone(&stop);

        let thread = thread::Builder::new()
            .name("mumina-evdev-ptt".to_string())
            .spawn(move || {
                run_evdev_loop(files, thread_code, thread_pressed, thread_stop, count);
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
        let n = self.device_count.load(Ordering::Acquire);
        if n == 0 {
            return HotkeyBackendStatus::FallbackWindowFocus {
                reason: "Input disconnected. Waiting for a replacement.".into(),
            };
        }
        HotkeyBackendStatus::Active {
            backend: format!("Linux evdev ({n} devices)"),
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
        LinuxHotkeyMode::WaylandPortal => portal::start(keybind, pressed_flag),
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

fn open_readable_input_devices(existing: &[Input]) -> Vec<Input> {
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
        if existing.iter().any(|i| i.path == path) {
            continue;
        }
        if let Ok(file) = OpenOptions::new()
            .read(true)
            .custom_flags(O_NONBLOCK_LINUX)
            .open(&path)
        {
            devices.push(Input {
                file,
                held: false,
                syncing: false,
                path,
            });
        }
    }
    devices
}

struct Input {
    path: PathBuf,
    file: File,
    held: bool,
    syncing: bool,
}

fn edge(held: &mut bool, syncing: &mut bool, wanted: u16, kind: u16, code: u16, value: i32) {
    if kind == 0 && code == 3 {
        // SYN_DROPPED. Ignore stale keys through SYN_REPORT.
        *held = false;
        *syncing = true;
    } else if kind == 0 && code == 0 {
        *syncing = false;
    } else if !*syncing && kind == EV_KEY && code == wanted && matches!(value, 0 | 1) {
        *held = value == 1;
    }
}

fn drain(input: &mut Input, previous: u16, wanted: u16) -> bool {
    let mut buf = [0u8; INPUT_EVENT_SIZE];
    let tail = INPUT_EVENT_SIZE - 8;

    if previous != wanted {
        input.held = false;
    }
    for _ in 0..256 {
        match input.file.read_exact(&mut buf) {
            Ok(()) => edge(
                &mut input.held,
                &mut input.syncing,
                wanted,
                u16::from_ne_bytes([buf[tail], buf[tail + 1]]),
                u16::from_ne_bytes([buf[tail + 2], buf[tail + 3]]),
                i32::from_ne_bytes([buf[tail + 4], buf[tail + 5], buf[tail + 6], buf[tail + 7]]),
            ),
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
            Err(_) => {
                return false;
            }
        }
    }
    true
}

#[test]
fn disconnected_keyboard_releases_only_its_own_press() {
    use std::{
        io::Write,
        os::{fd::OwnedFd, unix::net::UnixStream},
    };
    let keyboard = || {
        let (reader, mut writer) = UnixStream::pair().unwrap();
        reader.set_nonblocking(true).unwrap();
        let mut event = [0u8; INPUT_EVENT_SIZE];
        let tail = INPUT_EVENT_SIZE - 8;
        event[tail..tail + 2].copy_from_slice(&EV_KEY.to_ne_bytes());
        event[tail + 2..tail + 4].copy_from_slice(&29u16.to_ne_bytes());
        event[tail + 4..].copy_from_slice(&1i32.to_ne_bytes());
        writer.write_all(&event).unwrap();
        (
            Input {
                file: File::from(OwnedFd::from(reader)),
                path: PathBuf::new(),
                held: false,
                syncing: false,
            },
            writer,
        )
    };
    let (a, wa) = keyboard();
    let (b, wb) = keyboard();
    let mut inputs = vec![a, b];
    for writer in [wa, wb] {
        inputs.retain_mut(|i| drain(i, 29, 29));
        assert!(inputs.iter().all(|i| i.held));
        drop(writer);
        inputs.retain_mut(|i| drain(i, 29, 29));
        assert_eq!(inputs.iter().any(|i| i.held), inputs.len() == 1);
    }
    assert!(inputs.is_empty());
}

fn run_evdev_loop(
    mut files: Vec<Input>,
    target_code: Arc<AtomicU16>,
    pressed: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    count: Arc<AtomicUsize>,
) {
    let mut previous = 0;
    let mut rediscover = None;
    let mut retry = 1;
    while !stop.load(Ordering::Acquire) {
        let wanted = target_code.load(Ordering::Relaxed);
        files.retain_mut(|input| {
            if drain(input, previous, wanted) {
                true
            } else {
                retry = 1;
                rediscover = Some(std::time::Instant::now());
                false
            }
        });
        previous = wanted;
        pressed.store(files.iter().any(|i| i.held), Ordering::Release);
        if rediscover.is_some_and(|at| std::time::Instant::now() >= at) {
            files.extend(open_readable_input_devices(&files));
            count.store(files.len(), Ordering::Release);
            rediscover = Some(std::time::Instant::now() + Duration::from_secs(retry));
            retry = (retry * 2).min(if files.is_empty() { 3 } else { 15 });
        }
        thread::sleep(Duration::from_millis(8));
    }
    pressed.store(false, Ordering::Release);
}

#[test]
fn lost_key_events_release_and_require_a_fresh_press() {
    let (mut held, mut syncing) = (true, false);
    for (kind, code, value) in [(0, 3, 0), (1, 29, 1), (0, 0, 0), (1, 29, 2)] {
        edge(&mut held, &mut syncing, 29, kind, code, value);
        assert!(!held);
    }
    edge(&mut held, &mut syncing, 29, 1, 29, 1);
    assert!(held);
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
