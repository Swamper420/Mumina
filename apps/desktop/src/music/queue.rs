//! The bot's queue as this client knows it: every entry id in order, and the details of the
//! songs read so far. Rows exist for all of it, so the list has its full length (and the current
//! song its place) before the details arrive. Pure, unit-tested.

use std::collections::{HashMap, HashSet};

use mumina_protocol::{MAX_PANEL_PAGE, MusicPanel, MusicRequest, MusicTrack};

use super::rows;
use crate::MusicRow;

const PAGE: usize = MAX_PANEL_PAGE as usize;

#[derive(Debug, Default)]
pub struct QueueTracks {
    /// Entry ids in the order shown.
    ids: Vec<u64>,
    revision: u64,
    current: Option<u64>,
    tracks: HashMap<u64, MusicTrack>,
    /// Read for an older revision: shown, and read again once on screen.
    stale: HashSet<u64>,
    /// A page is on its way.
    loading: bool,
    /// The last page request failed: wait for a change before asking again.
    failed: bool,
    /// `ids` shows a move the bot has not confirmed.
    moved: bool,
    /// The rows differ from the last ones handed out.
    changed: bool,
}

/// An entry's row id in the UI.
#[must_use]
pub const fn row_id(entry_id: u64) -> i32 {
    (entry_id & 0x7fff_ffff) as i32
}

impl QueueTracks {
    /// Take over a published panel.
    pub fn apply(&mut self, panel: &MusicPanel) {
        if self.revision != panel.queue_revision || self.ids.len() != panel.queue_ids.len() {
            self.moved = false;
            self.changed = true;
            self.revision = panel.queue_revision;
            self.loading = false;
            self.failed = false;
            let live: HashSet<u64> = panel.queue_ids.iter().copied().collect();
            self.tracks.retain(|id, _| live.contains(id));
            self.stale = self.tracks.keys().copied().collect();
        }
        // Until its new order arrives, a dropped song stays where it was dropped.
        if !self.moved && self.ids != panel.queue_ids {
            self.ids.clone_from(&panel.queue_ids);
            self.changed = true;
        }
        self.current = panel
            .current_index
            .and_then(|i| panel.queue_ids.get(usize::try_from(i).ok()?).copied());
        for (id, track) in panel.queue_ids.iter().zip(&panel.queue) {
            self.stale.remove(id);
            if self.tracks.get(id) != Some(track) {
                self.tracks.insert(*id, track.clone());
                self.changed = true;
            }
        }
        if let (Some(id), Some(track)) = (self.current, &panel.current) {
            self.tracks.entry(id).or_insert_with(|| {
                self.changed = true;
                track.clone()
            });
        }
    }

    /// Whether `rows` gives something new since the last time this was asked.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Place of the current song.
    #[must_use]
    pub fn current_index(&self) -> Option<usize> {
        let current = self.current?;
        self.ids.iter().position(|id| *id == current)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn entry(&self, row: i32) -> Option<u64> {
        self.ids.iter().copied().find(|id| row_id(*id) == row)
    }

    /// The queued entries among `rows`, in queue order.
    #[must_use]
    pub fn entries(&self, rows: &[i32]) -> Vec<u64> {
        let rows: HashSet<i32> = rows.iter().copied().collect();
        self.ids
            .iter()
            .copied()
            .filter(|id| rows.contains(&row_id(*id)))
            .collect()
    }

    /// Those of `rows` that are still queued.
    #[must_use]
    pub fn present(&self, rows: &[i32]) -> Vec<i32> {
        self.entries(rows).into_iter().map(row_id).collect()
    }

    /// The page to ask for next: what `[first, last)` on screen lacks, else (`whole`) the first
    /// gap.
    pub fn next_page(&mut self, first: usize, last: usize, whole: bool) -> Option<MusicRequest> {
        if self.loading || self.failed || self.moved {
            return None;
        }
        let missing = |id: &u64| !self.tracks.contains_key(id);
        let last = last.min(self.ids.len());
        let seen = first.min(last)..last;
        let at = seen
            .clone()
            .find(|i| missing(&self.ids[*i]))
            .or_else(|| whole.then(|| self.ids.iter().position(missing)).flatten())
            .or_else(|| seen.clone().find(|i| self.stale.contains(&self.ids[*i])))?;
        self.loading = true;
        Some(MusicRequest::QueuePage {
            revision: self.revision,
            offset: u32::try_from(at / PAGE * PAGE).ok()?,
            limit: MAX_PANEL_PAGE,
        })
    }

    /// The answer to `next_page`: the rows that are new (none when it came too late).
    pub fn insert_page(
        &mut self,
        revision: u64,
        offset: u32,
        tracks: Vec<MusicTrack>,
    ) -> std::ops::Range<usize> {
        if revision != self.revision {
            return 0..0;
        }
        self.loading = false;
        if self.moved {
            return 0..0;
        }
        self.failed = tracks.is_empty();
        let from = (offset as usize).min(self.ids.len());
        let to = (from + tracks.len()).min(self.ids.len());
        for (id, track) in self.ids[from..].iter().zip(tracks) {
            self.stale.remove(id);
            self.tracks.insert(*id, track);
        }
        from..to
    }

    /// The page asked for at `revision` did not arrive.
    pub fn page_failed(&mut self, revision: u64) {
        if revision == self.revision {
            self.loading = false;
            self.failed = true;
        }
    }

    /// Places of the songs whose title, artist or link holds `query` (all of them when it is
    /// empty).
    pub fn matching(&self, query: &str) -> impl Iterator<Item = usize> + '_ {
        let query = query.trim().to_lowercase();
        (0..self.ids.len()).filter(move |i| {
            query.is_empty()
                || self
                    .tracks
                    .get(&self.ids[*i])
                    .is_some_and(|t| rows::matches(t, &query))
        })
    }

