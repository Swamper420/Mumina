//! Words and rows for the server pages. Pure, so it is tested without a window.

use mumina_protocol::{
    CacheKind, CacheStats, ChangeEntry, FixedSettings, MemorySettings, ServerOverview,
    SettingsReply, Severity, UnlistedFile, UnlistedFiles, UpdateStatus,
};

use super::amount::{self, show};
use crate::chat::format_time;
use crate::{BackupRow, ChangeRow, FactRow, ProblemRow, UnlistedRow};

/// How long people are warned before a restart.
pub const RESTART_DELAYS: [(&str, u32); 5] = [
    ("Not at all", 0),
    ("1 minute before", 60),
    ("5 minutes before", 300),
    ("15 minutes before", 900),
    ("1 hour before", 3600),
];

pub fn time(ms: u64) -> String {
    format_time(i64::try_from(ms).unwrap_or(i64::MAX))
}

pub fn count(n: u64, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn share(part: u64, whole: u64) -> f32 {
    if whole == 0 {
        0.0
    } else {
        (part as f64 / whole as f64).clamp(0.0, 1.0) as f32
    }
}

pub fn fact(label: &str, value: impl Into<String>, detail: impl Into<String>) -> FactRow {
    FactRow {
        label: label.into(),
        value: value.into().into(),
        detail: detail.into().into(),
        level: -1.0,
    }
}

fn duration(secs: u64) -> String {
    let (minutes, hours, days) = (secs / 60, secs / 3600, secs / 86_400);
    if days > 0 {
        count(days, "day", "days")
    } else if hours > 0 {
        count(hours, "hour", "hours")
    } else if minutes > 0 {
        count(minutes, "minute", "minutes")
    } else {
        count(secs, "second", "seconds")
    }
}

pub fn tiles(o: &ServerOverview) -> Vec<FactRow> {
    vec![
        fact(
            "People online",
            o.people_online.to_string(),
            format!("{} in voice", o.people_in_voice),
        ),
        fact(
            "Accounts",
            o.accounts.to_string(),
            count(o.bots_online.into(), "bot online", "bots online"),
        ),
        fact(
            "Running for",
            duration(o.uptime_secs),
            format!("Mumina {}", o.version),
        ),
        fact(
            "Sending",
            format!("{}/s", show(o.bytes_out_per_sec)),
            format!("receiving {}/s", show(o.bytes_in_per_sec)),
        ),
    ]
}

pub fn meters(o: &ServerOverview) -> Vec<FactRow> {
    let mut rows = vec![FactRow {
        level: o.cpu_permille as f32 / 1000.0,
        ..fact(
            "Processor",
            format!("{:.1}%", f64::from(o.cpu_permille) / 10.0),
            format!(
                "What Mumina uses of {}",
                count(o.cpu_cores.into(), "core", "cores")
            ),
        )
    }];
    if o.system_memory_total > 0 {
        let used = o
            .system_memory_total
            .saturating_sub(o.system_memory_available);
        rows.push(FactRow {
            level: share(used, o.system_memory_total),
            ..fact(
                "Memory",
                format!("{} of {}", show(used), show(o.system_memory_total)),
                format!("Mumina itself uses {}", show(o.memory_used)),
            )
        });
    }
    if o.disk_total > 0 {
        let used = o.disk_total.saturating_sub(o.disk_free);
        rows.push(FactRow {
            level: share(used, o.disk_total),
            ..fact(
                "Disk",
                format!("{} of {}", show(used), show(o.disk_total)),
                format!(
                    "Uploads take {}, the database {}",
                    show(o.media_bytes),
                    show(o.database_bytes)
                ),
            )
        });
    }
    rows
}

/// What the server reports, and what its bots say (`(bot, warning)`).
pub fn problems(o: &ServerOverview, bots: &[(String, String)]) -> Vec<ProblemRow> {
    let mut rows: Vec<ProblemRow> = o
        .problems
        .iter()
        .map(|p| {
            let detail = match (p.at_ms, p.count) {
                (None, _) => String::new(),
                (Some(at), 0 | 1) => time(at),
                (Some(at), n) => format!("{n} times, last {}", time(at)),
            };
            ProblemRow {
                text: p.text.clone().into(),
                detail: detail.into(),
                severe: p.severity == Severity::Error,
            }
        })
        .collect();
    rows.extend(bots.iter().map(|(bot, warning)| ProblemRow {
        text: format!("{bot}: {warning}").into(),
        ..ProblemRow::default()
    }));
    rows
}

fn cache_name(kind: CacheKind) -> &'static str {
    match kind {
        CacheKind::Messages => "Messages",
        CacheKind::Files => "Files",
        CacheKind::Thumbnails => "Preview pictures",
        CacheKind::Database => "Database",
    }
}

pub fn cache(c: &CacheStats) -> FactRow {
    let asked = c.hits.saturating_add(c.misses);
    let detail = if asked == 0 {
        String::new()
    } else {
        // Not "100%" while something still had to be read.
        let percent = (c.hits as f64 / asked as f64 * 100.0).floor();
        format!("{percent}% of what was needed was in memory")
    };
    FactRow {
        level: share(c.used_bytes, c.limit_bytes),
        ..fact(
            cache_name(c.kind),
            format!("{} of {}", show(c.used_bytes), show(c.limit_bytes)),
            detail,
        )
    }
}

