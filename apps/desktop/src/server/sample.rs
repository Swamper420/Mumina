//! A busy server with long names, for the tests that render the pages.

use mumina_protocol::{
    BackupInfo, BackupSettings, CacheKind, CacheStats, ChangeEntry, ChannelInfo, DayUsage,
    FixedSettings, MemorySettings, MusicBotSettings, MusicSettingsReply, Problem, ServerOverview,
    ServerSettings, SettingsReply, Severity, Statistics, StorageShare, UnlistedFile, UnlistedFiles,
    UpdateStatus, YtDlpStatus,
};
use slint::ComponentHandle;

use super::amount::{GB, MB};
use super::{bot, model, put_overview, put_settings, stats, text};
use crate::ui_util::string_model;
use crate::{AppWindow, ServerState};

const LONG: &str = "Maximiliana Featherstonehaugh-Wo";
const NOON: u64 = 1_800_000_000_000;

pub fn overview() -> ServerOverview {
    let problem = |severity, text: &str, at_ms, count| Problem {
        severity,
        text: text.into(),
        at_ms,
        count,
    };
    ServerOverview {
        version: "10.2.0".into(),
        uptime_secs: 12 * 86_400,
        people_online: 128,
        people_in_voice: 96,
        bots_online: 2,
        accounts: 240,
        cpu_permille: 312,
        cpu_cores: 16,
        memory_used: 9 * GB,
        system_memory_total: 128 * GB,
        system_memory_available: 101 * GB,
        disk_free: 380 * GB,
        disk_total: 2000 * GB,
        bytes_in_per_sec: 12 * MB + 300_000,
        bytes_out_per_sec: 115 * MB,
        database_bytes: 850 * MB,
        media_bytes: 1300 * GB,
        media_limit_bytes: 1500 * GB,
        caches: [(3, 97), (31, 82), (1, 99), (4, 0)]
            .into_iter()
            .zip(CacheKind::ALL)
            .map(|((gb, hits), kind)| CacheStats {
                kind,
                used_bytes: gb * GB,
                limit_bytes: 32 * GB,
                hits,
                misses: if hits == 0 { 0 } else { 100 - hits },
            })
            .collect(),
        problems: vec![
            problem(
                Severity::Error,
                "10.3.0 did not start, so the version before it was put back.",
                None,
                1,
            ),
            problem(
                Severity::Warning,
                "Uploads take 1300.0 GB of the 1500.0 GB they may. New ones are refused when it is full.",
                Some(NOON),
                12,
            ),
        ],
        restart_in_secs: Some(45),
        restart_needed: true,
        update: UpdateStatus {
            updater_found: true,
            last_check_ms: Some(NOON),
            latest: Some("10.3.0".into()),
            server_version: Some("10.2.0".into()),
            bot_version: Some("10.2.0".into()),
            update_available: true,
            ..UpdateStatus::default()
        },
    }
}

pub fn settings() -> SettingsReply {
    SettingsReply {
        revision: 1,
        settings: ServerSettings {
            server_name: "The Friday Night Voice Server of Everyone We Know".into(),
            max_users: 200,
            max_upload_bytes: 4 * GB,
            max_media_storage_bytes: 1500 * GB,
            max_screen_share_bitrate_kbps: Some(50_000),
            allow_bots: true,
            public_host: Some("a-rather-long-host-name.voice.example.org".into()),
            games: true,
            racing: true,
            web_enabled: true,
            memory: MemorySettings {
                total_mb: 65_536,
                files_mb: Some(32_768),
                ..MemorySettings::default()
            },
            backups: BackupSettings::default(),
            ..ServerSettings::default()
        },
        fixed: FixedSettings {
            config_path: Some("/etc/mumina-server/mumina-server.toml".into()),
            data_dir: "/var/lib/mumina-server/a-rather-long-folder-name/data".into(),
            listen_addr: "[::]:7474".into(),
            web_listen_addr: "[::]:7443".into(),
            web_built: true,
            games_built: true,
            own_certificate: false,
            fingerprint: "ab".repeat(32),
            read_only: Some("The configuration file /etc/mumina-server.toml is read-only.".into()),
        },
        restart_needed: true,
    }
}

