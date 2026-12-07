//! Chat commands understood by the `mumina-bot` CLI (`!watch`, `!pause`, `!seek 1:30`, ...).
//! Pure parsing only, so it is unit-tested without a server.

/// One parsed chat command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotCommand {
    Help,
    Ping,
    /// List playable files in the bot's media folder.
    Videos,
    /// Start a watch party.
    Watch(WatchTarget),
    Pause,
    Resume,
    Seek(SeekTarget),
    /// End the watch party.
    Stop,
    /// Play a media-folder file's sound into the voice channel.
    Say(String),
    /// Stop talking.
    Hush,
    /// Repeat back what each person says (proves the bot hears).
    Echo(bool),
    /// Who is in the channel.
    Who,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchTarget {
    /// The newest video/audio attachment posted in the channel.
    LastAttachment,
    /// A file from the media folder, by list number (1-based) or name.
    Local(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekTarget {
    Absolute(u64),
    Forward(u64),
    Backward(u64),
}

impl SeekTarget {
    /// Resolve against the current position (clamped at zero).
    #[must_use]
    pub fn resolve(self, current_ms: u64) -> u64 {
        match self {
            Self::Absolute(ms) => ms,
            Self::Forward(ms) => current_ms.saturating_add(ms),
            Self::Backward(ms) => current_ms.saturating_sub(ms),
        }
    }
}

/// Help text posted for `!help` (`{p}` is replaced by the prefix).
pub const HELP_TEXT: &str = "Commands: {p}watch <number|name> (from {p}videos) or {p}watch last \
(newest video in chat) · {p}pause · {p}resume · {p}seek <1:30 | +30 | -10> · {p}stop · \
{p}say <number|name> · {p}hush · {p}echo on|off · {p}who · {p}ping";

/// Parse `body` if it starts with `prefix`. `None`: not a command. `Some(Err)`: a malformed
/// command whose error message should be shown to the user.
#[must_use]
pub fn parse_command(prefix: &str, body: &str) -> Option<Result<BotCommand, String>> {
    let rest = body.trim().strip_prefix(prefix)?;
    let mut parts = rest.trim().splitn(2, char::is_whitespace);
    let name = parts.next()?.to_ascii_lowercase();
    let arg = parts.next().map(str::trim).unwrap_or_default();
    let usage = |text: &str| Some(Err(format!("Usage: {prefix}{text}")));
    let cmd = match name.as_str() {
        "help" | "commands" => BotCommand::Help,
        "ping" => BotCommand::Ping,
        "videos" | "list" | "media" => BotCommand::Videos,
        "watch" | "play" | "party" => match arg {
            "" => return usage("watch <number|name> or watch last"),
            "last" | "latest" => BotCommand::Watch(WatchTarget::LastAttachment),
            other => BotCommand::Watch(WatchTarget::Local(other.to_string())),
        },
        "pause" => BotCommand::Pause,
        "resume" | "unpause" | "continue" => BotCommand::Resume,
        "seek" | "goto" => match parse_seek(arg) {
            Some(target) => BotCommand::Seek(target),
            None => return usage("seek <1:30 | 90 | +30 | -10>"),
        },
        "stop" | "end" => BotCommand::Stop,
        "say" | "sound" => {
            if arg.is_empty() {
                return usage("say <number|name>");
            }
            BotCommand::Say(arg.to_string())
        }
        "hush" | "quiet" | "shutup" => BotCommand::Hush,
        "echo" => match arg.to_ascii_lowercase().as_str() {
            "on" | "" => BotCommand::Echo(true),
            "off" => BotCommand::Echo(false),
            _ => return usage("echo on|off"),
        },
        "who" => BotCommand::Who,
        _ => return None,
    };
    Some(Ok(cmd))
}

fn parse_seek(arg: &str) -> Option<SeekTarget> {
    if let Some(fwd) = arg.strip_prefix('+') {
        return parse_timestamp(fwd).map(SeekTarget::Forward);
    }
    if let Some(back) = arg.strip_prefix('-') {
        return parse_timestamp(back).map(SeekTarget::Backward);
    }
    parse_timestamp(arg).map(SeekTarget::Absolute)
}

/// `"90"`, `"1:30"`, `"1:02:03"` (optionally with a fractional seconds part) → milliseconds.
#[must_use]
pub fn parse_timestamp(raw: &str) -> Option<u64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let parts: Vec<&str> = raw.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let (secs_part, whole) = parts.split_last()?;
    let seconds: f64 = secs_part.parse().ok()?;
    if !seconds.is_finite() || seconds < 0.0 || (!whole.is_empty() && seconds >= 60.0) {
        return None;
    }
    let mut total_minutes: u64 = 0;
    for (i, part) in whole.iter().enumerate() {
        let v: u64 = part.parse().ok()?;
        if i > 0 && v >= 60 {
            return None;
        }
        total_minutes = total_minutes.checked_mul(60)?.checked_add(v)?;
    }
    let ms = total_minutes
        .checked_mul(60_000)?
        .checked_add((seconds * 1000.0).round() as u64)?;
    Some(ms)
}

/// `65_000` → `"1:05"`, `3_725_000` → `"1:02:05"`.
#[must_use]
pub fn format_timestamp(ms: u64) -> String {
    let total = ms / 1000;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands_and_ignores_chatter() {
        assert_eq!(parse_command("!", "hello there"), None);
        assert_eq!(parse_command("!", "!unknown"), None);
        assert_eq!(parse_command("!", " !PING "), Some(Ok(BotCommand::Ping)));
        assert_eq!(
            parse_command("!", "!watch last"),
            Some(Ok(BotCommand::Watch(WatchTarget::LastAttachment)))
        );
        assert_eq!(
            parse_command("!", "!watch  Big Buck Bunny.mp4"),
            Some(Ok(BotCommand::Watch(WatchTarget::Local(
                "Big Buck Bunny.mp4".into()
            ))))
        );
        assert!(matches!(parse_command("!", "!watch"), Some(Err(_))));
        assert_eq!(
            parse_command("!", "!seek 1:30"),
            Some(Ok(BotCommand::Seek(SeekTarget::Absolute(90_000))))
        );
        assert_eq!(
            parse_command("!", "!seek +15"),
            Some(Ok(BotCommand::Seek(SeekTarget::Forward(15_000))))
        );
        assert_eq!(
            parse_command("!", "!seek -1:00"),
            Some(Ok(BotCommand::Seek(SeekTarget::Backward(60_000))))
        );
        assert!(matches!(parse_command("!", "!seek soon"), Some(Err(_))));
        assert_eq!(
            parse_command("!", "!echo off"),
            Some(Ok(BotCommand::Echo(false)))
        );
        assert_eq!(
            parse_command("bot ", "bot stop"),
            Some(Ok(BotCommand::Stop))
        );
    }

    #[test]
    fn timestamps_round_trip() {
        assert_eq!(parse_timestamp("90"), Some(90_000));
        assert_eq!(parse_timestamp("1:30"), Some(90_000));
        assert_eq!(parse_timestamp("1:02:03"), Some(3_723_000));
        assert_eq!(parse_timestamp("0:01.5"), Some(1_500));
        assert_eq!(parse_timestamp("1:75"), None);
        assert_eq!(parse_timestamp("1:2:3:4"), None);
        assert_eq!(parse_timestamp("abc"), None);
        assert_eq!(format_timestamp(65_000), "1:05");
        assert_eq!(format_timestamp(3_725_000), "1:02:05");
        assert_eq!(SeekTarget::Backward(5_000).resolve(2_000), 0);
        assert_eq!(SeekTarget::Forward(5_000).resolve(2_000), 7_000);
    }
}
