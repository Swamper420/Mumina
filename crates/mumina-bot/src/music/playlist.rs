//! Indexed playlist / queue state machine and chat formatting for `mumina-music-bot`.
//! Pure logic with zero I/O so every transition and display string is unit-tested directly.

use std::path::PathBuf;

use rand::seq::SliceRandom;

use crate::commands::format_timestamp;
use crate::music::commands::RepeatMode;

/// One song in the playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackEntry {
    pub entry_id: u64,
    /// Canonical deduplication key (e.g. `youtube:dQw4w9WgXcQ`), when known.
    pub canonical_key: Option<String>,
    /// Original URL (or `local:<id>` for cache-only entries).
    pub source_url: String,
    /// User-supplied request URL if different from `source_url` (for URL alias caching).
    pub requested_url: Option<String>,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_ms: Option<u64>,
    /// Path in the local music cache once downloaded/resolved.
    pub local_path: Option<PathBuf>,
    /// Path to the locally cached 512px JPEG thumbnail, if available.
    pub thumb_path: Option<PathBuf>,
    /// Measured loudness normalization offset in dB, if computed.
    pub gain_db: Option<f32>,
    pub requested_by: String,
}

impl TrackEntry {
    #[must_use]
    pub fn display_duration(&self) -> String {
        self.duration_ms
            .map_or_else(|| "?:??".to_string(), format_timestamp)
    }

    #[must_use]
    pub fn is_cached(&self) -> bool {
        self.local_path.as_ref().is_some_and(|p| p.is_file())
    }
}

/// High-level playback state reported by `!now` and `!queue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Loading,
    Playing,
    Paused,
}

/// Indexed playlist with a current track cursor and repeat mode.
#[derive(Debug, Clone, Default)]
pub struct Playlist {
    revision: u64,
    next_id: u64,
    items: Vec<TrackEntry>,
    current: Option<usize>,
    repeat: RepeatMode,
}

