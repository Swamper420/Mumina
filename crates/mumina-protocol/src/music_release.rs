//! What kind of release an album in a music bot's library is, and when it came out.

use serde::{Deserialize, Serialize};

/// Most songs a release of unknown kind can have to pass for a single, and for an EP.
const MAX_SINGLE_TRACKS: u32 = 3;
const MAX_EP_TRACKS: u32 = 6;

/// How a release was published.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MusicReleaseKind {
    Album,
    Ep,
    Single,
}

impl MusicReleaseKind {
    /// What a release with this many songs most likely is.
    #[must_use]
    pub const fn guess(track_count: u32) -> Self {
        match track_count {
            // Nothing in it says nothing about it.
            0 => Self::Album,
            1..=MAX_SINGLE_TRACKS => Self::Single,
            _ if track_count <= MAX_EP_TRACKS => Self::Ep,
            _ => Self::Album,
        }
    }
}

/// What is known about a release. Peers that do not know this type leave it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MusicReleaseInfo {
    #[serde(default)]
    pub kind: Option<MusicReleaseKind>,
    /// Year it first came out.
    #[serde(default)]
    pub year: Option<u16>,
}

impl MusicReleaseInfo {
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.kind.is_some() && self.year.is_some()
    }

    /// The known kind, else a guess by the number of songs.
    #[must_use]
    pub fn kind_or_guess(&self, track_count: u32) -> MusicReleaseKind {
        self.kind
            .unwrap_or_else(|| MusicReleaseKind::guess(track_count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_kinds_are_guessed_by_length() {
        use MusicReleaseKind::{Album, Ep, Single};
        for (songs, kind) in [(1, Single), (3, Single), (4, Ep), (6, Ep), (7, Album)] {
            assert_eq!(MusicReleaseKind::guess(songs), kind, "{songs}");
        }
        let known = MusicReleaseInfo {
            kind: Some(Album),
            year: None,
        };
        assert_eq!(known.kind_or_guess(1), Album);
        assert_eq!(MusicReleaseInfo::default().kind_or_guess(1), Single);
    }
}
