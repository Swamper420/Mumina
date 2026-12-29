//! Pure view logic of Files: file kinds, type labels, and what a place shows with a search, a type
//! filter and a sort order.

use std::collections::HashMap;

use mumina_client_core::SharedFileView;

use super::tree::{Place, Tree, by_name};

/// `FileTile.kind` / category ids (0 is a folder, or everything).
pub const IMAGE: i32 = 1;
pub const VIDEO: i32 = 2;
pub const AUDIO: i32 = 3;
pub const DOCUMENT: i32 = 4;
pub const ARCHIVE: i32 = 5;
pub const OTHER: i32 = 6;

pub const CATEGORIES: [(i32, &str); 7] = [
    (0, "Everything"),
    (IMAGE, "Images"),
    (VIDEO, "Videos"),
    (AUDIO, "Music and audio"),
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

/// Where one is and what one looks for there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spot {
    pub place: Place,
    pub category: i32,
    pub query: String,
}

/// What a place shows.
#[derive(Default)]
pub struct Listing<'a> {
    pub folders: Vec<Place>,
    pub files: Vec<&'a SharedFileView>,
    /// Files of several folders in one list, so each should say where it is.
    pub flat: bool,
    /// Files of each category in `CATEGORIES`, whatever the type filter is.
    pub types: [usize; CATEGORIES.len()],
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
fn matches_query(file: &SharedFileView, location: &str, tokens: &[Term]) -> bool {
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
                &location.to_owned(),
            ]
            .iter()
            .any(|text| mumina_protocol::search::match_token(text, word).is_some())
        }
    })
}

/// What is in `spot`. A folder shows its folders and its own files; a search or a type filter looks
/// through everything below it.
#[must_use]
pub fn listing<'a>(
    tree: &Tree<'_>,
    files: impl Iterator<Item = &'a SharedFileView>,
    spot: &Spot,
    sort: usize,
    opened: &[String],
) -> Listing<'a> {
    let tokens = tokens(&spot.query);
    let place = spot.place;
    let virtual_place = matches!(place, Place::All | Place::Mine | Place::Opened);
    let looking = !tokens.is_empty() || spot.category != 0;
    let mut out = Listing {
        flat: virtual_place || looking,
        ..Listing::default()
    };
    let below = tree.below(place);
    if !looking {
        out.folders = tree.children(place).to_vec();
    } else if spot.category == 0 {
        let named = |p: &Place| {
            let name = tree.name(*p);
            !matches!(p, Place::Chat(_))
                && tokens.iter().all(|t| match t {
                    Term::Word(word) => mumina_protocol::search::match_token(&name, word).is_some(),
                    _ => false,
                })
        };
        out.folders = below.iter().copied().filter(named).collect();
        out.folders
            .sort_by(|a, b| by_name(&tree.name(*a), &tree.name(*b)));
    }
    if sort == 3 {
        out.folders.reverse();
    }

    // Where the files of each place are, for the places that count here.
    let places = match place {
        Place::Mine | Place::Opened => tree.below(Place::All),
        _ => below,
    };
    let locations: HashMap<Place, String> = std::iter::once(place)
        .chain(places)
        .map(|p| (p, tree.path_text(p)))
        .collect();
    for file in files {
        let at = Place::of(file);
        let location = match locations.get(&at) {
            Some(known) => known.as_str(),
            // A channel that is gone from the list.
            None if virtual_place => "",
            None => continue,
        };
        let listed = match place {
            Place::Mine => file.own,
            Place::Opened => opened.contains(&file.media_id),
            _ => true,
        };
        if !listed || !matches_query(file, location, &tokens) {
            continue;
        }
        let kind = kind_of(&file.mime_type, &file.filename);
        out.types[0] += 1;
        if let Some(count) = usize::try_from(kind)
            .ok()
            .and_then(|k| out.types.get_mut(k))
        {
            *count += 1;
        }
        if (out.flat || at == place) && (spot.category == 0 || kind == spot.category) {
            out.files.push(file);
        }
    }
    sort_files(&mut out.files, sort);
    if place == Place::Opened {
        out.files
            .sort_by_key(|file| opened.iter().position(|id| *id == file.media_id));
    }
    out
}