impl Playlist {
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn locate(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|t| t.entry_id == id)
    }
    fn assign_ids(&mut self, entries: &mut [TrackEntry]) {
        self.revision = self.revision.wrapping_add(1);
        for entry in entries {
            self.next_id = self.next_id.wrapping_add(1);
            entry.entry_id = self.next_id;
        }
    }
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    #[must_use]
    pub fn items(&self) -> &[TrackEntry] {
        &self.items
    }

    #[must_use]
    pub const fn current_index(&self) -> Option<usize> {
        self.current
    }

    #[must_use]
    pub fn current_track(&self) -> Option<&TrackEntry> {
        self.current.and_then(|i| self.items.get(i))
    }

    pub fn current_track_mut(&mut self) -> Option<&mut TrackEntry> {
        self.current.and_then(|i| self.items.get_mut(i))
    }

    #[must_use]
    pub fn get(&self, index: usize) -> Option<&TrackEntry> {
        self.items.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut TrackEntry> {
        self.revision += 1;
        self.items.get_mut(index)
    }

    #[must_use]
    pub const fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    /// Append one track and return its 0-based index.
    pub fn push(&mut self, entry: TrackEntry) -> usize {
        let idx = self.items.len();
        let mut entry = entry;
        self.assign_ids(std::slice::from_mut(&mut entry));
        self.items.push(entry);
        idx
    }

    /// Append multiple tracks and return the 0-based index of the first added track (if any).
    pub fn extend(&mut self, entries: Vec<TrackEntry>) -> Option<usize> {
        if entries.is_empty() {
            return None;
        }
        let first = self.items.len();
        let mut entries = entries;
        self.assign_ids(&mut entries);
        self.items.extend(entries);
        Some(first)
    }

    /// Insert `entries` before 0-based `index` (clamped to the end), keeping the cursor on the
    /// same track. Returns the index of the first inserted track (if any).
    pub fn insert_at(&mut self, index: usize, entries: Vec<TrackEntry>) -> Option<usize> {
        if entries.is_empty() {
            return None;
        }
        let at = index.min(self.items.len());
        let n = entries.len();
        let mut entries = entries;
        self.assign_ids(&mut entries);
        self.items.splice(at..at, entries);
        if let Some(cur) = self.current
            && cur >= at
        {
            self.current = Some(cur + n);
        }
        Some(at)
    }

    /// Move the track at 0-based `from` to 0-based `to` (clamped), keeping the cursor on the same
    /// track. Returns false when `from` is out of range.
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() {
            return false;
        }
        let to = to.min(self.items.len() - 1);
        if from == to {
            return true;
        }
        self.revision += 1;
        let item = self.items.remove(from);
        self.items.insert(to, item);
        if let Some(cur) = self.current {
            self.current = Some(if cur == from {
                to
            } else if from < cur && cur <= to {
                cur - 1
            } else if to <= cur && cur < from {
                cur + 1
            } else {
                cur
            });
        }
        true
    }

    /// Select a 1-based playlist position. Returns the 0-based index if in range.
    pub fn select_one_based(&mut self, num: usize) -> Option<usize> {
        if num == 0 || num > self.items.len() {
            return None;
        }
        let idx = num - 1;
        self.current = Some(idx);
        Some(idx)
    }

    /// Pick which track to start when `!play` is issued while stopped.
    pub fn select_for_start(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            self.current = None;
            return None;
        }
        let idx = self.current.filter(|&i| i < self.items.len()).unwrap_or(0);
        self.current = Some(idx);
        Some(idx)
    }

    /// Index of the next track to pre-fetch while `current` is playing (does not mutate cursor).
    #[must_use]
    pub fn peek_next_index(&self) -> Option<usize> {
        if self.items.is_empty() {
            return None;
        }
        match self.current {
            None => Some(0),
            Some(idx) => {
                if idx + 1 < self.items.len() {
                    Some(idx + 1)
                } else if self.repeat == RepeatMode::All && self.items.len() > 1 {
                    Some(0)
                } else {
                    None
                }
            }
        }
    }

    /// Advance cursor after the current track finishes naturally (honors `RepeatMode::One`).
    pub fn advance_on_finish(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            self.current = None;
            return None;
        }
        match self.current {
            None => {
                self.current = Some(0);
                Some(0)
            }
            Some(idx) => match self.repeat {
                RepeatMode::One if idx < self.items.len() => Some(idx),
                RepeatMode::All => {
                    let next = (idx + 1) % self.items.len();
                    self.current = Some(next);
                    Some(next)
                }
                RepeatMode::Off | RepeatMode::One => {
                    if idx + 1 < self.items.len() {
                        let next = idx + 1;
                        self.current = Some(next);
                        Some(next)
                    } else {
                        self.current = None;
                        None
                    }
                }
            },
        }
    }

    /// Explicitly skip to the next track (`!skip` moves past the current track even in `RepeatMode::One`).
    pub fn skip(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            self.current = None;
            return None;
        }
        match self.current {
            None => {
                self.current = Some(0);
                Some(0)
            }
            Some(idx) => {
                if idx + 1 < self.items.len() {
                    let next = idx + 1;
                    self.current = Some(next);
                    Some(next)
                } else if self.repeat == RepeatMode::All {
                    self.current = Some(0);
                    Some(0)
                } else {
                    self.current = None;
                    None
                }
            }
        }
    }

    /// Move to the previous track (`!prev`).
    pub fn previous(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            self.current = None;
            return None;
        }
        match self.current {
            None => {
                let last = self.items.len() - 1;
                self.current = Some(last);
                Some(last)
            }
            Some(0) => {
                if self.repeat == RepeatMode::All {
                    let last = self.items.len() - 1;
                    self.current = Some(last);
                    Some(last)
                } else {
                    Some(0)
                }
            }
            Some(idx) => {
                let prev = idx - 1;
                self.current = Some(prev);
                Some(prev)
            }
        }
    }

    /// Remove a 1-based item. Returns `(removed_entry, was_current)`.
    pub fn remove_one_based(&mut self, num: usize) -> Option<(TrackEntry, bool)> {
        if num == 0 || num > self.items.len() {
            return None;
        }
        let idx = num - 1;
        self.revision += 1;
        let removed = self.items.remove(idx);
        let was_current = match self.current {
            Some(cur) if cur == idx => {
                if self.items.is_empty() || idx >= self.items.len() {
                    self.current = None;
                }
                true
            }
            Some(cur) if idx < cur => {
                self.current = Some(cur - 1);
                false
            }
            _ => false,
        };
        Some((removed, was_current))
    }

    /// Shuffle upcoming items after the current track (or the entire list when idle).
    /// Returns the number of shuffled items.
    pub fn shuffle_upcoming(&mut self) -> usize {
        let start = match self.current {
            Some(cur) if cur + 1 < self.items.len() => cur + 1,
            Some(_) => return 0,
            None => 0,
        };
        self.revision += 1;
        let slice = &mut self.items[start..];
        let mut rng = rand::thread_rng();
        slice.shuffle(&mut rng);
        slice.len()
    }

    pub fn clear(&mut self) {
        self.revision += 1;
        self.items.clear();
        self.current = None;
    }

    /// Format `!queue [page]` output cleanly within Mumina's chat message size limit.
    #[must_use]
    pub fn format_queue(
        &self,
        status: PlaybackStatus,
        page: Option<usize>,
        page_size: usize,
    ) -> String {
        if self.items.is_empty() {
            return "Playlist is empty. Add music with !url <url>, !playlist <url>, or !yplay <keywords>."
                .to_string();
        }
        let per_page = page_size.max(1);
        let total_pages = self.items.len().div_ceil(per_page);
        let default_page = self
            .current
            .map_or(1, |cur| (cur / per_page) + 1)
            .clamp(1, total_pages);
        let page_num = page.unwrap_or(default_page).clamp(1, total_pages);
        let start = (page_num - 1) * per_page;
        let end = (start + per_page).min(self.items.len());

        let mut lines = Vec::with_capacity(end - start + 2);
        let repeat_note = if self.repeat == RepeatMode::Off {
            String::new()
        } else {
            format!(" · repeat: {}", self.repeat.as_str())
        };
        lines.push(format!(
            "Playlist ({} track{}, page {}/{total_pages}{repeat_note}):",
            self.items.len(),
            if self.items.len() == 1 { "" } else { "s" },
            page_num,
        ));
        for (offset, entry) in self.items[start..end].iter().enumerate() {
            let idx = start + offset;
            let marker = if self.current == Some(idx) {
                match status {
                    PlaybackStatus::Playing => "▶ ",
                    PlaybackStatus::Paused => "⏸ ",
                    PlaybackStatus::Loading => "⏳ ",
                    PlaybackStatus::Stopped => "• ",
                }
            } else {
                "  "
            };
            let local_tag = if entry.is_cached() { " [saved]" } else { "" };
            lines.push(format!(
                "{marker}{}. {} [{}]{local_tag}",
                idx + 1,
                entry.title,
                entry.display_duration(),
            ));
        }
        if total_pages > 1 {
            lines.push(format!("Use !queue <1-{total_pages}> to view other pages."));
        }
        lines.join("\n")
    }

    /// Format `!now` / `!np` output with a crisp ASCII progress bar.
    #[must_use]
    pub fn format_now_playing(
        &self,
        status: PlaybackStatus,
        elapsed_ms: u64,
        volume_pct: u8,
    ) -> String {
        let Some(idx) = self.current else {
            return "Nothing is playing right now.".to_string();
        };
        let Some(entry) = self.items.get(idx) else {
            return "Nothing is playing right now.".to_string();
        };
        let state_label = match status {
            PlaybackStatus::Playing => "Now playing",
            PlaybackStatus::Paused => "Paused",
            PlaybackStatus::Loading => "Loading",
            PlaybackStatus::Stopped => "Stopped (selected)",
        };
        let by = entry
            .uploader
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|u| format!(" — {u}"))
            .unwrap_or_default();
        let bar = format_progress_bar(elapsed_ms, entry.duration_ms);
        let source_tag = if entry.is_cached() {
            "saved locally"
        } else {
            "streaming"
        };
        let repeat_tag = if self.repeat == RepeatMode::Off {
            String::new()
        } else {
            format!(" · repeat: {}", self.repeat.as_str())
        };
        let norm_tag = entry
            .gain_db
            .filter(|g| g.is_finite() && g.abs() >= 0.3)
            .map(|g| format!(" · norm {g:+.1} dB"))
            .unwrap_or_default();
        let mut out = format!(
            "{state_label} (#{}/{}): {}{by}\n{bar} · vol {volume_pct}% · {source_tag}{norm_tag}{repeat_tag}",
            idx + 1,
            self.items.len(),
            entry.title,
        );
        if entry.source_url.starts_with("http://") || entry.source_url.starts_with("https://") {
            out.push('\n');
            out.push_str(&entry.source_url);
        }
        out
    }
}

