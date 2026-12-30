//! Pure mapping from music panel types to the Slint view model (no UI state, unit-tested).

use mumina_client_core::BotPanelView;
use mumina_protocol::{
    BotPanel, MusicHistoryEntry, MusicLibraryEntry, MusicPanel, MusicPlaylistItem,
    MusicPlaylistSummary, MusicStatus, MusicTrack,
};

use crate::MusicRow;

/// `m:ss`, or `h:mm:ss` past an hour.
#[must_use]
pub fn clock(ms: u64) -> String {
    crate::ui_util::format_clock(ms)
}

/// Duration column text (`?` when unknown).
#[must_use]
pub fn duration(ms: Option<u64>) -> String {
    ms.map_or_else(|| "–".to_string(), clock)
}

/// "just now", "5 min ago", "3 h ago", "2 days ago".
#[must_use]
pub fn ago(then_ms: i64, now_ms: i64) -> String {
    let secs = (now_ms - then_ms).max(0) / 1000;
    match secs {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        _ => {
            let days = secs / 86_400;
            format!("{days} day{} ago", if days == 1 { "" } else { "s" })
        }
    }
}

#[must_use]
pub fn bytes(n: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    let n = n as f64;
    if n >= 1024.0 * MIB {
        format!("{:.1} GiB", n / (1024.0 * MIB))
    } else {
        format!("{:.1} MiB", n / MIB)
    }
}

/// Cache figures for the foot of the rail and their tooltip: "1.2 of 5.0 GiB saved".
#[must_use]
pub fn cache_text(songs: u32, bytes: u64, limit: Option<u64>) -> (String, String) {
    let count = if songs == 1 {
        "1 song".to_string()
    } else {
        format!("{songs} songs")
    };
    // A cache may contain only empty entries.
    if bytes == 0 && songs > 0 {
        return (
            format!("{count} saved"),
            format!("The bot has {count} saved."),
        );
    }
    match limit.filter(|l| *l > 0) {
        Some(limit) => {
            let pct = (bytes as f64 / limit as f64 * 100.0).round().min(999.0);
            (
                // The unit once is enough when both have the same one.
                {
                    let (used, limit) = (self::bytes(bytes), self::bytes(limit));
                    let used = match (used.split_once(' '), limit.split_once(' ')) {
                        (Some((n, a)), Some((_, b))) if a == b => n,
                        _ => &used,
                    };
                    format!("{used} of {limit} saved")
                },
                format!(
                    "The bot has {count} saved, using {} of its {} cache ({pct}% full).\nThe songs played least recently are removed when it is full.",
                    self::bytes(bytes),
                    self::bytes(limit)
                ),
            )
        }
        None => (
            format!("{} saved", self::bytes(bytes)),
            format!(
                "The bot has {count} saved, using {}. Its cache has no size limit.",
                self::bytes(bytes)
            ),
        ),
    }
}

/// "128 songs saved · 1.2 GiB".
#[must_use]
pub fn library_summary(total: u32, bytes: u64, searching: bool) -> String {
    let what = if searching { "found" } else { "saved" };
    let count = format!("{} {what}", songs(total));
    if bytes > 0 {
        format!("{count} · {}", self::bytes(bytes))
    } else {
        count
    }
}

#[must_use]
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[must_use]
pub fn to_int(id: i64) -> i32 {
    i32::try_from(id).unwrap_or(i32::MAX)
}

/// A song row without its cover (the caller fills `thumb` from its cache).
#[must_use]
pub fn song_row(id: i32, track: &MusicTrack, sub: String) -> MusicRow {
    MusicRow {
        id,
        key: track.key.clone().into(),
        title: track.title.clone().into(),
        artist: track.artist.clone().unwrap_or_default().into(),
        sub: sub.into(),
        duration: duration(track.duration_ms).into(),
        url: track.url.clone().unwrap_or_default().into(),
        art: track.has_thumbnail,
        cached: track.cached,
        ..MusicRow::default()
    }
}

#[must_use]
pub fn search_rows(tracks: &[MusicTrack]) -> Vec<MusicRow> {
    tracks
        .iter()
        .enumerate()
        .map(|(i, track)| {
            let sub = if track.cached {
                "Saved in bot cache".to_string()
            } else {
                String::new()
            };
            song_row(i32::try_from(i).unwrap_or(i32::MAX), track, sub)
        })
        .collect()
}

