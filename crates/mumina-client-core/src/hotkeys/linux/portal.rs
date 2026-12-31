//! The compositor owns global shortcut bindings and asks for permission.
use super::*;
use ashpd::desktop::CreateSessionOptions;
use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use std::sync::LazyLock;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::{oneshot, watch};

/// ashpd keeps one D-Bus connection for the whole process, and its reader lives on the runtime that
/// opened it. This one stays, so that a new key or mode finds the connection still working.
static RUNTIME: LazyLock<Result<Runtime, String>> = LazyLock::new(|| {
    Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("mumina-portal")
        .enable_all()
        .build()
        .map_err(|e| e.to_string())
});

struct Portal {
    pressed: Arc<AtomicBool>,
    status: watch::Receiver<HotkeyBackendStatus>,
    _lifetime: oneshot::Sender<()>,
}

impl HotkeyBackend for Portal {
    fn status(&self) -> HotkeyBackendStatus {
        self.status.borrow().clone()
    }
    fn is_pressed(&self) -> bool {
        self.pressed.load(Ordering::Acquire)
    }
    fn set_keybind(&mut self, key: &str) -> Result<(), String> {
        *self = launch(key, Arc::new(AtomicBool::new(false)), false)?;
        Ok(())
    }
}

fn fallback(reason: String) -> HotkeyBackendStatus {
    HotkeyBackendStatus::FallbackWindowFocus { reason }
}

pub(super) fn start(key: &str, pressed: Arc<AtomicBool>) -> Box<dyn HotkeyBackend> {
    start_binding(key, pressed, false)
}

pub(super) fn start_action(key: &str, pressed: Arc<AtomicBool>) -> Box<dyn HotkeyBackend> {
    start_binding(key, pressed, true)
}

fn start_binding(key: &str, pressed: Arc<AtomicBool>, action: bool) -> Box<dyn HotkeyBackend> {
    match launch(key, pressed.clone(), action) {
        Ok(p) => Box::new(p),
        Err(e) => Box::new(ManualHotkeyBackend::new(key, pressed, fallback(e))),
    }
}

/// The key by its xkb name. Letters are lower case: an upper-case one would ask for Shift too.
fn trigger(key: &str) -> Option<String> {
    let name = match key {
        "Mouse4" | "Mouse5" => return None,
        "Space" => "space",
        "ControlLeft" => "Control_L",
        "ControlRight" => "Control_R",
        "AltLeft" => "Alt_L",
        "AltRight" => "Alt_R",
        "ShiftLeft" => "Shift_L",
        "ShiftRight" => "Shift_R",
        "Backquote" => "grave",
        "CapsLock" => "Caps_Lock",
        _ => match key.strip_prefix("Key") {
            Some(letter) => return Some(letter.to_ascii_lowercase()),
            None => key.strip_prefix("Digit").unwrap_or(key),
        },
    };
    Some(name.to_string())
}

#[test]
fn keys_are_named_the_way_xkb_does() {
    for (key, name) in [
        ("KeyV", Some("v")),
        ("Digit5", Some("5")),
        ("F12", Some("F12")),
        ("ControlLeft", Some("Control_L")),
        ("Mouse4", None),
    ] {
        assert_eq!(trigger(key).as_deref(), name);
    }
}

fn launch(key: &str, pressed: Arc<AtomicBool>, action: bool) -> Result<Portal, String> {
    let key = normalize_keybind(key).ok_or("Unsupported PTT shortcut")?;
    let (tx, status) = watch::channel(fallback("Waiting for desktop shortcut permission".into()));
    let (lifetime, stop) = oneshot::channel();
    let flag = pressed.clone();
    thread::Builder::new()
        .name("mumina-portal-ptt".into())
        .spawn(move || {
            let result = match &*RUNTIME {
                Ok(rt) => rt
                    .block_on(listen(&key, action, &flag, &tx, stop))
                    .map_err(|e| e.to_string()),
                Err(e) => Err(e.clone()),
            };
            flag.store(false, Ordering::Release);
            let reason = result
                .err()
                .unwrap_or_else(|| "Shortcut unavailable or permission withdrawn".into());
            tx.send_replace(fallback(reason));
        })
        .map_err(|e| e.to_string())?;
    Ok(Portal {
        pressed,
        status,
        _lifetime: lifetime,
    })
}

async fn listen(
    key: &str,
    action: bool,
    flag: &AtomicBool,
    tx: &watch::Sender<HotkeyBackendStatus>,
    mut stop: oneshot::Receiver<()>,
) -> Result<(), Box<dyn std::error::Error>> {
    let portal = GlobalShortcuts::new().await?;
    let session = portal
        .create_session(CreateSessionOptions::default())
        .await?;
    let run = async {
        // ashpd serializes a Session as its D-Bus object path.
        let path = serde_json::to_value(&session)?;
        let mut closed = session.receive_closed().await?;
        let mut down = portal.receive_activated().await?;
        let mut up = portal.receive_deactivated().await?;
        let mut changes = portal.receive_shortcuts_changed().await?;
        let action_id = format!("mumina-voice-{key}");
        let description = format!("Toggle Mumina voice actions bound to {key}");
        let (id, label) = if action {
            (action_id.as_str(), description.as_str())
        } else {
            ("mumina-ptt", "Hold to talk in Mumina")
        };
        let shortcut = NewShortcut::new(id, label).preferred_trigger(trigger(key).as_deref());
        let bound = portal
            .bind_shortcuts(&session, &[shortcut], None, BindShortcutsOptions::default())
            .await?
            .response()?;
        let update = |keys: &[ashpd::desktop::global_shortcuts::Shortcut]| {
            flag.store(false, Ordering::Release);
            let Some(binding) = keys
                .iter()
                .find(|k| k.id() == id && !k.trigger_description().is_empty())
            else {
                return false;
            };
            tx.send_replace(HotkeyBackendStatus::Active {
                backend: format!("Desktop portal · {}", binding.trigger_description()),
            });
            true
        };
        if !update(bound.shortcuts()) {
            return Ok(());
        }
        loop {
            tokio::select! {
                biased;
                _=closed.next()=>break,
                ev=down.next()=>{
                    let Some(ev)=ev else{break;};
                    if ev.shortcut_id()==id && path==ev.session_handle().as_str(){flag.store(true,Ordering::Release);}
                }
                ev=up.next()=>{
                    let Some(ev)=ev else{break;};
                    if ev.shortcut_id()==id && path==ev.session_handle().as_str(){flag.store(false,Ordering::Release);}
                }
                ev=changes.next()=>{
                    let Some(ev)=ev else{break;};
                    if path==ev.session_handle().as_str() && !update(ev.shortcuts()) {break;}
                }
            }
        }
        Ok(())
    };
    let result = tokio::select! { _=&mut stop=>Ok(()), r=run=>r };
    flag.store(false, Ordering::Release);
    let _ = session.close().await;
    result
}