fn statistics() -> Statistics {
    let share = |name: &str, gb: u64, files| StorageShare {
        name: name.into(),
        bytes: gb * GB,
        files,
    };
    Statistics {
        days: (0..30u32)
            .map(|i| DayUsage {
                start_ms: NOON + u64::from(i) * 86_400_000,
                bytes_in: u64::from(i % 7 + 1) * GB,
                bytes_out: u64::from(i % 5 + 2) * 4 * GB,
                messages: i * 37 % 400,
                voice_minutes: i * 97 % 1500,
                peak_people: i % 9 * 13,
            })
            .collect(),
        storage_by_person: vec![
            share(LONG, 700, 12_345),
            share("Terry", 90, 300),
            share("Anna", 1, 1),
        ],
        storage_by_type: vec![share("Videos", 600, 1000), share("Pictures", 90, 9000)],
    }
}

pub fn fill(ui: &AppWindow) {
    let st = ui.global::<ServerState>();
    st.set_available(true);
    st.set_connected(true);
    st.set_restart_delays(string_model(text::RESTART_DELAYS.map(|(name, _)| name)));
    st.set_periods(string_model(stats::PERIODS.map(|(name, _)| name)));
    st.set_period(1);
    put_settings(&st, &settings());
    let warning = "yt-dlp 2026.08.01 is out of date, so songs may not load.";
    put_overview(&st, &overview(), &[("MusicBot".into(), warning.into())]);

    let files = UnlistedFiles {
        files: (0..6)
            .map(|i| UnlistedFile {
                media_id: i.to_string(),
                filename: "a holiday video with a name that goes on for quite a while.mp4".into(),
                byte_len: (40 - i) * MB,
                uploader: LONG.into(),
                created_at_ms: NOON,
            })
            .collect(),
        total_files: 640,
        freeable_bytes: 7 * GB,
    };
    st.set_unlisted_text(text::unlisted(&files).into());
    let rows = files.files.iter().map(|f| text::unlisted_row(f, true));
    st.set_unlisted(model(rows.collect()));
    st.set_unlisted_ready(true);
    st.set_unlisted_chosen(6);
    st.set_chosen_text("Delete 6 (225 MB)...".into());

    let backup = |i: u64| BackupInfo {
        name: format!("2026-12-{:02}-180500-automatic.mumina-backup", 30 - i),
        created_at_ms: NOON - i * 86_400_000,
        bytes: 850 * MB,
        automatic: i > 0,
    };
    st.set_backups(model(
        (0..5).map(|i| text::backup_row(&backup(i))).collect(),
    ));
    st.set_backups_ready(true);

    let s = statistics();
    st.set_charts(model(stats::charts(&s)));
    st.set_by_person(model(stats::shares(&s.storage_by_person)));
    st.set_by_type(model(stats::shares(&s.storage_by_type)));
    st.set_statistics_ready(true);

    let change = |id| ChangeEntry {
        id,
        at_ms: NOON,
        who: LONG.into(),
        what: "Memory for caches: 128 MB → 65536 MB, of which files 32768 MB".into(),
    };
    st.set_changes(model(
        (0..12).map(|i| text::change_row(&change(i))).collect(),
    ));
    st.set_changes_ready(true);
    st.set_more_changes(true);

    let reply = MusicSettingsReply {
        settings: MusicBotSettings {
            channel_id: Some(2),
            cache_limit_mb: 20 * 1024,
            ..MusicBotSettings::default()
        },
        has_cookies: true,
        ytdlp: YtDlpStatus {
            version: Some("2026.08.01".into()),
            latest: Some("2026.12.05".into()),
            error: Some("Downloading yt-dlp failed: the connection was closed.".into()),
            ..YtDlpStatus::default()
        },
        ..MusicSettingsReply::default()
    };
    let music = ChannelInfo {
        id: 2,
        name: "Music and Other Noise".into(),
        description: String::new(),
        position: 0,
        is_default: false,
    };
    st.set_bots(string_model(["MusicBot", "Second Bot"]));
    bot::sample(&st, &reply, &[music]);
}
