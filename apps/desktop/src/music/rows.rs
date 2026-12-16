//! Pure mapping from music panel types to the Slint view model (no UI state, unit-tested).

use mumina_client_core::BotPanelView;
use mumina_protocol::{
    BotPanel, MusicHistoryEntry, MusicLibraryEntry, MusicPanel, MusicPlaylistItem,
    MusicPlaylistSummary, MusicStatus, MusicTrack,
};

use crate::{MusicPlaylistRow, MusicRow};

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

/// Status bar cache figures and their tooltip: "Cache: 128 songs · 1.2 GiB of 5.0 GiB".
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
            format!("Cache: {count}"),
            format!("The bot has {count} saved."),
        );
    }
    match limit.filter(|l| *l > 0) {
        Some(limit) => {
            let pct = (bytes as f64 / limit as f64 * 100.0).round().min(999.0);
            (
                format!(
                    "Cache: {count} · {} of {}",
                    self::bytes(bytes),
                    self::bytes(limit)
                ),
                format!(
                    "The bot has {count} saved, using {} of its {} cache ({pct}% full).\nThe songs played least recently are removed when it is full.",
                    self::bytes(bytes),
                    self::bytes(limit)
                ),
            )
        }
        None => (
            format!("Cache: {count} · {}", self::bytes(bytes)),
            format!(
                "The bot has {count} saved, using {}. Its cache has no size limit.",
                self::bytes(bytes)
            ),
        ),
    }
}

/// Library tab footer: "Showing 100 of 128 saved songs · 1.2 GiB".
#[must_use]
pub fn library_summary(shown: usize, total: u32, bytes: u64, searching: bool) -> String {
    let what = if searching {
        "matching songs"
    } else {
        "saved songs"
    };
    let count = if shown as u64 >= u64::from(total) {
        format!("{total} {what}")
    } else {
        format!("Showing {shown} of {total} {what}")
    };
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

fn to_int(id: i64) -> i32 {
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
        thumb: slint::Image::default(),
        has_thumb: false,
        art: track.has_thumbnail,
        cached: track.cached,
        current: false,
        selected: false,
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

#[must_use]
pub fn queue_rows(panel: &MusicPanel) -> Vec<MusicRow> {
    let current = panel.current_index.and_then(|i| usize::try_from(i).ok());
    panel
        .queue
        .iter()
        .enumerate()
        .map(|(i, track)| {
            let sub = if track.requested_by.is_empty() {
                String::new()
            } else {
                format!("queued by {}", track.requested_by)
            };
            let mut row = song_row(i32::try_from(i).unwrap_or(i32::MAX), track, sub);
            row.current = current == Some(i);
            row
        })
        .collect()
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

#[must_use]
pub fn playlist_item_rows(items: &[MusicPlaylistItem]) -> Vec<MusicRow> {
    items
        .iter()
        .map(|i| song_row(to_int(i.id), &i.track, String::new()))
        .collect()
}

#[must_use]
pub fn playlist_detail(p: &MusicPlaylistSummary) -> String {
    let songs = if p.track_count == 1 {
        "1 song".to_string()
    } else {
        format!("{} songs", p.track_count)
    };
    if p.total_duration_ms > 0 {
        format!("{songs} · {}", clock(p.total_duration_ms))
    } else {
        songs
    }
}

#[must_use]
pub fn playlist_rows(lists: &[MusicPlaylistSummary]) -> Vec<MusicPlaylistRow> {
    lists
        .iter()
        .map(|p| MusicPlaylistRow {
            id: to_int(p.id),
            name: p.name.clone().into(),
            detail: playlist_detail(p).into(),
        })
        .collect()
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
        assert_eq!(text, "Cache: 128 songs · 1.0 GiB of 4.0 GiB");
        assert!(tip.contains("25% full"), "{tip}");
        assert_eq!(cache_text(1, 0, None).0, "Cache: 1 song");
        assert_eq!(cache_text(0, 0, None).0, "Cache: 0 songs · 0.0 MiB");
        assert_eq!(
            library_summary(100, 128, gib, false),
            "Showing 100 of 128 saved songs · 1.0 GiB"
        );
        assert_eq!(library_summary(3, 3, 0, true), "3 matching songs");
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
    fn queue_rows_mark_the_current_song() {
        let panel = MusicPanel {
            current_index: Some(1),
            queue: vec![
                MusicTrack {
                    title: "A".into(),
                    requested_by: "Alice".into(),
                    ..MusicTrack::default()
                },
                MusicTrack {
                    title: "B".into(),
                    duration_ms: Some(61_000),
                    ..MusicTrack::default()
                },
            ],
            ..MusicPanel::default()
        };
        let rows = queue_rows(&panel);
        assert!(!rows[0].current && rows[1].current);
        assert_eq!(rows[0].sub, "queued by Alice");
        assert_eq!(rows[1].duration, "1:01");
        assert_eq!(rows[1].id, 1);
    }
}
