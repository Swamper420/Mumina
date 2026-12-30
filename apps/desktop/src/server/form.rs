//! `ServerSettings` as the text fields and check boxes of the settings pages, and back.

use mumina_protocol::{BackupSettings, MemorySettings, ServerSettings, UpdateMode};

use super::amount;
use crate::ServerData;

/// Days between automatic backups.
const PERIODS: [(u16, &str); 6] = [
    (0, "Never"),
    (1, "Every day"),
    (3, "Every 3 days"),
    (7, "Every week"),
    (14, "Every 2 weeks"),
    (30, "Every 30 days"),
];
/// What the server takes for one screen share.
const SHARE_KBPS: std::ops::RangeInclusive<u32> = 633..=1_000_000;

/// The choices, with the one from the configuration file at the end if it is another.
pub fn periods(every_days: u16) -> Vec<String> {
    let mut names: Vec<String> = PERIODS.iter().map(|(_, name)| (*name).into()).collect();
    if !PERIODS.iter().any(|(days, _)| *days == every_days) {
        names.push(format!("Every {every_days} days"));
    }
    names
}

fn mbits(kbps: u32) -> String {
    (f64::from(kbps) / 1000.0).to_string()
}

pub fn to_data(s: &ServerSettings) -> ServerData {
    let own = |mb: Option<u32>| mb.map(amount::write_mb).unwrap_or_default().into();
    let m = &s.memory;
    let limits = [m.messages_mb, m.files_mb, m.thumbnails_mb, m.database_mb];
    let period = PERIODS
        .iter()
        .position(|(days, _)| *days == s.backups.every_days)
        .unwrap_or(PERIODS.len());
    ServerData {
        name: s.server_name.clone().into(),
        max_users: match s.max_users {
            0 => String::new(),
            n => n.to_string(),
        }
        .into(),
        upload_limit: amount::write(s.max_upload_bytes).into(),
        storage_limit: amount::write(s.max_media_storage_bytes).into(),
        share_limit: s
            .max_screen_share_bitrate_kbps
            .map(mbits)
            .unwrap_or_default()
            .into(),
        allow_bots: s.allow_bots,
        member_invites: s.allow_member_invites,
        public_host: s.public_host.clone().unwrap_or_default().into(),
        games: s.games,
        racing: s.racing,
        draw: s.draw,
        chickens: s.chickens,
        web: s.web_enabled,
        web_url: s.web_public_url.clone().unwrap_or_default().into(),
        memory: amount::write_mb(m.total_mb).into(),
        own_caches: limits.iter().any(Option::is_some),
        cache_messages: own(m.messages_mb),
        cache_files: own(m.files_mb),
        cache_thumbnails: own(m.thumbnails_mb),
        cache_database: own(m.database_mb),
        backup_period: i32::try_from(period).unwrap_or(0),
        backup_keep: i32::from(s.backups.keep),
        backup_first: s.backups.before_updates,
        updates_by_hand: s.update_mode == UpdateMode::Manual,
    }
}

/// The memory part alone, for the text below it.
pub fn memory(d: &ServerData, old: &MemorySettings) -> Result<MemorySettings, String> {
    let total_mb = amount::read_mb(&d.memory, old.total_mb)
        .ok_or("Memory: write an amount like 512 MB or 4 GB.")?;
    let mut limits = [None; 4];
    if d.own_caches {
        let before = [
            old.messages_mb,
            old.files_mb,
            old.thumbnails_mb,
            old.database_mb,
        ];
        for (i, text) in amount::cache_fields(d).into_iter().enumerate() {
            limits[i] = amount::read_optional_mb(text, before[i])
                .ok_or("Memory: write each limit like 512 MB, or leave it empty.")?;
        }
    }
    let [messages_mb, files_mb, thumbnails_mb, database_mb] = limits;
    let memory = MemorySettings {
        total_mb,
        messages_mb,
        files_mb,
        thumbnails_mb,
        database_mb,
    };
    if total_mb < MemorySettings::MIN_TOTAL_MB {
        return Err(format!(
            "Memory: the caches need at least {} MB.",
            MemorySettings::MIN_TOTAL_MB
        ));
    }
    let sum: u64 = memory.limits_mb().iter().map(|mb| u64::from(*mb)).sum();
    if sum > u64::from(total_mb) {
        return Err("Memory: the single caches are larger than all of them together.".into());
    }
    Ok(memory)
}

