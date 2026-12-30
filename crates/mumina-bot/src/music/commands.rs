//! Chat commands understood by `mumina-music-bot`.
//! Pure parsing only, so every command and edge case is unit-tested without a server.

use crate::commands::{SeekTarget, parse_timestamp};

/// Repeat / loop mode for the playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    One,
    All,
}

impl RepeatMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::One => "one",
            Self::All => "all",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" | "none" | "false" | "0" => Some(Self::Off),
            "one" | "track" | "song" | "single" | "1" => Some(Self::One),
            "all" | "queue" | "playlist" | "on" => Some(Self::All),
            _ => None,
        }
    }
}

/// One parsed music-bot chat command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicCommand {
    /// `!pause` — pause playback.
    Pause,
    /// `!stop` — stop playback (keeps playlist intact).
    Stop,
    /// `!play [{num}]` / `!p [{num}]` — resume / start playing, or jump to 1-based track `num`.
    Play(Option<usize>),
    /// `!skip` / `!next` — jump to the next song.
    Skip,
    /// `!prev` / `!back` — jump to the previous song.
    Previous,
    /// `!volume [{0..=100}]` — get or change playback volume.
    Volume(Option<u8>),
    /// `!now` / `!np` — display the current song and progress.
    Now,
    /// `!queue [{page}]` / `!q [{page}]` — display items in the playlist.
    Queue { page: Option<usize> },
    /// `!url {url}` — add a YouTube, SoundCloud, or other yt-dlp-supported URL.
    AddUrl(String),
    /// `!playlist {url} [{offset}]` — add playlist items starting from 1-based `offset` (default 1).
    AddPlaylist { url: String, offset: usize },
    /// `!play {keywords}` — add the best match on YouTube Music.
    PlaySong(String),
    /// `!yplay {keywords}` — search YouTube and add the first result to the playlist.
    YoutubePlay(String),
    /// `!seek <1:30 | +15 | -10>` — seek inside the current song.
    Seek(SeekTarget),
    /// `!remove {num}` / `!rm {num}` — remove 1-based track `num` from the playlist.
    Remove(usize),
    /// `!clear` — stop playback and empty the playlist.
    Clear,
    /// `!shuffle` — shuffle upcoming songs in the playlist.
    Shuffle,
    /// `!repeat [off|one|all]` / `!loop [off|one|all]` — get or set repeat mode.
    Repeat(Option<RepeatMode>),
    /// `!cache [query]` / `!saved [query]` — list or search locally cached songs.
    Saved(Option<String>),
    /// `!local <id|query>` — add a song directly from the local cache (no network).
    AddLocal(String),
    /// `!who` — list peers in the channel.
    Who,
    /// `!ping` — health check.
    Ping,
    /// `!help` — command reference.
    Help,
}

/// Help text posted for `!help` (`{p}` is replaced by the configured prefix).
pub const MUSIC_HELP_TEXT: &str = "\
Music commands:\n\
  {p}url <url> — add YouTube, SoundCloud, etc.\n\
  {p}playlist <url> [offset] — add a playlist starting from item #offset\n\
  {p}play <keywords> ({p}p) — add a song from YouTube Music\n\
  {p}yplay <keywords> — add the first YouTube video found\n\
  {p}play [num] — resume / start playing (or jump to #num)\n\
  {p}pause · {p}stop · {p}skip · {p}prev · {p}seek <1:30|+15|-10>\n\
  {p}volume [0-100] — get or set volume\n\
  {p}now ({p}np) — show current song · {p}queue [page] ({p}q) — show playlist\n\
  {p}remove <num> · {p}clear · {p}shuffle · {p}repeat [off|one|all]\n\
  {p}cache [query] — browse saved songs · {p}local <id|query> — queue from local cache";

fn strip_angle_brackets(raw: &str) -> &str {
    raw.trim()
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .map_or(raw.trim(), str::trim)
}

fn parse_positive_usize(raw: &str) -> Option<usize> {
    let n = raw.trim().parse::<usize>().ok()?;
    (n >= 1).then_some(n)
}

fn parse_seek_arg(arg: &str) -> Option<SeekTarget> {
    if let Some(fwd) = arg.strip_prefix('+') {
        return parse_timestamp(fwd).map(SeekTarget::Forward);
    }
    if let Some(back) = arg.strip_prefix('-') {
        return parse_timestamp(back).map(SeekTarget::Backward);
    }
    parse_timestamp(arg).map(SeekTarget::Absolute)
}

