//! What a game says about itself (`game.toml` in its source, CBOR in its `.mgame`).

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{ARCADE_API, OLDEST_ARCADE_API};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// The [`crate::ARCADE_API`] it was built for.
    pub api: u16,
    /// Names the game for good: its saved data belongs to it. Lowercase letters, digits and `-`.
    pub id: String,
    pub name: String,
    pub version: String,
    /// One line for the Arcade.
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub rooms: Rooms,
    /// Most players in one room, or in the whole world of a [`Rooms::World`] game.
    #[serde(default = "default_max_players")]
    pub max_players: u16,
    /// Playable without a keyboard. Phones hide the games that aren't.
    #[serde(default = "yes")]
    pub touch: bool,
    /// Prefers a wide screen: phones turn sideways for it.
    #[serde(default)]
    pub landscape: bool,
    /// Can't do without a graphics card.
    #[serde(default)]
    pub gpu: bool,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    /// Topics of other games it wants to hear about, as `game-id/topic`.
    #[serde(default)]
    pub listens: Vec<String>,
}

/// How players of a game come together.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rooms {
    /// Players open and join rooms in the Arcade. Each room is a game of its own.
    #[default]
    Rooms,
    /// Everyone is in the same game, which sorts out by itself who plays with whom.
    World,
}

/// What a game may only do after saying so. The Arcade shows these to players.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Permission {
    /// The server half runs all the time and hears who is online and in which channel.
    /// Only for [`Rooms::World`].
    Presence,
    /// Record a few seconds of the player's microphone, asking each time.
    Microphone,
    /// A later version's. Keeps older apps able to read the manifest.
    #[serde(other)]
    Unknown,
}

const fn default_max_players() -> u16 {
    8
}

const fn yes() -> bool {
    true
}

/// Why a game can't be used.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ManifestError {
    #[error("the game needs a newer Mumina (arcade version {0}, this one has {ARCADE_API})")]
    TooNew(u16),
    #[error("the game was made for an older Mumina (arcade version {0})")]
    TooOld(u16),
    #[error("\"{0}\" is not a valid game id: use up to 32 lowercase letters, digits and \"-\"")]
    BadId(String),
    #[error("{0} is missing, too long or has line breaks")]
    BadText(&'static str),
    #[error("max_players must be between 1 and 256")]
    BadPlayers,
    #[error("only a game with rooms = \"world\" can have the presence permission")]
    PresenceNeedsWorld,
    #[error("too many permissions or topics")]
    TooMuch,
}

fn is_windows_reserved(id: &str) -> bool {
    matches!(
        id,
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
}

/// Whether `id` can name a game. Such a name is safe as a file name too.
#[must_use]
pub fn is_valid_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && !id.starts_with('-')
        && !id.ends_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !is_windows_reserved(id)
}

impl Manifest {
    #[must_use]
    pub fn may(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }

    /// # Errors
    /// What is wrong with it.
    pub fn check(&self) -> Result<(), ManifestError> {
        if self.api > ARCADE_API {
            return Err(ManifestError::TooNew(self.api));
        }
        if self.api < OLDEST_ARCADE_API {
            return Err(ManifestError::TooOld(self.api));
        }
        if !is_valid_id(&self.id) {
            return Err(ManifestError::BadId(self.id.clone()));
        }
        let text = |what, text: &str, required: bool, max: usize| {
            let fits = text.chars().count() <= max && !text.chars().any(char::is_control);
            if fits && !(required && text.trim().is_empty()) {
                Ok(())
            } else {
                Err(ManifestError::BadText(what))
            }
        };
        text("name", &self.name, true, 40)?;
        text("version", &self.version, true, 24)?;
        text("summary", &self.summary, false, 160)?;
        text("author", &self.author, false, 60)?;
        if !(1..=256).contains(&self.max_players) {
            return Err(ManifestError::BadPlayers);
        }
        if self.may(Permission::Presence) && self.rooms != Rooms::World {
            return Err(ManifestError::PresenceNeedsWorld);
        }
        if self.permissions.len() > 16
            || self.listens.len() > 16
            || self.listens.iter().any(|topic| topic.len() > 80)
        {
            return Err(ManifestError::TooMuch);
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn manifest() -> Manifest {
        Manifest {
            api: ARCADE_API,
            id: "pong".into(),
            name: "Pong".into(),
            version: "1.0.0".into(),
            summary: String::new(),
            author: String::new(),
            rooms: Rooms::Rooms,
            max_players: 2,
            touch: true,
            landscape: false,
            gpu: false,
            permissions: Vec::new(),
            listens: Vec::new(),
        }
    }

    #[test]
    fn ids_are_safe_file_names() {
        for good in ["pong", "draw-guess", "2048"] {
            assert!(is_valid_id(good), "{good}");
        }
        for bad in [
            "",
            "..",
            "a/b",
            "Pong",
            "-a",
            "a-",
            "a b",
            "con",
            "nul",
            "com1",
            "lpt9",
            &"a".repeat(33),
        ] {
            assert!(!is_valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn a_manifest_says_what_is_wrong() {
        assert_eq!(manifest().check(), Ok(()));
        let with = |change: fn(&mut Manifest)| {
            let mut m = manifest();
            change(&mut m);
            m.check().unwrap_err()
        };
        assert_eq!(with(|m| m.api = 99), ManifestError::TooNew(99));
        assert_eq!(
            with(|m| m.name = " ".into()),
            ManifestError::BadText("name")
        );
        assert_eq!(with(|m| m.max_players = 0), ManifestError::BadPlayers);
        assert_eq!(
            with(|m| m.permissions = vec![Permission::Presence]),
            ManifestError::PresenceNeedsWorld
        );
    }

    #[test]
    fn unknown_permissions_and_fields_can_be_read() {
        #[derive(Serialize)]
        struct Later {
            api: u16,
            id: &'static str,
            name: &'static str,
            version: &'static str,
            permissions: [&'static str; 1],
            hologram: bool,
        }
        let bytes = crate::encode(&Later {
            api: 1,
            id: "pong",
            name: "Pong",
            version: "2",
            permissions: ["teleport"],
            hologram: true,
        });
        let read: Manifest = crate::decode(&bytes).unwrap();
        assert_eq!(read.permissions, [Permission::Unknown]);
        assert_eq!(read.max_players, 8);
    }
}