/// The settings the form describes, or what is wrong with it. `old` is what the form was filled
/// with. The server checks everything again.
pub fn read(d: &ServerData, old: &ServerSettings) -> Result<ServerSettings, String> {
    let text = |t: &str| {
        let t = t.trim();
        (!t.is_empty()).then(|| t.to_string())
    };
    let server_name = text(&d.name).ok_or("The server needs a name.")?;
    if server_name.chars().count() > 64 {
        return Err("The name can have at most 64 characters.".into());
    }
    let max_users = match text(&d.max_users) {
        None => 0,
        Some(n) => n
            .parse()
            .map_err(|_| "Most people at once: write a number up to 65535, or nothing.")?,
    };
    let max_upload_bytes = amount::read(&d.upload_limit, old.max_upload_bytes)
        .ok_or("Largest upload: write an amount like 500 MB or 4 GB.")?;
    if max_upload_bytes < amount::MB {
        return Err("Largest upload: at least 1 MB.".into());
    }
    let max_media_storage_bytes = amount::read(&d.storage_limit, old.max_media_storage_bytes)
        .ok_or("All uploads together: write an amount like 100 GB.")?;
    if max_media_storage_bytes < max_upload_bytes {
        return Err("All uploads together: at least as much as the largest upload.".into());
    }
    let max_screen_share_bitrate_kbps = match text(&d.share_limit) {
        None => None,
        Some(t) => Some(share_kbps(&t, old.max_screen_share_bitrate_kbps)?),
    };
    let public_host = text(&d.public_host);
    if public_host
        .as_deref()
        .is_some_and(|h| h.contains('/') || h.contains(char::is_whitespace))
    {
        return Err("Public address: only a name or an IP address, like chat.example.org.".into());
    }
    let web_public_url = text(&d.web_url);
    if web_public_url
        .as_deref()
        .is_some_and(|u| !(u.starts_with("https://") || u.starts_with("http://")))
    {
        return Err("Web address: it has to begin with https://.".into());
    }
    let every_days = usize::try_from(d.backup_period)
        .ok()
        .and_then(|i| PERIODS.get(i))
        .map_or(old.backups.every_days, |(days, _)| *days);
    Ok(ServerSettings {
        server_name,
        max_users,
        max_upload_bytes,
        max_media_storage_bytes,
        max_screen_share_bitrate_kbps,
        allow_bots: d.allow_bots,
        allow_member_invites: d.member_invites,
        public_host,
        games: d.games,
        racing: d.racing,
        draw: d.draw,
        chickens: d.chickens,
        web_enabled: d.web,
        web_public_url,
        memory: memory(d, &old.memory)?,
        backups: BackupSettings {
            every_days,
            keep: u16::try_from(d.backup_keep).unwrap_or(1).max(1),
            before_updates: d.backup_first,
        },
        update_mode: if d.updates_by_hand {
            UpdateMode::Manual
        } else {
            UpdateMode::WhenIdle
        },
    })
}

fn share_kbps(text: &str, old: Option<u32>) -> Result<u32, String> {
    if let Some(old) = old.filter(|old| mbits(*old) == text) {
        return Ok(old);
    }
    let wrong = "One screen share: write 0.7 to 1000 Mbit/s, or nothing.";
    let mbits: f64 = text.replace(',', ".").parse().map_err(|_| wrong)?;
    let kbps = (mbits * 1000.0).round() as u32;
    if SHARE_KBPS.contains(&kbps) {
        Ok(kbps)
    } else {
        Err(wrong.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> ServerSettings {
        ServerSettings {
            server_name: "Friday Night".into(),
            max_users: 0,
            max_upload_bytes: 5_000_000_001,
            max_media_storage_bytes: 123_456_789_012,
            max_screen_share_bitrate_kbps: Some(12_345),
            allow_bots: true,
            public_host: Some("chat.example.org".into()),
            memory: MemorySettings {
                total_mb: 4000,
                files_mb: Some(1234),
                ..MemorySettings::default()
            },
            backups: BackupSettings {
                every_days: 5,
                keep: 90,
                before_updates: false,
            },
            update_mode: UpdateMode::Manual,
            ..ServerSettings::default()
        }
    }

    #[test]
    fn a_form_nobody_touched_changes_nothing() {
        for s in [
            settings(),
            ServerSettings {
                server_name: "A".into(),
                max_upload_bytes: amount::GB,
                max_media_storage_bytes: 9 * amount::GB,
                ..ServerSettings::default()
            },
        ] {
            assert_eq!(read(&to_data(&s), &s), Ok(s));
        }
        assert_eq!(periods(5).last().map(String::as_str), Some("Every 5 days"));
        assert_eq!(periods(1).len(), PERIODS.len());
    }

    #[test]
    fn what_was_typed_is_read() {
        let old = settings();
        let mut d = to_data(&old);
        d.max_users = " 40 ".into();
        d.upload_limit = "2 GB".into();
        d.share_limit = "7,5".into();
        d.public_host = " ".into();
        d.own_caches = false;
        d.memory = "8 GB".into();
        d.backup_period = 0;
        let new = read(&d, &old).unwrap();
        assert_eq!(new.max_users, 40);
        assert_eq!(new.max_upload_bytes, 2 * amount::GB);
        assert_eq!(new.max_screen_share_bitrate_kbps, Some(7500));
        assert_eq!(new.public_host, None);
        assert_eq!((new.memory.total_mb, new.memory.files_mb), (8192, None));
        assert_eq!(new.backups.every_days, 0);
    }

    #[test]
    fn mistakes_are_named() {
        let old = settings();
        let wrong = |change: fn(&mut ServerData), begins: &str| {
            let mut d = to_data(&old);
            change(&mut d);
            let problem = read(&d, &old).unwrap_err();
            assert!(problem.starts_with(begins), "{problem}");
        };
        wrong(|d| d.name = " ".into(), "The server needs");
        wrong(|d| d.max_users = "many".into(), "Most people");
        wrong(|d| d.upload_limit = "500".into(), "Largest upload");
        wrong(|d| d.storage_limit = "1 GB".into(), "All uploads");
        wrong(|d| d.share_limit = "0.1".into(), "One screen share");
        wrong(|d| d.public_host = "http://a".into(), "Public address");
        wrong(|d| d.web_url = "a.example".into(), "Web address");
        wrong(|d| d.memory = "8 MB".into(), "Memory: the caches need");
        wrong(|d| d.cache_files = "9 GB".into(), "Memory: the single");
        wrong(|d| d.cache_database = "x".into(), "Memory: write each");
    }
}