    #[must_use]
    pub fn row(&self, index: usize) -> MusicRow {
        let id = self.ids[index];
        let mut row = match self.tracks.get(&id) {
            Some(track) => {
                let sub = if track.requested_by.is_empty() {
                    String::new()
                } else {
                    format!("queued by {}", track.requested_by)
                };
                rows::song_row(row_id(id), track, sub)
            }
            None => MusicRow {
                id: row_id(id),
                loading: true,
                ..MusicRow::default()
            },
        };
        row.number = i32::try_from(index + 1).unwrap_or(i32::MAX);
        row.current = self.current == Some(id);
        row
    }

    /// Put `entries` in front of the song at position `before`, at once in what is shown;
    /// `None` when that changes nothing.
    pub fn move_to(&mut self, entries: &[u64], before: usize) -> Option<MusicRequest> {
        let before = before.min(self.ids.len());
        let picked: HashSet<u64> = entries.iter().copied().collect();
        let block: Vec<u64> = self
            .ids
            .iter()
            .copied()
            .filter(|id| picked.contains(id))
            .collect();
        let rest = |ids: &[u64]| -> Vec<u64> {
            ids.iter()
                .copied()
                .filter(|id| !picked.contains(id))
                .collect()
        };
        let mut next = rest(&self.ids[..before]);
        next.extend(&block);
        next.extend(rest(&self.ids[before..]));
        if block.is_empty() || next == self.ids {
            return None;
        }
        self.ids = next;
        self.moved = true;
        self.changed = true;
        Some(MusicRequest::MoveQueued {
            entry_ids: block,
            before: u32::try_from(before).ok()?,
            revision: self.revision,
        })
    }

    /// The bot refused the move: the next `apply` brings its order back.
    pub fn undo_move(&mut self) {
        self.moved = false;
    }

