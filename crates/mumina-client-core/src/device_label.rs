//! What a device is called until its user names it: the operating system, e.g. "Windows 11",
//! "Arch Linux (KDE Plasma)" or "Android 16". Never the host name, because everyone on the
//! server can see the label.

use std::sync::OnceLock;

/// The label for this device. The system is asked once per run.
pub(crate) fn default_device_label() -> String {
    static LABEL: OnceLock<String> = OnceLock::new();
    LABEL.get_or_init(detect).clone()
}

#[cfg(target_os = "linux")]
fn detect() -> String {
    let release = std::fs::read_to_string("/etc/os-release")
        .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    linux_label(&release, &desktop)
}

#[cfg(target_os = "windows")]
fn detect() -> String {
    use std::os::windows::process::CommandExt;
    /// Don't flash a console window.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let answer = std::process::Command::new("cmd")
        .args(["/c", "ver"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default();
    windows_label(&answer)
}

#[cfg(target_os = "android")]
fn detect() -> String {
    let release = std::process::Command::new("/system/bin/getprop")
        .arg("ro.build.version.release")
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default();
    android_label(&release)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "android")))]
fn detect() -> String {
    "Computer".to_string()
}

/// Distribution and desktop environment, from `os-release` and `XDG_CURRENT_DESKTOP`.
#[cfg(any(test, target_os = "linux"))]
fn linux_label(os_release: &str, current_desktop: &str) -> String {
    let field = |key: &str| {
        os_release.lines().find_map(|line| {
            let value = line.strip_prefix(key)?.strip_prefix('=')?;
            let value = value.trim().trim_matches(['"', '\'']).trim();
            (!value.is_empty()).then_some(value)
        })
    };
    let mut label = field("NAME").unwrap_or("Linux").to_string();
    // Rolling distributions have no version.
    if let Some(version) = field("VERSION_ID") {
        label = format!("{label} {version}");
    }
    // Most specific last, e.g. "ubuntu:GNOME".
    let desktop = current_desktop.rsplit(':').find(|d| !d.trim().is_empty());
    match desktop.map(str::trim) {
        None => label,
        Some("KDE") => format!("{label} (KDE Plasma)"),
        Some("X-Cinnamon") => format!("{label} (Cinnamon)"),
        Some(other) => format!("{label} ({other})"),
    }
}

/// From the answer of `ver`: "Microsoft Windows [Version 10.0.22631.4460]". Windows 11 still
/// calls itself 10.0 and starts at build 22000.
#[cfg(any(test, target_os = "windows"))]
fn windows_label(ver: &str) -> String {
    let mut numbers = ver
        .split(|c: char| !c.is_ascii_digit())
        .filter(|n| !n.is_empty())
        .map(|n| n.parse::<u32>().unwrap_or(0));
    match (numbers.next(), numbers.next(), numbers.next()) {
        (Some(10), Some(0), Some(build)) if build >= 22_000 => "Windows 11",
        (Some(10), ..) => "Windows 10",
        _ => "Windows",
    }
    .to_string()
}

#[cfg(any(test, target_os = "android"))]
fn android_label(release: &str) -> String {
    format!("Android {}", release.trim()).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_names_the_distribution_and_desktop() {
        let arch = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n";
        assert_eq!(linux_label(arch, "KDE"), "Arch Linux (KDE Plasma)");
        assert_eq!(linux_label(arch, ""), "Arch Linux");
        let ubuntu = "PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\n";
        assert_eq!(linux_label(ubuntu, "ubuntu:GNOME"), "Ubuntu 24.04 (GNOME)");
        assert_eq!(
            linux_label("NAME='Linux Mint'\n", "X-Cinnamon"),
            "Linux Mint (Cinnamon)"
        );
        assert_eq!(linux_label("", "sway"), "Linux (sway)");
        assert_eq!(linux_label("NAME=\n", ":"), "Linux");
    }

    #[test]
    fn windows_is_told_apart_by_build() {
        let ver = |build| format!("\r\nMicrosoft Windows [Version 10.0.{build}]\r\n");
        assert_eq!(windows_label(&ver("22631.4460")), "Windows 11");
        assert_eq!(windows_label(&ver("22000.1")), "Windows 11");
        assert_eq!(windows_label(&ver("19045.5131")), "Windows 10");
        assert_eq!(
            windows_label("Microsoft Windows [Version 6.3.9600]"),
            "Windows"
        );
        assert_eq!(windows_label(""), "Windows");
    }

    #[test]
    fn android_names_its_version() {
        assert_eq!(android_label("16\n"), "Android 16");
        assert_eq!(android_label(""), "Android");
    }

    #[test]
    fn the_host_name_stays_private() {
        let label = default_device_label();
        assert!(!label.is_empty());
        if let Ok(host) = std::fs::read_to_string("/proc/sys/kernel/hostname") {
            assert_ne!(label, host.trim());
        }
    }
}
