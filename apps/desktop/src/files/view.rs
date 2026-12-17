//! Pure view logic of the Files window: file kinds, type labels, filtering, sorting and the
//! navigation counts.

use mumina_client_core::SharedFileView;

/// `FileTile.kind` / category ids (0 is "All files").
pub const IMAGE: i32 = 1;
pub const VIDEO: i32 = 2;
pub const AUDIO: i32 = 3;
pub const DOCUMENT: i32 = 4;
pub const ARCHIVE: i32 = 5;
pub const OTHER: i32 = 6;

pub const CATEGORIES: [(i32, &str); 7] = [
    (0, "All files"),
    (IMAGE, "Images"),
    (VIDEO, "Videos"),
    (AUDIO, "Music & audio"),
    (DOCUMENT, "Documents"),
    (ARCHIVE, "Archives"),
    (OTHER, "Other"),
];

pub const SORT_OPTIONS: [&str; 12] = [
    "Newest first",
    "Oldest first",
    "Name A-Z",
    "Name Z-A",
    "Largest first",
    "Smallest first",
    "Recently modified",
    "Modified oldest",
    "Highest resolution",
    "Lowest resolution",
    "Longest first",
    "Shortest first",
];

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

/// The kind of a file from its MIME type, falling back to its extension.
#[must_use]
pub fn kind_of(mime: &str, name: &str) -> i32 {
    let mime = mime.to_ascii_lowercase();
    let ext = extension(name);
    if mime.starts_with("image/") {
        return IMAGE;
    }
    if mime.starts_with("video/") {
        return VIDEO;
    }
    if mime.starts_with("audio/") {
        return AUDIO;
    }
    let archive_mime = [
        "application/zip",
        "application/x-7z-compressed",
        "application/x-rar-compressed",
        "application/vnd.rar",
        "application/x-tar",
        "application/gzip",
        "application/x-gzip",
        "application/x-bzip2",
        "application/x-xz",
        "application/zstd",
    ];
    if archive_mime.contains(&mime.as_str()) {
        return ARCHIVE;
    }
    let document_mime = mime.starts_with("text/")
        || mime == "application/pdf"
        || mime == "application/rtf"
        || mime == "application/json"
        || mime == "application/epub+zip"
        || mime == "application/msword"
        || mime.starts_with("application/vnd.openxmlformats-officedocument")
        || mime.starts_with("application/vnd.oasis.opendocument")
        || mime.starts_with("application/vnd.ms-");
    if document_mime {
        return DOCUMENT;
    }
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "tif" | "tiff" | "heic"
        | "avif" | "ico" => IMAGE,
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "flv" | "ts" => VIDEO,
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" | "wma" | "aiff" | "aif"
        | "mid" | "midi" => AUDIO,
        "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" => ARCHIVE,
        "pdf" | "txt" | "md" | "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "csv"
        | "ppt" | "pptx" | "odp" | "epub" | "json" | "log" => DOCUMENT,
        _ => OTHER,
    }
}

