//! Installing a verified update: swap the AppImage (Linux), swap the program or run the NSIS
//! installer (Windows), or hand the APK to the system installer (Android).

use std::path::{Path, PathBuf};

use mumina_update::client::{Patched, Place, Prepared};

/// Where the update goes on this platform.
#[derive(Debug, Clone)]
pub enum Target {
    /// Replace the running AppImage in place.
    AppImage(PathBuf),
    /// Swap the running program, or run the NSIS installer from a temporary folder.
    Windows { program: PathBuf, dir: PathBuf },
    /// Hand the APK (in the app cache) to the Android package installer.
    Apk {
        installed: Option<PathBuf>,
        dir: PathBuf,
    },
}

impl Target {
    pub fn find() -> Result<Self, String> {
        if cfg!(any(target_os = "android", target_os = "windows")) {
            let dir = std::env::temp_dir().join("mumina-update");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            if cfg!(target_os = "android") {
                let installed = installed_apk();
                return Ok(Self::Apk { installed, dir });
            }
            let program = std::env::current_exe().map_err(|e| e.to_string())?;
            return Ok(Self::Windows { program, dir });
        }
        match std::env::var_os("APPIMAGE") {
            Some(p) if !p.is_empty() => Ok(Self::AppImage(PathBuf::from(p))),
            _ => Err(
                "Automatic updates are only available for the AppImage build. Install the new version from GitHub Releases."
                    .into(),
            ),
        }
    }

    pub fn place(&self) -> Place {
        match self {
            // Same folder, so the final rename is atomic. Hidden while it is incomplete.
            Self::AppImage(current) => Place {
                installed: Some(current.clone()),
                downloads: current.parent().unwrap_or(Path::new(".")).to_owned(),
                prefix: ".",
                patched: Patched::Asset,
            },
            Self::Windows { program, dir } => Place {
                installed: Some(program.clone()),
                downloads: dir.clone(),
                prefix: "",
                patched: Patched::Program(program.with_extension("exe.new")),
            },
            Self::Apk { installed, dir } => Place {
                installed: installed.clone(),
                downloads: dir.clone(),
                prefix: "",
                patched: Patched::Asset,
            },
        }
    }
}

#[cfg(target_os = "android")]
use crate::android::installed_apk;

#[cfg(not(target_os = "android"))]
fn installed_apk() -> Option<PathBuf> {
    None
}

/// Install the verified update and start the new version.
pub fn apply(update: &Prepared, target: &Target, version: &str) -> Result<(), String> {
    match (target, update) {
        (Target::AppImage(current), Prepared::Asset(file)) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| e.to_string())?;
            }
            std::fs::rename(file, current)
                .map_err(|e| format!("cannot replace the AppImage: {e}"))?;
            start(current).map_err(|e| format!("cannot restart Mumina: {e}"))
        }
        (Target::Windows { program, .. }, Prepared::Program(new)) => {
            mumina_update::client::swap_program(new, program, start)
                .map_err(|e| format!("cannot replace {}: {e}", program.display()))?;
            set_installed_version(program, version);
            Ok(())
        }
        (Target::Windows { .. }, Prepared::Asset(installer)) => {
            // `/UPDATE` makes the installer start Mumina again when it finishes.
            std::process::Command::new(installer)
                .args(["/S", "/UPDATE"])
                .spawn()
                .map(drop)
                .map_err(|e| format!("cannot start the installer: {e}"))
        }
        (Target::Apk { .. }, Prepared::Asset(_apk)) => {
            #[cfg(target_os = "android")]
            crate::android::install_apk(_apk)
                .map_err(|e| format!("cannot open the installer: {e}"))?;
            Ok(())
        }
        (Target::AppImage(_) | Target::Apk { .. }, Prepared::Program(_)) => {
            Err("this platform installs whole packages".into())
        }
    }
}

fn start(program: &Path) -> std::io::Result<()> {
    std::process::Command::new(program).spawn().map(drop)
}

/// Delete the program that this one has replaced, once it has exited (Windows).
pub fn clean_up() {
    if !cfg!(target_os = "windows") {
        return;
    }
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    std::thread::spawn(move || {
        for _ in 0..60 {
            if mumina_update::client::remove_retired(&program) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

/// Show the new version under "Installed apps". Only the NSIS installer writes it otherwise.
#[cfg(target_os = "windows")]
fn set_installed_version(program: &Path, version: &str) {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    use windows::core::w;

    // A copy that was not installed has no entry of its own.
    if !program.with_file_name("uninstall.exe").exists() {
        return;
    }
    let value: Vec<u16> = version.encode_utf16().chain([0]).collect();
    // A version is a few bytes long.
    let bytes = (value.len() * 2) as u32;
    // SAFETY: the key and value names are static UTF-16 literals, and `value` holds `bytes` bytes
    // of NUL-terminated UTF-16.
    #[allow(unsafe_code)]
    let result = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Mumina"),
            w!("DisplayVersion"),
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            bytes,
        )
    };
    if result.is_err() {
        tracing::warn!("cannot update the installed version: {result:?}");
    }
}

#[cfg(not(target_os = "windows"))]
fn set_installed_version(_: &Path, _: &str) {}