pub fn memory_shares(m: &MemorySettings) -> String {
    let parts: Vec<String> = CacheKind::ALL
        .iter()
        .zip(m.limits_mb())
        .map(|(kind, mb)| {
            let name = cache_name(*kind).to_lowercase();
            format!("{name} {}", show(u64::from(mb) * amount::MB))
        })
        .collect();
    format!("Shared out as {}.", parts.join(", "))
}

/// The most the server lets its caches have, in MB.
pub fn most_memory_mb(o: &ServerOverview) -> Option<u64> {
    let mb = o.system_memory_total / amount::MB * 3 / 4;
    (mb > 0).then_some(mb)
}

pub fn memory_hint(o: &ServerOverview) -> String {
    most_memory_mb(o).map_or_else(String::new, |most| {
        format!(
            "The computer has {} of memory, and {} of it are free. Caches can get up to {}.",
            show(o.system_memory_total),
            show(o.system_memory_available),
            show(most * amount::MB)
        )
    })
}

pub fn fixed(f: &FixedSettings) -> Vec<FactRow> {
    let mut rows = vec![fact("Listens on", f.listen_addr.as_str(), "")];
    if f.web_built {
        rows.push(fact(
            "Web client listens on",
            f.web_listen_addr.as_str(),
            "",
        ));
    }
    let certificate = if f.own_certificate {
        "From the configuration"
    } else {
        "Made by the server"
    };
    // In groups, to compare it by eye.
    let letters: Vec<char> = f.fingerprint.chars().collect();
    let groups: Vec<String> = letters.chunks(8).map(|c| c.iter().collect()).collect();
    rows.push(fact("Certificate", certificate, groups.join(" ")));
    rows.push(fact("Data folder", "", f.data_dir.as_str()));
    if let Some(path) = &f.config_path {
        rows.push(fact("Configuration file", "", path.as_str()));
    }
    rows
}

pub fn saved(reply: &SettingsReply) -> &'static str {
    if reply.restart_needed {
        "Saved. Some of it counts after a restart (Overview)."
    } else {
        "Saved."
    }
}

pub fn storage(o: &ServerOverview) -> String {
    format!(
        "Uploads take {} of the {} they may. The disk has {} free.",
        show(o.media_bytes),
        show(o.media_limit_bytes),
        show(o.disk_free)
    )
}

pub fn storage_level(o: &ServerOverview) -> f32 {
    share(o.media_bytes, o.media_limit_bytes)
}

pub fn unlisted(u: &UnlistedFiles) -> String {
    if u.total_files == 0 {
        return "There are none.".into();
    }
    let all = format!(
        "{}, {} together.",
        count(u.total_files.into(), "file", "files"),
        show(u.freeable_bytes)
    );
    if u.files.len() < u.total_files as usize {
        format!("{all} These are the {} largest.", u.files.len())
    } else {
        all
    }
}

pub fn unlisted_row(f: &UnlistedFile, chosen: bool) -> UnlistedRow {
    let name = if f.filename.trim().is_empty() {
        "Unnamed file"
    } else {
        &f.filename
    };
    UnlistedRow {
        id: f.media_id.clone().into(),
        name: name.into(),
        detail: format!(
            "{} · {} · {}",
            show(f.byte_len),
            f.uploader,
            time(f.created_at_ms)
        )
        .into(),
        chosen,
    }
}

pub fn backup_row(b: &mumina_protocol::BackupInfo) -> BackupRow {
    let made = if b.automatic {
        "automatic"
    } else {
        "made by hand"
    };
    BackupRow {
        name: b.name.clone().into(),
        title: time(b.created_at_ms).into(),
        detail: format!("{} · {made} · {}", show(b.bytes), b.name).into(),
    }
}

pub fn change_row(c: &ChangeEntry) -> ChangeRow {
    ChangeRow {
        what: c.what.clone().into(),
        detail: format!("{} · {}", c.who, time(c.at_ms)).into(),
    }
}

pub fn versions(u: &UpdateStatus) -> Vec<FactRow> {
    let mut rows = Vec::new();
    if let Some(version) = &u.server_version {
        rows.push(fact("Server", version.as_str(), ""));
    }
    if let Some(version) = &u.bot_version {
        rows.push(fact("Bots on the server's computer", version.as_str(), ""));
    }
    if u.updater_found {
        rows.push(fact(
            "Newest release",
            u.latest.as_deref().unwrap_or("Not known yet"),
            u.last_check_ms
                .map(|at| format!("Looked {}", time(at)))
                .unwrap_or_default(),
        ));
    }
    rows
}