/// Put files in the order `SORT_OPTIONS[sort]`.
fn sort_files(files: &mut [&SharedFileView], sort: usize) {
    let names = |a: &&SharedFileView, b: &&SharedFileView| {
        by_name(&a.filename, &b.filename).then_with(|| a.media_id.cmp(&b.media_id))
    };
    let newest = |a: &&SharedFileView, b: &&SharedFileView| {
        b.created_at_unix_ms
            .cmp(&a.created_at_unix_ms)
            .then_with(|| a.media_id.cmp(&b.media_id))
    };
    match sort {
        1 => files.sort_by(|a, b| newest(b, a)),
        2 => files.sort_by(names),
        3 => files.sort_by(|a, b| names(b, a)),
        4 => files.sort_by(|a, b| b.byte_len.cmp(&a.byte_len).then_with(|| newest(a, b))),
        5 => files.sort_by(|a, b| a.byte_len.cmp(&b.byte_len).then_with(|| newest(a, b))),
        6..=11 => files.sort_by(|a, b| {
            let key = |v: &SharedFileView| match sort {
                6 | 7 => v.details.modified_ms.map(i128::from),
                8 | 9 => v
                    .details
                    .dimensions
                    .map(|(w, h)| i128::from(w) * i128::from(h)),
                _ => v.details.duration_ms.map(i128::from),
            };
            match (key(a), key(b)) {
                (Some(x), Some(y)) if sort.is_multiple_of(2) => y.cmp(&x),
                (Some(x), Some(y)) => x.cmp(&y),
                // Unknown values go last.
                (x, y) => y.cmp(&x),
            }
            .then_with(|| newest(a, b))
        }),
        _ => files.sort_by(newest),
    }
}

/// "3 folders · 24 files · 1.2 GiB".
#[must_use]
pub fn amount(folders: usize, files: usize, bytes: u64) -> String {
    let many = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let mut parts = Vec::new();
    if folders > 0 {
        parts.push(many(folders, "folder"));
    }
    if files > 0 {
        parts.push(many(files, "file"));
        parts.push(crate::ui_util::format_bytes(bytes));
    }
    if parts.is_empty() {
        return "Empty".into();
    }
    parts.join(" · ")
}