/// "PNG image", "FLAC audio", "PDF document", ...
#[must_use]
pub fn type_label(kind: i32, name: &str) -> String {
    let ext = extension(name).to_ascii_uppercase();
    let noun = match kind {
        IMAGE => "image",
        VIDEO => "video",
        AUDIO => "audio",
        DOCUMENT => "document",
        ARCHIVE => "archive",
        _ => "file",
    };
    if ext.is_empty() || ext.len() > 5 {
        let mut s = noun.to_string();
        if let Some(first) = s.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        s
    } else {
        format!("{ext} {noun}")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    pub category: i32,
    /// Channel id, or -1 for all.
    pub folder: i32,
    pub query: String,
    pub sort: usize,
    pub show_bots: bool,
    pub library_only: bool,
    pub mine: bool,
    pub recent: bool,
    pub accessed: Option<Vec<String>>,
}

enum Term {
    Size(char, u64),
    From(String),
    Ext(String),
    Date(bool, jiff::civil::Date),
    Word(Vec<char>),
    Invalid,
}
fn tokens(query: &str) -> Vec<Term> {
    query
        .to_lowercase()
        .split_whitespace()
        .map(|t| {
            if let Some(ext) = t.strip_prefix("ext:") {
                return Term::Ext(ext.trim_start_matches('.').into());
            }
            if let Some(name) = t.strip_prefix("from:") {
                return Term::From(name.into());
            }
            if let Some(date) = t
                .strip_prefix("after:")
                .or_else(|| t.strip_prefix("before:"))
            {
                return date
                    .parse::<jiff::civil::Date>()
                    .map_or(Term::Invalid, |d| Term::Date(t.starts_with("after:"), d));
            }
            if let Some(size) = t.strip_prefix("size:") {
                let op = size.chars().next().unwrap_or('=');
                let number = size.trim_start_matches(['>', '<', '=']);
                let n = number
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(number.len());
                let factor = match &number[n..] {
                    "" | "b" => 1,
                    "kb" | "kib" => 1024,
                    "mb" | "mib" => 1024 * 1024,
                    "gb" | "gib" => 1024 * 1024 * 1024,
                    _ => return Term::Invalid,
                };
                return number[..n]
                    .parse::<u64>()
                    .ok()
                    .and_then(|v| v.checked_mul(factor))
                    .map_or(Term::Invalid, |v| Term::Size(op, v));
            }
            Term::Word(t.chars().collect())
        })
        .collect()
}
fn matches_query(file: &SharedFileView, channel: &str, tokens: &[Term]) -> bool {
    tokens.iter().all(|term| match term {
        Term::Invalid => false,
        Term::Size(op, v) => match op {
            '>' => file.byte_len > *v,
            '<' => file.byte_len < *v,
            _ => file.byte_len == *v,
        },
        Term::From(name) => file.uploader_nickname.to_lowercase().contains(name),
        Term::Ext(ext) => extension(&file.filename) == *ext,
        Term::Date(after, date) => jiff::Timestamp::from_millisecond(file.created_at_unix_ms)
            .is_ok_and(|t| {
                (t.to_zoned_datetime(jiff::tz::TimeZone::system()).date() >= *date) == *after
            }),
        Term::Word(word) => {
            let kind = kind_of(&file.mime_type, &file.filename);
            [
                &file.filename,
                &file.uploader_nickname,
                &file.mime_type,
                &type_label(kind, &file.filename),
                &format!("#{channel}"),
            ]
            .iter()
            .any(|text| mumina_protocol::search::match_token(text, word).is_some())
        }
    })
}

/// Filters other than category and folder (they get their own counts).
fn passes_base(
    file: &SharedFileView,
    f: &Filters,
    tokens: &[Term],
    channel_name: &dyn Fn(u16) -> String,
) -> bool {
    (f.show_bots || !file.uploader_is_bot || file.own)
        && (!f.mine || file.own)
        && (!f.recent
            || file.created_at_unix_ms >= jiff::Timestamp::now().as_millisecond() - 604_800_000)
        && f.accessed
            .as_ref()
            .is_none_or(|ids| ids.contains(&file.media_id))
        && (!f.library_only || file.in_library)
        && matches_query(file, &channel_name(file.channel_id), tokens)
}

fn in_folder(file: &SharedFileView, folder: i32) -> bool {
    folder < 0 || i32::from(file.channel_id) == folder
}

fn in_category(file: &SharedFileView, category: i32) -> bool {
    category == 0 || kind_of(&file.mime_type, &file.filename) == category
}

/// The files to show, in display order.
#[must_use]
pub fn visible<'a>(
    files: &'a [SharedFileView],
    f: &Filters,
    channel_name: &dyn Fn(u16) -> String,
) -> Vec<&'a SharedFileView> {
    let tokens = tokens(&f.query);
    let mut out: Vec<&SharedFileView> = files
        .iter()
        .filter(|file| {
            passes_base(file, f, &tokens, channel_name)
                && in_folder(file, f.folder)
                && in_category(file, f.category)
        })
        .collect();
    let by_name = |a: &&SharedFileView, b: &&SharedFileView| {
        a.filename
            .to_lowercase()
            .cmp(&b.filename.to_lowercase())
            .then_with(|| a.media_id.cmp(&b.media_id))
    };
    let newest = |a: &&SharedFileView, b: &&SharedFileView| {
        b.created_at_unix_ms
            .cmp(&a.created_at_unix_ms)
            .then_with(|| a.media_id.cmp(&b.media_id))
    };
    match f.sort {
        1 => out.sort_by(|a, b| newest(b, a)),
        2 => out.sort_by(by_name),
        3 => out.sort_by(|a, b| by_name(b, a)),
        4 => out.sort_by(|a, b| b.byte_len.cmp(&a.byte_len).then_with(|| newest(a, b))),
        5 => out.sort_by(|a, b| a.byte_len.cmp(&b.byte_len).then_with(|| newest(a, b))),
        6..=11 => out.sort_by(|a, b| {
            let key = |v: &SharedFileView| match f.sort {
                6 | 7 => v.details.modified_ms.map(i128::from),
                8 | 9 => v
                    .details
                    .dimensions
                    .map(|(w, h)| i128::from(w) * i128::from(h)),
                _ => v.details.duration_ms.map(i128::from),
            };
            match (key(a), key(b)) {
                (Some(x), Some(y)) => {
                    if f.sort.is_multiple_of(2) {
                        y.cmp(&x)
                    } else {
                        x.cmp(&y)
                    }
                }
                (x, y) => y.cmp(&x),
            }
            .then_with(|| newest(a, b))
        }),
        _ => out.sort_by(newest),
    }
    if let Some(ids) = &f.accessed {
        out.sort_by_key(|file| ids.iter().position(|id| *id == file.media_id));
    }
    out
}

