//! Bulk queue edits: moving and removing several songs at once, clearing part of the queue, and
//! undoing the last removal.

use super::{Playlist, TrackEntry};

/// Songs the last removal took out, so it can be undone.
#[derive(Debug, Clone, Default)]
pub(super) struct Removed {
    /// Each song with the position it had, in queue order.
    songs: Vec<(usize, TrackEntry)>,
    /// The cursor before the removal, restored when the queue was emptied.
    current: Option<usize>,
}

/// Which songs [`Playlist::clear_scope`] drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClearScope {
    All,
    /// Before the current song.
    Played,
    /// After the current song.
    Upcoming,
}

impl Playlist {
    /// Move the songs `ids`, kept in queue order, in front of the song now at 0-based `before`
    /// (the queue length or more: to the end). The cursor stays on its song. Returns false when an
    /// id is not queued.
    pub fn move_block(&mut self, ids: &[u64], before: usize) -> bool {
        let Some(positions) = self.positions(ids) else {
            return false;
        };
        let before = before.min(self.items.len());
        let at = before - positions.iter().filter(|p| **p < before).count();
        // Already there: keep the revision, so nobody's view goes stale for nothing.
        if positions.iter().enumerate().all(|(n, p)| *p == at + n) {
            return true;
        }
        let playing = self.current_track().map(|t| t.entry_id);
        let block = self.split_off(&positions);
        self.items.splice(at..at, block);
        self.revision += 1;
        self.current = playing.and_then(|id| self.locate(id));
        true
    }

    /// Remove the songs `ids` as one undoable step. Returns whether the current song was among
    /// them (the cursor then points at the song that follows it), or `None` when an id is not
    /// queued.
    pub fn remove_block(&mut self, ids: &[u64]) -> Option<bool> {
        let positions = self.positions(ids)?;
        Some(self.take_out(&positions))
    }

    /// Drop the songs `scope` names as one undoable step; returns how many that was.
    pub fn clear_scope(&mut self, scope: ClearScope) -> usize {
        let len = self.items.len();
        let range = match (scope, self.current) {
            (ClearScope::All, _) | (ClearScope::Upcoming, None) => 0..len,
            (ClearScope::Played, current) => 0..current.unwrap_or(0).min(len),
            (ClearScope::Upcoming, Some(current)) => (current + 1).min(len)..len,
        };
        let positions: Vec<usize> = range.collect();
        self.take_out(&positions);
        if scope == ClearScope::All {
            self.current = None;
        }
        positions.len()
    }

