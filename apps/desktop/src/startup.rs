//! The OS entry is the source of truth, so an external removal is respected.
use std::{io, rc::Rc};

use slint::ComponentHandle;

use crate::{SettingsState, app::MainPresenter};

pub fn install(app: &Rc<MainPresenter>) {
    let a = Rc::clone(app);
    app.ui
        .global::<SettingsState>()
        .on_change_startup(move |enabled| {
            if !a.ui.global::<SettingsState>().get_startup_busy() {
                sync(&a, Some(enabled));
            }
        });
    sync(app, None);
}

fn sync(app: &Rc<MainPresenter>, change: Option<bool>) {
    app.ui.global::<SettingsState>().set_startup_busy(true);
    app.spawn(
        async move {
            tokio::task::spawn_blocking(move || entry(change))
                .await
                .map_err(io::Error::other)?
        },
        |app, result| {
            let state = app.ui.global::<SettingsState>();
            state.set_startup_busy(false);
            match result {
                Ok(enabled) => state.set_launch_at_login(enabled),
                Err(e) => {
                    let message = format!("Could not access launch at login: {e}");
                    tracing::warn!("{message}");
                    if state.get_open() {
                        state.set_error(message.into());
                    }
                }
            }
        },
    );
}

#[cfg(target_os = "linux")]
fn entry(change: Option<bool>) -> io::Result<bool> {
    let dirs =
        directories::BaseDirs::new().ok_or_else(|| io::Error::other("No config directory"))?;
    let path = dirs.config_dir().join("autostart").join("mumina.desktop");
    let exe = std::env::var_os("APPIMAGE")
        .filter(|p| !p.is_empty())
        .map_or_else(std::env::current_exe, |p| Ok(p.into()))?;
    linux_entry(&path, &exe, change)
}

#[cfg(target_os = "linux")]
fn linux_entry(
    path: &std::path::Path,
    exe: &std::path::Path,
    change: Option<bool>,
) -> io::Result<bool> {
    use std::fs;
    match change {
        Some(true) => {
            let name = exe
                .to_str()
                .filter(|name| exe.is_absolute() && !name.chars().any(char::is_control))
                .ok_or_else(|| io::Error::other("Invalid application path"))?;
            // Exec quoting is interpreted after desktop-file string unescaping.
            let mut quoted = String::new();
            for c in name.chars() {
                match c {
                    '"' | '`' | '$' => quoted.push_str(r"\\"),
                    '\\' => quoted.push_str(r"\\\"),
                    '%' => quoted.push('%'),
                    _ => {}
                }
                quoted.push(c);
            }
            fs::create_dir_all(path.parent().unwrap())?;
            let text = format!(
                "[Desktop Entry]\nType=Application\nName=Mumina\nExec=\"{quoted}\"\nTerminal=false\n"
            );
            let temp = path.with_extension(format!("{}.tmp", std::process::id()));
            fs::write(&temp, text)?;
            fs::rename(temp, path)?;
            Ok(true)
        }
        Some(false) => match fs::remove_file(path) {
            Ok(()) => Ok(false),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        },
        None => match fs::read_to_string(path) {
            Ok(data) => Ok(data.lines().any(|l| l.starts_with("Exec="))
                && !data.lines().any(|l| {
                    matches!(l.trim(), "Hidden=true" | "X-GNOME-Autostart-enabled=false")
                })),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        },
    }
}

#[cfg(target_os = "windows")]
fn entry(change: Option<bool>) -> io::Result<bool> {
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE},
    };
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = if change == Some(true) {
        hkcu.create_subkey(RUN)?.0
    } else {
        let access = if change.is_some() {
            KEY_SET_VALUE
        } else {
            KEY_READ
        };
        match hkcu.open_subkey_with_flags(RUN, access) {
            Ok(key) => key,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        }
    };
    let result = match change {
        Some(true) => key
            .set_value(
                "Mumina",
                &format!("\"{}\"", std::env::current_exe()?.display()),
            )
            .map(|()| true),
        Some(false) => key.delete_value("Mumina").map(|()| false),
        None => key.get_raw_value("Mumina").map(|_| true),
    };
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        result => result,
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn login_entry_round_trip_and_exec_quoting() {
    use std::{fs, path::Path};
    let path = std::env::temp_dir().join(format!("mumina-login-{}.desktop", std::process::id()));
    let exe = Path::new("/Apps/50% $cash \"Mumina\".AppImage");
    assert!(linux_entry(&path, exe, Some(true)).unwrap());
    assert!(linux_entry(&path, exe, None).unwrap());
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains(r#"Exec="/Apps/50%% \\$cash \\"Mumina\\".AppImage""#)
    );
    assert!(!linux_entry(&path, exe, Some(false)).unwrap());
    assert!(!linux_entry(&path, exe, None).unwrap());
    assert!(linux_entry(&path, Path::new("/app\nExec=other"), Some(true)).is_err());
}