/// Human text for where a file is shared.
#[must_use]
pub fn where_text(file: &SharedFileView) -> &'static str {
    match (file.in_library, file.message_id.is_some()) {
        (true, true) => "Here and in chat",
        (true, false) => "Here only",
        _ => "In chat only",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tree::tests::{file, folder};
    use mumina_client_core::{SharedFilesStatus, SharedFilesView};

    fn named(name: &str, mime: &str, created: i64, bytes: u64) -> SharedFileView {
        let mut f = file(name, 1, None);
        f.mime_type = mime.into();
        f.created_at_unix_ms = created;
        f.byte_len = bytes;
        f
    }

    /// "cat.png" and "notes.txt" in #lobby, "Theme.flac" in "Folder 7" of #music, and a bot's
    /// "cover.jpg" posted in the chat of #music.
    fn library() -> (Vec<(u16, String)>, SharedFilesView) {
        let mut song = named("Theme.flac", "audio/flac", 20, 900);
        (song.channel_id, song.folder_id) = (2, Some(7));
        let mut cover = named("cover.jpg", "image/jpeg", 50, 10);
        cover.channel_id = 2;
        cover.uploader_is_bot = true;
        cover.in_library = false;
        cover.message_id = Some(1);
        let mut cat = named("cat.png", "image/png", 30, 300);
        cat.own = true;
        let view = SharedFilesView {
            status: SharedFilesStatus::Ready,
            files: vec![cat, song, named("notes.txt", "text/plain", 10, 5), cover],
            folders: vec![folder(7, 2, None)],
        };
        (vec![(1, "lobby".into()), (2, "music".into())], view)
    }

    fn seen(place: Place, category: i32, query: &str, sort: usize) -> (Vec<Place>, Vec<String>) {
        let (channels, view) = library();
        let tree = Tree::new(&channels, Some(&view), |_| true);
        let spot = Spot {
            place,
            category,
            query: query.into(),
        };
        let opened = [
            view.files[2].media_id.clone(),
            view.files[0].media_id.clone(),
        ];
        let list = listing(&tree, view.files.iter(), &spot, sort, &opened);
        let names = list.files.iter().map(|f| f.filename.clone()).collect();
        (list.folders, names)
    }

    #[test]
    fn kinds_from_mime_and_extension() {
        assert_eq!(kind_of("image/png", "a"), IMAGE);
        assert_eq!(kind_of("video/mp4", "a"), VIDEO);
        assert_eq!(kind_of("audio/flac", "a"), AUDIO);
        assert_eq!(kind_of("application/zip", "a"), ARCHIVE);
        assert_eq!(kind_of("application/pdf", "a"), DOCUMENT);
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
    fn a_folder_shows_what_is_in_it_and_a_search_what_is_below_it() {
        let music = Place::Channel(2);
        let inside = Place::Folder(7);
        assert_eq!(
            seen(music, 0, "", 0),
            (vec![inside, Place::Chat(2)], vec![])
        );
        assert_eq!(seen(inside, 0, "", 0).1, ["Theme.flac"]);
        assert_eq!(seen(Place::Chat(2), 0, "", 0).1, ["cover.jpg"]);
        assert_eq!(
            seen(music, AUDIO, "", 0),
            (vec![], vec!["Theme.flac".into()])
        );
        assert_eq!(seen(music, 0, "flac", 0).1, ["Theme.flac"]);
        assert_eq!(seen(Place::Channel(1), 0, "flac", 0).1, [""; 0]);
        // Folders are found by name, the files in them by where they are.
        let (folders, files) = seen(Place::All, 0, "folder", 0);
        assert_eq!((folders, files), (vec![inside], vec!["Theme.flac".into()]));
        assert_eq!(seen(Place::All, 0, "#lobby image", 0).1, ["cat.png"]);
    }

    #[test]
    fn the_first_page_has_every_channel_and_the_newest_files() {
        let (folders, files) = seen(Place::All, 0, "", 0);
        assert_eq!(folders, [Place::Channel(1), Place::Channel(2)]);
        assert_eq!(files, ["cover.jpg", "cat.png", "Theme.flac", "notes.txt"]);
        assert_eq!(
            seen(Place::Mine, 0, "", 0),
            (vec![], vec!["cat.png".into()])
        );
        // The last one opened comes first, whatever the sort order is.
        assert_eq!(seen(Place::Opened, 0, "", 2).1, ["notes.txt", "cat.png"]);
    }

    #[test]
    fn sorting() {
        let sorted = |sort| seen(Place::All, 0, "", sort).1;
        assert_eq!(sorted(1)[0], "notes.txt");
        assert_eq!(
            sorted(2),
            ["cat.png", "cover.jpg", "notes.txt", "Theme.flac"]
        );
        assert_eq!(sorted(3)[0], "Theme.flac");
        assert_eq!(sorted(4)[0], "Theme.flac");
        assert_eq!(sorted(5)[0], "notes.txt");
    }

    #[test]
    fn types_are_counted_whatever_the_filter_is() {
        let (channels, view) = library();
        let tree = Tree::new(&channels, Some(&view), |_| true);
        let mut spot = Spot::default();
        for category in [0, IMAGE] {
            spot.category = category;
            let types = listing(&tree, view.files.iter(), &spot, 0, &[]).types;
            assert_eq!(types, [4, 2, 0, 1, 1, 0, 0]);
        }
    }

    #[test]
    fn structured_search_and_unknown_metadata() {
        let mut clip = named("holiday.mp4", "video/mp4", 100, 2_000_000);
        clip.details.duration_ms = Some(300);
        let files = [named("readme", "text/plain", 200, 5), clip];
        let channels = [(1, "lobby".to_string())];
        let tree = Tree::new(&channels, None, |_| true);
        let found = |query: &str, sort| -> Vec<_> {
            let spot = Spot {
                query: query.into(),
                ..Spot::default()
            };
            let list = listing(&tree, files.iter(), &spot, sort, &[]);
            list.files.iter().map(|f| f.filename.as_str()).collect()
        };
        let query = "holdiay ext:MP4 from:ali size:>1MB before:2025-01-01";
        assert_eq!(found(query, 0), ["holiday.mp4"]);
        assert_eq!(found("size:<1KB", 0), ["readme"]);
        assert_eq!(found("size:lots", 0), [""; 0]);
        assert_eq!(found("", 11), ["holiday.mp4", "readme"]);
    }

    #[test]
    fn amounts() {
        assert_eq!(amount(0, 0, 0), "Empty");
        assert_eq!(amount(1, 0, 0), "1 folder");
        assert_eq!(amount(2, 1, 1024), "2 folders · 1 file · 1.0 KiB");
    }
}