/// Render a compact 16-slot ASCII progress bar (e.g. `[=====>----------] 1:12 / 3:45`).
#[must_use]
pub fn format_progress_bar(elapsed_ms: u64, duration_ms: Option<u64>) -> String {
    const SLOTS: usize = 16;
    let elapsed_str = format_timestamp(elapsed_ms);
    let Some(dur) = duration_ms.filter(|&d| d > 0) else {
        return format!("{elapsed_str} / live");
    };
    let clamped = elapsed_ms.min(dur);
    let filled = ((clamped as u128 * SLOTS as u128) / dur as u128) as usize;
    let mut bar = String::with_capacity(SLOTS + 2);
    bar.push('[');
    for i in 0..SLOTS {
        if i < filled {
            bar.push('=');
        } else if i == filled && filled < SLOTS {
            bar.push('>');
        } else {
            bar.push('-');
        }
    }
    bar.push(']');
    format!("{bar} {elapsed_str} / {}", format_timestamp(dur))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(title: &str) -> TrackEntry {
        TrackEntry {
            entry_id: 0,
            canonical_key: Some(format!("youtube:{title}")),
            source_url: format!("https://youtu.be/{title}"),
            requested_url: None,
            title: title.to_string(),
            uploader: Some("Artist".into()),
            duration_ms: Some(180_000),
            local_path: None,
            thumb_path: None,
            gain_db: None,
            requested_by: "Alice".into(),
        }
    }

    #[test]
    fn duplicate_tracks_keep_their_ids_beyond_the_panel_preview() {
        let mut p = Playlist::default();
        p.extend(vec![sample("Repeat"); 2000]);
        let last = p.get(1999).unwrap().entry_id;
        let before = p.revision();
        assert!(p.move_item(1999, 0));
        assert!(p.revision() > before);
        assert_eq!(p.locate(last), Some(0));
        p.remove_one_based(1);
        assert!(p.locate(last).is_none());
        p.push(sample("Repeat"));
        assert_ne!(p.get(1999).unwrap().entry_id, last);
    }
    #[test]
    fn playlist_navigation_and_repeat_modes() {
        let mut pl = Playlist::new();
        pl.push(sample("One"));
        pl.push(sample("Two"));
        pl.push(sample("Three"));

        assert_eq!(pl.select_for_start(), Some(0));
        assert_eq!(pl.advance_on_finish(), Some(1));
        assert_eq!(pl.skip(), Some(2));
        // End of list with RepeatMode::Off stops.
        assert_eq!(pl.advance_on_finish(), None);

        // RepeatMode::One loops current on natural finish, but !skip still advances.
        assert_eq!(pl.select_one_based(2), Some(1));
        pl.set_repeat(RepeatMode::One);
        assert_eq!(pl.advance_on_finish(), Some(1));
        assert_eq!(pl.skip(), Some(2));

        // RepeatMode::All wraps around both forward and backward.
        pl.set_repeat(RepeatMode::All);
        assert_eq!(pl.skip(), Some(0));
        assert_eq!(pl.previous(), Some(2));
    }

    fn titles(pl: &Playlist) -> Vec<&str> {
        pl.items().iter().map(|t| t.title.as_str()).collect()
    }

    #[test]
    fn insert_and_move_keep_the_cursor_on_the_same_track() {
        let mut pl = Playlist::new();
        for t in ["A", "B", "C", "D"] {
            pl.push(sample(t));
        }
        pl.select_one_based(2); // B

        // Insert right after the current track ("play next").
        assert_eq!(pl.insert_at(2, vec![sample("X"), sample("Y")]), Some(2));
        assert_eq!(titles(&pl), ["A", "B", "X", "Y", "C", "D"]);
        assert_eq!(pl.current_track().expect("cur").title, "B");

        // Inserting before the cursor shifts it.
        assert_eq!(pl.insert_at(0, vec![sample("Z")]), Some(0));
        assert_eq!(pl.current_track().expect("cur").title, "B");
        assert_eq!(pl.insert_at(99, vec![sample("End")]), Some(7));
        assert_eq!(pl.insert_at(0, Vec::new()), None);

        // Moving the current track, and moving others across it.
        assert!(pl.move_item(2, 0));
        assert_eq!(pl.current_index(), Some(0));
        assert_eq!(pl.current_track().expect("cur").title, "B");
        assert!(pl.move_item(3, 0));
        assert_eq!(pl.current_track().expect("cur").title, "B");
        assert!(pl.move_item(0, 100));
        assert_eq!(titles(&pl).last().copied(), Some("X"));
        assert_eq!(pl.current_track().expect("cur").title, "B");
        assert!(!pl.move_item(42, 0));
    }

    #[test]
    fn remove_updates_cursor_and_formats_display() {
        let mut pl = Playlist::new();
        pl.push(sample("First"));
        pl.push(sample("Second"));
        pl.push(sample("Third"));
        pl.select_one_based(2);

        let (removed, was_current) = pl.remove_one_based(1).expect("remove #1");
        assert_eq!(removed.title, "First");
        assert!(!was_current);
        assert_eq!(pl.current_index(), Some(0));
        assert_eq!(pl.current_track().expect("cur").title, "Second");

        let q = pl.format_queue(PlaybackStatus::Playing, None, 10);
        assert!(q.contains("▶ 1. Second [3:00]"));
        assert!(q.contains("  2. Third [3:00]"));

        let np = pl.format_now_playing(PlaybackStatus::Playing, 90_000, 75);
        assert!(np.contains("Now playing (#1/2): Second — Artist"));
        assert!(np.contains("1:30 / 3:00"));
        assert!(np.contains("vol 75%"));
    }
}