/// Files per category (within the chosen folder) and per folder (within the chosen category).
#[must_use]
pub fn counts(
    files: &[SharedFileView],
    f: &Filters,
    channel_name: &dyn Fn(u16) -> String,
) -> (
    Vec<(i32, usize)>,
    std::collections::BTreeMap<u16, usize>,
    usize,
) {
    let tokens = tokens(&f.query);
    let mut by_category = vec![0usize; CATEGORIES.len()];
    let mut by_folder = std::collections::BTreeMap::new();
    let mut all_folders = 0usize;
    for file in files
        .iter()
        .filter(|file| passes_base(file, f, &tokens, channel_name))
    {
        if in_folder(file, f.folder) {
            by_category[0] += 1;
            let kind = kind_of(&file.mime_type, &file.filename);
            if let Some(slot) = usize::try_from(kind)
                .ok()
                .and_then(|k| by_category.get_mut(k))
            {
                *slot += 1;
            }
        }
        if in_category(file, f.category) {
            all_folders += 1;
            *by_folder.entry(file.channel_id).or_insert(0) += 1;
        }
    }
    let categories = CATEGORIES
        .iter()
        .zip(by_category)
        .map(|((id, _), n)| (*id, n))
        .collect();
    (categories, by_folder, all_folders)
}

