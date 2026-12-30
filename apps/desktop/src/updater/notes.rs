//! Keep notes independent of the installer and the next online update check.
//! Only the running executable's version may select a summary.
use std::{fs, path::Path, rc::Rc};

use semver::Version;
use slint::ComponentHandle;

use super::{MainPresenter, UpdateState, current_version};

const BUNDLED: &str = include_str!(concat!(env!("OUT_DIR"), "/release-notes.md"));

pub(super) fn load(app: &Rc<MainPresenter>) {
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let dir = ctrl.config_dir().await;
            tokio::task::spawn_blocking(move || for_launch(&dir, &current_version(), BUNDLED)).await
        },
        |app, result| {
            if let Ok((text, open)) = result {
                let state = app.ui.global::<UpdateState>();
                state.set_notes(text.into());
                state.set_notes_open(open);
            }
        },
    );
}

fn file(dir: &Path, version: &Version) -> std::path::PathBuf {
    dir.join(format!("release-notes-{version}.txt"))
}

/// Called only after verifying the payload. A failed or declined installation
/// cannot display future notes on the next launch of the old executable.
pub(super) fn save(dir: &Path, version: &Version, notes: Option<&str>) {
    if let Some(notes) = notes.map(summary).filter(|s| !s.is_empty())
        && let Err(e) = fs::write(file(dir, version), notes)
    {
        tracing::warn!("Could not cache release notes: {e}");
    }
}

fn for_launch(dir: &Path, version: &Version, bundled: &str) -> (String, bool) {
    let marker = dir.join("last-version");
    let previous = fs::read_to_string(&marker)
        .ok()
        .and_then(|v| Version::parse(v.trim()).ok());
    let notes = fs::read_to_string(file(dir, version))
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| summary(bundled));
    // Older clients never wrote a version marker. Their existing settings
    // distinguish an upgrade from installing Mumina on a fresh profile.
    let upgraded = previous.as_ref().map_or_else(
        || !marker.exists() && dir.join("settings.toml").is_file(),
        |v| v < version,
    );
    if previous.is_none() || upgraded {
        if let Err(e) = fs::write(marker, version.to_string()) {
            tracing::warn!("Could not remember the running version: {e}");
        } else if let Some(old) = previous {
            let _ = fs::remove_file(file(dir, &old));
        }
    }
    let open = upgraded && !notes.is_empty();
    (notes, open)
}

/// Release notes are Markdown. Display a bounded plain-text excerpt, with
/// headings and lists intact and no executable markup or remote images.
fn summary(markdown: &str) -> String {
    let mut result = String::new();
    for line in markdown.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let heading = line.starts_with('#');
        let line = line
            .trim_start_matches('#')
            .trim()
            .replace("**", "")
            .replace('`', "");
        if line.is_empty() || line == "---" {
            continue;
        }
        if !result.is_empty() {
            result.push_str(if heading { "\n\n" } else { "\n" });
        }
        if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            result.push_str("• ");
            result.push_str(item);
        } else {
            result.push_str(&line);
        }
        if result.chars().count() > 1500 {
            result.truncate(result.char_indices().nth(1500).unwrap().0);
            result.push('…');
            break;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_release_only_once_even_after_rollback_or_cancelled_update() {
        let dir = std::env::temp_dir().join(format!("mumina-news-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let launch = |n| for_launch(&dir, &Version::new(1, n, 0), "Bundled");
        assert!(!launch(0).1);
        save(
            &dir,
            &Version::new(1, 2, 0),
            Some("## Voice\n- **New** `keys`"),
        );
        assert!(!launch(0).1);
        assert_eq!(launch(1), ("Bundled".into(), true));
        assert_eq!(launch(2), ("Voice\n• New keys".into(), true));
        assert!(!launch(2).1);
        assert!(!launch(0).1);
        assert!(!launch(2).1);
        assert!(!for_launch(&dir, &Version::new(2, 0, 0), "  ").1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn upgrading_a_profile_from_before_version_tracking() {
        let dir = std::env::temp_dir().join(format!("mumina-news-legacy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("settings.toml"), "schema_version = 8").unwrap();
        assert!(for_launch(&dir, &current_version(), "Changes").1);
        assert!(!for_launch(&dir, &current_version(), "Changes").1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn long_notes_are_bounded_on_character_boundaries() {
        let text = summary(&"🎧".repeat(2000));
        assert_eq!(text.chars().count(), 1501);
        assert!(text.ends_with('…'));
    }
}