pub fn update(u: &UpdateStatus) -> String {
    let latest = u.latest.as_deref().unwrap_or("The new release");
    if !u.updater_found {
        "This server cannot update itself: mumina-update is not set up on its computer. \
         docs/DEPLOYMENT.md shows how."
            .into()
    } else if u.in_progress {
        "Waiting for the updater. The server restarts when a new release is installed.".into()
    } else if u.rolled_back {
        format!("{latest} did not start, so the server went back. It waits for the next release.")
    } else if let Some(error) = &u.last_error {
        error.clone()
    } else if u.update_available {
        format!("{latest} can be installed.")
    } else if u.latest.is_some() {
        "Everything is up to date.".into()
    } else {
        String::new()
    }
}

pub fn can_update(u: &UpdateStatus) -> bool {
    u.updater_found && u.update_available && !u.rolled_back
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::Problem;

    #[test]
    fn an_overview_reads_like_sentences() {
        let o = ServerOverview {
            version: "10.2.0".into(),
            uptime_secs: 3 * 86_400 + 5,
            people_online: 4,
            people_in_voice: 2,
            bots_online: 1,
            cpu_permille: 123,
            cpu_cores: 8,
            system_memory_total: 64 * amount::GB,
            system_memory_available: 48 * amount::GB,
            media_bytes: 12 * amount::GB,
            media_limit_bytes: 100 * amount::GB,
            disk_free: 500 * amount::GB,
            ..ServerOverview::default()
        };
        let t = tiles(&o);
        assert_eq!(
            (t[0].value.as_str(), t[0].detail.as_str()),
            ("4", "2 in voice")
        );
        assert_eq!(t[1].detail, "1 bot online");
        assert_eq!(t[2].value, "3 days");
        let m = meters(&o);
        assert_eq!(m.len(), 2, "no disk numbers, no disk row");
        assert_eq!(m[0].value, "12.3%");
        assert_eq!((m[1].value.as_str(), m[1].level), ("16 GB of 64 GB", 0.25));
        assert_eq!(
            storage(&o),
            "Uploads take 12 GB of the 100 GB they may. The disk has 500 GB free."
        );
        assert!(memory_hint(&o).ends_with("Caches can get up to 48 GB."));
        assert_eq!(memory_hint(&ServerOverview::default()), "");
    }

    #[test]
    fn problems_of_the_bots_come_after_the_servers() {
        let o = ServerOverview {
            problems: vec![Problem {
                severity: Severity::Error,
                text: "Disk full.".into(),
                at_ms: Some(1_800_000_000_000),
                count: 3,
            }],
            ..ServerOverview::default()
        };
        let rows = problems(&o, &[("DJ".into(), "yt-dlp is old.".into())]);
        assert!(rows[0].severe && rows[0].detail.starts_with("3 times, last 20"));
        assert_eq!(rows[1].text, "DJ: yt-dlp is old.");
        assert!(!rows[1].severe);
    }

    #[test]
    fn caches_never_round_up_to_all() {
        let c = CacheStats {
            kind: CacheKind::Files,
            used_bytes: amount::GB,
            limit_bytes: 2 * amount::GB,
            hits: 9999,
            misses: 1,
        };
        let row = cache(&c);
        assert_eq!(row.detail, "99% of what was needed was in memory");
        assert_eq!((row.value.as_str(), row.level), ("1 GB of 2 GB", 0.5));
        assert_eq!(
            cache(&CacheStats {
                hits: 0,
                misses: 0,
                ..c
            })
            .detail,
            ""
        );
        let shares = memory_shares(&MemorySettings {
            total_mb: 4096,
            ..MemorySettings::default()
        });
        assert_eq!(
            shares,
            "Shared out as messages 614 MB, files 2 GB, preview pictures 409 MB, database 1 GB."
        );
    }

    #[test]
    fn a_release_that_did_not_start_is_not_offered() {
        let mut u = UpdateStatus {
            updater_found: true,
            latest: Some("11.0.0".into()),
            update_available: true,
            ..UpdateStatus::default()
        };
        assert!(can_update(&u));
        assert_eq!(update(&u), "11.0.0 can be installed.");
        u.rolled_back = true;
        assert!(!can_update(&u));
        assert!(update(&u).starts_with("11.0.0 did not start"));
        assert!(update(&UpdateStatus::default()).contains("DEPLOYMENT.md"));
    }

    #[test]
    fn leftover_files_say_when_the_list_is_cut() {
        let file = UnlistedFile {
            media_id: "m".into(),
            filename: " ".into(),
            byte_len: amount::MB,
            uploader: "Terry".into(),
            created_at_ms: 1_800_000_000_000,
        };
        assert!(
            unlisted_row(&file, true)
                .detail
                .starts_with("1 MB · Terry · 20")
        );
        assert_eq!(unlisted_row(&file, true).name, "Unnamed file");
        let mut u = UnlistedFiles {
            files: vec![file],
            total_files: 1,
            freeable_bytes: amount::MB,
        };
        assert_eq!(unlisted(&u), "1 file, 1 MB together.");
        u.total_files = 600;
        assert!(unlisted(&u).ends_with("These are the 1 largest."));
        assert_eq!(unlisted(&UnlistedFiles::default()), "There are none.");
    }
}