/// `query` (lower case) is in the title, artist or link.
#[must_use]
pub fn matches(track: &MusicTrack, query: &str) -> bool {
    track.title.to_lowercase().contains(query)
        || track
            .artist
            .as_deref()
            .is_some_and(|a| a.to_lowercase().contains(query))
        || track
            .url
            .as_deref()
            .is_some_and(|u| u.to_lowercase().contains(query))
}

#[must_use]
pub fn history_rows(entries: &[MusicHistoryEntry], now: i64) -> Vec<MusicRow> {
    entries
        .iter()
        .map(|e| {
            let by = if e.track.requested_by.is_empty() {
                String::new()
            } else {
                format!(" by {}", e.track.requested_by)
            };
            song_row(
                to_int(e.id),
                &e.track,
                format!("played {}{by}", ago(e.played_at_unix_ms, now)),
            )
        })
        .collect()
}

#[must_use]
pub fn library_rows(entries: &[MusicLibraryEntry]) -> Vec<MusicRow> {
    entries
        .iter()
        .map(|e| {
            let sub = if e.track.cached {
                let plays = match e.play_count {
                    0 => "never played".to_string(),
                    1 => "1 play".to_string(),
                    n => format!("{n} plays"),
                };
                format!("{plays} · {}", bytes(e.size_bytes))
            } else {
                "In playlist · not cached".to_string()
            };
            song_row(to_int(e.id), &e.track, sub)
        })
        .collect()
}

/// Rows of the songs from `from` on that match `query`, numbered by their place in the whole
/// list.
#[must_use]
pub fn playlist_item_rows(items: &[MusicPlaylistItem], from: usize, query: &str) -> Vec<MusicRow> {
    let query = query.trim().to_lowercase();
    items
        .iter()
        .enumerate()
        .skip(from)
        .filter(|(_, item)| query.is_empty() || matches(&item.track, &query))
        .map(|(i, item)| {
            let mut row = song_row(to_int(item.id), &item.track, String::new());
            row.number = i32::try_from(i + 1).unwrap_or(i32::MAX);
            row
        })
        .collect()
}

/// "1 song", "12 songs".
#[must_use]
pub fn songs(n: u32) -> String {
    if n == 1 {
        "1 song".to_string()
    } else {
        format!("{n} songs")
    }
}