/// Parse `body` if it starts with `prefix`.
///
/// - `None`: ordinary chat message (not a known music command).
/// - `Some(Ok(cmd))`: valid command.
/// - `Some(Err(usage))`: malformed arguments; reply with `usage`.
#[must_use]
pub fn parse_music_command(prefix: &str, body: &str) -> Option<Result<MusicCommand, String>> {
    let rest = body.trim().strip_prefix(prefix)?;
    let mut parts = rest.trim().splitn(2, char::is_whitespace);
    let name = parts.next()?.to_ascii_lowercase();
    let arg = parts.next().map(str::trim).unwrap_or_default();
    let usage = |text: &str| Some(Err(format!("Usage: {prefix}{text}")));

    let cmd = match name.as_str() {
        "pause" => MusicCommand::Pause,
        "stop" => MusicCommand::Stop,
        "play" | "p" => {
            if arg.is_empty() {
                MusicCommand::Play(None)
            } else {
                match parse_positive_usize(arg) {
                    Some(num) => MusicCommand::Play(Some(num)),
                    None if arg.bytes().all(|b| b.is_ascii_digit()) => {
                        return usage("play [number | song]");
                    }
                    None => MusicCommand::PlaySong(arg.to_string()),
                }
            }
        }
        "skip" | "next" => MusicCommand::Skip,
        "prev" | "previous" | "back" => MusicCommand::Previous,
        "volume" | "vol" | "v" => {
            if arg.is_empty() {
                MusicCommand::Volume(None)
            } else {
                let cleaned = arg.trim().trim_end_matches('%').trim();
                match cleaned.parse::<u8>() {
                    Ok(v) if v <= 100 => MusicCommand::Volume(Some(v)),
                    _ => return usage("volume [0-100]"),
                }
            }
        }
        "now" | "np" | "nowplaying" => MusicCommand::Now,
        "queue" | "q" | "list" => {
            if arg.is_empty() {
                MusicCommand::Queue { page: None }
            } else {
                match parse_positive_usize(arg) {
                    Some(page) => MusicCommand::Queue { page: Some(page) },
                    None => return usage("queue [page]"),
                }
            }
        }
        "url" | "add" => {
            let url = strip_angle_brackets(arg);
            if url.is_empty() || url.contains(char::is_whitespace) {
                return usage("url <https://...>");
            }
            MusicCommand::AddUrl(url.to_string())
        }
        "playlist" | "pl" => {
            let mut tokens = arg.split_whitespace();
            let Some(raw_url) = tokens.next() else {
                return usage("playlist <url> [offset]");
            };
            let url = strip_angle_brackets(raw_url);
            if url.is_empty() {
                return usage("playlist <url> [offset]");
            }
            let offset = match tokens.next() {
                None => 1,
                Some(raw_off) => match parse_positive_usize(raw_off) {
                    Some(n) if tokens.next().is_none() => n,
                    _ => return usage("playlist <url> [offset] (offset must be >= 1)"),
                },
            };
            MusicCommand::AddPlaylist {
                url: url.to_string(),
                offset,
            }
        }
        "yplay" | "yt" | "search" => {
            if arg.is_empty() {
                return usage("yplay <keywords>");
            }
            MusicCommand::YoutubePlay(arg.to_string())
        }
        "seek" => match parse_seek_arg(arg) {
            Some(target) => MusicCommand::Seek(target),
            None => return usage("seek <1:30 | 90 | +15 | -10>"),
        },
        "remove" | "rm" | "del" => match parse_positive_usize(arg) {
            Some(num) => MusicCommand::Remove(num),
            None => return usage("remove <number>"),
        },
        "clear" => MusicCommand::Clear,
        "shuffle" => MusicCommand::Shuffle,
        "repeat" | "loop" => {
            if arg.is_empty() {
                MusicCommand::Repeat(None)
            } else {
                match RepeatMode::parse(arg) {
                    Some(mode) => MusicCommand::Repeat(Some(mode)),
                    None => return usage("repeat [off|one|all]"),
                }
            }
        }
        "cache" | "saved" => {
            if arg.is_empty() {
                MusicCommand::Saved(None)
            } else {
                MusicCommand::Saved(Some(arg.to_string()))
            }
        }
        "local" => {
            if arg.is_empty() {
                return usage("local <cache-id | search keywords>");
            }
            MusicCommand::AddLocal(arg.to_string())
        }
        "who" => MusicCommand::Who,
        "ping" => MusicCommand::Ping,
        "help" | "commands" => MusicCommand::Help,
        _ => return None,
    };

    Some(Ok(cmd))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_required_music_commands() {
        assert_eq!(parse_music_command("!", "just chatting"), None);
        assert_eq!(parse_music_command("!", "!notacmd"), None);
        assert_eq!(
            parse_music_command("!", "!pause"),
            Some(Ok(MusicCommand::Pause))
        );
        assert_eq!(
            parse_music_command("!", "!stop"),
            Some(Ok(MusicCommand::Stop))
        );
        assert_eq!(
            parse_music_command("!", "!play"),
            Some(Ok(MusicCommand::Play(None)))
        );
        assert_eq!(
            parse_music_command("!", "!p"),
            Some(Ok(MusicCommand::Play(None)))
        );
        assert_eq!(
            parse_music_command("!", "!play 3"),
            Some(Ok(MusicCommand::Play(Some(3))))
        );
        assert_eq!(
            parse_music_command("!", "!p 12"),
            Some(Ok(MusicCommand::Play(Some(12))))
        );
        assert!(matches!(parse_music_command("!", "!play 0"), Some(Err(_))));
        assert_eq!(
            parse_music_command("!", "!play 99 red balloons"),
            Some(Ok(MusicCommand::PlaySong("99 red balloons".into())))
        );

        assert_eq!(
            parse_music_command("!", "!skip"),
            Some(Ok(MusicCommand::Skip))
        );
        assert_eq!(
            parse_music_command("!", "!volume"),
            Some(Ok(MusicCommand::Volume(None)))
        );
        assert_eq!(
            parse_music_command("!", "!volume 75"),
            Some(Ok(MusicCommand::Volume(Some(75))))
        );
        assert_eq!(
            parse_music_command("!", "!volume 100%"),
            Some(Ok(MusicCommand::Volume(Some(100))))
        );
        assert_eq!(
            parse_music_command("!", "!volume 0"),
            Some(Ok(MusicCommand::Volume(Some(0))))
        );
        assert!(matches!(
            parse_music_command("!", "!volume 101"),
            Some(Err(_))
        ));
        assert!(matches!(
            parse_music_command("!", "!volume -5"),
            Some(Err(_))
        ));

        assert_eq!(
            parse_music_command("!", "!now"),
            Some(Ok(MusicCommand::Now))
        );
        assert_eq!(parse_music_command("!", "!np"), Some(Ok(MusicCommand::Now)));
        assert_eq!(
            parse_music_command("!", "!queue"),
            Some(Ok(MusicCommand::Queue { page: None }))
        );
        assert_eq!(
            parse_music_command("!", "!queue 2"),
            Some(Ok(MusicCommand::Queue { page: Some(2) }))
        );
        assert_eq!(
            parse_music_command("!", "!url <https://youtu.be/dQw4w9WgXcQ>"),
            Some(Ok(MusicCommand::AddUrl(
                "https://youtu.be/dQw4w9WgXcQ".into()
            )))
        );
        assert!(matches!(parse_music_command("!", "!url"), Some(Err(_))));
        assert_eq!(
            parse_music_command("!", "!playlist https://youtube.com/playlist?list=PL1"),
            Some(Ok(MusicCommand::AddPlaylist {
                url: "https://youtube.com/playlist?list=PL1".into(),
                offset: 1,
            }))
        );
        assert_eq!(
            parse_music_command("!", "!playlist https://youtube.com/playlist?list=PL1 5"),
            Some(Ok(MusicCommand::AddPlaylist {
                url: "https://youtube.com/playlist?list=PL1".into(),
                offset: 5,
            }))
        );
        assert!(matches!(
            parse_music_command("!", "!playlist https://youtube.com/playlist?list=PL1 0"),
            Some(Err(_))
        ));
        assert_eq!(
            parse_music_command("!", "!yplay daft punk around the world"),
            Some(Ok(MusicCommand::YoutubePlay(
                "daft punk around the world".into()
            )))
        );
        assert!(matches!(
            parse_music_command("!", "!yplay   "),
            Some(Err(_))
        ));
    }

    #[test]
    fn parses_extra_music_commands() {
        assert_eq!(
            parse_music_command("!", "!seek 1:30"),
            Some(Ok(MusicCommand::Seek(SeekTarget::Absolute(90_000))))
        );
        assert_eq!(
            parse_music_command("!", "!seek +15"),
            Some(Ok(MusicCommand::Seek(SeekTarget::Forward(15_000))))
        );
        assert_eq!(
            parse_music_command("!", "!remove 2"),
            Some(Ok(MusicCommand::Remove(2)))
        );
        assert_eq!(
            parse_music_command("!", "!repeat all"),
            Some(Ok(MusicCommand::Repeat(Some(RepeatMode::All))))
        );
        assert_eq!(
            parse_music_command("!", "!repeat"),
            Some(Ok(MusicCommand::Repeat(None)))
        );
        assert_eq!(
            parse_music_command("!", "!cache synthwave"),
            Some(Ok(MusicCommand::Saved(Some("synthwave".into()))))
        );
        assert_eq!(
            parse_music_command("!", "!local 4"),
            Some(Ok(MusicCommand::AddLocal("4".into())))
        );
    }
}
