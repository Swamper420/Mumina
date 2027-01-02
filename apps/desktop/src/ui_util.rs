//! Shared desktop view-layer helpers: formatting, Slint model diffing, channel lookup,
//! OS file/folder opening and app directories.

use std::path::Path;
#[cfg(not(target_os = "android"))]
use std::process::{Command, Stdio};

use directories::ProjectDirs;
use mumina_client_core::ClientSnapshot;
use slint::{Model, ModelRc, SharedString, VecModel};

/// Human-readable file size (`B`, `KiB`, `MiB`, `GiB`).
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Format milliseconds as `m:ss` or `h:mm:ss`.
pub fn format_clock(ms: u64) -> String {
    let total = ms / 1000;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Diff `rows` into an existing `VecModel` in place so unchanged rows keep their Slint state.
pub fn sync_model<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    let cur = model.row_count();
    let new = rows.len();
    for (i, row) in rows.into_iter().enumerate() {
        if i < cur {
            if model.row_data(i).as_ref() != Some(&row) {
                model.set_row_data(i, row);
            }
        } else {
            model.push(row);
        }
    }
    while model.row_count() > new {
        model.remove(model.row_count() - 1);
    }
}

/// Update a Slint `ModelRc<T>` property in place when it already holds a `VecModel<T>`,
/// avoiding tearing down and recreating repeated items mid-hover or mid-click.
pub fn sync_model_prop<T: Clone + PartialEq + 'static>(
    current: ModelRc<T>,
    set: impl FnOnce(ModelRc<T>),
    rows: Vec<T>,
) {
    if let Some(vec) = current.as_any().downcast_ref::<VecModel<T>>() {
        sync_model(vec, rows);
    } else {
        set(ModelRc::new(VecModel::from(rows)));
    }
}

/// Build a `ModelRc<SharedString>` from any string iterator.
#[allow(dead_code)] // Shared utility for Slint string list models.
pub fn string_model<I, S>(items: I) -> ModelRc<SharedString>
where
    I: IntoIterator<Item = S>,
    S: Into<SharedString>,
{
    let rows: Vec<SharedString> = items.into_iter().map(Into::into).collect();
    ModelRc::new(VecModel::from(rows))
}

/// Look up a channel's display name from the latest `ClientSnapshot`.
#[allow(dead_code)] // Shared utility for channel name lookups.
pub fn channel_name(snap: &ClientSnapshot, id: u16) -> Option<String> {
    snap.channels
        .iter()
        .find(|c| c.id == id)
        .map(|c| c.name.clone())
}

/// Open a local file or directory in the OS file manager / default handler with stdio silenced.
#[cfg(target_os = "android")]
pub fn open_path_in_os(path: &Path) -> Result<(), String> {
    crate::android::open_path(path).map_err(|e| e.to_string())
}

/// Open a local file or directory in the OS file manager / default handler with stdio silenced.
#[cfg(not(target_os = "android"))]
pub fn open_path_in_os(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err("refusing to open a relative path".into());
    }
    #[cfg(target_os = "windows")]
    let status = Command::new("explorer")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    #[cfg(target_os = "macos")]
    let status = Command::new("open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    status.map(|_| ()).map_err(|e| e.to_string())
}

/// Standard OS app directories for Mumina.
pub fn app_project_dirs() -> Option<ProjectDirs> {
    ProjectDirs::from("org", "mumina", "Mumina")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_model_prop_preserves_vec_model_identity() {
        let mut current: ModelRc<i32> = ModelRc::default();
        let mut set_calls = 0;

        sync_model_prop(
            current.clone(),
            |m| {
                set_calls += 1;
                current = m;
            },
            vec![1, 2, 3],
        );
        assert_eq!(set_calls, 1);
        let initial = current.clone();

        sync_model_prop(
            current.clone(),
            |m| {
                set_calls += 1;
                current = m;
            },
            vec![1, 4],
        );
        assert_eq!(set_calls, 1);
        assert_eq!(current, initial);
        assert_eq!(current.row_count(), 2);
        assert_eq!(current.row_data(0), Some(1));
        assert_eq!(current.row_data(1), Some(4));
    }
}