    /// Where "play next" is: right after the current song.
    #[must_use]
    pub fn after_current(&self) -> usize {
        self.current_index().map_or(0, |i| i + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(n: u64) -> MusicTrack {
        MusicTrack {
            key: format!("k{n}"),
            title: format!("Song {n}"),
            ..MusicTrack::default()
        }
    }

    fn panel(ids: std::ops::Range<u64>, revision: u64, current: u32) -> MusicPanel {
        let ids: Vec<u64> = ids.collect();
        MusicPanel {
            current_index: Some(current),
            current: ids.get(current as usize).map(|n| track(*n)),
            queue: ids.iter().take(16).map(|n| track(*n)).collect(),
            queue_total: ids.len() as u32,
            queue_ids: ids,
            queue_revision: revision,
            ..MusicPanel::default()
        }
    }

    fn page(request: Option<MusicRequest>) -> Option<u32> {
        match request {
            Some(MusicRequest::QueuePage { offset, .. }) => Some(offset),
            None => None,
            other => panic!("{other:?}"),
        }
    }

    fn found(q: &QueueTracks, query: &str) -> Vec<usize> {
        q.matching(query).collect()
    }

    #[test]
    fn a_long_queue_has_all_its_rows_and_loads_what_is_on_screen_first() {
        let mut q = QueueTracks::default();
        q.apply(&panel(1000..1520, 7, 333));
        assert_eq!((q.len(), q.current_index()), (520, Some(333)));
        let row = q.row(333);
        assert!(row.current && !row.loading && row.number == 334);
        assert!(!q.row(15).loading && q.row(16).loading);
        assert_eq!(page(q.next_page(325, 340, true)), Some(200));
        assert_eq!(page(q.next_page(325, 340, true)), None, "one at a time");
        assert_eq!(
            q.insert_page(7, 200, (1200..1400).map(track).collect()),
            200..400
        );
        // Then the gaps nobody looks at, from the start, when the whole queue is wanted.
        assert_eq!(page(q.next_page(325, 340, false)), None);
        assert_eq!(page(q.next_page(325, 340, true)), Some(0));
        assert_eq!(
            q.insert_page(7, 0, (1000..1200).map(track).collect()),
            0..200
        );
        assert_eq!(page(q.next_page(325, 340, true)), Some(400));
        q.page_failed(7);
        assert_eq!(
            page(q.next_page(325, 340, true)),
            None,
            "waits for a change"
        );
        assert_eq!(found(&q, "SONG 1399 "), [399]);
        assert_eq!(found(&q, "").len(), 520);
    }

    #[test]
    fn a_new_revision_keeps_the_songs_and_refreshes_those_on_screen() {
        let mut q = QueueTracks::default();
        q.apply(&panel(0..300, 1, 0));
        assert!(q.take_changed() && !q.take_changed());
        q.apply(&panel(0..300, 1, 0));
        assert!(!q.take_changed(), "the same panel again costs nothing");
        assert_eq!(page(q.next_page(0, 20, true)), Some(0));
        q.insert_page(1, 0, (0..200).map(track).collect());
        assert_eq!(page(q.next_page(0, 20, true)), Some(200));
        // An answer for an older revision is dropped.
        q.apply(&panel(0..300, 2, 1));
        assert!(q.take_changed());
        assert_eq!(q.insert_page(1, 200, (200..300).map(track).collect()), 0..0);
        assert!(!q.row(150).loading);
        assert_eq!(page(q.next_page(0, 10, false)), None, "the panel has these");
        assert_eq!(page(q.next_page(20, 30, false)), Some(0));
    }

    #[test]
    fn a_move_shows_at_once_and_skips_nothing_changes() {
        let mut q = QueueTracks::default();
        q.apply(&panel(0..10, 3, 2));
        assert_eq!(q.move_to(&[4, 5], 4), None);
        assert_eq!(q.move_to(&[4, 5], 6), None);
        assert_eq!(q.move_to(&[99], 0), None);
        assert_eq!(
            q.move_to(&[7, 1], 5),
            Some(MusicRequest::MoveQueued {
                entry_ids: vec![1, 7],
                before: 5,
                revision: 3
            }),
            "queue order, positions as they were"
        );
        assert_eq!(q.ids, [0, 2, 3, 4, 1, 7, 5, 6, 8, 9]);
        assert_eq!(q.after_current(), 2, "follows the song, not its place");
        // Other news about the same queue leaves it there; a refusal and a new order do not.
        q.apply(&panel(0..10, 3, 2));
        assert_eq!(q.ids[4], 1);
        q.undo_move();
        q.apply(&panel(0..10, 3, 2));
        assert_eq!(q.ids, (0..10).collect::<Vec<_>>());
        assert!(q.move_to(&[0], 10).is_some());
        q.apply(&panel(0..10, 4, 2));
        assert_eq!(q.ids[0], 0);
    }

    #[test]
    fn row_ids_are_never_negative() {
        assert_eq!(row_id(5), 5);
        assert!(row_id(u64::MAX) >= 0);
        let mut q = QueueTracks::default();
        q.apply(&panel(0xffff_ffff_0000..0xffff_ffff_0003, 1, 0));
        assert_eq!(q.entry(row_id(0xffff_ffff_0002)), Some(0xffff_ffff_0002));
    }
}