/// "Library · posted in chat", for the details pane.
#[must_use]
pub fn where_text(file: &SharedFileView) -> String {
    match (file.in_library, file.message_id.is_some()) {
        (true, true) => "In the library and posted in chat".to_string(),
        (true, false) => "In the library".to_string(),
        (false, _) => "Attached to a chat message".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, mime: &str, channel: u16, created: i64, len: u64) -> SharedFileView {
        SharedFileView {
            details: Default::default(),
            media_id: format!("{name}-{created}"),
            filename: name.into(),
            mime_type: mime.into(),
            byte_len: len,
            channel_id: channel,
            uploader_nickname: "Alice".into(),
            uploader_fingerprint: String::new(),
            uploader_is_bot: false,
            own: false,
            can_manage: false,
            created_at_unix_ms: created,
            in_library: true,
            message_id: None,
        }
    }

    fn names(files: &[&SharedFileView]) -> Vec<String> {
        files.iter().map(|f| f.filename.clone()).collect()
    }

    fn channel(id: u16) -> String {
        if id == 1 {
            "Lobby".into()
        } else {
            "Music".into()
        }
    }

    #[test]
    fn kinds_come_from_the_mime_type_then_the_extension() {
        assert_eq!(kind_of("image/png", "a.bin"), IMAGE);
        assert_eq!(kind_of("video/mp4", "a"), VIDEO);
        assert_eq!(kind_of("audio/flac", "a"), AUDIO);
        assert_eq!(kind_of("application/zip", "a"), ARCHIVE);
        assert_eq!(kind_of("application/pdf", "a"), DOCUMENT);
        assert_eq!(kind_of("text/plain", "notes"), DOCUMENT);
        assert_eq!(kind_of("application/octet-stream", "Song.MP3"), AUDIO);
        assert_eq!(kind_of("application/octet-stream", "clip.mkv"), VIDEO);
        assert_eq!(kind_of("application/octet-stream", "backup.7z"), ARCHIVE);
        assert_eq!(kind_of("application/octet-stream", "game.exe"), OTHER);
        assert_eq!(kind_of("application/octet-stream", "README"), OTHER);
    }

    #[test]
    fn type_labels_use_the_extension() {
        assert_eq!(type_label(IMAGE, "cat.png"), "PNG image");
        assert_eq!(type_label(AUDIO, "a.flac"), "FLAC audio");
        assert_eq!(type_label(OTHER, "README"), "File");
        assert_eq!(type_label(DOCUMENT, "x.averylongext"), "Document");
    }

    #[test]
    fn structured_search_and_unknown_metadata() {
        let mut clip = file("holiday.mp4", "video/mp4", 1, 100, 2_000_000);
        clip.details.duration_ms = Some(300);
        let files = [file("readme", "text/plain", 1, 200, 5), clip];
        let mut f = Filters {
            folder: -1,
            query: "holdiay ext:MP4 from:ali size:>1MB before:2025-01-01".into(),
            ..Default::default()
        };
        assert_eq!(names(&visible(&files, &f, &channel)), ["holiday.mp4"]);
        f.query = "size:<1KB".into();
        assert_eq!(names(&visible(&files, &f, &channel)), ["readme"]);
        f.query.clear();
        f.sort = 11;
        assert_eq!(
            names(&visible(&files, &f, &channel)),
            ["holiday.mp4", "readme"]
        );
    }
    #[test]
    fn filtering_sorting_and_counts() {
        let mut bot = file("cover.jpg", "image/jpeg", 2, 50, 10);
        bot.uploader_is_bot = true;
        bot.in_library = false;
        bot.message_id = Some(1);
        let files = vec![
            file("cat.png", "image/png", 1, 30, 300),
            file("Theme.flac", "audio/flac", 2, 20, 900),
            file("notes.txt", "text/plain", 1, 10, 5),
            bot,
        ];
        let mut f = Filters {
            folder: -1,
            ..Filters::default()
        };

        // Bot posts are hidden unless asked for.
        assert_eq!(
            names(&visible(&files, &f, &channel)),
            ["cat.png", "Theme.flac", "notes.txt"]
        );
        f.show_bots = true;
        assert_eq!(visible(&files, &f, &channel).len(), 4);
        f.library_only = true;
        assert_eq!(visible(&files, &f, &channel).len(), 3);
        f.library_only = false;

        f.category = IMAGE;
        assert_eq!(
            names(&visible(&files, &f, &channel)),
            ["cover.jpg", "cat.png"]
        );
        f.category = 0;
        f.folder = 1;
        assert_eq!(
            names(&visible(&files, &f, &channel)),
            ["cat.png", "notes.txt"]
        );
        f.folder = -1;

        // Search matches names, types, uploaders and folders; every word must match.
        f.query = "flac".into();
        assert_eq!(names(&visible(&files, &f, &channel)), ["Theme.flac"]);
        f.query = "#lobby image".into();
        assert_eq!(names(&visible(&files, &f, &channel)), ["cat.png"]);
        f.query = "alice".into();
        assert_eq!(visible(&files, &f, &channel).len(), 4);
        f.query.clear();

        f.sort = 2;
        assert_eq!(
            names(&visible(&files, &f, &channel)),
            ["cat.png", "cover.jpg", "notes.txt", "Theme.flac"]
        );
        f.sort = 4;
        assert_eq!(names(&visible(&files, &f, &channel))[0], "Theme.flac");
        f.sort = 1;
        assert_eq!(names(&visible(&files, &f, &channel))[0], "notes.txt");

        // Category counts stay within the folder; folder counts within the category.
        f.folder = 1;
        f.category = IMAGE;
        let (cats, folders, all) = counts(&files, &f, &channel);
        assert_eq!(cats[0], (0, 2));
        assert_eq!(cats[IMAGE as usize], (IMAGE, 1));
        assert_eq!(cats[DOCUMENT as usize], (DOCUMENT, 1));
        assert_eq!(folders.get(&1), Some(&1));
        assert_eq!(folders.get(&2), Some(&1));
        assert_eq!(all, 2);
    }
}
