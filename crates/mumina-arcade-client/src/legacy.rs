//! Cars and circuits that people saved on this device while Race was part of Mumina. Race finds
//! them the first time it runs here, and Mumina keeps the old files.

use std::fs;
use std::path::Path;

use crate::files::Saves;

/// Puts `garage.json` into `legacy/garage` and every file in `tracks/` into `legacy/track/<name>`,
/// as they are. `arcade` is the arcade's folder, next to which they were.
pub(crate) fn carry_over(arcade: &Path, game: &str, saves: &mut Saves) {
    let Some(settings) = arcade.parent().filter(|_| game == "race") else {
        return;
    };
    if let Ok(cars) = fs::read(settings.join("garage.json")) {
        saves.put("legacy/garage".into(), cars);
    }
    for file in fs::read_dir(settings.join("tracks"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = file.path();
        let name = path.file_stem().and_then(|name| name.to_str());
        if path.extension().is_some_and(|e| e == "json")
            && let (Some(name), Ok(track)) = (name, fs::read(&path))
        {
            // One that is too large to keep is skipped.
            saves.put(format!("legacy/track/{name}"), track);
        }
    }
}

#[cfg(test)]
mod tests {
    use mumina_arcade::abi::Reply;

    use crate::files::Files;

    use super::*;

    #[test]
    fn race_finds_what_was_saved_before_it_was_a_game_of_its_own() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("garage.json"), "[]").unwrap();
        fs::create_dir(dir.path().join("tracks")).unwrap();
        fs::write(dir.path().join("tracks/abc.json"), "{}").unwrap();
        let files = Files::new(dir.path().join("arcade"));
        assert_eq!(
            files.saves(None, "pong").keys("", None),
            Reply::Keys(Vec::new())
        );
        let mut saves = files.saves(None, "race");
        let found = vec!["legacy/garage".into(), "legacy/track/abc".into()];
        assert_eq!(saves.keys("", None), Reply::Keys(found.clone()));
        for key in &found {
            saves.delete(key);
        }
        // Only once.
        assert_eq!(
            files.saves(None, "race").keys("", None),
            Reply::Keys(Vec::new())
        );
        assert!(dir.path().join("tracks/abc.json").exists());
    }
}