    /// How many songs [`Self::undo_removal`] would bring back.
    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.removed.songs.len()
    }

    /// Put the last removed songs back where they were; returns how many.
    pub fn undo_removal(&mut self) -> usize {
        let Removed { songs, current } = std::mem::take(&mut self.removed);
        let count = songs.len();
        if count == 0 {
            return 0;
        }
        self.revision += 1;
        let playing = self.current_track().map(|t| t.entry_id);
        let was_empty = self.items.is_empty();
        let mut stayed = std::mem::take(&mut self.items).into_iter();
        for (at, song) in songs {
            let gap = at.saturating_sub(self.items.len());
            self.items.extend(stayed.by_ref().take(gap));
            self.items.push(song);
        }
        self.items.extend(stayed);
        self.current = if was_empty {
            current.filter(|c| *c < self.items.len())
        } else {
            playing.and_then(|id| self.locate(id))
        };
        count
    }

    /// 0-based positions of `ids`, sorted and without repeats; `None` when one is not queued.
    fn positions(&self, ids: &[u64]) -> Option<Vec<usize>> {
        let wanted: std::collections::HashSet<u64> = ids.iter().copied().collect();
        let found: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, t)| wanted.contains(&t.entry_id))
            .map(|(i, _)| i)
            .collect();
        (!found.is_empty() && found.len() == wanted.len()).then_some(found)
    }

    /// Take the songs at sorted `positions` out of the list, in order, in one pass.
    fn split_off(&mut self, positions: &[usize]) -> Vec<TrackEntry> {
        let mut wanted = positions.iter().copied().peekable();
        let mut taken = Vec::with_capacity(positions.len());
        let mut kept = Vec::with_capacity(self.items.len() - positions.len());
        for (i, song) in std::mem::take(&mut self.items).into_iter().enumerate() {
            if wanted.next_if_eq(&i).is_some() {
                taken.push(song);
            } else {
                kept.push(song);
            }
        }
        self.items = kept;
        taken
    }

    /// Remove the songs at sorted `positions`, remembering them for undo.
    pub(super) fn take_out(&mut self, positions: &[usize]) -> bool {
        if positions.is_empty() {
            return false;
        }
        self.revision += 1;
        let current = self.current;
        let songs = positions.iter().copied().zip(self.split_off(positions));
        let songs = songs.collect();
        self.removed = Removed { songs, current };
        let removed_current = current.is_some_and(|c| positions.contains(&c));
        self.current = current
            .map(|c| c - positions.iter().filter(|p| **p < c).count())
            .filter(|c| *c < self.items.len());
        removed_current
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{sample, titles};
    use super::*;

    fn queue(names: &[&str], current: usize) -> Playlist {
        let mut pl = Playlist::new();
        pl.extend(names.iter().map(|n| sample(n)).collect());
        pl.select_one_based(current + 1);
        pl
    }

    fn ids(pl: &Playlist, names: &[&str]) -> Vec<u64> {
        pl.items()
            .iter()
            .filter(|t| names.contains(&t.title.as_str()))
            .map(|t| t.entry_id)
            .collect()
    }

    fn now(pl: &Playlist) -> &str {
        pl.current_track().map_or("-", |t| t.title.as_str())
    }

    #[test]
    fn a_block_moves_in_queue_order_and_the_cursor_follows_its_song() {
        let mut pl = queue(&["A", "B", "C", "D", "E"], 2);
        // Scattered songs land together; `before` counts positions before the move.
        let picked = ids(&pl, &["A", "D"]);
        assert!(pl.move_block(&[picked[1], picked[0]], 5));
        assert_eq!(titles(&pl), ["B", "C", "E", "A", "D"]);
        assert_eq!(now(&pl), "C");
        // Up to the front, taking the current song along.
        let picked = ids(&pl, &["C", "A"]);
        assert!(pl.move_block(&picked, 0));
        assert_eq!(titles(&pl), ["C", "A", "B", "E", "D"]);
        assert_eq!(now(&pl), "C");
        // Into the gap inside or next to itself: nothing changes, not even the revision.
        let (picked, revision) = (ids(&pl, &["A", "B"]), pl.revision());
        for before in 1..=3 {
            assert!(pl.move_block(&picked, before));
        }
        assert_eq!(pl.revision(), revision);
        assert!(!pl.move_block(&[picked[0], 999], 0), "unknown song");
        assert!(!pl.move_block(&[], 0));
        assert_eq!(titles(&pl), ["C", "A", "B", "E", "D"]);
    }

    #[test]
    fn removals_undo_in_place() {
        let mut pl = queue(&["A", "B", "C", "D", "E"], 2);
        assert_eq!(pl.undo_len(), 0);
        assert_eq!(pl.remove_block(&ids(&pl, &["A", "D"])), Some(false));
        assert_eq!((titles(&pl), now(&pl)), (vec!["B", "C", "E"], "C"));
        assert_eq!(pl.undo_len(), 2);
        assert_eq!(pl.undo_removal(), 2);
        assert_eq!(titles(&pl), ["A", "B", "C", "D", "E"]);
        assert_eq!(now(&pl), "C");
        assert_eq!(pl.undo_removal(), 0, "only once");

        // Removing the current song moves on to the next one, and undo does not jump back.
        assert_eq!(pl.remove_block(&ids(&pl, &["C"])), Some(true));
        assert_eq!(now(&pl), "D");
        assert_eq!(pl.undo_removal(), 1);
        assert_eq!((titles(&pl)[2], now(&pl)), ("C", "D"));
        assert_eq!(pl.remove_block(&[12345]), None);
    }

    #[test]
    fn clearing_part_of_the_queue_keeps_the_current_song() {
        let mut pl = queue(&["A", "B", "C", "D"], 1);
        assert_eq!(pl.clear_scope(ClearScope::Upcoming), 2);
        assert_eq!((titles(&pl), now(&pl)), (vec!["A", "B"], "B"));
        assert_eq!(pl.clear_scope(ClearScope::Upcoming), 0);
        assert_eq!(pl.undo_len(), 2, "clearing nothing keeps the undo");
        assert_eq!(pl.clear_scope(ClearScope::Played), 1);
        assert_eq!((titles(&pl), now(&pl)), (vec!["B"], "B"));

        let mut pl = queue(&["A", "B", "C"], 1);
        assert_eq!(pl.clear_scope(ClearScope::All), 3);
        assert!(pl.is_empty() && pl.current_index().is_none());
        assert_eq!(pl.undo_removal(), 3);
        assert_eq!((titles(&pl), now(&pl)), (vec!["A", "B", "C"], "B"));
    }
}