/// Long times as people say them: "48 min", "3 h 5 min".
#[must_use]
pub fn length(ms: u64) -> String {
    let min = ms.div_ceil(60_000);
    match (min / 60, min % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// "12 songs · 48 min".
#[must_use]
pub fn playlist_detail(p: &MusicPlaylistSummary) -> String {
    let songs = songs(p.track_count);
    if p.total_duration_ms > 0 {
        format!("{songs} · {}", length(p.total_duration_ms))
    } else {
        songs
    }
}

/// The line under an open playlist's name.
#[must_use]
pub fn playlist_facts(p: &MusicPlaylistSummary, now: i64) -> String {
    let mut facts = match p.release.year {
        Some(year) => format!("{year} · {}", playlist_detail(p)),
        None => playlist_detail(p),
    };
    if !p.created_by.is_empty() {
        facts.push_str(&format!(" · by {}", p.created_by));
    }
    if p.updated_at_unix_ms > 0 {
        facts.push_str(&format!(" · changed {}", ago(p.updated_at_unix_ms, now)));
    }
    facts
}

/// "24 songs · 1 h 20 min left".
#[must_use]
pub fn queue_summary(total: u32, remaining_ms: Option<u64>) -> String {
    match (total, remaining_ms.filter(|ms| *ms > 0)) {
        (0, _) => String::new(),
        (n, Some(left)) => format!("{} · {} left", songs(n), length(left)),
        (n, None) => songs(n),
    }
}

/// 0 stopped, 1 loading, 2 playing, 3 paused (as `MusicBar.status` / `MusicState.status`).
#[must_use]
pub const fn status_code(status: MusicStatus) -> i32 {
    match status {
        MusicStatus::Stopped => 0,
        MusicStatus::Loading => 1,
        MusicStatus::Playing => 2,
        MusicStatus::Paused => 3,
    }
}

/// The music panel of a bot panel (`None` for kinds this client does not draw).
#[must_use]
pub const fn music(view: &BotPanelView) -> Option<&MusicPanel> {
    match &view.panel {
        BotPanel::Music(m) => Some(m),
    }
}

/// Which music bot the sidebar bar follows: the one in our voice channel, else the one in the
/// channel whose chat we read, else one that is playing or paused anywhere, else any (so its
/// library and playlists are always one click away).
#[must_use]
pub fn pick_bar_bot(
    panels: &[BotPanelView],
    voice_channel: Option<u16>,
    chat_channel: Option<u16>,
) -> Option<u16> {
    let musical = || panels.iter().filter(|p| music(p).is_some());
    let in_channel = |ch: Option<u16>| {
        ch.and_then(|ch| {
            musical()
                .find(|p| p.channel_id == Some(ch))
                .map(|p| p.bot_session_id)
        })
    };
    in_channel(voice_channel)
        .or_else(|| in_channel(chat_channel))
        .or_else(|| {
            musical()
                .find(|p| {
                    music(p).is_some_and(|m| {
                        matches!(m.status, MusicStatus::Playing | MusicStatus::Paused)
                    })
                })
                .map(|p| p.bot_session_id)
        })
        .or_else(|| musical().next().map(|p| p.bot_session_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn view(bot: u16, channel: Option<u16>, status: MusicStatus) -> BotPanelView {
        BotPanelView {
            bot_session_id: bot,
            bot_nickname: format!("bot{bot}"),
            channel_id: channel,
            panel: BotPanel::Music(MusicPanel {
                status,
                ..MusicPanel::default()
            }),
            age: Duration::ZERO,
        }
    }

    #[test]
    fn times_and_sizes_read_naturally() {
        assert_eq!(clock(65_000), "1:05");
        assert_eq!(clock(3_725_000), "1:02:05");
        assert_eq!(duration(None), "–");
        assert_eq!(ago(0, 30_000), "just now");
        assert_eq!(ago(0, 5 * 60_000), "5 min ago");
        assert_eq!(ago(0, 3 * 3_600_000), "3 h ago");
        assert_eq!(ago(0, 86_400_000), "1 day ago");
        assert_eq!(bytes(5 * 1024 * 1024), "5.0 MiB");
    }

    #[test]
    fn cache_figures_read_naturally() {
        let gib = 1024 * 1024 * 1024;
        let (text, tip) = cache_text(128, gib, Some(4 * gib));
        assert_eq!(text, "1.0 of 4.0 GiB saved");
        assert!(tip.contains("25% full"), "{tip}");
        assert_eq!(cache_text(1, 0, None).0, "1 song saved");
        assert_eq!(cache_text(0, 0, None).0, "0.0 MiB saved");
        assert_eq!(
            library_summary(128, gib, false),
            "128 songs saved · 1.0 GiB"
        );
        assert_eq!(library_summary(3, 0, true), "3 songs found");
    }

    #[test]
    fn the_bar_follows_our_voice_channel_first() {
        let panels = [
            view(1, Some(10), MusicStatus::Playing),
            view(2, Some(20), MusicStatus::Stopped),
            view(3, Some(30), MusicStatus::Stopped),
        ];
        assert_eq!(pick_bar_bot(&panels, Some(20), Some(30)), Some(2));
        assert_eq!(pick_bar_bot(&panels, None, Some(30)), Some(3));
        assert_eq!(pick_bar_bot(&panels, Some(99), None), Some(1));
        let idle = [
            view(2, Some(20), MusicStatus::Stopped),
            view(4, Some(40), MusicStatus::Paused),
        ];
        assert_eq!(pick_bar_bot(&idle, None, None), Some(4));
        assert_eq!(pick_bar_bot(&idle[..1], None, None), Some(2));
        assert_eq!(pick_bar_bot(&[], Some(1), Some(2)), None);
    }

    #[test]
    fn list_facts_read_naturally() {
        assert_eq!(queue_summary(0, None), "");
        assert_eq!(queue_summary(1, None), "1 song");
        assert_eq!(
            queue_summary(24, Some(4_790_000)),
            "24 songs · 1 h 20 min left"
        );
        assert_eq!(length(7_200_000), "2 h");
        assert_eq!(length(30_000), "1 min");
    }

    #[test]
    fn filtered_playlist_songs_keep_their_numbers() {
        let item = |id, title: &str| MusicPlaylistItem {
            id,
            track: MusicTrack {
                title: title.into(),
                ..MusicTrack::default()
            },
        };
        let items = [item(7, "One"), item(9, "Two"), item(11, "Three")];
        let rows = playlist_item_rows(&items, 0, " T");
        let got: Vec<_> = rows.iter().map(|r| (r.id, r.number)).collect();
        assert_eq!(got, [(9, 2), (11, 3)]);
    }
}
